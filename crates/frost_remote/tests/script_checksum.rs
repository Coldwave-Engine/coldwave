//! The script reads the same completed world the protocol reports, without hashing
//! its observations back into that world. The fixture prints, and tests inspect its log.
#![cfg(all(feature = "protocol", feature = "script", feature = "anim"))]

mod common;

use std::path::Path;

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const PROBE: &str = include_str!("../../../fixtures/checksum/probe.luau");
const AFTER: &str = include_str!("../../../fixtures/checksum/after.luau");
const PROJECT: &str = include_str!("../../../fixtures/checksum/sample.toml");
const SCENE: &str = include_str!("../../../fixtures/checksum/scene.toml");

fn game(project: &str, scripts: &[(&str, &str)]) -> Server {
    let mut files =
        vec![("game.toml".to_owned(), project.to_owned()), ("scene.toml".to_owned(), SCENE.to_owned())];
    files.extend(scripts.iter().map(|(name, code)| ((*name).to_owned(), (*code).to_owned())));
    Server::new(
        Session::from_files(Path::new("game.toml"), files).unwrap(),
        Dialect::Protocol,
        Trust::Trusted,
    )
}

fn fixture() -> Server {
    game(PROJECT, &[("probe.luau", PROBE), ("after.luau", AFTER)])
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    common::send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
}

fn ok(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = call(server, method, params);
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

fn checksum(server: &mut Server) -> Value {
    ok(server, "game.info", json!({}))["checksum"].clone()
}

fn cursor(server: &mut Server) -> Value {
    ok(server, "log.since", json!({}))["made"].clone()
}

fn reads(server: &mut Server, after: Value, expected: &Value, count: usize) {
    let log = ok(server, "log.since", json!({"after": after}));
    let lines = log["lines"].as_array().unwrap();
    assert_eq!(lines.len(), count, "{log}");
    for line in lines {
        assert_eq!(&line["text"], expected, "{line}");
    }
    let text = expected.as_str().unwrap();
    assert_eq!(text.len(), 16);
    assert!(text.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)));
}

#[test]
fn each_read_is_the_previous_completed_step_and_changes_nothing() {
    let mut observed = fixture();
    let silent =
        |code: &str| code.lines().filter(|line| !line.contains("print(")).collect::<Vec<_>>().join("\n");
    let mut plain = game(PROJECT, &[("probe.luau", &silent(PROBE)), ("after.luau", &silent(AFTER))]);
    let initial = checksum(&mut observed);
    reads(&mut observed, json!(0), &initial, 1);
    assert_eq!(initial, checksum(&mut plain));
    for step in 1..=8 {
        let before = checksum(&mut observed);
        let after = cursor(&mut observed);
        let done = ok(&mut observed, "game.step", json!({}));
        let baseline = ok(&mut plain, "game.step", json!({}));
        assert_eq!(done["step"], step);
        assert_eq!(done["checksum"], baseline["checksum"]);
        assert_eq!(done["checksum"], checksum(&mut observed));
        assert_ne!(before, done["checksum"]);
        reads(&mut observed, after, &before, 3);
    }
}

#[test]
fn restores_seeks_and_between_step_edits_keep_the_completed_value() {
    let mut server = fixture();
    ok(&mut server, "game.step", json!({"steps": 3}));
    let completed = checksum(&mut server);
    ok(&mut server, "world.set", json!({"entity": "probe", "component": "Probe", "field": "n", "value": 50}));
    assert_ne!(completed, checksum(&mut server));
    let id = ok(&mut server, "game.snapshot", json!({}))["id"].clone();
    let bytes = server.session().moment();
    for restore in 0..3 {
        if restore == 1 {
            ok(&mut server, "game.restore", json!({"id": id}));
        } else if restore == 2 {
            server.session().put_moment(&bytes).unwrap();
        }
        let after = cursor(&mut server);
        ok(&mut server, "game.step", json!({}));
        reads(&mut server, after, &completed, 3);
    }
    ok(&mut server, "game.seek", json!({"step": 2}));
    let completed = checksum(&mut server);
    let after = cursor(&mut server);
    ok(&mut server, "game.step", json!({}));
    reads(&mut server, after, &completed, 3);
}

#[test]
fn a_failed_step_never_publishes_a_partial_checksum() {
    let (body, _) = PROBE.rsplit_once("\nend").unwrap();
    let code = format!("{body}\n    if get(probe, \"Probe\", \"n\") == 2 then error(\"failed\") end\nend\n");
    let mut server = game(PROJECT, &[("probe.luau", &code), ("after.luau", AFTER)]);
    ok(&mut server, "game.step", json!({}));
    let completed = checksum(&mut server);
    assert!(call(&mut server, "game.step", json!({})).get("error").is_some());
    let id = ok(&mut server, "game.snapshot", json!({}))["id"].clone();
    let bytes = server.session().moment();
    for restore in 0..3 {
        if restore == 1 {
            ok(&mut server, "game.restore", json!({"id": id}));
        } else if restore == 2 {
            server.session().put_moment(&bytes).unwrap();
        }
        let after = cursor(&mut server);
        ok(&mut server, "game.step", json!({}));
        reads(&mut server, after, &completed, 3);
    }
}

