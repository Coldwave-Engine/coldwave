//! Several grounds in one frame, each painted ground drawn in its own layers; and a ground
//! of more than 1024 samples a side, read and collided with at its own heights.

mod common;

use common::{decode, send};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::json;

/// A PNG `side` by `side`, every pixel `rgba` (grey when `rgba` is one byte).
fn flat(side: u32, pixel: &[u8]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, side, side);
    encoder.set_color(if pixel.len() == 1 { png::ColorType::Grayscale } else { png::ColorType::Rgba });
    encoder.write_header().unwrap().write_image_data(&pixel.repeat((side * side) as usize)).unwrap();
    file
}

/// A game in a folder of its own: `files` written there, seen from 30 metres straight above
/// the middle under an even light.
fn game(name: &str, things: &str, files: &[(&str, Vec<u8>)]) -> Session {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_grounds_{name}_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for (file, bytes) in files {
        std::fs::write(folder.join(file), bytes).unwrap();
    }
    let scene = format!(
        "[camera]\nTransform = {{ y = 30, turn = {{ x = -90 }} }}\nCamera = {{ fov = 60 }}\n\n[air]\nLight = {{ kind = \"ambient\", color = 0xffffff, energy = 1 }}\n{things}"
    );
    let project = "space = \"3d\"\nscene = \"scene.toml\"\n\n[window]\nsize = [160, 90]\n\n[physics]\n";
    std::fs::write(folder.join("scene.toml"), scene).unwrap();
    std::fs::write(folder.join("game.toml"), project).unwrap();
    Session::load(&folder.join("game.toml")).unwrap()
}

/// Two painted grounds side by side, one red and one blue: each is drawn in its own layer
/// (the second was once drawn in the first's, with nothing said).
#[test]
fn two_painted_grounds_in_one_frame_are_each_drawn_in_their_own_layers() {
    let painted = |image: &str| {
        format!(
            "heights = \"flat.png\"\nsize = [16, 16]\nblend = 0.1\nlayers = [{{ image = \"{image}\" }}]\n"
        )
        .into_bytes()
    };
    let things = "\n[left]\nTransform = { x = -9 }\nGround = { file = \"red.ground.toml\" }\n\n[right]\nTransform = { x = 9 }\nGround = { file = \"blue.ground.toml\" }\n";
    let mut session = game(
        "two",
        things,
        &[
            ("flat.png", flat(8, &[0])),
            ("red.png", flat(4, &[200, 30, 30, 255])),
            ("blue.png", flat(4, &[30, 30, 200, 255])),
            ("red.ground.toml", painted("red.png")),
            ("blue.ground.toml", painted("blue.png")),
        ],
    );
    session.step().unwrap();
    let Ok(frame) = session.capture() else {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    };
    let (width, height, pixels) = decode(&frame.png);
    let at = |x: u32| {
        let from = ((height / 2 * width + x) * 4) as usize;
        [pixels[from], pixels[from + 1], pixels[from + 2]]
    };
    let (left, right) = (at(width / 4), at(width * 3 / 4));
    assert!(left[0] > 2 * left[2].max(1), "the left ground is red: {left:?}");
    assert!(right[2] > 2 * right[0].max(1), "the right ground is blue, its own layer: {right:?}");
}

/// A ground of 1281 samples a side (over 1024, and odd: 1280 cells of a metre) is one ground
/// file: `ground.at` answers each sample's own height, between samples the surface's, and a
/// box dropped on it far from the middle comes to rest on the height there.
#[test]
fn a_ground_of_1281_samples_a_side_is_read_and_stood_on_at_its_own_heights() {
    let side = 1281u32;
    // 16 bits a sample: a slope along x and z, and a step of 4 metres every 64 samples.
    let sample = |column: u32, row: u32| (column * 20 + row * 10 + (column / 64 % 2) * 2621) as u16;
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, side, side);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Sixteen);
    let bytes: Vec<u8> = (0..side * side).flat_map(|at| sample(at % side, at / side).to_be_bytes()).collect();
    encoder.write_header().unwrap().write_image_data(&bytes).unwrap();
    let ground = "heights = \"land.png\"\nsize = [1280, 1280]\nlow = 0\nhigh = 100\n".to_owned().into_bytes();
    let things = "\n[land]\nTransform = {}\nGround = { file = \"land.ground.toml\" }\nCollider = { shape = \"ground\" }\n\n[crate]\nTransform = { x = 500.5, y = 60, z = -400.5 }\nCollider = { w = 1, h = 1, d = 1 }\nBody = {}\n";
    let session = game("wide", things, &[("land.png", file), ("land.ground.toml", ground)]);
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let mut call = |method: &str, params: serde_json::Value| {
        send(&mut server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
    };
    let metres = |column: u32, row: u32| f64::from(sample(column, row)) * 100.0 / 65535.0;
    for (column, row) in [(0, 0), (1280, 1280), (1280, 0), (640, 640), (63, 1000), (64, 1000), (1141, 240)] {
        let (x, z) = (f64::from(column) - 640.0, f64::from(row) - 640.0);
        let said = call("ground.at", json!({"x": x, "z": z}))["result"]["height"].as_f64().unwrap();
        assert!((said - metres(column, row)).abs() < 1e-3, "sample {column}, {row}: {said}");
    }
    // Between four samples of one slope: their mean.
    let between = call("ground.at", json!({"x": 500.5, "z": -400.5}))["result"]["height"].as_f64().unwrap();
    let mean = (metres(1140, 239) + metres(1141, 240)) / 2.0;
    assert!((between - mean).abs() < 1e-3, "{between} for {mean}");
    let reply = call("game.step", json!({"steps": 300}));
    assert!(reply["error"].is_null(), "{reply}");
    let rests = call("world.get", json!({"entity": "crate", "component": "Transform"}));
    let y = rests["result"]["components"]["Transform"]["y"].as_f64().unwrap_or_else(|| panic!("{rests}"));
    assert!(
        (y - 0.5 - between).abs() < 0.1,
        "the box rests on the ground there, {between}: its middle at {y}"
    );
}
