//! `[tuning]`: the numbers a game is tuned by, read by scripts and set by tools.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const PROJECT: &str = "scene = \"scene.toml\"\nscripts = [\"main.luau\"]\n\n[tuning]\nspeed = { value = 2, min = 0, max = 10, step = 0.5 }\ngravity = 9\n\n[input]\nactions = [\"go\"]\nrecording = [{ steps = 10, go = 1 }]\n";

/// A ball that moves `tuning.speed` a step while `go` is held, and says what the value
/// was when the script loaded.
const SCRIPT: &str = "local AT_LOAD = tuning.speed\nfunction step(dt)\n    local ball = find(\"ball\")\n    if input.held(\"go\") then\n        set(ball, \"Transform\", \"x\", get(ball, \"Transform\", \"x\") + tuning.speed)\n    end\n    state.at_load = AT_LOAD\nend\n";

fn session(project: &str, script: &str) -> Result<Session, frost_remote::RemoteError> {
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("scene.toml".to_owned(), b"[ball]\nTransform = { x = 0 }\n".to_vec()),
        ("main.luau".to_owned(), script.as_bytes().to_vec()),
    ];
    Session::from_files(Path::new("game.toml"), files)
}

fn served() -> Server {
    Server::new(session(PROJECT, SCRIPT).unwrap(), Dialect::Protocol, Trust::Write)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

fn ok(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = call(server, method, params);
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

fn x(server: &mut Server) -> f64 {
    ok(server, "world.get", json!({"entity": "ball"}))["components"]["Transform"]["x"].as_f64().unwrap()
}

fn at_load(server: &mut Server) -> Value {
    ok(server, "script.state", json!({}))["states"]["main.luau"]["at_load"].clone()
}

#[test]
fn a_tuning_value_is_listed_set_and_stays_set_when_the_game_is_loaded_again() {
    let mut server = served();
    let listed = ok(&mut server, "game.info", json!({}))["tuning"].clone();
    assert_eq!(
        listed,
        json!([
            {"name": "gravity", "value": 9.0, "default": 9.0, "min": null, "max": null, "step": null, "about": null},
            {"name": "speed", "value": 2.0, "default": 2.0, "min": 0.0, "max": 10.0, "step": 0.5, "about": null},
        ])
    );
    assert_eq!(ok(&mut server, "input.history", json!({}))["tuning"], json!([]));
    let plain = ok(&mut server, "game.seek", json!({"step": 10}));
    assert_eq!((x(&mut server), at_load(&mut server)), (20.0, json!(2)));

    // Set while the game runs: read from the next step on; a local keeps its copy.
    ok(&mut server, "input.set", json!({"player": 0, "action": "go", "value": 1}));
    let set = ok(&mut server, "tuning.set", json!({"name": "speed", "value": 3}));
    assert_eq!(
        (&set["name"], &set["value"], &set["step"]),
        (&json!("speed"), &json!(3.0), &json!(10)),
        "{set}"
    );
    let applies = set["applies"].as_str().unwrap();
    assert!(
        applies.starts_with("Now, where a script reads tuning.speed as it uses it.")
            && applies.contains("not until game.reset or game.seek"),
        "{set}"
    );
    ok(&mut server, "game.step", json!({}));
    assert_eq!((x(&mut server), at_load(&mut server)), (23.0, json!(2)));
    assert_eq!(
        ok(&mut server, "input.history", json!({}))["tuning"],
        json!([{"step": 10, "name": "speed", "value": 3.0}])
    );

    // Loaded again: the value is in place before the script loads, from step 0.
    ok(&mut server, "game.reset", json!({}));
    assert_eq!(ok(&mut server, "game.info", json!({}))["tuning"][1]["value"], 3.0);
    assert_eq!(
        ok(&mut server, "input.history", json!({}))["tuning"],
        json!([{"step": 0, "name": "speed", "value": 3.0}])
    );
    let tuned = ok(&mut server, "game.seek", json!({"step": 10}));
    assert_eq!((x(&mut server), at_load(&mut server)), (30.0, json!(3)));
    assert!(tuned["checksum"] != plain["checksum"], "the same recording, another value, another game");
    // The value itself is not in the checksum: one that changes nothing changes nothing.
    let before = ok(&mut server, "tuning.set", json!({"name": "gravity", "value": 1}));
    assert_eq!(ok(&mut server, "game.info", json!({}))["checksum"], tuned["checksum"], "{before}");

    // A snapshot holds the values. (A reset put every input at rest.)
    ok(&mut server, "input.set", json!({"player": 0, "action": "go", "value": 1}));
    let kept = ok(&mut server, "game.snapshot", json!({}))["id"].clone();
    ok(&mut server, "tuning.set", json!({"name": "speed", "value": 5}));
    ok(&mut server, "game.step", json!({}));
    assert_eq!(x(&mut server), 35.0);
    ok(&mut server, "game.restore", json!({"id": kept}));
    assert_eq!(ok(&mut server, "game.info", json!({}))["tuning"][1]["value"], 3.0);
    ok(&mut server, "game.step", json!({}));
    assert_eq!(x(&mut server), 33.0);
    assert_eq!(ok(&mut server, "input.history", json!({}))["tuning"].as_array().unwrap().len(), 2);

    // Back to the project's own value: nothing is carried any more.
    ok(&mut server, "tuning.set", json!({"name": "speed", "value": 2}));
    ok(&mut server, "tuning.set", json!({"name": "gravity", "value": 9}));
    assert_eq!(ok(&mut server, "game.seek", json!({"step": 10}))["checksum"], plain["checksum"]);
    assert_eq!(ok(&mut server, "input.history", json!({}))["tuning"], json!([]));
}

#[test]
fn a_value_out_of_its_range_and_a_name_the_project_does_not_have_are_refused() {
    let mut server = served();
    let over = call(&mut server, "tuning.set", json!({"name": "speed", "value": 10.5}));
    assert_eq!(over["error"]["data"]["code"], "E0435", "{over}");
    let said = over["error"]["message"].as_str().unwrap();
    assert!(said.contains("`speed` cannot be 10.5: it is from 0 to 10."), "{said}");
    let unknown = call(&mut server, "tuning.set", json!({"name": "sped", "value": 1}));
    let said = unknown["error"]["message"].as_str().unwrap();
    assert!(said.starts_with("E0415") && said.contains("gravity, speed"), "{said}");
    assert_eq!(ok(&mut server, "game.info", json!({}))["tuning"][1]["value"], 2.0);

    // In a script: a misspelt name is an error with the names there are, and so is a write.
    let typo =
        session(PROJECT, "function step(dt)\n    local s = tuning.sped\nend\n").unwrap().step().unwrap_err();
    let said = typo.to_string();
    assert!(
        said.contains("there is no tuning value named \"sped\". The project's: gravity, speed."),
        "{said}"
    );
    let write = session(PROJECT, "tuning.speed = 4\n").err().unwrap().to_string();
    assert!(write.contains("`tuning.speed` cannot be written by a script"), "{write}");

    // In the project file.
    for (entry, says) in [
        ("speed = \"fast\"", "tuning.speed"),
        ("speed = { value = 11, max = 10 }", "has a range its value is not in"),
        ("speed = { min = 0 }", "has no `value`"),
        ("speed = { value = 1, step = 0 }", "a `step` is more than 0"),
        ("speed = { value = 1, most = 2 }", "tuning.speed.most"),
    ] {
        let project = format!("scene = \"scene.toml\"\n\n[tuning]\n{entry}\n");
        let error = session(&project, "").err().unwrap().to_string();
        assert!(error.contains(says), "{entry}: {error}");
    }
}
