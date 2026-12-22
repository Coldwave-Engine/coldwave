//! What a game asks its player's hand to feel, through a session: `fixtures/haptics`, which
//! asks for all six kinds, and the switch that turns them off. Nothing here can buzz: a
//! session with no window writes the requests down beside the sounds.

mod common;

use std::path::Path;

use common::{fixtures, send};
use frost_core::{Haptic, PlayerId};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::json;

/// A game of one script, with one action, `off`.
fn game(script: &str) -> Session {
    let project = "scene = \"s.toml\"\nscripts = [\"play.luau\"]\n[input]\nactions = [\"off\"]\n";
    let files = [("game.toml", project), ("s.toml", ""), ("play.luau", script)];
    let files = files.map(|(name, text)| (name.to_owned(), text.to_owned()));
    Session::from_files(Path::new("game.toml"), files).unwrap()
}

#[test]
fn the_fixture_asks_for_all_six_kinds_and_for_none_while_its_switch_is_off() {
    let mut session = Session::load(&fixtures().join("../haptics/game.toml")).unwrap();
    let steps = session.replay().unwrap().steps;
    for _ in 0..steps {
        session.step_recorded().unwrap();
    }
    // Each in its turn, and LIGHT once more at a touch: HEAVY was touched while they were off.
    assert_eq!(session.haptics_made(), [2, 1, 1, 1, 1, 1]);
    assert_eq!(session.haptics_felt(), [0; Haptic::ALL.len()], "no window: nothing is handed on");

    // The same over the protocol, in the list the sounds are in.
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let reply = send(&mut server, r#"{"jsonrpc":"2.0","id":1,"method":"audio.requests"}"#);
    let asked: Vec<(u64, String)> = reply["result"]["requests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|request| {
            assert_eq!(request["request"], "haptic");
            (request["step"].as_u64().unwrap(), request["name"].as_str().unwrap().to_owned())
        })
        .collect();
    let turns = ["light", "medium", "heavy", "success", "warning", "error"];
    let turns = turns.iter().zip(1..).map(|(kind, turn)| (turn * 60, (*kind).to_owned()));
    assert_eq!(asked[..6], turns.collect::<Vec<_>>());
    assert_eq!((asked.len(), &asked[6].1[..]), (7, "light"));
}

#[test]
fn a_request_in_the_protocol_has_the_keys_of_a_sound_s() {
    let mut session = game("function step(dt) haptic.play(\"success\") end");
    session.step().unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let reply = send(&mut server, r#"{"jsonrpc":"2.0","id":1,"method":"audio.requests"}"#);
    assert_eq!(
        reply["result"]["requests"],
        json!([{"step": 1, "request": "haptic", "name": "success", "volume": null, "pitch": null, "pan": null, "seconds": null}])
    );
}

#[test]
fn a_kind_there_is_not_stops_the_step_on_its_line_and_lists_the_six() {
    let mut session = game("function step(dt)\n    haptic.play(\"rumble\")\nend");
    let error = session.step().unwrap_err();
    assert_eq!(error.code(), "E0302");
    let said = error.to_string();
    assert!(
        said.contains("play.luau line 2: `haptic.play` does not know the kind \"rumble\". The kinds are: light, medium, heavy, success, warning, error."),
        "{said}"
    );
}

#[test]
fn the_switch_is_put_back_with_the_game_and_a_game_started_again_has_haptics_on() {
    let script =
        "function step(dt)\n if input.held(\"off\") then haptic.on(false) end\n haptic.play(\"light\")\nend";
    let mut session = game(script);
    let play = |session: &mut Session, off: f32, steps: u64| {
        session.set_input(PlayerId(0), session.action("off").unwrap(), off);
        (0..steps).for_each(|_| session.step().unwrap());
        session.haptics_made()[0]
    };
    assert_eq!(play(&mut session, 0.0, 2), 2);
    let (kept, _) = session.snapshot().unwrap();
    assert_eq!(play(&mut session, 1.0, 1), 2);
    assert_eq!(play(&mut session, 0.0, 3), 2, "off until the game turns them on");
    session.restore(kept).unwrap();
    assert_eq!(play(&mut session, 0.0, 3), 5, "on, as they were at the snapshot");
    assert_eq!(play(&mut session, 1.0, 1), 5);
    session.reset().unwrap();
    assert_eq!(play(&mut session, 0.0, 3), 3, "on, as a game starts");
}
