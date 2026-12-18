//! Navigation inside a game: a script asks for paths with `nav.request` and reads them
//! with `nav.path`. What is held here is the rule that makes a path the same everywhere:
//! an answer arrives at a step that follows from the asks and the budget alone, a snapshot
//! taken while asks wait goes on to the same answers, and a tile is baked again when what
//! stands in it changes.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const PROJECT: &str = r#"scene = "s.toml"
scripts = ["play.luau"]

[physics]
gravity = [0, 0]

[navigation]
cell = 8
radius = 4
budget = 400
"#;

/// A field 400 wide with a wall across its middle that leaves a gap at the top, and a
/// gate that closes the gap.
const SCENE: &str = r#"[wall]
Transform = { x = 200, y = 80 }
Collider = { w = 16, h = 160 }
[gate]
Transform = { x = 200, y = 200 }
Collider = { w = 16, h = 80 }
[roof]
Transform = { x = 200, y = 248 }
Collider = { w = 400, h = 16 }
[floor]
Transform = { x = 200, y = -8 }
Collider = { w = 400, h = 16 }
[left]
Transform = { x = -8, y = 120 }
Collider = { w = 16, h = 272 }
[right]
Transform = { x = 408, y = 120 }
Collider = { w = 16, h = 272 }
"#;

/// Asks for six paths in its first step and keeps, for each, the step its answer came at.
const PLAY: &str = r#"state.n = 0
state.asked = {}
state.came = {}
function step(dt)
    state.n += 1
    if state.n == 1 then
        for at = 1, 6 do
            state.asked[at] = nav.request(20, 20 + at * 10, 380, 20 + at * 10)
        end
    end
    for at, id in state.asked do
        if not state.came[at] then
            local points, partial = nav.path(id)
            if points then
                state.came[at] = { step = state.n, partial = partial, points = points }
            end
        end
    end
    if state.n == 40 then
        despawn(find("gate"))
        state.again = nav.request(20, 20, 380, 20)
    end
    if state.again and not state.through then
        local points, partial = nav.path(state.again)
        if points then
            state.through = { step = state.n, partial = partial, points = points }
        end
    end
end
"#;

