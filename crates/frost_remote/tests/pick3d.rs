//! `frame.at` and `frame.in` in a 3D game: the thing a ray through a pixel meets first,
//! by its collider or else its mesh's box, and the things whose boxes, as the camera
//! projects them, touch a box of the frame. A 2D game is answered as it ever was.

mod common;

use std::path::Path;

use common::{send, served};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const SCENE: &str = r#"
[eye]
Transform = { x = 0, y = 0, z = 0 }
Camera = { fov = 60 }

[near]
Transform = { x = 0, y = 0, z = -5 }
Collider = { shape = "box", w = 1, h = 1, d = 1 }

[far]
Transform = { x = 0, y = 0, z = -10 }
Collider = { shape = "sphere", w = 4 }

[pill]
Transform = { x = -3, y = 0, z = -6 }
Collider = { shape = "capsule", w = 0.6, h = 2 }

[drum]
Transform = { x = 3, y = 0, z = -7, turn = { z = 90 } }
Collider = { shape = "cylinder", w = 1, h = 2 }

[behind]
Transform = { x = 0, y = 0, z = 5 }
Collider = { shape = "box", w = 1, h = 1, d = 1 }

[crate]
Transform = { x = 0, y = -2.5, z = -6 }
Mesh = { file = "art/crate.gltf" }

[rig]
Transform = { x = 2, y = 2, z = -6, turn = { y = 90 } }

[lamp]
Parent = { of = "rig" }
Transform = { x = 0, y = 0, z = 1, sx = 0.5, sy = 0.5, sz = 0.5 }
Mesh = { file = "art/crate.gltf" }

[ghost]
Transform = { x = -2, y = 2, z = -6 }
"#;

/// A 3D game of colliders and meshes seen by a camera at the origin that looks along -z,
/// in a frame of 320 by 180.
fn game() -> Server {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/lens");
    let project = "space = \"3d\"\nscene = \"s.toml\"\nmodels = [\"art/crate.gltf\"]\n\n[window]\nsize = [320, 180]\n\n[physics]\n";
    let files = [
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), SCENE.as_bytes().to_vec()),
        ("art/crate.gltf".to_owned(), std::fs::read(root.join("art/crate.gltf")).unwrap()),
    ];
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
    assert!(clip[3] > 0.0, "the point is in front of the camera");
    let (x, y) = (clip[0] / clip[3], clip[1] / clip[3]);
    (((x + 1.0) / 2.0 * 320.0) as u32, ((1.0 - y) / 2.0 * 180.0) as u32)
}

fn names(hits: &Value) -> Vec<&str> {
    hits.as_array().unwrap().iter().map(|hit| hit["name"].as_str().unwrap()).collect()
}

fn at(server: &mut Server, (x, y): (u32, u32)) -> Value {
    call(server, "frame.at", json!({"x": x, "y": y}))["hits"].clone()
}

fn close(found: &Value, expected: f64, within: f64) -> bool {
    (found.as_f64().unwrap() - expected).abs() <= within
}

#[test]
fn a_pixel_of_a_3d_picture_says_the_thing_the_ray_meets_the_nearer_first() {
    let mut server = game();
    let before = call(&mut server, "game.info", json!({}))["checksum"].clone();
    // The middle of the picture: the box 5 away, and the ball behind it.
    let hits = at(&mut server, (160, 90));
    assert_eq!(names(&hits), ["near", "far"], "{hits}");
    let near = &hits[0];
    assert_eq!((&near["kind"], &near["projected"]), (&json!("Collider"), &json!(true)), "{near}");
    // Its front face is 4.5 away, and the ball's 8.
    assert!(close(&near["distance"], 4.5, 0.01) && close(&near["point"][2], -4.5, 1e-4), "{near}");
    assert!(close(&hits[1]["distance"], 8.0, 0.01), "{hits}");
    // The same keys a 2D hit has, so one reader reads both.
    for key in [
        "entity", "name", "kind", "tile", "node", "layer", "alpha", "coverage", "added", "fills", "box",
        "turned", "pass", "material",
    ] {
        assert!(near.get(key).is_some(), "{key} in {near}");
    }
    // Its box in the picture is around its nearer face: 0.5 each way at 4.5 away.
    let half = 0.5 / (4.5 * (30_f64).to_radians().tan()) * 90.0;
    let side = |name: &str| near["box"][name].as_f64().unwrap();
    assert!((side("x") - (160.0 - half)).abs() < 0.01 && (side("w") - 2.0 * half).abs() < 0.01, "{near}");
    assert!((side("y") - (90.0 - half)).abs() < 0.01 && (side("h") - 2.0 * half).abs() < 0.01, "{near}");
    // Beside the box, the ball alone; in the sky, nothing; and nothing was changed.
    assert_eq!(names(&at(&mut server, (185, 90))), ["far"]);
    assert_eq!(at(&mut server, (5, 5)), json!([]));
    assert_eq!(call(&mut server, "game.info", json!({}))["checksum"], before);
}