#[test]
fn scene_callbacks_and_pending_scene_requests_are_in_the_boundary() {
    let project = PROJECT.replace("scripts =", "scenes = [\"next.toml\"]\nscripts =");
    let code = r#"
function on_scene(name)
    print(world.checksum())
    if name == "scene.toml" then scene.load("next.toml") end
end
function step(dt)
    print(world.checksum())
    set(find("probe"), "Probe", "n", 9)
    print(world.checksum())
end
"#;
    let mut server = game(&project, &[("probe.luau", code), ("after.luau", AFTER), ("next.toml", SCENE)]);
    let completed = checksum(&mut server);
    assert_ne!(
        completed,
        ok(&mut server, "log.since", json!({}))["lines"][0]["text"],
        "pending scene is part of the checksum"
    );
    // An ordinary whole moment omits CSUM and derives it from the restored world
    // and pending scene, including when restoring into another session.
    let moment = server.session().moment();
    let mut server = game(&project, &[("probe.luau", code), ("after.luau", AFTER), ("next.toml", SCENE)]);
    server.session().put_moment(&moment).unwrap();
    let after = cursor(&mut server);
    ok(&mut server, "game.step", json!({}));
    reads(&mut server, after, &completed, 4);
    let completed = checksum(&mut server);
    let after = cursor(&mut server);
    ok(&mut server, "game.step", json!({}));
    reads(&mut server, after, &completed, 3);
}

/// The fixture's code with no line that prints or is a comment: no word of it names the
/// checksum, so the game does not work it out.
fn quiet(code: &str) -> String {
    code.lines()
        .filter(|line| !line.contains("print(") && !line.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_script_that_first_names_the_checksum_in_a_reload_reads_the_last_step_s() {
    let mut server = game(PROJECT, &[("probe.luau", &quiet(PROBE)), ("after.luau", &quiet(AFTER))]);
    let mut plain = fixture();
    ok(&mut server, "game.step", json!({"steps": 3}));
    ok(&mut plain, "game.step", json!({"steps": 3}));
    let completed = checksum(&mut server);
    assert_eq!(completed, checksum(&mut plain), "reading it changes nothing");
    server.session().reload("after.luau", AFTER).unwrap();
    let after = cursor(&mut server);
    ok(&mut server, "game.step", json!({}));
    reads(&mut server, after, &completed, 1);
    let completed = checksum(&mut server);
    let after = cursor(&mut server);
    ok(&mut server, "game.step", json!({}));
    reads(&mut server, after, &completed, 1);
}

#[test]
fn a_snapshot_kept_before_the_checksum_was_read_gives_its_world_s() {
    let mut server = game(PROJECT, &[("probe.luau", &quiet(PROBE)), ("after.luau", &quiet(AFTER))]);
    ok(&mut server, "game.step", json!({"steps": 2}));
    let completed = checksum(&mut server);
    let id = ok(&mut server, "game.snapshot", json!({}))["id"].clone();
    let bytes = server.session().moment();
    ok(&mut server, "game.step", json!({"steps": 2}));
    server.session().reload("after.luau", AFTER).unwrap();
    for restore in 0..2 {
        if restore == 0 {
            ok(&mut server, "game.restore", json!({"id": id}));
        } else {
            server.session().put_moment(&bytes).unwrap();
        }
        let after = cursor(&mut server);
        ok(&mut server, "game.step", json!({}));
        reads(&mut server, after, &completed, 1);
    }
}

#[test]
fn a_name_put_together_while_the_game_runs_is_refused() {
    let code = "function step(dt)\n    print(world[\"check\" .. \"sum\"]())\nend\n";
    let mut server = game(PROJECT, &[("probe.luau", code), ("after.luau", &quiet(AFTER))]);
    let reply = call(&mut server, "game.step", json!({}));
    assert!(reply["error"].to_string().contains("was not kept"), "{reply}");
}

#[cfg(feature = "debug")]
#[test]
fn a_debugger_stop_does_not_publish_a_half_step() {
    let mut server = fixture();
    let completed = checksum(&mut server);
    ok(&mut server, "debug.attach", json!({}));
    let line = PROBE.lines().position(|line| line.contains("    set(")).unwrap() + 1;
    ok(&mut server, "debug.breakpoints", json!({"file": "probe.luau", "lines": [line]}));
    let after = cursor(&mut server);
    ok(&mut server, "game.step", json!({}));
    assert_eq!(server.session().steps(), 1);
    ok(&mut server, "debug.continue", json!({}));
    reads(&mut server, after, &completed, 3);
    let completed = checksum(&mut server);
    let after = cursor(&mut server);
    ok(&mut server, "game.step", json!({}));
    ok(&mut server, "debug.continue", json!({}));
    reads(&mut server, after, &completed, 3);
}

#[cfg(feature = "dotnet")]
#[test]
fn csharp_and_luau_read_the_same_completed_world() {
    let project = PROJECT.replace("\"after.luau\"", "\"after.luau\", \"probe.cs\"");
    let mut server = game(
        &project,
        &[
            ("probe.luau", PROBE),
            ("after.luau", AFTER),
            ("probe.cs", include_str!("../../../fixtures/checksum/probe.cs")),
        ],
    );
    let completed = checksum(&mut server);
    reads(&mut server, json!(0), &completed, 2);
    for _ in 0..8 {
        let completed = checksum(&mut server);
        let after = cursor(&mut server);
        ok(&mut server, "game.step", json!({}));
        reads(&mut server, after, &completed, 5);
    }
}
