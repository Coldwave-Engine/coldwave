//! The brick breaker template, Breaker: a whole recorded game through a session, its
//! three levels as three scenes, and a client that jumps to a level.

mod common;

use common::{fixtures, send};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn breaker() -> Server {
    let session = Session::load(&fixtures().join("../breaker/game.toml")).unwrap();
    assert_eq!((session.players(), session.seed(), session.frame_size()), (1, 11, (960, 540)));
    assert_eq!(session.warnings(), [] as [String; 0]);
    assert_eq!(session.scenes(), ["level1.toml", "level2.toml", "level3.toml"]);
    Server::new(session, Dialect::Protocol, Trust::Write)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())["result"].clone()
}

fn game(server: &mut Server) -> Value {
    call(server, "world.get", json!({"entity": "game"}))["components"]["Game"].clone()
}

fn count(server: &mut Server, kind: &str) -> usize {
    call(server, "world.entities", json!({"with": [kind]}))["entities"].as_array().unwrap().len()
}

#[test]
fn the_brick_breaker_s_recorded_game_clears_three_levels_without_losing_a_life() {
    let mut server = breaker();
    // The recording is a file of its own, read when the game is first stepped on it.
    assert!(server.session().recording_file().is_some_and(|file| file.ends_with("run.toml")));
    let mut modes = vec![(0, json!(""), json!(1))];
    for step in 1..=7236u64 {
        server.session().step_recorded().unwrap();
        let now = game(&mut server);
        if (&now["mode"], &now["level"]) != (&modes.last().unwrap().1, &modes.last().unwrap().2) {
            modes.push((step, now["mode"].clone(), now["level"].clone()));
        }
        // A level starts in the step that loaded it: the paddle and a ball are there
        // before any frame is drawn, so no step ends in a scene with only its file's
        // entities.
        assert_eq!(
            call(&mut server, "world.entities", json!({"with": ["Sprite"]}))["entities"]
                .as_array()
                .map(Vec::is_empty),
            Some(false)
        );
        if now["mode"] == "serve" {
            assert_eq!(count(&mut server, "Ball"), 1, "step {step}");
        }
    }
    assert_eq!(format!("{:016x}", server.session().checksum()), "f2131731f090e428");
    assert_eq!(
        game(&mut server),
        json!({"mode": "win", "level": 3, "score": 24440, "lives": 3, "combo": 0, "left": 0, "balls": 0})
    );
    let seen: Vec<(String, u64)> = modes
        .iter()
        .map(|(_, mode, level)| (mode.as_str().unwrap().to_owned(), level.as_u64().unwrap()))
        .collect();
    let stages: Vec<(&str, u64)> = seen.iter().map(|(mode, level)| (mode.as_str(), *level)).collect();
    assert_eq!(
        stages,
        [
            ("", 1),
            ("title", 1),
            ("serve", 1),
            ("play", 1),
            ("clear", 1),
            ("serve", 2),
            ("play", 2),
            ("clear", 2),
            ("serve", 3),
            ("play", 3),
            ("win", 3)
        ]
    );
    assert!(server.session().recording_file().is_none(), "read once");
}

#[test]
fn a_client_jumps_to_the_third_level_and_the_game_is_ready_to_serve_there() {
    let mut server = breaker();
    // Past the title, into the first level.
    call(&mut server, "game.step", json!({"steps": 30}));
    call(&mut server, "input.set", json!({"player": 0, "action": "launch", "value": 1}));
    call(&mut server, "game.step", json!({"steps": 1}));
    call(&mut server, "input.set", json!({"player": 0, "action": "launch", "value": 0}));
    assert_eq!(game(&mut server)["mode"], "serve");

    let loaded = call(&mut server, "scene.load", json!({"name": "level3.toml"}));
    assert_eq!(loaded["scene"], "level3.toml");
    // Before any step: the level's own entity, and what the script put there for it.
    let level = call(&mut server, "world.get", json!({"entity": "level"}));
    assert_eq!(level["components"]["Level"], json!({"number": 3, "name": "LAST WORD", "speed": 136}));
    let now = game(&mut server);
    assert_eq!((&now["mode"], &now["level"], &now["left"]), (&json!("serve"), &json!(3), &json!(63)));
    assert_eq!((count(&mut server, "Ball"), count(&mut server, "Trail")), (1, 3));
    assert!(call(&mut server, "world.get", json!({"entity": "paddle"}))["components"]["Sprite"].is_object());
    // Each kind of thing has its own component, and the banner its shadow.
    assert_eq!(count(&mut server, "Shadow"), 1);
    assert!(count(&mut server, "Word") > 10);
}
