//! Animation through a session: the stage runs after the scripts, and what it sends is
//! read by the scripts of the next step.

mod common;

use std::path::Path;

use common::{fixtures, send};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

#[test]
fn the_animation_fixture_hears_every_footfall_the_gate_and_the_bow() {
    let session = Session::load(&fixtures().join("../anim/game.toml")).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    call(&mut server, "game.step", json!({"steps": 150}));
    let heard = call(&mut server, "world.get", json!({"entity": "heard"}));
    assert_eq!(heard["result"]["components"]["Heard"], json!({"steps": 11, "opened": 91, "bowed": true}));
    let info = call(&mut server, "game.info", json!({}));
    assert_eq!(info["result"]["checksum"], "2c7b868d75c98e5e");
    // The gate's tween and the banner's ended and are gone; the walker's goes on.
    let listed = call(&mut server, "world.entities", json!({}));
    assert_eq!(listed["result"]["entities"].as_array().unwrap().len(), 8);
}

/// The order of a step, seen from a script: what animation did in a step is not there
/// yet for that step's scripts, and is there for the next step's, each event once.
#[test]
fn animation_runs_after_the_scripts_and_its_events_reach_them_a_step_later() {
    let project = "scene = \"scene.toml\"\nscripts = [\"play.luau\"]\n\n[clips]\nblink = { frame = [1, 1], count = 2, fps = 30, events = [{ frame = 1, name = \"shut\" }] }\n";
    let scene = "[eye]\nTransform = {}\nClip = { name = \"blink\" }\n";
    let script = r#"
state.seen, state.frames = {}, {}
function step(dt)
    table.insert(state.frames, get(find("eye"), "Clip", "frame"))
    for _, event in events("shut") do
        table.insert(state.seen, #state.frames)
        assert(event.entity == find("eye") and event.value == 1)
    end
    if #state.frames == 5 then
        tween(find("eye"), "Transform", "x", 6, 0.05, { done = "there" })
    end
    for _ in events("there") do state.there = #state.frames end
    state.x = get(find("eye"), "Transform", "x")
end
"#;
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("scene.toml".to_owned(), scene.as_bytes().to_vec()),
        ("play.luau".to_owned(), script.as_bytes().to_vec()),
    ];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);

    // Frame 1 comes up in the animation of step 2 (two steps a frame, at 30 a second):
    // a client that asks after that step is told, once.
    call(&mut server, "game.step", json!({"steps": 2}));
    let told = call(&mut server, "events.read", json!({}));
    assert_eq!(
        told["result"]["events"],
        json!([{"name": "shut", "entity": "e0.0", "other": null, "value": 1}])
    );
    call(&mut server, "game.step", json!({}));
    assert_eq!(call(&mut server, "events.read", json!({}))["result"]["events"], json!([]));

    call(&mut server, "game.step", json!({"steps": 7}));
    let state = call(&mut server, "script.state", json!({}))["result"]["states"]["play.luau"].clone();
    // A script reads the frame the animation of the step before left, and hears `shut`
    // in the step after the one whose animation sent it: steps 3 and 7.
    assert_eq!(state["frames"], json!([0, 0, 1, 1, 0, 0, 1, 1, 0, 0]));
    assert_eq!(state["seen"], json!([3, 7]));
    // The tween made in step 5 moved in that step's animation: three steps to get
    // there, the end written in step 7's animation, heard in step 8.
    assert_eq!((&state["there"], &state["x"]), (&json!(8), &json!(6)));
}

#[test]
fn a_scene_that_plays_a_clip_the_game_does_not_have_fails_the_load_and_says_which_there_are() {
    let project = "scene = \"scene.toml\"\n\n[clips]\nblink = { frame = [1, 1] }\n";
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("scene.toml".to_owned(), b"[eye]\nClip = { name = \"wink\" }\n".to_vec()),
    ];
    let error = Session::from_files(Path::new("game.toml"), files).err().unwrap();
    assert_eq!(
        error.to_string(),
        "E1001: `eye` plays the clip \"wink\", which is not a clip of this game. Its clips: blink. Use one of those, or declare \"wink\" under `[clips]` in the project file."
    );
}

#[test]
fn a_scene_with_a_tween_that_names_no_field_fails_the_load_and_the_check_says_why() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_remote_aimless_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let scene = folder.join("scene.toml");
    std::fs::write(&scene, "[hero]\nTransform = {}\n\n[pulse]\nTween = {}\n").unwrap();
    let error = Session::load(&scene).err().unwrap();
    assert_eq!(error.code(), "E1004", "{error}");
    let (problems, _) = Session::check(&scene);
    let found: Vec<(&str, bool)> =
        problems.iter().map(|problem| (problem.code.as_str(), problem.error)).collect();
    assert_eq!(found, [("E1004", true)], "{problems:?}");
    assert!(problems[0].message.starts_with("E1004: the `Tween` of `pulse` names no field to change"));
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Acts beside a sprite's `Clip` (fixtures/acts2d): the graph in the project file, not the
/// script, chooses the clip. On its recording the hero stands, runs, stands, jumps, falls,
/// lands (its landing played to its end once, `done`), stands, and jumps running to land
/// running: each state entered at the step its condition first held, its clip with it.
#[test]
fn a_sprite_s_acts_choose_its_clip_from_its_fields_and_events() {
    let session = Session::load(&fixtures().join("../acts2d/game.toml")).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    // The graph as an editor reads it.
    let info = call(&mut server, "game.info", json!({}));
    let acts = &info["result"]["acts"][0];
    assert_eq!((acts["name"].as_str(), acts["start"].as_str()), (Some("hero"), Some("idle")));
    assert_eq!(acts["any"], json!([{"to": "jump", "when": ["on jump"], "fade": 0.0}]));
    let land = acts["states"].as_array().unwrap().iter().find(|state| state["name"] == "land").unwrap();
    assert_eq!(land["go"][0]["when"], json!(["done", "Hero.vx != 0"]));
    let mut entered: Vec<(u64, String)> = Vec::new();
    for step in 1..=194u64 {
        call(&mut server, "game.seek", json!({"step": step}));
        let hero = call(&mut server, "world.get", json!({"entity": "hero"}));
        let parts = &hero["result"]["components"];
        let state = parts["Acts"]["state"].as_str().unwrap().to_owned();
        assert_eq!(
            parts["Clip"]["name"].as_str(),
            Some(state.as_str()),
            "step {step}: each state plays its clip"
        );
        if entered.last().is_none_or(|(_, last)| *last != state) {
            entered.push((step, state));
        }
    }
    let entered: Vec<(u64, &str)> = entered.iter().map(|(step, state)| (*step, state.as_str())).collect();
    assert_eq!(
        entered,
        [
            (1, "idle"),
            (21, "run"),
            (51, "idle"),
            (61, "jump"),
            (83, "fall"),
            (104, "land"),
            // The landing's two frames at 10 a second: 12 steps.
            (116, "idle"),
            (123, "jump"),
            (145, "fall"),
            (166, "land"),
            (178, "run"),
        ]
    );
}
