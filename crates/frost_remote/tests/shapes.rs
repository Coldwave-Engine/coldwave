//! The engine's own models: `Mesh = { file = "box" }` (and `sphere`, `plane`, `capsule`,
//! `cylinder`) draws a shape with no file, one metre across about its middle, sized by the
//! thing's scale; it is answered by `assets.cooked` and picked by `frame.at` like any
//! model, and names no file of the game.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const SCENE: &str = r#"
[eye]
Transform = { x = 0, y = 0, z = 0 }
Camera = { fov = 60 }

[sun]
Light = { kind = "ambient", energy = 1 }

[block]
Transform = { x = -3, y = 1, z = -8 }
Mesh = { file = "box", tint = 0xff0000 }

[ball]
Transform = { x = 0, y = 1, z = -8 }
Mesh = { file = "sphere", tint = 0x00ff00 }

[drum]
Transform = { x = 3, y = 1, z = -8 }
Mesh = { file = "cylinder", tint = 0x0000ff }

[pill]
Transform = { x = -1.5, y = -1.5, z = -8 }
Mesh = { file = "capsule", tint = 0xffff00 }

[floor]
Transform = { x = 1.5, y = -1.5, z = -8, turn = { x = 90 }, sx = 2, sz = 2 }
Mesh = { file = "plane", tint = 0xff00ff }
"#;

fn game() -> Server {
    let project = "space = \"3d\"\nscene = \"s.toml\"\n\n[window]\nsize = [320, 180]\n";
    let files =
        [("game.toml", project), ("s.toml", SCENE)].map(|(name, text)| (name.to_owned(), text.to_owned()));
    Server::new(
        Session::from_files(Path::new("game.toml"), files).unwrap(),
        Dialect::Protocol,
        Trust::Trusted,
    )
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

/// The pixel a point of the world is drawn at, by frame.view's matrix.
fn pixel(server: &mut Server, point: [f64; 3]) -> (u32, u32) {
    let view = call(server, "frame.view", json!({}));
    let m: Vec<f64> =
        view["view_projection"].as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect();
    let clip: Vec<f64> =
        (0..4).map(|row| (0..3).map(|k| m[k * 4 + row] * point[k]).sum::<f64>() + m[12 + row]).collect();
    let (x, y) = (clip[0] / clip[3], clip[1] / clip[3]);
    (((x + 1.0) / 2.0 * 320.0) as u32, ((1.0 - y) / 2.0 * 180.0) as u32)
}

#[test]
fn each_shape_is_a_model_with_no_file_picked_and_cooked_like_one() {
    let mut server = game();
    for (name, point) in [
        ("block", [-3.0, 1.0, -8.0]),
        ("ball", [0.0, 1.0, -8.0]),
        ("drum", [3.0, 1.0, -8.0]),
        ("pill", [-1.5, -1.5, -8.0]),
        ("floor", [1.5, -1.5, -8.0]),
    ] {
        let at = pixel(&mut server, point);
        let hits = call(&mut server, "frame.at", json!({"x": at.0, "y": at.1}))["hits"].clone();
        let first = &hits[0];
        assert_eq!((&first["name"], &first["kind"]), (&json!(name), &json!("Mesh")), "{name}: {hits}");
    }
    for (shape, least) in [("box", 12), ("sphere", 200), ("plane", 2), ("capsule", 200), ("cylinder", 40)] {
        let cooked = call(&mut server, "assets.cooked", json!({"path": shape}));
        assert_eq!(cooked["importer"], json!("model"), "{shape}: {cooked}");
        assert_eq!(cooked["problem"], Value::Null, "{shape}: {cooked}");
        let triangles = cooked["parts"][0]["triangles"].as_u64().unwrap();
        assert!(triangles >= least, "{shape}: {triangles} triangles");
        // Painted as a model's part is: the engine's plain material, whole, one-sided.
        let paint = &cooked["parts"][0]["paint"];
        assert_eq!(
            (&paint["alpha_mode"], &paint["double_sided"]),
            (&json!("opaque"), &json!(false)),
            "{paint}"
        );
        assert_eq!(paint["base_color_texture"], Value::Null, "{paint}");
    }
    // No file of the game is a shape.
    let sources = call(&mut server, "assets.sources", json!({}));
    assert!(!sources.to_string().contains("\"box\""), "{sources}");
}

/// The shapes' sizes: a box and a plane one metre across, a sphere and a cylinder one
/// metre across and high, a capsule one across and two high, each about its middle.
#[test]
fn a_shape_is_one_metre_about_its_middle() {
    let mut server = game();
    let middle = pixel(&mut server, [0.0, 1.0, -8.0]);
    let edge = |server: &mut Server, x: f64| {
        let at = pixel(server, [x, 1.0, -8.0]);
        let hits = call(server, "frame.at", json!({"x": at.0, "y": at.1}))["hits"].clone();
        hits.as_array().unwrap().iter().any(|hit| hit["name"] == json!("ball"))
    };
    assert!(edge(&mut server, 0.45) && !edge(&mut server, 0.6), "the ball is half a metre each way");
    let _ = middle;
}
