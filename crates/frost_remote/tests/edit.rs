//! `world.spawn` and `world.despawn`: an editor's changes to the running game, and what
//! `game.info` says of the project's `[window]`.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

fn server(granted: Trust) -> Server {
    let project = "scene = \"scene.toml\"\n\n[window]\nsize = [320, 180]\nbackground = 0x1d2b53\nfilter = \"linear\"\n\n[components]\nFoe = { health = 3, kind = \"\" }\n\n[physics]\n";
    let scene = "[ant]\nTransform = { x = 10 }\nFoe = { health = 1 }\n";
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("scene.toml".to_owned(), scene.as_bytes().to_vec()),
    ];
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, granted)
}

fn names(server: &mut Server) -> Vec<Value> {
    let listed = call(server, "world.entities", json!({}));
    listed["result"]["entities"].as_array().unwrap().iter().map(|entity| entity["name"].clone()).collect()
}

fn checksum(server: &mut Server) -> Value {
    call(server, "game.info", json!({}))["result"]["checksum"].clone()
}

#[test]
fn an_entity_is_spawned_with_its_components_and_despawned_and_a_reset_is_the_scene_again() {
    let mut server = server(Trust::Write);
    let start = checksum(&mut server);
    let made = call(
        &mut server,
        "world.spawn",
        json!({"name": "bee", "components": {"Transform": {"x": 20, "y": 4.5}, "Foe": {"kind": "bee"}, "Rect": {}}}),
    );
    assert_eq!(made["result"], json!({"entity": "e1.0", "name": "bee"}));
    let bee = call(&mut server, "world.get", json!({"entity": "bee"}));
    assert_eq!(bee["result"]["components"]["Transform"], json!({"x": 20.0, "y": 4.5}));
    assert_eq!(
        bee["result"]["components"]["Foe"],
        json!({"health": 3, "kind": "bee"}),
        "the rest at defaults"
    );
    assert_eq!(bee["result"]["components"]["Rect"]["w"], json!(1.0));
    assert_ne!(checksum(&mut server), start, "the world changed");

    // With no name, and with nothing at all: an entity is still an entity.
    let bare = call(&mut server, "world.spawn", json!({"components": {}}));
    assert_eq!(bare["result"], json!({"entity": "e2.0", "name": null}));
    assert_eq!(names(&mut server), [json!("ant"), json!("bee"), json!(null)]);

    // By name and by id; one that is gone is not there to remove twice.
    assert_eq!(
        call(&mut server, "world.despawn", json!({"entity": "ant"}))["result"],
        json!({"entity": "e0.0"})
    );
    assert_eq!(
        call(&mut server, "world.despawn", json!({"entity": "e2.0"}))["result"],
        json!({"entity": "e2.0"})
    );
    assert_eq!(names(&mut server), [json!("bee")]);
    let gone = call(&mut server, "world.despawn", json!({"entity": "ant"}));
    assert_eq!(gone["error"]["data"]["code"], "E0414", "{gone}");

    // The game steps on with what it was given, and a reset is the scene file again.
    call(&mut server, "game.step", json!({"steps": 3}));
    assert_eq!(names(&mut server), [json!("bee")]);
    call(&mut server, "game.reset", json!({}));
    assert_eq!((names(&mut server), checksum(&mut server)), (vec![json!("ant")], start));
}

#[test]
fn a_spawn_with_a_mistake_in_it_makes_no_entity() {
    let mut server = server(Trust::Write);
    let start = checksum(&mut server);
    let wrong = [
        (json!({"components": {"Fo": {}}}), "E0415", "this game has no component named \"Fo\""),
        (json!({"components": {"Foe": {"heath": 1}}}), "E0004", "\"Foe\" has no field \"heath\""),
        (
            json!({"components": {"Foe": {"health": 1.5}}}),
            "E0416",
            "field \"Foe.health\" holds a whole number",
        ),
        (json!({"components": {"Transform": {"x": 1}, "Foe": {"kind": 7}}}), "E0416", "holds a string"),
        (json!({"components": {"Foe": 3}}), "E0413", "\"components\".\"Foe\" must be an object"),
        (json!({"name": "ant", "components": {"Foe": {}}}), "E0006", "ant"),
        (json!({"name": "bee"}), "E0413", "\"components\" is missing"),
        // What a scene would be refused for is refused here, and the game runs on.
        (json!({"components": {"Transform": {}, "Sprite": {"image": "nope.png"}}}), "E0420", "nope.png"),
        (json!({"components": {"Transform": {}, "Clip": {"name": "walk"}}}), "E1001", "walk"),
        (json!({"components": {"Transform": {}, "Collider": {"shape": "blob"}}}), "E1102", "blob"),
        // A tween that would stop every step: it names no field, one that is no number,
        // or an easing that is not one.
        (json!({"components": {"Tween": {}}}), "E1004", "names no field to change"),
        (
            json!({"components": {"Tween": {"component": "Foe", "field": "kind"}}}),
            "E1003",
            "which is not a number",
        ),
        (
            json!({"components": {"Tween": {"component": "Foe", "field": "health", "ease": "sine"}}}),
            "E1002",
            "sine",
        ),
    ];
    for (params, code, says) in wrong {
        let refused = call(&mut server, "world.spawn", params.clone());
        assert_eq!(refused["error"]["data"]["code"], code, "{params}: {refused}");
        assert!(refused["error"]["message"].as_str().unwrap().contains(says), "{refused}");
        assert_eq!(
            (names(&mut server), checksum(&mut server)),
            (vec![json!("ant")], start.clone()),
            "{params}"
        );
    }
    call(&mut server, "game.step", json!({}));
    assert_eq!(names(&mut server), [json!("ant")], "no step trips over what was refused");
}

