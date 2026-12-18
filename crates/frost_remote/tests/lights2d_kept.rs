//! 2D shadows keep what they make from one picture to the next (a picture's traced outline
//! with the alpha it was traced from, a map's outline with its text, a light's map with
//! every number it was made from), compared with those inputs each picture, never trusted
//! by a version or a slot. So however the world came to be as it is (stepped, put back,
//! sought back and on, drawn aside at another step, reset, a slot used again by another
//! thing), the picture is the one a game loaded fresh and stepped there draws.
//! `fixtures/lights2d/shadows.toml`: a lamp going round and a torch's sweeping cone cast
//! from a crate's collider, a barrel's alpha and a wall's solid tiles.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const GAME: &str = "fixtures/lights2d/shadows.toml";

fn game() -> Server {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(GAME);
    Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Write)
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let reply =
        send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string());
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

/// The picture of the game as it stands, as its PNG's text.
fn picture(server: &mut Server) -> String {
    ask(server, "frame.capture", json!({}))["png"].as_str().unwrap().to_owned()
}

/// The picture the game loaded fresh draws after `steps` steps, `then` done to it there.
fn fresh(steps: u64, then: &dyn Fn(&mut Server)) -> String {
    let mut server = game();
    if steps > 0 {
        ask(&mut server, "game.step", json!({"steps": steps}));
    }
    then(&mut server);
    picture(&mut server)
}

/// The barrel taken away and a crate's picture put in its slot, casting by its alpha.
fn swapped(server: &mut Server) {
    ask(server, "world.despawn", json!({"entity": "barrel"}));
    let crate_there = json!({
        "Transform": {"x": 210, "y": 110},
        "Sprite": {"image": "art/crate.png", "w": 24, "h": 24, "layer": 1},
        "Occluder": {"shape": "alpha"},
    });
    ask(server, "world.spawn", json!({"name": "box", "components": crate_there}));
}

#[test]
fn every_way_the_world_is_replaced_casts_the_shadows_a_fresh_game_casts() {
    let mut server = game();
    let first = send(
        &mut server,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}}).to_string(),
    );
    if first["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    let none = |_: &mut Server| {};
    // Stepped a picture at a time: each light's map kept while it stands, made as it moves.
    for _ in 0..40 {
        ask(&mut server, "game.step", json!({"steps": 1}));
        picture(&mut server);
    }
    assert_eq!(picture(&mut server), fresh(40, &none), "stepped");
    assert_eq!(picture(&mut server), fresh(40, &none), "held");
    let id = ask(&mut server, "game.snapshot", json!({}))["id"].clone();
    ask(&mut server, "game.step", json!({"steps": 25}));
    assert_eq!(picture(&mut server), fresh(65, &none), "on");
    ask(&mut server, "game.restore", json!({"id": id}));
    assert_eq!(picture(&mut server), fresh(40, &none), "put back");
    ask(&mut server, "game.seek", json!({"step": 20}));
    assert_eq!(picture(&mut server), fresh(20, &none), "sought back");
    ask(&mut server, "game.seek", json!({"step": 50}));
    assert_eq!(picture(&mut server), fresh(50, &none), "sought on");
    let aside = ask(&mut server, "frame.capture", json!({"step": 30}))["png"].as_str().unwrap().to_owned();
    assert_eq!(aside, fresh(30, &none), "aside");
    assert_eq!(picture(&mut server), fresh(50, &none), "after an aside");
    // Another thing in the barrel's slot, with another picture: its outline is its own.
    swapped(&mut server);
    assert_eq!(picture(&mut server), fresh(50, &swapped), "a slot used again");
    ask(&mut server, "game.reset", json!({}));
    assert_eq!(picture(&mut server), fresh(0, &none), "reset");
    ask(&mut server, "game.step", json!({"steps": 50}));
    assert_eq!(picture(&mut server), fresh(50, &none), "stepped after a reset");
}

#[test]
fn shadows_darken_the_yard_where_the_occluders_stand_between() {
    let mut server = game();
    let first = send(
        &mut server,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}}).to_string(),
    );
    if first["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    // The same yard with nothing casting: its pictures differ, the shadows being all of it.
    let cast = picture(&mut server);
    let unshadowed = |server: &mut Server| {
        for light in ["lamp", "torch"] {
            ask(
                server,
                "world.set",
                json!({"entity": light, "component": "Light", "field": "shadows", "value": false}),
            );
        }
    };
    unshadowed(&mut server);
    assert_ne!(picture(&mut server), cast, "shadows change the picture");
}
