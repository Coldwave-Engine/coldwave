//! `Follow` keeps a 3D game's camera behind the thing it names and looking at it, with no
//! line of script: as the scene starts, and after the scripts and the animation of every
//! step; a wall between the camera and what it follows brings the camera in front of it
//! at once, from the first picture on.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const PROJECT: &str = "space = \"3d\"\nscene = \"s.toml\"\nscripts = [\"s.luau\"]\n[physics]\n";

/// The hero stands 2 metres in front of a wall at z = 3 (its face at z = 2.5), facing -z,
/// so the place 6 metres behind it is through the wall. Its script walks it along -z for
/// two seconds, then stands it still.
const SCENE: &str = r#"
[camera]
Transform = { y = 10 }
Camera = {}
Follow = { of = "hero" }

[hero]
Transform = { y = 0.9, z = 0.5, turn = { y = 180 } }
Collider = { shape = "capsule", w = 0.6, h = 1.8 }
Mover = {}

[floor]
Transform = { y = -0.5 }
Collider = { w = 40, h = 1, d = 40 }

[wall]
Transform = { y = 2, z = 3 }
Collider = { w = 40, h = 4, d = 1 }
"#;

const SCRIPT: &str = "function step(dt)\n    state.n = (state.n or 0) + 1\n    set(find(\"hero\"), \"Mover\", \"vz\", if state.n <= 120 then -4 else 0)\nend\n";

fn server() -> Server {
    let files = [("game.toml", PROJECT), ("s.toml", SCENE), ("s.luau", SCRIPT)]
        .map(|(name, text)| (name.to_owned(), text.to_owned()));
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    Server::new(session, Dialect::Protocol, Trust::Trusted)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

fn place(server: &mut Server, name: &str) -> [f64; 7] {
    let read = call(server, "world.get", json!({"entity": name, "component": "Transform"}));
    ["x", "y", "z", "qx", "qy", "qz", "qw"]
        .map(|field| read["components"]["Transform"][field].as_f64().unwrap())
}

/// Which way a turn's -z points: where a camera looks.
fn looking(q: [f64; 7]) -> [f64; 3] {
    let [x, y, z, w] = [q[3], q[4], q[5], q[6]];
    // -z turned by the quaternion.
    [-(2.0 * (x * z + w * y)), -(2.0 * (y * z - w * x)), -(1.0 - 2.0 * (x * x + y * y))]
}

#[test]
fn the_camera_is_behind_the_hero_in_front_of_the_wall_from_the_first_picture_and_follows_it() {
    let mut server = server();
    // As the scene starts: in front of the wall's face (z = 2.5), not 6 behind at z = 6.5,
    // above the hero, and looking at the point a metre above it.
    let [x, y, z, ..] = place(&mut server, "camera");
    assert!(x.abs() < 1e-4, "{x}");
    assert!(z > 0.5 && z < 2.5, "in front of the wall, behind the hero: {z}");
    assert!(y > 1.9 && y < 3.9, "above the point it looks at: {y}");
    let eye = place(&mut server, "camera");
    let way = looking(eye);
    let to = [0.0 - eye[0], 1.9 - eye[1], 0.5 - eye[2]];
    let long = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
    assert!(way.iter().zip(to).all(|(a, b)| (a - b / long).abs() < 1e-3), "it looks at the hero: {way:?}");

    // Walking away from the wall, the hero leaves room: the camera eases back out to 6
    // behind and 3 above it once the hero stands.
    call(&mut server, "game.step", json!({"steps": 180}));
    let hero = place(&mut server, "hero");
    let [_, y, z, ..] = place(&mut server, "camera");
    assert!((hero[2] + 7.5).abs() < 0.1, "the hero walked 2 seconds at 4: {}", hero[2]);
    assert!((z - (hero[2] + 6.0)).abs() < 0.1, "6 behind it: {z} and {}", hero[2]);
    assert!((y - (hero[1] + 3.0)).abs() < 0.1, "3 above it: {y}");

    // Played again it is the same game, bit for bit.
    let first = call(&mut server, "world.checksum", json!({}))["checksum"].clone();
    let mut again = self::server();
    call(&mut again, "game.step", json!({"steps": 180}));
    assert_eq!(call(&mut again, "world.checksum", json!({}))["checksum"], first);
}

#[test]
fn a_follow_in_a_2d_game_eases_the_camera_to_the_thing_and_its_offset() {
    let files = [
        ("game.toml", "scene = \"s.toml\"\n"),
        (
            "s.toml",
            "[hero]\nTransform = { x = 40, y = 10 }\n\n[camera]\nTransform = {}\nCamera = {}\nFollow = { of = \"hero\", y = 30 }\n",
        ),
    ]
    .map(|(name, text)| (name.to_owned(), text.to_owned()));
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let place = |server: &mut Server| {
        let read = call(server, "world.get", json!({"entity": "camera", "component": "Transform"}));
        let fields = &read["components"]["Transform"];
        (fields["x"].as_f64().unwrap(), fields["y"].as_f64().unwrap())
    };
    // As the scene starts it is there at once.
    assert_eq!(place(&mut server), (40.0, 40.0));
    call(
        &mut server,
        "world.set",
        json!({"entity": "hero", "component": "Transform", "field": "x", "value": 100}),
    );
    call(&mut server, "game.step", json!({"steps": 1}));
    let (x, y) = place(&mut server);
    assert!(x > 40.0 && x < 100.0 && y == 40.0, "eased a step's share of the way: {x}, {y}");
    call(&mut server, "game.step", json!({"steps": 120}));
    assert!((place(&mut server).0 - 100.0).abs() < 0.01);
}
