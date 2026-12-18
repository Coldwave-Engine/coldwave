//! The physics' components and `Font` are in a game only when it has the part: the
//! physics by a `[physics]` table or a scene that gives an entity one of its
//! components, `Font` by a `[fonts]` table. Scripts are not read to decide it.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const OWN: [&str; 6] = ["Body", "Collider", "TileCollider", "Mover", "Joint", "Font"];

fn game(project: &str, scene: &str, script: &str) -> Server {
    let files = [("game.toml", project), ("s.toml", scene), ("s.luau", script)]
        .map(|(name, text)| (name.to_owned(), text.as_bytes().to_vec()));
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    Server::new(session, Dialect::Protocol, Trust::Trusted)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
}

/// Which of the optional components the game has, in the order of `OWN`.
fn has(server: &mut Server) -> Vec<String> {
    let listed = call(server, "world.components", json!({}))["result"]["components"].clone();
    let names: Vec<&str> = listed.as_array().unwrap().iter().filter_map(|one| one["name"].as_str()).collect();
    OWN.iter().filter(|own| names.contains(own)).map(|own| (*own).to_owned()).collect()
}

const PROJECT: &str = "scene = \"s.toml\"\nscripts = [\"s.luau\"]\n";
const DOT: &str = "[dot]\nTransform = { x = 1, y = 2 }\nRect = {}\n";
const IDLE: &str = "function step(dt) end\n";

#[test]
fn a_game_has_the_physics_by_its_table_or_a_scene_and_font_by_its_table() {
    let physics = &OWN[..5];
    let collider = "function step(dt)\n  if false then spawn(\"x\", { Collider = { w = 4 } }) end\nend\n";
    let cases: [(&str, &str, &str, &[&str]); 6] = [
        (PROJECT, DOT, IDLE, &[]),
        // A scene that gives an entity one, as a key or as a table of its own.
        (PROJECT, "[dot]\nTransform = {}\nCollider = { w = 4 }\n", IDLE, physics),
        (PROJECT, "[dot]\nTransform = {}\n[dot.Mover]\nvx = 4\n", IDLE, physics),
        // The word elsewhere in a scene is not a key: a text, a comment.
        (
            PROJECT,
            "# Collider = none\n[dot]\nTransform = {}\nText = { text = \"Collider = 1\" }\n",
            IDLE,
            &[],
        ),
        // What a script does is not guessed at: one that makes colliders needs the table.
        (PROJECT, DOT, collider, &[]),
        ("scene = \"s.toml\"\nscripts = [\"s.luau\"]\n[physics]\n", DOT, collider, physics),
    ];
    for (project, scene, script, expected) in cases {
        let mut server = game(project, scene, script);
        assert_eq!(has(&mut server), expected, "{project}{scene}{script}");
        // And it runs: a part that is not there has nothing to do.
        let stepped = call(&mut server, "game.step", json!({"steps": 3}));
        assert_eq!(stepped["result"]["step"], 3, "{stepped}");
    }
    // The animation's two are in every game.
    let mut server = game("scene = \"s.toml\"\n", DOT, IDLE);
    let listed = call(&mut server, "world.components", json!({}))["result"]["components"].clone();
    let names: Vec<&str> = listed.as_array().unwrap().iter().filter_map(|one| one["name"].as_str()).collect();
    assert!(names.contains(&"Clip") && names.contains(&"Tween"), "{names:?}");
}

#[test]
fn naming_one_the_game_does_not_have_says_what_to_write() {
    let mut server = game(PROJECT, DOT, IDLE);
    let checksum = call(&mut server, "game.step", json!({}))["result"]["checksum"].clone();
    // A client that writes or spawns one.
    let set = json!({"entity": "dot", "component": "Collider", "field": "w", "value": 4});
    let spawn = json!({"components": {"Transform": {}, "Collider": {}}});
    for (method, params) in [("world.set", set), ("world.spawn", spawn)] {
        let refused = call(&mut server, method, params);
        let said = refused["error"]["message"].as_str().unwrap();
        assert!(said.starts_with("E0415: this game has no component named \"Collider\"."), "{said}");
        assert!(said.contains("add a `[physics]` table to the project file"), "{said}");
    }
    let font = json!({"entity": "dot", "component": "Font", "field": "style", "value": "big"});
    let said = call(&mut server, "world.set", font)["error"]["message"].to_string();
    assert!(said.contains("a `[fonts]` table"), "{said}");
    // A component that is nobody's gets no such advice.
    let set = json!({"entity": "dot", "component": "Colider", "field": "w", "value": 4});
    let said = call(&mut server, "world.set", set)["error"]["message"].to_string();
    assert!(!said.contains("physics") && !said.contains("[fonts]"), "{said}");

    // A script, reloaded into the running game or there from the start.
    let reload = |server: &mut Server, source: &str| {
        server.session().reload("s.luau", source).unwrap();
        server.session().step().unwrap_err().to_string()
    };
    let said = reload(&mut server, "function step(dt) set(find(\"dot\"), \"Collider\", \"w\", 4) end\n");
    assert!(
        said.contains("no component is named \"Collider\"") && said.contains("add a `[physics]` table"),
        "{said}"
    );
    let said = reload(&mut server, "function step(dt) physics.overlap(0, 0, 4, 4) end\n");
    assert!(said.contains("`physics.overlap` needs physics") && said.contains("Add `[physics]`"), "{said}");
    assert!(has(&mut server).is_empty());

    // The same files with a physics table come to the same checksum: what a game does
    // not use is no part of what it is.
    let mut with = game("scene = \"s.toml\"\nscripts = [\"s.luau\"]\n[physics]\n", DOT, IDLE);
    assert_eq!(call(&mut with, "game.step", json!({}))["result"]["checksum"], checksum);
}
