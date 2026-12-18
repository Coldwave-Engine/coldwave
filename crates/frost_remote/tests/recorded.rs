//! `frame.capture {step}`: a picture of a step of the game's recorded run, drawn without
//! moving the game. The engine plays the recording aside to the step and draws that world;
//! the live game's step, world, checksum and kept moments are as they were, and the picture
//! is what a game loaded fresh and played to that step on its recording draws.

mod common;

use std::path::Path;

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    common::send(server, &line)
}

#[test]
fn a_step_of_the_recorded_run_is_drawn_and_the_game_does_not_move() {
    let figure = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/figure/game.toml");
    // What a fresh game played to step 120 on its recording draws.
    let mut fresh = Server::new(Session::load(&figure).unwrap(), Dialect::Protocol, Trust::Write);
    let sought = ask(&mut fresh, "game.seek", json!({"step": 120}));
    assert!(sought.get("error").is_none(), "{sought}");
    let wanted = ask(&mut fresh, "frame.capture", json!({}));
    if wanted["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }

    let mut server = Server::new(Session::load(&figure).unwrap(), Dialect::Protocol, Trust::Write);
    ask(&mut server, "game.step", json!({"steps": 40}));
    // A change of the live game's own, which the recorded run does not have.
    ask(
        &mut server,
        "world.set",
        json!({"entity": "idle", "component": "Pose", "field": "clip", "value": "wave"}),
    );
    let before = ask(&mut server, "frame.capture", json!({}))["result"]["png"].clone();
    let info = |server: &mut Server| {
        let info = ask(server, "game.info", json!({}))["result"].clone();
        (info["step"].clone(), info["checksum"].clone())
    };
    let was = info(&mut server);
    let kept = ask(&mut server, "game.snapshot", json!({}))["result"]["id"].clone();
    let drawn = ask(&mut server, "frame.capture", json!({"step": 120}));
    assert!(drawn.get("error").is_none(), "{drawn}");
    assert_eq!(drawn["result"]["png"], wanted["result"]["png"], "what a fresh game played to step 120 draws");
    assert_eq!(info(&mut server), was, "the game's step and checksum are as they were");
    assert_eq!(ask(&mut server, "frame.capture", json!({}))["result"]["png"], before, "and its own picture");
    assert!(
        ask(&mut server, "game.restore", json!({"id": kept})).get("error").is_none(),
        "its kept moments too"
    );
    // With an eye, as any picture.
    let eyed = ask(
        &mut server,
        "frame.capture",
        json!({"step": 120, "eye": {"at": [0, 3, 12], "turn": [0, 0, 0, 1]}, "width": 64, "height": 48}),
    );
    assert_eq!(
        (eyed["result"]["width"].as_u64(), eyed["result"]["height"].as_u64()),
        (Some(64), Some(48)),
        "{eyed}"
    );

    // Once a seek has kept moments of the recording, the run is played from the nearest at
    // or before the step, in this game, which is put back after: the same picture.
    ask(&mut server, "game.seek", json!({"step": 170}));
    let was = info(&mut server);
    let from_kept = ask(&mut server, "frame.capture", json!({"step": 120}));
    assert_eq!(from_kept["result"]["png"], wanted["result"]["png"], "from a kept moment");
    assert_eq!(info(&mut server), was);

    // Past the furthest of the steps it has played (170), its recording and its replay (180).
    let past = ask(&mut server, "frame.capture", json!({"step": 181}));
    let said = past["error"]["message"].as_str().unwrap_or_default();
    assert!(said.contains("181") && said.contains("180"), "past the session's run: {past}");
    assert_eq!(info(&mut server), was);

    let files = vec![
        ("game.toml".to_owned(), b"scene = \"s.toml\"\n".to_vec()),
        ("s.toml".to_owned(), b"[box]\nTransform = { x = 4, y = 4 }\nRect = { w = 2, h = 2 }\n".to_vec()),
    ];
    let mut bare = Server::new(
        Session::from_files(Path::new("game.toml"), files).unwrap(),
        Dialect::Protocol,
        Trust::Read,
    );
    // A game with no recording and no replay that has played no step has only step 0.
    assert!(ask(&mut bare, "frame.capture", json!({"step": 0})).get("error").is_none());
    let none = ask(&mut bare, "frame.capture", json!({"step": 1}));
    let said = none["error"]["message"].as_str().unwrap_or_default();
    assert!(said.contains("past") && said.contains("step 0"), "{none}");
}

/// `step` names a step of the run a seek winds through, the picture a seek there shows,
/// without seeking. Pong played 100 steps on held input that is not its recording: the
/// picture of step 50 is the one a twin that played the same and then sought to 50 shows,
/// and the live game is where it was; a step past the furthest of what it has played, its
/// recording and its replay is refused.
#[test]
fn step_is_the_picture_a_seek_there_shows() {
    let pong = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/pong/game.toml");
    let play = |server: &mut Server| {
        ask(server, "input.set", json!({"player": 0, "action": "move", "value": 1}));
        ask(server, "game.step", json!({"steps": 100}));
    };
    let mut twin = Server::new(Session::load(&pong).unwrap(), Dialect::Protocol, Trust::Write);
    play(&mut twin);
    assert!(ask(&mut twin, "game.seek", json!({"step": 50})).get("error").is_none());
    let sought = ask(&mut twin, "frame.capture", json!({}));
    if sought["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    let mut server = Server::new(Session::load(&pong).unwrap(), Dialect::Protocol, Trust::Write);
    play(&mut server);
    let info = |server: &mut Server| {
        let info = ask(server, "game.info", json!({}))["result"].clone();
        (info["step"].clone(), info["checksum"].clone())
    };
    let was = info(&mut server);
    let live = ask(&mut server, "frame.capture", json!({}))["result"]["png"].clone();
    let drawn = ask(&mut server, "frame.capture", json!({"step": 50}));
    assert_eq!(drawn["result"]["png"], sought["result"]["png"], "the picture a seek to 50 shows");
    assert_eq!(info(&mut server), was);
    assert_eq!(ask(&mut server, "frame.capture", json!({}))["result"]["png"], live);
    let past = ask(&mut server, "frame.capture", json!({"step": 2125}));
    assert!(past["error"]["message"].as_str().unwrap_or_default().contains("2124"), "{past}");
}

/// `frame.capture {from, inputs, steps}`: the picture a `game.try` of those inputs from that
/// snapshot shows, without moving the game, as an editor's timeline of a live run draws a
/// moment it keeps no picture of. Refused when a change other than input falls in the
/// stretch, naming its step and what it was.
#[test]
fn from_a_snapshot_with_inputs_is_the_picture_a_try_shows() {
    let pong = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/pong/game.toml");
    let live = |server: &mut Server| {
        ask(server, "input.set", json!({"player": 0, "action": "move", "value": -1}));
        ask(server, "game.step", json!({"steps": 30}));
        let id = ask(server, "game.snapshot", json!({}))["result"]["id"].clone();
        ask(server, "game.step", json!({"steps": 60}));
        id
    };
    let inputs = json!([{"steps": 25, "move": 1}, {"steps": 15}]);
    let mut twin = Server::new(Session::load(&pong).unwrap(), Dialect::Protocol, Trust::Trusted);
    let id = live(&mut twin);
    let tried = ask(&mut twin, "game.try", json!({"from": id, "inputs": inputs}));
    assert!(tried.get("error").is_none(), "{tried}");
    let wanted = ask(&mut twin, "frame.capture", json!({}));
    if wanted["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    ask(&mut twin, "game.try", json!({"from": id, "inputs": [{"steps": 20, "move": 1}]}));
    let shorter = ask(&mut twin, "frame.capture", json!({}));

    let mut server = Server::new(Session::load(&pong).unwrap(), Dialect::Protocol, Trust::Trusted);
    assert_eq!(live(&mut server), id);
    let info = |server: &mut Server| {
        let info = ask(server, "game.info", json!({}))["result"].clone();
        (info["step"].clone(), info["checksum"].clone())
    };
    let (was, own) =
        (info(&mut server), ask(&mut server, "frame.capture", json!({}))["result"]["png"].clone());
    let drawn = ask(&mut server, "frame.capture", json!({"from": id, "inputs": inputs}));
    assert!(drawn.get("error").is_none(), "{drawn}");
    assert_eq!(drawn["result"]["png"], wanted["result"]["png"], "what game.try then a capture shows");
    // `steps` stops the stretch short of its inputs.
    let short = ask(&mut server, "frame.capture", json!({"from": id, "inputs": inputs, "steps": 20}));
    assert_eq!(short["result"]["png"], shorter["result"]["png"], "20 steps of the inputs");
    let over = ask(
        &mut server,
        "frame.capture",
        json!({"from": id, "inputs": inputs, "overlay": "physics", "width": 64}),
    );
    assert_eq!(over["result"]["width"].as_u64(), Some(64), "an overlay and a size combine: {over}");
    assert_eq!(info(&mut server), was, "the game's step and checksum as they were");
    assert_eq!(ask(&mut server, "frame.capture", json!({}))["result"]["png"], own, "and its picture");
    let back = ask(&mut server, "game.restore", json!({"id": id}));
    assert!(back.get("error").is_none() && back["result"]["step"] == 30, "the snapshot still kept: {back}");
    ask(&mut server, "game.step", json!({"steps": 60}));

    // A change of the world at step 50 lies in a stretch from 30 for 40 steps, not in one of 10.
    let mut edited = Server::new(Session::load(&pong).unwrap(), Dialect::Protocol, Trust::Trusted);
    ask(&mut edited, "input.set", json!({"player": 0, "action": "move", "value": -1}));
    ask(&mut edited, "game.step", json!({"steps": 30}));
    let id = ask(&mut edited, "game.snapshot", json!({}))["result"]["id"].clone();
    ask(&mut edited, "game.step", json!({"steps": 20}));
    let set = ask(
        &mut edited,
        "world.set",
        json!({"entity": "ball", "component": "Transform", "field": "x", "value": 40}),
    );
    assert!(set.get("error").is_none(), "{set}");
    ask(&mut edited, "game.step", json!({"steps": 20}));
    let refused = ask(&mut edited, "frame.capture", json!({"from": id, "steps": 40}));
    let said = refused["error"]["message"].as_str().unwrap_or_default();
    assert!(said.contains("step 50") && said.contains("world.set"), "{refused}");
    assert!(ask(&mut edited, "frame.capture", json!({"from": id, "steps": 10})).get("error").is_none());
    // So does a script's code swapped since the snapshot: at step 80, after one at 70.
    let later = ask(&mut edited, "game.snapshot", json!({}))["result"]["id"].clone();
    ask(&mut edited, "game.step", json!({"steps": 10}));
    let source = std::fs::read_to_string(pong.with_file_name("pong.luau")).unwrap();
    let swapped =
        ask(&mut edited, "script.reload", json!({"name": "pong.luau", "source": format!("{source}\n")}));
    assert!(swapped.get("error").is_none(), "{swapped}");
    let refused = ask(&mut edited, "frame.capture", json!({"from": later, "steps": 20}));
    let said = refused["error"]["message"].as_str().unwrap_or_default();
    assert!(said.contains("step 80") && said.contains("pong.luau"), "{refused}");

    let missing = ask(&mut edited, "frame.capture", json!({"from": 99, "steps": 1}));
    assert!(missing.get("error").is_some(), "{missing}");
    let both = ask(&mut edited, "frame.capture", json!({"from": id, "step": 3}));
    assert!(both["error"]["message"].as_str().unwrap_or_default().contains("\"step\""), "{both}");
}

/// What a picture of step 600 costs (release, by hand: `cargo test --release -p frost_remote
/// --test recorded -- --ignored --nocapture`): fixtures/wheels's 600-step run, the first time
/// on a game loaded aside, then from the moment a seek kept.
#[test]
#[ignore]
fn a_picture_of_step_600_costs_its_replay() {
    let wheels = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/wheels/game.toml");
    let mut server = Server::new(Session::load(&wheels).unwrap(), Dialect::Protocol, Trust::Write);
    ask(&mut server, "frame.capture", json!({}));
    for how in ["loaded aside", "loaded aside again", "after a seek to 600"] {
        if how.starts_with("after") {
            ask(&mut server, "game.seek", json!({"step": 600}));
            ask(&mut server, "game.seek", json!({"step": 10}));
        }
        let started = std::time::Instant::now();
        let answer = ask(&mut server, "frame.capture", json!({"step": 600}));
        assert!(answer["result"]["png"].is_string(), "{answer}");
        println!("step 600, {how}: {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
    }
    ask(&mut server, "game.seek", json!({"step": 0}));
    let id = ask(&mut server, "game.snapshot", json!({}))["result"]["id"].clone();
    for _ in 0..2 {
        let started = std::time::Instant::now();
        let answer = ask(&mut server, "frame.capture", json!({"from": id, "steps": 600}));
        assert!(answer["result"]["png"].is_string(), "{answer}");
        println!("600 steps from a snapshot: {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
    }
}
