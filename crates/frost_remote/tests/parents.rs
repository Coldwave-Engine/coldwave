//! `Parent`: what a thing is under, for the Things tree and for places, in 2D and 3D.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn game(top: &str, scene: &str, script: &str) -> Result<Session, frost_remote::RemoteError> {
    let (keys, tables) =
        top.split_once('[').map_or((top, String::new()), |(keys, rest)| (keys, format!("[{rest}")));
    let project = format!("{keys}\nscene = \"s.toml\"\nscripts = [\"s.luau\"]\n{tables}");
    let files = [("s.toml", scene), ("s.luau", script), ("game.toml", project.as_str())]
        .map(|(name, text)| (name.to_owned(), text.to_owned()));
    Session::from_files(Path::new("game.toml"), files)
}

fn served(top: &str, scene: &str) -> Server {
    Server::new(game(top, scene, "function step() end").unwrap(), Dialect::Protocol, Trust::Trusted)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = call(server, method, params);
    assert!(reply["error"].is_null(), "{method}: {reply}");
    reply["result"].clone()
}

fn field(server: &mut Server, entity: &str, component: &str, name: &str) -> f64 {
    let got = ask(server, "world.get", json!({"entity": entity, "component": component}));
    got["components"][component][name].as_f64().unwrap()
}

const TREE: &str = "[actors]\n\n[hero]\nTransform = { x = 5 }\nParent = { of = \"actors\" }\n\n[props]\n\n[crate]\nTransform = { x = 1 }\nParent = { of = \"props\" }\n\n[villain]\nTransform = {}\nParent = { of = \"actors\" }\n";

#[test]
fn the_things_tree_is_the_engine_s_answer() {
    let mut server = served("", TREE);
    // Sorted as the Things tree sorts: by where the scene writes each, then by slot.
    let tree_order = |mut entities: Vec<Value>| {
        entities.sort_by_key(|e| e["line"].as_u64().unwrap_or(u64::MAX));
        entities
    };
    let entities =
        tree_order(ask(&mut server, "world.entities", json!({}))["entities"].as_array().unwrap().clone());
    let tree: Vec<(String, Value)> =
        entities.iter().map(|e| (e["name"].as_str().unwrap().to_owned(), e["parent"].clone())).collect();
    // In the order the scene writes them (its loader makes them in the order of their names).
    let expected = [
        ("actors", None),
        ("hero", Some("actors")),
        ("props", None),
        ("crate", Some("props")),
        ("villain", Some("actors")),
    ];
    let expected: Vec<(String, Value)> =
        expected.iter().map(|(name, under)| ((*name).to_owned(), json!(under))).collect();
    assert_eq!(tree, expected);
    // Where each is written, and a thing made at run time after them.
    assert_eq!((entities[3]["file"].clone(), entities[3]["line"].clone()), (json!("s.toml"), json!(9)));
    ask(&mut server, "world.spawn", json!({"name": "aardvark", "under": "actors", "components": {}}));
    let entities =
        tree_order(ask(&mut server, "world.entities", json!({}))["entities"].as_array().unwrap().clone());
    assert_eq!((entities[5]["name"].clone(), entities[5]["line"].clone()), (json!("aardvark"), Value::Null));
    let said =
        call(&mut server, "world.move", json!({"entity": "crate", "under": "actors", "before": "hero"}));
    assert!(said["error"]["message"].as_str().unwrap().contains("not built yet"), "{said}");
    // A group has no Transform, so being in one moves nothing.
    assert_eq!(field(&mut server, "hero", "Transform", "x"), 5.0);
}

