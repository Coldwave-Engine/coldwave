//! What a 3D game DRAWS at a pixel: `frame.at`'s `drawn`, the nearest triangle of every mesh
//! drawn, as drawn (posed shapes too), whatever colliders the game has, with its part,
//! triangle and material. Held against the picture the device draws.

mod common;

use std::path::Path;

use common::{decode, send, unbase64};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// A camera looking down -z at a waving figure with no collider, in front of a wide crate
/// whose collider reaches forward past the figure; ambient light alone, on black.
const SCENE: &str = r#"
[cam]
Transform = { x = 0, y = 0.95, z = 3.5 }
Camera = { fov = 40 }

[body]
Transform = { x = 0, y = 0, z = -2, sx = 3, sy = 2.4, sz = 0.2 }
Mesh = { file = "art/crate.gltf" }
# In its own units, which the Transform scales: 3 by 2.4 by 6 in the world, from z = -5 to 1.
Collider = { shape = "box", w = 1, h = 1, d = 30 }

[air]
Light = { kind = "ambient", color = 0xffffff, energy = 1 }
"#;

const FRONT: &str = r#"
[front]
Transform = { x = 0, y = 0, z = 0 }
Mesh = { file = "art/figure.gltf" }
Pose = { clip = "wave", time = 0.4, speed = 0 }
"#;

fn game(front: bool) -> Server {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let project = "space = \"3d\"\nscene = \"s.toml\"\nmodels = [\"art/crate.gltf\", \"art/figure.gltf\"]\n\n[window]\nsize = [320, 180]\nbackground = 0x000000\n\n[physics]\n";
    let scene = if front { format!("{SCENE}{FRONT}") } else { SCENE.to_owned() };
    let files = [
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), scene.into_bytes()),
        ("art/crate.gltf".to_owned(), std::fs::read(fixtures.join("lens/art/crate.gltf")).unwrap()),
        ("art/figure.gltf".to_owned(), std::fs::read(fixtures.join("figure/art/figure.gltf")).unwrap()),
    ];
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, Trust::Read)
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
}

