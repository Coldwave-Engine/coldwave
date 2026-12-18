//! A step that fails: the game says which, that its world is that step's part way, and
//! which was the last good one.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
}

#[test]
fn a_failed_step_is_named_and_the_last_good_one_can_be_gone_back_to() {
    // The ball moves one a step; at step 5 the script moves it again and then fails.
    let project = "scene = \"s.toml\"\nscripts = [\"go.luau\"]\nreplay = { steps = 10, checksum = \"0000000000000000\" }\n";
    let script = "function step(dt)\n    local ball = find(\"ball\")\n    state.n = (state.n or 0) + 1\n    set(ball, \"Transform\", \"x\", get(ball, \"Transform\", \"x\") + 1)\n    if state.n == 5 then error(\"the ball is lost\") end\nend\n";
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), b"[ball]\nTransform = { x = 0, y = 0 }\n".to_vec()),
        ("go.luau".to_owned(), script.as_bytes().to_vec()),
    ];
    let mut server = Server::new(
        Session::from_files(Path::new("game.toml"), files).unwrap(),
        Dialect::Protocol,
        Trust::Write,
    );
    let info = |server: &mut Server| {
        let info = call(server, "game.info", json!({}))["result"].clone();
        (info["step"].clone(), info["failed_step"].clone(), info["whole"].clone())
    };
    assert_eq!(info(&mut server), (json!(0), Value::Null, json!(true)));
    call(&mut server, "game.step", json!({"steps": 4}));
    assert_eq!(info(&mut server), (json!(4), Value::Null, json!(true)));

    let failed = call(&mut server, "game.step", json!({}));
    assert_eq!(failed["error"]["data"]["code"], "E0302", "{failed}");
    // Counted, and the world is as the step left it part way: its write is in it.
    assert_eq!(info(&mut server), (json!(5), json!(5), json!(false)));
    let x = |server: &mut Server| {
        let got = call(server, "world.get", json!({"entity": "ball", "component": "Transform"}));
        got["result"]["components"]["Transform"]["x"].clone()
    };
    assert_eq!(x(&mut server), json!(5.0));

    // The last good step is brought back by a seek, and it is whole.
    call(&mut server, "game.seek", json!({"step": 4}));
    assert_eq!((info(&mut server), x(&mut server)), ((json!(4), Value::Null, json!(true)), json!(4.0)));
    // A snapshot keeps it either way.
    let failed = call(&mut server, "game.step", json!({}));
    assert!(failed.get("error").is_some());
    let kept = call(&mut server, "game.snapshot", json!({}))["result"]["id"].clone();
    call(&mut server, "game.seek", json!({"step": 2}));
    assert_eq!(info(&mut server).1, Value::Null);
    call(&mut server, "game.restore", json!({"id": kept}));
    assert_eq!(info(&mut server), (json!(5), json!(5), json!(false)));
    call(&mut server, "game.reset", json!({}));
    assert_eq!(info(&mut server), (json!(0), Value::Null, json!(true)));
}

/// A script mistake that only `step` meets is found by a check, which plays the game's
/// first second: the audit's mistakes that passed `frost check` and died at step 1 (a
/// component's name, a field's, a function's, an undefined global, a sound not listed
/// or misspelt) and one that dies at step 30.
#[test]
fn a_check_plays_the_first_second_and_reports_the_step_that_fails() {
    let checked = |body: &str| -> Value {
        let project =
            "scene = \"s.toml\"\nscripts = [\"go.luau\"]\n\n[components]\nPlayer = { speed = 1.0 }\n";
        let script = format!("function step(dt)\n    local player = find(\"player\")\n    state.n = (state.n or 0) + 1\n    {body}\nend\n");
        let files = vec![
            ("game.toml".to_owned(), project.as_bytes().to_vec()),
            ("s.toml".to_owned(), b"[player]\nTransform = { x = 0, y = 0 }\nPlayer = {}\n".to_vec()),
            ("go.luau".to_owned(), script.into_bytes()),
        ];
        let session = Session::from_files(Path::new("game.toml"), files).unwrap();
        let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
        call(&mut server, "game.check", json!({}))["result"].clone()
    };
    let fine = checked("set(player, \"Transform\", \"x\", get(player, \"Transform\", \"x\") + get(player, \"Player\", \"speed\"))");
    assert_eq!((fine["errors"].clone(), fine["warnings"].clone()), (json!(0), json!(0)), "{fine}");
    for (body, says) in [
        ("get(player, \"Transfrom\", \"x\")", "no component is named \"Transfrom\""),
        ("get(player, \"Player\", \"sped\")", "has no field \"sped\""),
        ("sound.paly(\"hit.wav\")", "go.luau"),
        ("local q = undefinedthing.foo", "go.luau"),
        ("sound.play(\"sounds/hti.wav\")", "E0421"),
        ("if state.n == 30 then error(\"the ball is lost\") end", "the ball is lost"),
    ] {
        let found = checked(body);
        assert_eq!(found["errors"], 1, "{body}: {found}");
        let message = found["problems"][0]["message"].as_str().unwrap();
        assert!(message.contains(says), "{body}: {message}");
        let step = if body.contains("30") { 30 } else { 1 };
        // A sound the script names by a literal is found in its text, before any step.
        let tail = match says {
            "E0421" => "(found in the script's text by `frost check`, without playing it.)".to_owned(),
            _ => format!(
                "(found by `frost check`, which plays the game's first second: it failed in step {step}.)"
            ),
        };
        assert!(message.ends_with(&tail), "{body}: {message}");
    }
}