#[test]
fn a_spawned_collider_is_a_body_before_any_step_and_gone_with_its_entity() {
    let mut server = server(Trust::Write);
    let shapes = |server: &mut Server| {
        call(server, "physics.read", json!({}))["result"]["shapes"].as_array().unwrap().len()
    };
    assert_eq!(shapes(&mut server), 0);
    let wall = json!({"name": "wall", "components": {"Transform": {"x": 50, "y": 50}, "Collider": {"w": 10, "h": 40}}});
    call(&mut server, "world.spawn", wall);
    assert_eq!(shapes(&mut server), 1, "an editor's overlay has it without a step");
    call(&mut server, "world.despawn", json!({"entity": "wall"}));
    assert_eq!(shapes(&mut server), 0);
}

#[test]
fn spawning_and_despawning_are_writes_and_game_info_says_how_the_window_is_drawn() {
    let mut reader = server(Trust::Read);
    for (method, params) in
        [("world.spawn", json!({"components": {}})), ("world.despawn", json!({"entity": "ant"}))]
    {
        let refused = call(&mut reader, method, params);
        assert_eq!(refused["error"]["data"]["code"], "E0417", "{refused}");
    }
    assert_eq!(names(&mut reader), [json!("ant")]);

    let info = call(&mut reader, "game.info", json!({}));
    assert_eq!(
        (&info["result"]["background"], &info["result"]["filter"]),
        (&json!(0x1d2b53), &json!("linear")),
        "the project's [window]"
    );
    let files = vec![("scene.toml".to_owned(), Vec::new())];
    let bare = Session::from_files(Path::new("scene.toml"), files).unwrap();
    let info = call(&mut Server::new(bare, Dialect::Protocol, Trust::Read), "game.info", json!({}));
    assert_eq!(
        (&info["result"]["background"], &info["result"]["filter"]),
        (&json!(0x15171c), &json!("nearest")),
        "what a project that says nothing gets"
    );
}

/// A preset is written first, whatever order a client gives it in, so what is given beside
/// it changes it: by `world.spawn` and by `world.insert`, as in a scene.
#[test]
fn a_preset_given_by_a_client_is_changed_by_what_is_given_beside_it() {
    // A game whose texts name `Emitter` has it.
    let scene = "[ant]\nTransform = { x = 10 }\n\n[fire]\nTransform = {}\nEmitter = { rate = 0 }\n";
    let files = vec![
        ("game.toml".to_owned(), b"scene = \"scene.toml\"\n".to_vec()),
        ("scene.toml".to_owned(), scene.as_bytes().to_vec()),
    ];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let given = json!({"glow": 0.2, "preset": "fire"});
    let made = call(&mut server, "world.spawn", json!({"name": "torch", "components": {"Emitter": given}}));
    assert!(made.get("error").is_none(), "{made}");
    let put =
        call(&mut server, "world.insert", json!({"entity": "ant", "component": "Emitter", "fields": given}));
    assert!(put.get("error").is_none(), "{put}");
    for name in ["torch", "ant"] {
        let emitter =
            &call(&mut server, "world.get", json!({"entity": name}))["result"]["components"]["Emitter"];
        assert_eq!(emitter["glow"], json!(0.2), "{name}: given beside the preset");
        assert_eq!(emitter["frame"], json!("flame"), "{name}: the rest from the preset");
    }
}
