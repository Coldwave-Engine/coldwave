//! A shadow map's squares are kept from one frame to the next while what they were drawn
//! from is the same (`frost_gfx`'s `kept.rs`): the record is of the maps, compared with each
//! frame's batch, never of the world. So however the world came to be as it is (stepped,
//! sought back, put back, reset, drawn aside at another step or from another eye), the
//! picture is the one a game loaded fresh and stepped there draws. `fixtures/night`: two
//! braziers and a walking guard's lamp cast into the atlas, the guard meeting some of each
//! light's faces and not others, so its frames keep some squares and draw others.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn night() -> Server {
    game("fixtures/night/game.toml")
}

fn game(path: &str) -> Server {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path);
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

/// The picture `fixtures/night` loaded fresh draws after `steps` steps.
fn fresh(steps: u64) -> String {
    fresh_of("fixtures/night/game.toml", steps)
}

/// The picture the game at `path` loaded fresh draws after `steps` steps.
fn fresh_of(path: &str, steps: u64) -> String {
    let mut server = game(path);
    if steps > 0 {
        ask(&mut server, "game.step", json!({"steps": steps}));
    }
    picture(&mut server)
}

#[test]
fn every_way_the_world_is_replaced_draws_the_shadows_a_fresh_game_draws() {
    let mut server = night();
    let first = send(
        &mut server,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}}).to_string(),
    );
    if first["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    // Stepped, a frame at a time: each frame keeps what did not move.
    for _ in 0..40 {
        ask(&mut server, "game.step", json!({"steps": 1}));
        picture(&mut server);
    }
    assert_eq!(picture(&mut server), fresh(40), "stepped");
    // Held: drawn again with nothing moved, every square kept.
    assert_eq!(picture(&mut server), fresh(40), "held");
    // Put back from a snapshot after going on.
    let id = ask(&mut server, "game.snapshot", json!({}))["id"].clone();
    ask(&mut server, "game.step", json!({"steps": 25}));
    assert_eq!(picture(&mut server), fresh(65), "on");
    ask(&mut server, "game.restore", json!({"id": id}));
    assert_eq!(picture(&mut server), fresh(40), "put back");
    // Sought back, and forwards.
    ask(&mut server, "game.seek", json!({"step": 20}));
    assert_eq!(picture(&mut server), fresh(20), "sought back");
    ask(&mut server, "game.seek", json!({"step": 50}));
    assert_eq!(picture(&mut server), fresh(50), "sought on");
    // Drawn aside at another step, then the game as it stands.
    let aside = ask(&mut server, "frame.capture", json!({"step": 30}))["png"].as_str().unwrap().to_owned();
    assert_eq!(aside, fresh(30), "aside");
    assert_eq!(picture(&mut server), fresh(50), "after an aside");
    // From another eye, then the game's own.
    let eye = json!({"eye": {"at": [0.0, 6.0, 9.0], "turn": [0.0, 0.0, 0.0, 1.0]}});
    ask(&mut server, "frame.capture", eye);
    assert_eq!(picture(&mut server), fresh(50), "after an eye");
    // Reset.
    ask(&mut server, "game.reset", json!({}));
    assert_eq!(picture(&mut server), fresh(0), "reset");
}

/// `stress/lamps`: the cart rolls past one lantern while the other lights and the sun's
/// cascades stand still, so a frame keeps some squares of a map and clears others to far
/// (the far triangle on the device), and each is the picture a fresh game draws.
#[test]
fn a_map_that_keeps_some_squares_and_draws_others_draws_what_a_fresh_game_draws() {
    let lamps = "stress/lamps/game.toml";
    let mut server = game(lamps);
    let first = send(
        &mut server,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}}).to_string(),
    );
    if first["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    for _ in 0..12 {
        ask(&mut server, "game.step", json!({"steps": 1}));
        picture(&mut server);
    }
    assert_eq!(picture(&mut server), fresh_of(lamps, 12));
}