fn serving(project: &str, play: &str) -> Server {
    let files: Vec<(String, Vec<u8>)> = vec![
        ("game.toml".into(), project.into()),
        ("s.toml".into(), SCENE.into()),
        ("play.luau".into(), play.into()),
    ];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    Server::new(session, Dialect::Protocol, Trust::Trusted)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

fn state(server: &mut Server) -> Value {
    call(server, "script.state", json!({}))["result"]["states"]["play.luau"].clone()
}

#[test]
fn answers_come_at_the_steps_the_budget_fixes_and_the_same_every_run() {
    let mut server = serving(PROJECT, PLAY);
    call(&mut server, "game.step", json!({"steps": 39}));
    let first = state(&mut server);
    let came: Vec<u64> = (0..6).map(|at| first["came"][at]["step"].as_u64().unwrap()).collect();
    // Asked in step 1, the first is answered in the physics of step 2. The wall is shut,
    // so each search spends the step's whole budget and is the only one of its step.
    assert_eq!(came, [2, 3, 4, 5, 6, 7], "{first}");
    for at in 0..6 {
        let path = &first["came"][at];
        assert_eq!(path["partial"], true, "the gate shuts the gap: {path}");
        assert!(path["points"][1]["x"].as_f64().unwrap() < 200.0);
    }
    // The gate goes at step 40, and the tiles under it are baked again: through the gap.
    call(&mut server, "game.step", json!({"steps": 21}));
    let later = state(&mut server);
    let through = &later["through"];
    assert_eq!((through["step"].as_u64(), through["partial"].as_bool()), (Some(41), Some(false)), "{later}");
    let points = through["points"].as_array().unwrap();
    let last = &points[points.len() - 1];
    assert_eq!((last["x"].as_f64(), last["y"].as_f64()), (Some(380.0), Some(20.0)));
    assert!(points.iter().any(|point| point["y"].as_f64().unwrap() > 160.0), "over the wall: {through}");
    // A second game from the same files: the same state, to the last bit of every point.
    let mut second = serving(PROJECT, PLAY);
    call(&mut second, "game.step", json!({"steps": 60}));
    assert_eq!(state(&mut second), later);
    let sum = |server: &mut Server| call(server, "world.checksum", json!({}))["result"]["checksum"].clone();
    assert_eq!(sum(&mut second), sum(&mut server));
}

#[test]
fn a_snapshot_taken_while_asks_wait_goes_on_to_the_same_answers() {
    let mut server = serving(PROJECT, PLAY);
    // After step 3, two of the six are answered and four wait.
    call(&mut server, "game.step", json!({"steps": 3}));
    let kept = call(&mut server, "game.snapshot", json!({}))["result"]["id"].clone();
    call(&mut server, "game.step", json!({"steps": 57}));
    let (first, sum) = (state(&mut server), call(&mut server, "world.checksum", json!({}))["result"].clone());
    call(&mut server, "game.restore", json!({"id": kept}));
    let back = state(&mut server);
    assert_eq!(back["came"].as_array().map(Vec::len), Some(2), "{back}");
    call(&mut server, "game.step", json!({"steps": 57}));
    assert_eq!(state(&mut server), first);
    assert_eq!(call(&mut server, "world.checksum", json!({}))["result"], sum);
}

#[test]
fn a_game_without_physics_and_a_number_never_given_are_refused_in_a_sentence() {
    let bare = "scene = \"s.toml\"\nscripts = [\"play.luau\"]\n";
    let files: Vec<(String, Vec<u8>)> = vec![
        ("game.toml".into(), bare.into()),
        ("s.toml".into(), "[thing]\nTransform = { x = 0, y = 0 }\n".into()),
        ("play.luau".into(), "function step(dt) nav.request(0, 0, 10, 10) end".into()),
    ];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    let refused = call(&mut server, "game.step", json!({})).to_string();
    assert!(refused.contains("`nav.request` needs physics") && refused.contains("[physics]"), "{refused}");
    let mut server = serving(PROJECT, "function step(dt) nav.path(7) end");
    let refused = call(&mut server, "game.step", json!({})).to_string();
    assert!(refused.contains("`nav.path` was given 7, which is no path being waited for"), "{refused}");
    let mut server = serving(PROJECT, "function step(dt) nav.request(0, 0, 10) end");
    let refused = call(&mut server, "game.step", json!({})).to_string();
    assert!(refused.contains("`nav.request` takes `nav.request(x1, y1, x2, y2)`"), "{refused}");
    // A 3D game with no `[navigation]` table has no mesh, and says so.
    let files: Vec<(String, Vec<u8>)> = vec![
        ("game.toml".into(), "space = \"3d\"\nscene = \"s.toml\"\nscripts = [\"play.luau\"]\n".into()),
        ("s.toml".into(), "[thing]\nTransform = { x = 0, y = 0, z = 0 }\n".into()),
        ("play.luau".into(), "function step(dt) nav.request(0, 0, 0, 10, 0, 10) end".into()),
    ];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    let refused = call(&mut server, "game.step", json!({})).to_string();
    assert!(
        refused.contains("`nav.request` finds paths in a 3D game that has a `[navigation]` table"),
        "{refused}"
    );
    // With one, a path has two ends of three numbers each.
    let mut server = serving3d("function step(dt) nav.request(0, 0, 10, 10) end");
    let refused = call(&mut server, "game.step", json!({})).to_string();
    assert!(refused.contains("`nav.request` takes `nav.request(x1, y1, z1, x2, y2, z2)`"), "{refused}");
    // A game that never asks keeps nothing: its checksum is what it was before navigation.
    let mut quiet = serving(PROJECT, "function step(dt) end");
    call(&mut quiet, "game.step", json!({"steps": 3}));
    let parts = call(&mut quiet, "world.checksum", json!({})).to_string();
    assert!(!parts.contains("nav"), "{parts}");
}

const PROJECT3D: &str = r#"space = "3d"
scene = "s.toml"
scripts = ["play.luau"]

[navigation]
budget = 40
"#;

/// A floor 24 by 24 with a wall across its middle that leaves a gap at one end, a gate
/// that closes the gap, and a second floor up a ramp too steep to walk.
const SCENE3D: &str = r#"[floor]
Transform = { x = 0, y = -0.5, z = 0 }
Collider = { w = 24, h = 1, d = 24 }
[wall]
Transform = { x = 0, y = 1, z = -2 }
Collider = { w = 1, h = 2, d = 20 }
[gate]
Transform = { x = 0, y = 1, z = 10 }
Collider = { w = 1, h = 2, d = 4 }
[pillar]
Transform = { x = 6, y = 1, z = 0 }
Collider = { shape = "cylinder", w = 2, h = 2 }
[ball]
Transform = { x = -6, y = 0.2, z = 3 }
Collider = { shape = "sphere", w = 3 }
"#;

/// The 2D script's asks, with a third number to each end.
const PLAY3D: &str = r#"state.n = 0
state.asked = {}
state.came = {}
function step(dt)
    state.n += 1
    if state.n == 1 then
        for at = 1, 6 do
            state.asked[at] = nav.request(-9, 0.9, -9 + at * 2, 9, 0.9, -9 + at * 2)
        end
    end
    for at, id in state.asked do
        if not state.came[at] then
            local points, partial = nav.path(id)
            if points then
                state.came[at] = { step = state.n, partial = partial, points = points }
            end
        end
    end
    if state.n == 40 then
        despawn(find("gate"))
        state.again = nav.request(-9, 0.9, -9, 9, 0.9, -9)
    end
    if state.again and not state.through then
        local points, partial = nav.path(state.again)
        if points then
            state.through = { step = state.n, partial = partial, points = points }
        end
    end
end
"#;

fn serving3d(play: &str) -> Server {
    let files: Vec<(String, Vec<u8>)> = vec![
        ("game.toml".into(), PROJECT3D.into()),
        ("s.toml".into(), SCENE3D.into()),
        ("play.luau".into(), play.into()),
    ];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    Server::new(session, Dialect::Protocol, Trust::Trusted)
}

#[test]
fn in_3d_answers_come_at_the_steps_the_budget_fixes_on_a_mesh_baked_again_when_a_collider_goes() {
    let mut server = serving3d(PLAY3D);
    call(&mut server, "game.step", json!({"steps": 39}));
    let first = state(&mut server);
    let came: Vec<u64> = (0..6).map(|at| first["came"][at]["step"].as_u64().unwrap()).collect();
    // Asked in step 1, the first is answered in the physics of step 2; the budget is 40
    // polygons a step, a search that has looked at fewer leaves the rest to the next ask,
    // and a step starts no search once its searches have looked at that many.
    assert_eq!(came, CAME, "{first}");
    for at in 0..6 {
        let path = &first["came"][at];
        assert_eq!(path["partial"], true, "the gate shuts the gap: {path}");
        let points = path["points"].as_array().unwrap();
        assert!(points.len() >= 2 && points.iter().all(|point| point["x"].as_f64().unwrap() < 0.0), "{path}");
        assert!(points[0]["z"].is_number() && points[0]["y"].as_f64().unwrap().abs() < 0.3, "{path}");
    }
    // The gate goes at step 40, and the tiles under it are baked again: through the gap.
    call(&mut server, "game.step", json!({"steps": 21}));
    let later = state(&mut server);
    let through = &later["through"];
    assert_eq!(through["partial"].as_bool(), Some(false), "{later}");
    let points = through["points"].as_array().unwrap();
    let last = &points[points.len() - 1];
    assert_eq!((last["x"].as_f64(), last["z"].as_f64()), (Some(9.0), Some(-9.0)));
    assert!(points.iter().any(|point| point["z"].as_f64().unwrap() > 8.0), "through the gap: {through}");
    // A second game from the same files: the same state, to the last bit of every point.
    let mut second = serving3d(PLAY3D);
    call(&mut second, "game.step", json!({"steps": 60}));
    assert_eq!(state(&mut second), later);
    let sum = |server: &mut Server| call(server, "world.checksum", json!({}))["result"]["checksum"].clone();
    assert_eq!(sum(&mut second), sum(&mut server));
}

/// The steps the six answers of the test above come at.
const CAME: [u64; 6] = [2, 2, 2, 3, 3, 3];

#[test]
fn in_3d_a_snapshot_taken_while_asks_wait_goes_on_to_the_same_answers_in_a_game_that_baked_nothing() {
    let mut server = serving3d(PLAY3D);
    call(&mut server, "game.step", json!({"steps": 2}));
    let kept = call(&mut server, "game.snapshot", json!({}))["result"]["id"].clone();
    call(&mut server, "game.step", json!({"steps": 58}));
    let (first, sum) = (state(&mut server), call(&mut server, "world.checksum", json!({}))["result"].clone());
    call(&mut server, "game.restore", json!({"id": kept}));
    call(&mut server, "game.step", json!({"steps": 58}));
    assert_eq!(state(&mut server), first);
    assert_eq!(call(&mut server, "world.checksum", json!({}))["result"], sum);
    // A game that asks nothing bakes nothing and keeps nothing.
    let mut quiet = serving3d("function step(dt) end");
    call(&mut quiet, "game.step", json!({"steps": 3}));
    let parts = call(&mut quiet, "world.checksum", json!({})).to_string();
    assert!(!parts.contains("nav"), "{parts}");
}
