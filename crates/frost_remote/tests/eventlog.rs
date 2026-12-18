//! The event log keeps each event a step sent once.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

#[test]
fn an_event_sent_in_a_step_is_in_the_log_once() {
    let script = "function step(dt)\n    state.n = (state.n or 0) + 1\n    if state.n == 3 then send(\"rang\", nil, 1) end\nend\n";
    let files = vec![
        ("game.toml".to_owned(), b"scene = \"s.toml\"\nscripts = [\"go.luau\"]\n".to_vec()),
        ("s.toml".to_owned(), b"[ball]\nTransform = { x = 0 }\n".to_vec()),
        ("go.luau".to_owned(), script.as_bytes().to_vec()),
    ];
    let mut server = Server::new(
        Session::from_files(Path::new("game.toml"), files).unwrap(),
        Dialect::Protocol,
        Trust::Write,
    );
    let ask = |server: &mut Server, method: &str, params: Value| {
        send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
            ["result"]
            .clone()
    };
    ask(&mut server, "game.step", json!({"steps": 6}));
    let since = ask(&mut server, "events.since", json!({}));
    let steps: Vec<u64> =
        since["events"].as_array().unwrap().iter().map(|event| event["step"].as_u64().unwrap()).collect();
    // Taken after each stage of the step, it was there four times.
    assert_eq!((steps, &since["made"]), (vec![3], &json!(1)), "{since}");
}