/// A still scene with shadows kept (a sun in cascades, a spot with its own map, a lamp in the
/// atlas) and sixteen more lamps, and a seventeenth a script moves into the view and out of it
/// step by step: its frames are drawn by the many-lights twin and the plain pipelines in
/// turn, and every one is the picture a fresh game draws, so switching forgets no kept square
/// and keeps none stale.
#[test]
fn a_seventeenth_light_in_and_out_of_view_keeps_the_shadows_a_fresh_game_draws() {
    let first = picture_of(&mut flicker(), 0);
    let Some(first) = first else { return };
    let mut server = flicker();
    let mut seen = vec![first];
    for step in 1..=12 {
        ask(&mut server, "game.step", json!({"steps": 1}));
        let now = picture(&mut server);
        assert_eq!(now, picture_of(&mut flicker(), step).unwrap(), "step {step}");
        // Seventeen lights reach the view on odd steps, so a lamp past the strongest lights
        // some pixel (drawn by the twin); sixteen on even ones, so none.
        assert_eq!(lit_past_the_strongest(&mut server), step % 2 == 1, "step {step}");
        seen.push(now);
    }
    // The seventeenth lights the floor in view (odd steps) and not out of it (even ones).
    assert_ne!(seen[11], seen[12], "the seventeenth light lights what it reaches");
    assert_eq!(seen[10], seen[12], "and out of view the plain frame is as it was");
}

/// The flickering lamps' game, from texts.
fn flicker() -> Server {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let project = "space = \"3d\"\nscene = \"s.toml\"\nscripts = [\"flicker.luau\"]\nmodels = [\"art/crate.gltf\"]\n\n[window]\nsize = [320, 180]\nbackground = 0x000000\n";
    let mut scene = String::from(
        r#"
[cam]
Transform = { x = 0, y = 5, z = 9, turn = { x = -32 } }
Camera = { fov = 60 }

[floor]
Transform = { x = 0, y = -0.1, z = -2, sx = 24, sy = 0.1, sz = 20 }
Mesh = { file = "art/crate.gltf" }

[crate]
Transform = { x = 0.5, y = 0, z = -1 }
Mesh = { file = "art/crate.gltf" }

[sun]
Transform = { turn = { y = -50, x = -40 } }
Light = { kind = "sun", color = 0xfff0d8, energy = 0.6, shadows = true, range = 10, cascades = 2 }

[spot]
Transform = { x = -2, y = 4, z = 1, turn = { x = -70 } }
Light = { kind = "spot", color = 0xffffff, energy = 2, range = 9, inner = 15, outer = 25, shadows = true }

[torch]
Transform = { x = 2, y = 1.5, z = 0 }
Light = { kind = "point", color = 0xffc080, energy = 2, range = 5, shadows = true }

[seventeenth]
Transform = { x = 0, y = 0.8, z = 3 }
Light = { kind = "point", color = 0x40ff80, energy = 3, range = 3 }
"#,
    );
    for i in 0..14 {
        let (x, z) = ((i % 7) as f32 * 2.6 - 7.8, (i / 7) as f32 * -4.0 - 3.0);
        scene += &format!(
            "\n[lamp{i}]\nTransform = {{ x = {x}, y = 0.9, z = {z} }}\nLight = {{ kind = \"point\", color = 0xff9040, energy = 1.2, range = 2.4 }}\n"
        );
    }
    // Odd steps in view, even ones far out of it.
    let script = "function step(dt)\n    state.n = (state.n or 0) + 1\n    local x = if state.n % 2 == 1 then 0 else 400\n    place(find(\"seventeenth\"), x, 0.8, 3, 0, 0, 0, 1)\nend\n";
    let files = [
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), scene.into_bytes()),
        ("flicker.luau".to_owned(), script.as_bytes().to_vec()),
        ("art/crate.gltf".to_owned(), std::fs::read(fixtures.join("lens/art/crate.gltf")).unwrap()),
    ];
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, Trust::Write)
}

/// The picture of `server` after `steps` steps from where it stands; None on a machine with
/// no graphics adapter.
fn picture_of(server: &mut Server, steps: u64) -> Option<String> {
    if steps > 0 {
        ask(server, "game.step", json!({"steps": steps}));
    }
    let reply = send(
        server,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}}).to_string(),
    );
    if reply["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return None;
    }
    Some(reply["result"]["png"].as_str().unwrap().to_owned())
}

/// Whether a lamp past the strongest gives light to some pixel of a grid of the frame.
fn lit_past_the_strongest(server: &mut Server) -> bool {
    (10..180).step_by(20).any(|y| {
        (10..320).step_by(20).any(|x| {
            let at = ask(server, "frame.at", json!({"x": x, "y": y}));
            at["drawn"]["light"].as_array().is_some_and(|lights| {
                lights.iter().any(|light| {
                    light["why"].as_str().is_some_and(|why| why.contains("casts no shadow"))
                        && light["share"].as_f64().unwrap_or(0.0) > 0.0
                })
            })
        })
    })
}
