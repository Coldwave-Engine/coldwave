//! `frame.at`'s light reads the sun's shadow map, which a device copies out only whole:
//! a held frame is copied once, however many pixels are asked of it, and a step, an edit
//! or another eye draws and copies it again. Alone in its file: the count is the process's.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const SCENE: &str = r#"
[cam]
Transform = { x = 0, y = 3, z = 6, turn = { x = -25 } }
Camera = { fov = 45 }

[floor]
Transform = { x = 0, y = -0.1, z = 0, sx = 12, sy = 0.1, sz = 10 }
Mesh = { file = "art/crate.gltf" }

[box]
Transform = { x = 0, y = 0, z = 0 }
Mesh = { file = "art/crate.gltf" }

[sun]
Transform = { turn = { y = -40, x = -50 } }
Light = { kind = "sun", color = 0xffffff, energy = 1, shadows = true, range = 8 }
"#;

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let reply =
        send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string());
    assert!(reply.get("error").is_none() || method == "frame.capture", "{method}: {reply}");
    reply
}

#[test]
fn a_held_frame_s_shadow_map_is_copied_once_and_again_after_a_step_or_an_edit() {
    let crate_file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/lens/art/crate.gltf");
    let project =
        "space = \"3d\"\nscene = \"s.toml\"\nmodels = [\"art/crate.gltf\"]\n\n[window]\nsize = [320, 180]\n";
    let files = [
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), SCENE.as_bytes().to_vec()),
        ("art/crate.gltf".to_owned(), std::fs::read(crate_file).unwrap()),
    ];
    let mut server = Server::new(
        Session::from_files(Path::new("game.toml"), files).unwrap(),
        Dialect::Protocol,
        Trust::Write,
    );
    let first = ask(&mut server, "frame.capture", json!({}));
    if first["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    let copied = frost_remote::shadow_maps_copied;
    let sun = |answer: &Value| {
        let light =
            answer["result"]["drawn"]["light"].as_array().unwrap_or_else(|| panic!("{answer}")).clone();
        light.into_iter().find(|light| light["kind"] == "sun").unwrap()["why"].clone()
    };
    let before = copied();
    let once = ask(&mut server, "frame.at", json!({"x": 160, "y": 150}));
    assert_eq!(copied(), before + 1, "the first ask copies the map");
    let again = ask(&mut server, "frame.at", json!({"x": 160, "y": 150}));
    assert_eq!(copied(), before + 1, "a second ask of the held frame does not");
    assert_eq!(once, again, "and answers the same");
    for x in [40, 100, 220, 280] {
        ask(&mut server, "frame.at", json!({"x": x, "y": 160}));
    }
    assert_eq!(copied(), before + 1, "nor do other pixels of it");
    println!("the sun at the floor: {}", sun(&once));

    ask(&mut server, "game.step", json!({"steps": 1}));
    ask(&mut server, "frame.at", json!({"x": 160, "y": 150}));
    assert_eq!(copied(), before + 2, "a step drops the copy");
    ask(&mut server, "frame.at", json!({"x": 160, "y": 150}));
    assert_eq!(copied(), before + 2);

    ask(
        &mut server,
        "world.set",
        json!({"entity": "box", "component": "Transform", "field": "x", "value": 1.5}),
    );
    ask(&mut server, "frame.at", json!({"x": 160, "y": 150}));
    assert_eq!(copied(), before + 3, "an edit drops it");

    let eye = json!({"at": [0, 5, 6], "turn": [-0.3826834, 0, 0, 0.9238795]});
    ask(&mut server, "frame.at", json!({"x": 160, "y": 150, "eye": eye}));
    assert_eq!(copied(), before + 4, "another eye's map is another");
    ask(&mut server, "frame.at", json!({"x": 160, "y": 150}));
    assert_eq!(copied(), before + 5, "and the frame's own again after it");
}
