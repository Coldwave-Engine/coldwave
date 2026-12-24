//! What the game's text names: graph.uses and script.complete, read from the text.

mod common;

use std::path::{Path, PathBuf};

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let reply =
        send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string());
    assert!(reply.get("error").is_none(), "{method} failed: {reply}");
    reply["result"].clone()
}

fn ballast() -> (Server, PathBuf) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ballast");
    let session = Session::load(&folder.join("game.toml")).unwrap();
    (Server::new(session, Dialect::Protocol, Trust::Read), folder)
}

/// The text at a line and a UTF-16 column of a file.
fn at(folder: &Path, file: &str, line: u64, column: u64, length: usize) -> String {
    let text = std::fs::read_to_string(folder.join(file)).unwrap();
    let line = text.lines().nth(line as usize - 1).unwrap();
    let units: Vec<u16> = line.encode_utf16().collect();
    let from = column as usize - 1;
    String::from_utf16(&units[from..(from + length).min(units.len())]).unwrap()
}

#[test]
fn every_use_of_a_name_points_at_its_text_in_the_scripts_the_scenes_and_the_project() {
    let (mut server, folder) = ballast();
    for (kind, name, hows) in [
        ("part", "Hero", &["project", "scene"][..]),
        ("thing", "hero", &["scene", "find"][..]),
        ("action", "jump", &["project", "input.held"][..]),
        ("field", "shown", &["set"][..]),
        ("part", "Node", &["set"][..]),
    ] {
        let answer = ask(&mut server, "graph.uses", json!({"kind": kind, "name": name}));
        assert_eq!((&answer["read"], &answer["columns"]), (&json!("text"), &json!("utf16")));
        let uses = answer["uses"].as_array().unwrap();
        assert!(!uses.is_empty(), "{kind} {name}: {answer}");
        for one in uses {
            let (file, line, column) = (
                one["file"].as_str().unwrap(),
                one["line"].as_u64().unwrap(),
                one["column"].as_u64().unwrap(),
            );
            assert_eq!(
                at(&folder, file, line, column, name.encode_utf16().count()),
                name,
                "{kind} {name}: {one}"
            );
        }
        for how in hows {
            assert!(uses.iter().any(|one| one["how"] == *how), "{kind} {name} has no use by {how}: {answer}");
        }
    }
    let none = ask(&mut server, "graph.uses", json!({"kind": "part", "name": "NoSuchPart"}));
    assert_eq!(none["uses"], json!([]));
    let wrong = send(&mut server, &json!({"jsonrpc": "2.0", "id": 1, "method": "graph.uses", "params": {"kind": "colour", "name": "x"}}).to_string());
    assert_eq!(wrong["error"]["data"]["code"], "E0413");
}

/// A small game with a part, a tuning key, actions and a thing.
fn small() -> Server {
    let project = "scene = \"s.toml\"\nscripts = [\"go.luau\"]\n\n[components]\nFoe = { health = 3, kind = \"\" }\n\n[tuning]\nspeed = 2\nspin = 1\n\n[input]\nactions = [\"jump\", \"fire\"]\n";
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), b"[ant]\nFoe = { health = 1 }\n\n[bee]\nFoe = {}\n".to_vec()),
        ("go.luau".to_owned(), b"function step(dt) send(\"hurt\", nil) end\n".to_vec()),
    ];
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, Trust::Read)
}

fn labels(answer: &Value) -> Vec<&str> {
    answer["items"].as_array().unwrap().iter().map(|item| item["label"].as_str().unwrap()).collect()
}