#[test]
fn every_shape_is_met_where_it_is_and_not_beside_it() {
    let mut server = game();
    // A capsule 0.6 across and 2 high, upright: its round ends are met, its corners not.
    let top = pixel(&mut server, [-3.0, 0.95, -6.0]);
    assert_eq!(names(&at(&mut server, top)), ["pill"]);
    let corner = pixel(&mut server, [-2.72, 0.97, -6.0]);
    assert_eq!(at(&mut server, corner), json!([]));
    // A cylinder 1 across and 2 high, laid on its side by its turn: 2 wide, 1 high.
    let end = pixel(&mut server, [3.9, 0.0, -7.0]);
    assert_eq!(names(&at(&mut server, end)), ["drum"]);
    let above = pixel(&mut server, [3.0, 0.9, -7.0]);
    assert_eq!(at(&mut server, above), json!([]));
    // A ball is round: beside it, inside the box around it, nothing.
    let beside = pixel(&mut server, [1.8, 1.8, -10.0]);
    assert_eq!(at(&mut server, beside), json!([]));
}

#[test]
fn a_thing_with_no_collider_is_met_by_its_mesh_s_box_where_its_parents_put_it() {
    let mut server = game();
    // The crate's model is a unit across and 1.05 high, standing on its own origin.
    let middle = pixel(&mut server, [0.0, -2.0, -6.0]);
    let hits = at(&mut server, middle);
    assert_eq!(names(&hits), ["crate"], "{hits}");
    assert_eq!((&hits[0]["kind"], &hits[0]["pass"]), (&json!("Mesh"), &json!("meshes")));
    // The lamp is half the size, under a rig turned a quarter about y: its own z = 1 is
    // the world's x + 1, so it stands at 3, 2, -6.
    let lamp = pixel(&mut server, [3.0, 2.25, -6.0]);
    assert_eq!(names(&at(&mut server, lamp)), ["lamp"]);
    let unparented = pixel(&mut server, [2.0, 2.25, -5.0]);
    assert_eq!(at(&mut server, unparented), json!([]));
    // A thing with neither is not met.
    let ghost = pixel(&mut server, [-2.0, 2.0, -6.0]);
    assert_eq!(at(&mut server, ghost), json!([]));
}

#[test]
fn a_box_of_a_3d_picture_says_the_things_whose_projected_boxes_touch_it() {
    let mut server = game();
    let within = |server: &mut Server, [x, y, w, h]: [u32; 4]| {
        call(server, "frame.in", json!({"x": x, "y": y, "w": w, "h": h}))["hits"].clone()
    };
    // The whole frame: everything in front of the camera, the nearer first, and never
    // what is behind it.
    let all = within(&mut server, [0, 0, 320, 180]);
    assert_eq!(names(&all), ["near", "crate", "pill", "lamp", "drum", "far"], "{all}");
    for hit in all.as_array().unwrap() {
        assert_eq!((&hit["projected"], &hit["coverage"]), (&json!(true), &Value::Null), "{hit}");
        assert!(hit.get("point").is_none() && hit.get("distance").is_none(), "{hit}");
    }
    // The left third: the capsule alone.
    assert_eq!(names(&within(&mut server, [0, 0, 100, 180])), ["pill"]);
    // The middle column: the box, the crate under it and the ball behind.
    assert_eq!(names(&within(&mut server, [150, 0, 20, 180])), ["near", "crate", "far"]);
    // A corner of sky.
    assert_eq!(within(&mut server, [0, 0, 20, 20]), json!([]));
    // Some things alone: the whole frame's hits of those, in its order.
    let asked = json!({"x": 0, "y": 0, "w": 320, "h": 180, "entities": ["far", "pill", "behind"]});
    let some = call(&mut server, "frame.in", asked)["hits"].clone();
    let both: Vec<Value> = all
        .as_array()
        .unwrap()
        .iter()
        .filter(|hit| ["far", "pill"].contains(&hit["name"].as_str().unwrap()))
        .cloned()
        .collect();
    assert_eq!(some, json!(both));
}

#[test]
fn a_floor_that_passes_under_the_camera_is_met_in_front_and_never_behind() {
    let mut server = game();
    let floor = json!({"Transform": {"x": 0, "y": -3, "z": 0}, "Collider": {"w": 40, "h": 1, "d": 40}});
    call(&mut server, "world.spawn", json!({"name": "floor", "components": floor}));
    call(&mut server, "game.step", json!({}));
    // Low in the picture the ray comes down on its top, 2.5 under the eye and in front:
    // row 170 is 80.5 of the 90 rows under the middle, so 2.5 down is 4.84 away.
    let hits = at(&mut server, (160, 170));
    assert_eq!(names(&hits), ["floor"], "{hits}");
    let point = |k: usize| hits[0]["point"][k].as_f64().unwrap();
    assert!((point(1) + 2.5).abs() < 1e-3 && (point(2) + 4.841).abs() < 1e-3, "{hits}");
    // Above its far edge is sky: the half of it behind the camera is never met.
    assert_eq!(at(&mut server, (40, 105)), json!([]));
    assert_eq!(names(&at(&mut server, (40, 114))), ["floor"]);
    assert_eq!(at(&mut server, (160, 5)), json!([]));
    // Its box starts at that far edge, 20 away: 2.5 under the eye there.
    let all = call(&mut server, "frame.in", json!({"x": 0, "y": 0, "w": 320, "h": 180}))["hits"].clone();
    let found = all.as_array().unwrap().iter().find(|hit| hit["name"] == "floor").unwrap();
    let edge = 90.0 + 2.5 / (20.0 * 30_f64.to_radians().tan()) * 90.0;
    assert!(close(&found["box"]["y"], edge, 0.01), "{found}");
    assert!(!names(&all).contains(&"behind"), "{all}");
}