#[test]
fn what_is_drawn_at_a_pixel_is_the_nearest_triangle_drawn_not_a_collider_or_a_box() {
    let (mut with, mut without) = (game(true), game(false));
    let pictures = [&mut with, &mut without].map(|server| ask(server, "frame.capture", json!({})));
    if pictures[0]["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    let [(w, h, a), (_, _, b)] =
        pictures.map(|answer| decode(&unbase64(answer["result"]["png"].as_str().unwrap())));
    let (w, h) = (w as i32, h as i32);
    let differs = |x: i32, y: i32| {
        let at = (y * w + x) as usize * 4;
        a[at..at + 3] != b[at..at + 3]
    };
    // Pixels whose every neighbour the figure draws, or none does: no edge to tie on.
    let all =
        |x: i32, y: i32, drawn: bool| (-1..=1).all(|dy| (-1..=1).all(|dx| differs(x + dx, y + dy) == drawn));
    let inside: Vec<(i32, i32)> =
        (1..h - 1).flat_map(|y| (1..w - 1).map(move |x| (x, y))).filter(|(x, y)| all(*x, *y, true)).collect();
    assert!(inside.len() > 100, "the figure is drawn: {} pixels", inside.len());
    let (left, right) =
        (inside.iter().map(|p| p.0).min().unwrap(), inside.iter().map(|p| p.0).max().unwrap());
    let (top, bottom) =
        (inside.iter().map(|p| p.1).min().unwrap(), inside.iter().map(|p| p.1).max().unwrap());
    let at = |server: &mut Server, (x, y): (i32, i32)| {
        let answer = ask(server, "frame.at", json!({"x": x, "y": y}));
        assert!(answer.get("error").is_none(), "{answer}");
        answer["result"].clone()
    };

    // Where the figure is drawn, it is the answer: not the body's collider in front of it.
    let chest = inside[inside.len() / 2];
    let found = at(&mut with, chest);
    let drawn = &found["drawn"];
    assert_eq!(drawn["name"], "front", "{found}");
    assert!(drawn["part"].is_u64() && drawn["triangle"].is_u64() && drawn["primitive"].is_u64(), "{drawn}");
    assert!(drawn["material"] == "slate" || drawn["material"] == "pale", "{drawn}");
    assert!(drawn["distance"].as_f64().is_some_and(|d| d > 3.0 && d < 4.0), "{drawn}");
    // Every pixel the figure is drawn at says so.
    for pixel in inside.iter().step_by(7) {
        assert_eq!(at(&mut with, *pixel)["drawn"]["name"], "front", "at {pixel:?}");
    }
    // Within the figure's box on the picture but where it draws nothing: the body behind.
    let beside: Vec<(i32, i32)> = (top..=bottom)
        .flat_map(|y| (left..=right).map(move |x| (x, y)))
        .filter(|(x, y)| all(*x, *y, false))
        .filter(|(x, y)| a[(y * w + x) as usize * 4..][..3] != [0, 0, 0])
        .collect();
    assert!(!beside.is_empty(), "a pixel of the body inside the figure's box");
    for pixel in beside.iter().step_by(5) {
        assert_eq!(at(&mut with, *pixel)["drawn"]["name"], "body", "at {pixel:?}");
    }
    // The ray meets the body's collider first, and the figure's box before its triangles:
    // neither is what is drawn.
    let firsts = |found: &Value| {
        found["hits"].as_array().unwrap().iter().map(|hit| hit["name"].clone()).collect::<Vec<_>>()
    };
    assert_eq!(firsts(&found)[0], "body", "the collider in front: {found}");
    let box_only = at(&mut with, beside[0]);
    let first = (firsts(&box_only)[0].clone(), box_only["drawn"]["name"].clone());
    assert_eq!(
        first,
        (json!("front"), json!("body")),
        "the figure's box, where it draws nothing: {box_only}"
    );
    // Where nothing is drawn, nothing is.
    assert!(at(&mut with, (2, 2))["drawn"].is_null());

    // blame.pixel names the thing drawn first, who made it and what put it there.
    assert!(ask(&mut with, "blame.on", json!({})).get("error").is_none());
    let blamed = ask(&mut with, "blame.pixel", json!({"x": chest.0, "y": chest.1}));
    let first = &blamed["result"]["hits"][0];
    assert_eq!((&first["name"], &first["kind"]), (&json!("front"), &json!("Mesh")), "{blamed}");
    assert_eq!(first["made"]["kind"], "scene", "{first}");
    assert_eq!(first["drawn"]["triangle"], drawn["triangle"], "the same triangle as frame.at: {first}");
    let placed: Vec<&str> =
        first["placed"].as_array().unwrap().iter().map(|f| f["field"].as_str().unwrap()).collect();
    assert_eq!(placed, ["x", "y", "z", "file", "clip"], "{first}");
    let behind = ask(&mut with, "blame.pixel", json!({"x": beside[0].0, "y": beside[0].1}));
    assert_eq!(behind["result"]["hits"][0]["name"], "body", "{behind}");
}

/// What `frame.at`'s `drawn` costs (release, by hand: `cargo test --release -p frost_remote
/// --test pixel3d -- --ignored --nocapture`): stress/office's 300 posed figures, a pixel
/// in the middle of the picture, `frame.at` with `drawn` against the same answer's hits.
#[test]
#[ignore]
fn what_is_drawn_costs_a_ray_against_the_boxes_it_meets() {
    let office = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../stress/office/game.toml");
    let mut server = Server::new(Session::load(&office).unwrap(), Dialect::Protocol, Trust::Write);
    ask(&mut server, "game.step", json!({"steps": 30}));
    ask(&mut server, "frame.capture", json!({}));
    let mut took = Vec::new();
    for x in (300..660).step_by(12) {
        let started = std::time::Instant::now();
        let answer = ask(&mut server, "frame.at", json!({"x": x, "y": 300}));
        took.push(started.elapsed().as_secs_f64() * 1000.0);
        assert!(answer.get("error").is_none(), "{answer}");
    }
    took.sort_by(f64::total_cmp);
    println!(
        "frame.at in the office: median {:.3} ms, most {:.3} ms",
        took[took.len() / 2],
        took[took.len() - 1]
    );
}