#[test]
fn a_place_in_a_script_being_written_is_offered_the_names_of_this_game_that_fit() {
    let mut server = small();
    let complete = |server: &mut Server, source: &str, line: u64, column: u64| {
        ask(
            server,
            "script.complete",
            json!({"file": "go.luau", "source": source, "line": line, "column": column}),
        )
    };
    let source = "local hp = get(e, \"F\nlocal k = get(e, \"Foe\", \"\")\nlocal s = tuning.sp\nif input.held(\"\") then end\nlocal who = find(\"\")\nevents(\"\")\n";
    let part = complete(&mut server, source, 1, 21);
    assert_eq!(
        (labels(&part), &part["from"], &part["read"]),
        // `Follow` and `For` are the engine's, in every game.
        (vec!["Follow", "For", "Foe"], &json!(20), &json!("text")),
        "{part}"
    );
    assert_eq!(part["items"][0]["kind"], "part");
    let fields = complete(&mut server, source, 2, 26);
    assert_eq!(labels(&fields), ["health", "kind"], "{fields}");
    let details: Vec<&Value> =
        fields["items"].as_array().unwrap().iter().map(|item| &item["detail"]).collect();
    assert_eq!(details, [&json!("Foe.health: whole number = 3"), &json!("Foe.kind: text = \"\"")]);
    let tuning = complete(&mut server, source, 3, 20);
    assert_eq!((labels(&tuning), &tuning["from"]), (vec!["speed", "spin"], &json!(18)), "{tuning}");
    assert_eq!(labels(&complete(&mut server, source, 4, 16)), ["jump", "fire"]);
    assert_eq!(labels(&complete(&mut server, source, 5, 19)), ["ant", "bee"]);
    assert_eq!(labels(&complete(&mut server, source, 6, 9)), ["hurt"], "the events the scripts send");
    // Where the engine knows no names go: nothing, said so.
    let nothing = complete(&mut server, source, 1, 3);
    assert_eq!(nothing["items"], json!([]));
    // A field the project declares is found in the project and the scene, by part.
    let uses = ask(&mut server, "graph.uses", json!({"kind": "field", "name": "health", "part": "Foe"}));
    let places: Vec<(&str, u64, &str)> = uses["uses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (one["file"].as_str().unwrap(), one["line"].as_u64().unwrap(), one["how"].as_str().unwrap())
        })
        .collect();
    assert_eq!(places, [("game.toml", 5, "project"), ("s.toml", 2, "scene")]);
    let tuning = ask(&mut server, "graph.uses", json!({"kind": "tuning", "name": "spin"}));
    assert_eq!(tuning["uses"], json!([{"file": "game.toml", "line": 9, "column": 1, "how": "project"}]));
}

#[test]
fn a_program_without_the_test_of_a_change_says_so() {
    let mut server = small();
    let reply = send(
        &mut server,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "change.test", "params": {"says": ["Foe.health"]}})
            .to_string(),
    );
    assert_eq!(reply["error"]["data"]["code"], "E0452", "{reply}");
}

/// Who plays a clip: where the project declares it, the scene things that start with it
/// and the script lines that set it with the name written out.
#[test]
fn a_clip_s_uses_are_its_declaration_the_things_that_start_with_it_and_the_lines_that_set_it() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/anim");
    let session = Session::load(&folder.join("game.toml")).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let uses = |server: &mut Server, name: &str| {
        let answer = ask(server, "graph.uses", json!({"kind": "clip", "name": name}));
        let uses = answer["uses"].as_array().unwrap().clone();
        for one in &uses {
            let (file, line, column) = (
                one["file"].as_str().unwrap(),
                one["line"].as_u64().unwrap(),
                one["column"].as_u64().unwrap(),
            );
            assert_eq!(at(&folder, file, line, column, name.len()), name, "{one}");
        }
        uses.iter()
            .map(|one| {
                format!("{}:{} {}", one["file"].as_str().unwrap(), one["line"], one["how"].as_str().unwrap())
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        uses(&mut server, "walk"),
        ["anim.luau:32 set", "game.toml:23 project", "scene.toml:13 scene"]
    );
    assert_eq!(uses(&mut server, "bow"), ["anim.luau:26 set", "game.toml:25 project"]);
    assert_eq!(uses(&mut server, "turn"), ["game.toml:24 project", "scene.toml:18 scene"]);
    assert!(uses(&mut server, "time").is_empty() && uses(&mut server, "none").is_empty());
}