/// frame.in {ids} answers which things are in the box, each once in the order of the
/// hits, and {limit} the first hits and how many were left out; nothing else changes.
#[test]
fn a_box_may_be_answered_by_ids_alone_and_at_most_so_many() {
    let mut server = game();
    let whole = json!({"x": 0, "y": 0, "w": 320, "h": 180});
    let ask = |server: &mut Server, more: Value| {
        let mut params = whole.clone();
        params.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        call(server, "frame.in", params)
    };
    let all = call(&mut server, "frame.in", whole.clone());
    assert!(all.get("more").is_none() && all.get("ids").is_none(), "{all}");
    let hits = all["hits"].as_array().unwrap().clone();
    let mut wanted: Vec<Value> = Vec::new();
    for hit in &hits {
        if !wanted.contains(&hit["entity"]) {
            wanted.push(hit["entity"].clone());
        }
    }
    let ids = ask(&mut server, json!({"ids": true}));
    assert_eq!((&ids["ids"], &ids["hits"]), (&json!(wanted), &json!([])), "{ids}");
    let first = ask(&mut server, json!({"limit": 2}));
    assert_eq!((&first["hits"], &first["more"]), (&json!(hits[..2]), &json!(hits.len() - 2)));
    let none = ask(&mut server, json!({"limit": 0, "ids": true}));
    assert_eq!((&none["ids"], &none["more"]), (&json!([]), &json!(wanted.len())));
    let past = ask(&mut server, json!({"limit": 1000}));
    assert_eq!((&past["hits"], &past["more"]), (&all["hits"], &json!(0)));
    let wrong = send(
        &mut server,
        &json!({"jsonrpc": "2.0", "id": 9, "method": "frame.in", "params": {"x": 0, "y": 0, "w": 1, "h": 1, "ids": 1}}).to_string(),
    );
    assert!(wrong["error"]["message"].as_str().unwrap().contains("\"ids\" is 1"), "{wrong}");
}

#[test]
fn what_a_layer_draws_over_the_meshes_is_in_front_of_them() {
    let mut server = game();
    let spawn = json!({"components": {"Transform": {"x": 0, "y": 0}, "Rect": {"w": 8, "h": 8}}});
    call(&mut server, "world.spawn", spawn);
    let hits = at(&mut server, (160, 90));
    let kinds: Vec<&str> = hits.as_array().unwrap().iter().map(|hit| hit["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["Rect", "Collider", "Collider"], "{hits}");
    assert!(hits[0].get("projected").is_none(), "{hits}");
}

#[test]
fn the_same_question_has_the_same_answer_every_time() {
    let ask = || {
        let mut server = game();
        let mut said = String::new();
        for (x, y) in [(160, 90), (185, 90), (5, 5), (60, 90), (250, 90)] {
            said += &at(&mut server, (x, y)).to_string();
        }
        said + &call(&mut server, "frame.in", json!({"x": 0, "y": 0, "w": 320, "h": 180})).to_string()
    };
    assert_eq!(ask(), ask());
}

/// FNV-1a, 64 bits.
fn fnv(text: &str) -> u64 {
    text.bytes()
        .fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

#[test]
fn a_2d_game_is_answered_byte_for_byte_as_before() {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    let mut said = String::new();
    let mut ask = |server: &mut Server, method: &str, params: Value| {
        let request = json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params});
        said += &server.handle(&request.to_string()).unwrap();
    };
    for steps in [0, 150] {
        if steps > 0 {
            call(&mut server, "game.step", json!({"steps": steps}));
        }
        let view = call(&mut server, "frame.view", json!({}));
        let (width, height) = (view["width"].as_u64().unwrap(), view["height"].as_u64().unwrap());
        for row in 0..18 {
            for column in 0..32 {
                let (x, y) = (column * width / 32 + 3, row * height / 18 + 3);
                ask(&mut server, "frame.at", json!({"x": x, "y": y}));
            }
        }
        ask(&mut server, "frame.in", json!({"x": 0, "y": 0, "w": width, "h": height}));
        ask(
            &mut server,
            "frame.in",
            json!({"x": width / 4, "y": height / 4, "w": width / 2, "h": height / 2}),
        );
        ask(&mut server, "frame.view", json!({}));
    }
    // What the engine answered before a 3D game was answered at all (origin/main at
    // bf7308f1), every reply as its bytes.
    assert_eq!((said.len(), fnv(&said)), BEFORE, "a 2D game's answers changed");
}

const BEFORE: (usize, u64) = (92698, 179112314218214099);