#[test]
fn a_thing_spawned_under_a_group_is_in_it_and_despawning_the_group_takes_what_is_in_it() {
    let mut server = served("", TREE);
    let made = ask(
        &mut server,
        "world.spawn",
        json!({"name": "ghost", "under": "actors", "components": {"Transform": {}}}),
    );
    assert_eq!(made["name"], "ghost");
    let entities = ask(&mut server, "world.entities", json!({}))["entities"].as_array().unwrap().clone();
    assert!(entities.iter().any(|e| e["name"] == "ghost" && e["parent"] == "actors"));
    let said = call(&mut server, "world.spawn", json!({"under": "nobody", "components": {}}));
    assert!(said["error"]["message"].as_str().unwrap().contains("nobody"), "{said}");
    ask(&mut server, "world.despawn", json!({"entity": "actors"}));
    let left: Vec<Value> = ask(&mut server, "world.entities", json!({}))["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].clone())
        .collect();
    assert_eq!(left, [json!("crate"), json!("props")], "the actors went with their group (in slot order)");
}

#[test]
fn under_a_thing_with_a_transform_a_place_is_local_and_moving_can_keep_the_world_place() {
    let scene =
        "[cart]\nTransform = { x = 10, y = 2 }\nRotation = { angle = 90 }\n\n[box]\nTransform = { x = 1 }\n";
    let mut server = served("", scene);
    // Kept where it is: under a cart turned a quarter, a box at (1, 0) is at (0, 9) of the cart.
    ask(&mut server, "world.move", json!({"entity": "box", "under": "cart", "keep": "world"}));
    let (x, y) = (field(&mut server, "box", "Transform", "x"), field(&mut server, "box", "Transform", "y"));
    assert!((x - -2.0).abs() < 1e-5 && (y - 9.0).abs() < 1e-5, "{x} {y}");
    assert!((field(&mut server, "box", "Rotation", "angle") - 270.0).abs() < 1e-4);
    // Moved out again, keeping its world place, it is back where it was.
    ask(&mut server, "world.move", json!({"entity": "box", "under": "", "keep": "world"}));
    let (x, y) = (field(&mut server, "box", "Transform", "x"), field(&mut server, "box", "Transform", "y"));
    assert!((x - 1.0).abs() < 1e-5 && y.abs() < 1e-5, "{x} {y}");
    // Moved with its own place kept, it is where the cart puts it.
    ask(&mut server, "world.move", json!({"entity": "box", "under": "cart"}));
    assert_eq!(field(&mut server, "box", "Transform", "x"), 1.0);
}

#[test]
fn a_3d_place_under_a_parent_keeps_its_world_place_when_moved() {
    let scene = "[rig]\nTransform = { x = 1, y = 2, z = 3, turn = { y = 90 }, sx = 2, sy = 2, sz = 2 }\n\n[lamp]\nTransform = { x = 3, y = 2, z = 3 }\n";
    let mut server = served("space = \"3d\"", scene);
    ask(&mut server, "world.move", json!({"entity": "lamp", "under": "rig", "keep": "world"}));
    // Two along the world's x is one along the rig's +z (turned a quarter), at its scale of 2.
    let local: Vec<f64> =
        ["x", "y", "z"].iter().map(|f| field(&mut server, "lamp", "Transform", f)).collect();
    assert!(local[0].abs() < 1e-5 && local[1].abs() < 1e-5 && (local[2] - 1.0).abs() < 1e-5, "{local:?}");
    assert!((field(&mut server, "lamp", "Transform", "sx") - 0.5).abs() < 1e-6);
}

#[test]
fn a_loop_itself_and_a_body_under_a_placed_parent_are_refused() {
    let said = game("", "[a]\nParent = { of = \"a\" }\n", "").err().unwrap().to_string();
    assert!(said.contains("E0455") && said.contains("itself"), "{said}");
    let said = game("", "[a]\nParent = { of = \"b\" }\n\n[b]\nParent = { of = \"a\" }\n", "")
        .err()
        .unwrap()
        .to_string();
    assert!(said.contains("E0455") && said.contains("loop"), "{said}");
    let deep: String =
        (0..34).map(|at| format!("[n{at}]\nParent = {{ of = \"n{}\" }}\n\n", at + 1)).collect::<String>()
            + "[n34]\n";
    let said = game("", &deep, "").err().unwrap().to_string();
    assert!(said.contains("E0455") && said.contains("more than 32"), "{said}");
    let said = game("[physics]", "[cart]\nTransform = {}\n\n[crate]\nTransform = {}\nCollider = {}\nBody = {}\nParent = { of = \"cart\" }\n", "")
        .err()
        .unwrap()
        .to_string();
    assert!(said.contains("E0455") && said.contains("`Body`"), "{said}");
    // Under a group a body is fine.
    game(
        "[physics]",
        "[crates]\n\n[crate]\nTransform = {}\nCollider = {}\nBody = {}\nParent = { of = \"crates\" }\n",
        "",
    )
    .unwrap();
    // A move into a loop is refused and leaves the world as it was.
    let mut server = served("", "[a]\n\n[b]\nParent = { of = \"a\" }\n");
    let before = ask(&mut server, "world.checksum", json!({}))["checksum"].clone();
    let said = call(&mut server, "world.move", json!({"entity": "a", "under": "b"}));
    assert!(said["error"]["message"].as_str().unwrap().contains("loop"), "{said}");
    assert_eq!(ask(&mut server, "world.checksum", json!({}))["checksum"], before);
}

#[test]
fn blame_names_who_moved_a_thing_and_a_snapshot_puts_the_move_back() {
    let mut server = served("", TREE);
    ask(&mut server, "blame.on", json!({}));
    let id = ask(&mut server, "game.snapshot", json!({}))["id"].clone();
    ask(&mut server, "world.move", json!({"entity": "crate", "under": "actors"}));
    let why =
        ask(&mut server, "blame.value", json!({"entity": "crate", "component": "Parent", "field": "of"}));
    assert_eq!(why["writer"]["kind"], "client", "{why}");
    ask(&mut server, "game.restore", json!({"id": id}));
    let entities = ask(&mut server, "world.entities", json!({}))["entities"].as_array().unwrap().clone();
    assert!(entities.iter().any(|e| e["name"] == "crate" && e["parent"] == "props"), "{entities:?}");
}

/// A robot's root, turned a quarter and flipped to face left, and its head on it.
const ROBOT: &str = "[root]\nTransform = { x = 100, y = 40 }\nRotation = { angle = 90 }\nScale = { x = -1 }\n\n[head]\nTransform = { x = 10, y = 0 }\nRect = { w = 4, h = 4 }\nParent = { of = \"root\" }\n";

#[test]
fn where_a_thing_under_a_placed_parent_is_is_read_composed_everywhere_but_get() {
    // A script reads it with `placed`; `get` reads its own, local fields.
    let script = "function step()\n    local x, y, angle = placed(find(\"head\"))\n    state.seen = { x, y, angle, get(find(\"head\"), \"Transform\", \"x\") }\nend\n";
    let mut session = game("", ROBOT, script).unwrap();
    session.step().unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    let seen = ask(&mut server, "script.state", json!({}));
    let state = seen["states"].as_object().unwrap().values().next().unwrap().clone();
    let seen: Vec<f64> = state["seen"].as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect();
    // Ten along the flipped root's x is ten to its left, turned a quarter: straight down.
    assert!((seen[0] - 100.0).abs() < 1e-4 && (seen[1] - 30.0).abs() < 1e-4, "{seen:?}");
    assert!((seen[2] - 90.0).abs() < 1e-4 && seen[3] == 10.0, "{seen:?}");
    // world.entities answers the same place for it, and none for the root.
    let entities = ask(&mut server, "world.entities", json!({}))["entities"].clone();
    let of = |name: &str| {
        entities.as_array().unwrap().iter().find(|e| e["name"] == name).unwrap()["placed"].clone()
    };
    assert_eq!(of("root"), Value::Null);
    let at = of("head")["at"].clone();
    assert!(
        (at[0].as_f64().unwrap() - 100.0).abs() < 1e-4 && (at[1].as_f64().unwrap() - 30.0).abs() < 1e-4,
        "{at}"
    );
    // And it is picked where it is drawn: at 100, 30 of the world (no camera: the frame,
    // 540 high).
    let picked = ask(&mut server, "frame.at", json!({"x": 100, "y": 540 - 30}));
    assert!(picked["hits"].as_array().unwrap().iter().any(|hit| hit["name"] == "head"), "{picked}");
}

#[test]
fn a_body_put_under_a_placed_parent_while_the_game_runs_is_refused_at_the_next_step() {
    let script = "function step()\n    if not state.done then\n        state.done = true\n        spawn({ Transform = {}, Collider = {}, Body = {}, Parent = { of = \"cart\" } })\n    end\nend\n";
    let mut session = game("[physics]", "[cart]\nTransform = {}\n", script).unwrap();
    session.step().unwrap();
    let said = session.step().unwrap_err().to_string();
    assert!(said.contains("E0455") && said.contains("the running game") && said.contains("`cart`"), "{said}");
}

#[test]
fn a_spin_on_a_body_is_refused_by_the_scene_and_while_the_game_runs() {
    let scene = "[wheel]\nTransform = {}\nCollider = {}\nBody = {}\nSpin = { rate = 90 }\n";
    let said = game("[physics]", scene, "").err().unwrap().to_string();
    assert!(said.contains("E0455") && said.contains("`Spin`") && said.contains("`Body.spin`"), "{said}");
    let script = "function step()\n    if not state.done then\n        state.done = true\n        spawn({ Transform = {}, Collider = {}, Body = {}, Spin = { rate = 90 } })\n    end\nend\n";
    let mut session = game("[physics]", "[floor]\nTransform = {}\n", script).unwrap();
    session.step().unwrap();
    let said = session.step().unwrap_err().to_string();
    assert!(said.contains("E0455") && said.contains("`Spin`"), "{said}");
}
