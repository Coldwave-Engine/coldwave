//! `view_projection`: the matrix a 3D game's meshes are drawn with, as frame.capture and
//! frame.view answer it, so an editor can put a point of the world on the picture.

mod common;

use std::path::Path;

use common::{decode, no_adapter, send, unbase64};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// A crate seen from above and to its right by a camera turned a little, on black.
fn crate_game() -> Server {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/lens");
    let project = "space = \"3d\"\nscene = \"s.toml\"\nmodels = [\"art/crate.gltf\"]\n\n[window]\nsize = [320, 180]\nbackground = 0x000000\n";
    let scene = "[eye]\nTransform = { x = 0.8, y = 1.6, z = 2.6, turn = { x = -20, y = 12 } }\nCamera = { fov = 60 }\n\n\
                 [box]\nTransform = { x = 0.1, z = -0.4, turn = { y = 25 } }\nMesh = { file = \"art/crate.gltf\" }\n\n\
                 [air]\nLight = { kind = \"ambient\", color = 0xffffff, energy = 1 }\n";
    let files = [
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), scene.as_bytes().to_vec()),
        ("art/crate.gltf".to_owned(), std::fs::read(root.join("art/crate.gltf")).unwrap()),
    ];
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, Trust::Read)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params});
    send(server, &request.to_string())
}

/// Where `point` of the world is in a picture `size` by the matrix `m` (column-major,
/// world to clip): the reference's own sentence, followed to the letter.
fn pixel(m: &[f64], point: [f64; 3], size: (f64, f64)) -> (f64, f64) {
    let clip: Vec<f64> =
        (0..4).map(|row| (0..3).map(|k| m[k * 4 + row] * point[k]).sum::<f64>() + m[12 + row]).collect();
    let (x, y) = (clip[0] / clip[3], clip[1] / clip[3]);
    assert!(clip[3] > 0.0, "the point is in front of the camera");
    ((x + 1.0) / 2.0 * size.0, (1.0 - y) / 2.0 * size.1)
}

#[test]
fn a_crate_s_corners_through_the_answered_matrix_bound_what_the_capture_drew() {
    let mut server = crate_game();
    let before = call(&mut server, "game.info", json!({}))["result"]["checksum"].clone();
    let reply = call(&mut server, "frame.capture", json!({}));
    if reply.get("error").is_some() && no_adapter("a_crate_s_corners", &reply["error"]["data"]["code"]) {
        return;
    }
    let captured = &reply["result"];
    let matrix: Vec<f64> =
        captured["view_projection"].as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect();
    assert_eq!(matrix.len(), 16);
    let (width, height, rgba) = decode(&unbase64(captured["png"].as_str().unwrap()));
    assert_eq!((width, height), (320, 180));
    // The crate's model is a body half a unit each way across and deep and one unit up,
    // and a lid 0.4 each way from 1 to 1.05 up (its glTF says so); the box stands 0.1 to
    // the right and 0.4 away, turned 25 degrees about y.
    let (sin, cos) = 25_f64.to_radians().sin_cos();
    let mut low = (f64::MAX, f64::MAX);
    let mut high = (f64::MIN, f64::MIN);
    let corners = |half: f64, (bottom, top): (f64, f64)| {
        [-half, half]
            .into_iter()
            .flat_map(move |x| [bottom, top].into_iter().flat_map(move |y| [-half, half].map(|z| (x, y, z))))
    };
    for (x, y, z) in corners(0.5, (0.0, 1.0)).chain(corners(0.4, (1.0, 1.05))) {
        let turned = [x * cos + z * sin + 0.1, y, -x * sin + z * cos - 0.4];
        let (px, py) = pixel(&matrix, turned, (f64::from(width), f64::from(height)));
        low = (low.0.min(px), low.1.min(py));
        high = (high.0.max(px), high.1.max(py));
    }
    // What the capture drew: every pixel that is not the black background.
    let mut drawn_low = (u32::MAX, u32::MAX);
    let mut drawn_high = (0, 0);
    for y in 0..height {
        for x in 0..width {
            let at = ((y * width + x) * 4) as usize;
            if rgba[at..at + 3] != [0, 0, 0] {
                drawn_low = (drawn_low.0.min(x), drawn_low.1.min(y));
                drawn_high = (drawn_high.0.max(x + 1), drawn_high.1.max(y + 1));
            }
        }
    }
    let near = |a: f64, b: u32| (a - f64::from(b)).abs() <= 1.0;
    assert!(
        near(low.0, drawn_low.0) && near(low.1, drawn_low.1) && near(high.0, drawn_high.0) && near(high.1, drawn_high.1),
        "the corners through the matrix span {low:?} to {high:?}; the capture drew {drawn_low:?} to {drawn_high:?}"
    );
    // frame.view answers the same numbers for the frame now, drawing nothing; a smaller
    // capture keeps the frame's shape and so its matrix; nothing moves the checksum.
    let viewed = call(&mut server, "frame.view", json!({}))["result"]["view_projection"].clone();
    assert_eq!(viewed, captured["view_projection"]);
    let small = call(&mut server, "frame.capture", json!({"width": 160}));
    assert_eq!(small["result"]["view_projection"], captured["view_projection"]);
    assert_eq!(call(&mut server, "game.info", json!({}))["result"]["checksum"], before);
}

#[test]
fn a_2d_game_answers_no_view_projection_its_view_says_what_it_shows() {
    let mut server = common::served(Dialect::Protocol, Trust::Read);
    let viewed = &call(&mut server, "frame.view", json!({}))["result"];
    assert!(viewed.get("view").is_some() && viewed.get("view_projection").is_none(), "{viewed}");
    let reply = call(&mut server, "frame.capture", json!({"width": 32}));
    if reply.get("error").is_some()
        && no_adapter("a_2d_game_answers_no_view_projection", &reply["error"]["data"]["code"])
    {
        return;
    }
    assert!(reply["result"].get("view_projection").is_none(), "{}", reply["result"]["view"]);
}
