//! `eye`: a 3D game drawn, picked and measured from a place that is not its camera's, for
//! an editor that looks around a paused game. Nothing of the game changes.

mod common;

use std::path::Path;

use common::{decode, no_adapter, send, served, unbase64};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const SCENE: &str = r#"
[cam]
Transform = { x = 0.8, y = 1.6, z = 2.6, turn = { x = -20, y = 12 } }
Camera = { fov = 50, near = 0.2 }

[near]
Transform = { x = 0.1, y = 0, z = -0.4, turn = { y = 25 } }
Mesh = { file = "art/crate.gltf" }

[back]
Transform = { x = 0, y = 0, z = 9 }
Mesh = { file = "art/crate.gltf" }

[post]
Transform = { x = 3, y = 0.5, z = 9 }
Collider = { shape = "box", w = 1, h = 1, d = 1 }

[air]
Light = { kind = "ambient", color = 0xffffff, energy = 1 }
"#;

/// A crate in front of the game's camera, and a crate and a post behind it, on black.
fn game() -> Server {
    game_of(|_| {})
}

/// The same game, with its crate's model changed first.
fn game_of(change: impl Fn(&mut Value)) -> Server {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/lens");
    let mut model: Value =
        serde_json::from_slice(&std::fs::read(root.join("art/crate.gltf")).unwrap()).unwrap();
    change(&mut model);
    let project = "space = \"3d\"\nscene = \"s.toml\"\nmodels = [\"art/crate.gltf\"]\n\n[window]\nsize = [320, 180]\nbackground = 0x000000\n\n[physics]\n";
    let files = [
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), SCENE.as_bytes().to_vec()),
        ("art/crate.gltf".to_owned(), model.to_string().into_bytes()),
    ];
    Server::new(
        Session::from_files(Path::new("game.toml"), files).unwrap(),
        Dialect::Protocol,
        Trust::Trusted,
    )
}

fn reply(server: &mut Server, method: &str, params: Value) -> Value {
    send(server, &json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params}).to_string())
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = reply(server, method, params);
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

/// The refusal of a command: its code and its words.
fn refused(server: &mut Server, method: &str, params: Value) -> (String, String) {
    let reply = reply(server, method, params);
    let error = &reply["error"];
    assert!(error.is_object(), "{method} was answered: {reply}");
    (error["data"]["code"].as_str().unwrap().to_owned(), error["message"].as_str().unwrap().to_owned())
}

/// The game camera's own place and turn, as an eye.
fn own_eye(server: &mut Server) -> Value {
    let read = call(server, "world.get", json!({"entity": "cam", "component": "Transform"}));
    let field = |field: &str| read["components"]["Transform"][field].clone();
    let (at, turn) = (["x", "y", "z"].map(field), ["qx", "qy", "qz", "qw"].map(field));
    json!({"at": at, "turn": turn})
}

/// Straight down from 8 up, over the crate behind the camera: a quarter turn about x.
fn above() -> Value {
    let half = std::f64::consts::FRAC_1_SQRT_2;
    json!({"at": [0, 8, 9], "turn": [-half, 0, 0, half], "fov": 40})
}

/// The pixel a point of the world is at by a matrix a command answered.
fn pixel(matrix: &Value, point: [f64; 3]) -> (f64, f64) {
    let m: Vec<f64> = matrix.as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect();
    let clip: Vec<f64> =
        (0..4).map(|row| (0..3).map(|k| m[k * 4 + row] * point[k]).sum::<f64>() + m[12 + row]).collect();
    assert!(clip[3] > 0.0, "the point is in front of the eye");
    ((clip[0] / clip[3] + 1.0) / 2.0 * 320.0, (1.0 - clip[1] / clip[3]) / 2.0 * 180.0)
}

#[test]
fn an_eye_where_the_camera_is_sees_what_the_camera_sees() {
    let mut server = game();
    let eye = own_eye(&mut server);
    // With no graphics device: the same matrix, the same pick, the same boxes.
    let plain = call(&mut server, "frame.view", json!({}));
    let through = call(&mut server, "frame.view", json!({"eye": eye}));
    assert_eq!(through["view_projection"], plain["view_projection"]);
    let (x, y) = pixel(&plain["view_projection"], [0.1, 0.5, -0.4]);
    let at = json!({"x": x as u32, "y": y as u32});
    let hit = call(&mut server, "frame.at", at.clone())["hits"].clone();
    assert_eq!(hit[0]["name"], "near", "{hit}");
    let mut with = at;
    with["eye"] = eye.clone();
    assert_eq!(call(&mut server, "frame.at", with)["hits"], hit);
    let all = json!({"x": 0, "y": 0, "w": 320, "h": 180});
    let mut all_with = all.clone();
    all_with["eye"] = eye.clone();
    assert_eq!(call(&mut server, "frame.in", all_with)["hits"], call(&mut server, "frame.in", all)["hits"]);
    // And with one: the same pixels, with the same matrix.
    let plain = reply(&mut server, "frame.capture", json!({}));
    if plain.get("error").is_some()
        && no_adapter("an_eye_where_the_camera_is", &plain["error"]["data"]["code"])
    {
        return;
    }
    let through = call(&mut server, "frame.capture", json!({"eye": eye}));
    assert_eq!(through["view_projection"], plain["result"]["view_projection"]);
    assert_eq!(through["png"], plain["result"]["png"], "the pictures differ");
}

#[test]
fn an_eye_above_what_is_behind_the_camera_shows_and_picks_it_there() {
    let mut server = game();
    // The game's camera sees the crate in front of it and never the one behind.
    let all = json!({"x": 0, "y": 0, "w": 320, "h": 180});
    let seen = call(&mut server, "frame.in", all.clone())["hits"].clone();
    let names = |hits: &Value| -> Vec<String> {
        hits.as_array().unwrap().iter().map(|hit| hit["name"].as_str().unwrap().to_owned()).collect()
    };
    assert_eq!(names(&seen), ["near"]);
    // From above, the crate behind is in the middle, its lid 6.95 under the eye, and the
    // post beside it; the one in front of the camera is out of the picture.
    let view = call(&mut server, "frame.view", json!({"eye": above()}));
    assert_ne!(view["view_projection"], call(&mut server, "frame.view", json!({}))["view_projection"]);
    let (x, y) = pixel(&view["view_projection"], [0.0, 1.05, 9.0]);
    assert!((x - 160.0).abs() < 0.01 && (y - 90.0).abs() < 0.01, "{x}, {y}");
    let hits = call(&mut server, "frame.at", json!({"x": 160, "y": 90, "eye": above()}))["hits"].clone();
    assert_eq!((&hits[0]["name"], &hits[0]["kind"]), (&json!("back"), &json!("Mesh")), "{hits}");
    assert!((hits[0]["distance"].as_f64().unwrap() - 6.95).abs() < 0.01, "{hits}");
    let mut all_above = all;
    all_above["eye"] = above();
    let seen = call(&mut server, "frame.in", all_above)["hits"].clone();
    assert_eq!(names(&seen), ["back", "post"], "{seen}");
    // The post's box is where the eye's own matrix puts it: from the left of its foot,
    // the farther, to the right of its top, the nearer.
    let (left, _) = pixel(&view["view_projection"], [2.5, 0.0, 9.0]);
    let (right, _) = pixel(&view["view_projection"], [3.5, 1.0, 9.0]);
    let post = &seen[1]["box"];
    let (x, w) = (post["x"].as_f64().unwrap(), post["w"].as_f64().unwrap());
    assert!((x - left).abs() < 0.01 && (x + w - right).abs() < 0.01, "{post}, {left} to {right}");
    // The picture shows it there: the crate's lid in the middle, black in a corner.
    let shot = reply(&mut server, "frame.capture", json!({"eye": above()}));
    if shot.get("error").is_some() && no_adapter("an_eye_above", &shot["error"]["data"]["code"]) {
        return;
    }
    assert_eq!(shot["result"]["view_projection"], view["view_projection"]);
    let (width, height, rgba) = decode(&unbase64(shot["result"]["png"].as_str().unwrap()));
    assert_eq!((width, height), (320, 180));
    let colour = |x: u32, y: u32| rgba[((y * width + x) * 4) as usize..][..3].to_vec();
    assert_ne!(colour(160, 90), [0, 0, 0], "the crate is drawn in the middle");
    assert_eq!(colour(5, 5), [0, 0, 0], "and nothing in the corner");
    // The next plain picture is the camera's again.
    let plain = call(&mut server, "frame.capture", json!({}));
    assert_eq!(plain["view_projection"], call(&mut server, "frame.view", json!({}))["view_projection"]);
}

#[test]
fn looking_through_an_eye_changes_nothing_and_keeps_nothing() {
    let mut server = game();
    call(&mut server, "game.step", json!({"steps": 3}));
    let before = [
        call(&mut server, "world.checksum", json!({})),
        call(&mut server, "input.history", json!({})),
        call(&mut server, "frame.view", json!({})),
        call(&mut server, "frame.at", json!({"x": 160, "y": 90})),
        call(&mut server, "frame.in", json!({"x": 0, "y": 0, "w": 320, "h": 180})),
    ];
    let kept = call(&mut server, "game.snapshot", json!({}));
    for turn in 0..6 {
        let mut eye = above();
        eye["at"][0] = json!(turn);
        call(&mut server, "frame.view", json!({"eye": eye}));
        call(&mut server, "frame.at", json!({"x": 160, "y": 90, "eye": eye}));
        call(&mut server, "frame.in", json!({"x": 0, "y": 0, "w": 320, "h": 180, "eye": eye}));
        let shot = reply(&mut server, "frame.capture", json!({"eye": eye}));
        assert!(shot.get("error").is_none() || shot["error"]["data"]["code"] == "E0201", "{shot}");
        // A refused eye leaves nothing behind either.
        refused(
            &mut server,
            "frame.at",
            json!({"x": 160, "y": 90, "eye": {"at": [0, 0, 0], "turn": [0, 0, 0, 3]}}),
        );
    }
    let after = [
        call(&mut server, "world.checksum", json!({})),
        call(&mut server, "input.history", json!({})),
        call(&mut server, "frame.view", json!({})),
        call(&mut server, "frame.at", json!({"x": 160, "y": 90})),
        call(&mut server, "frame.in", json!({"x": 0, "y": 0, "w": 320, "h": 180})),
    ];
    assert_eq!(after, before);
    let again = call(&mut server, "game.snapshot", json!({}));
    assert_eq!(
        (&again["bytes"], &again["checksum"], &again["step"]),
        (&kept["bytes"], &kept["checksum"], &kept["step"])
    );
}

#[test]
fn what_the_layers_draw_is_the_game_s_own_view_and_no_eye_sees_it() {
    let mut server = game();
    let spawn = json!({"components": {"Transform": {"x": 0.8, "y": 1.6}, "Rect": {"w": 400, "h": 400}}});
    call(&mut server, "world.spawn", spawn);
    let kinds = |hits: &Value| -> Vec<String> {
        hits.as_array().unwrap().iter().map(|hit| hit["kind"].as_str().unwrap().to_owned()).collect()
    };
    let plain = call(&mut server, "frame.at", json!({"x": 160, "y": 90}))["hits"].clone();
    assert_eq!(kinds(&plain)[0], "Rect", "{plain}");
    let eye = own_eye(&mut server);
    let through = call(&mut server, "frame.at", json!({"x": 160, "y": 90, "eye": eye}))["hits"].clone();
    assert!(!kinds(&through).contains(&"Rect".to_owned()), "{through}");
    let boxed = call(&mut server, "frame.in", json!({"x": 0, "y": 0, "w": 320, "h": 180, "eye": eye}));
    assert_eq!(kinds(&boxed["hits"]), ["Mesh"], "{boxed}");
}

#[test]
fn an_eye_that_cannot_be_looked_through_is_refused_in_words() {
    let mut server = game();
    let eye = |turn: Value, more: Value| {
        let mut eye = json!({"at": [0, 1, 4], "turn": turn});
        for (key, value) in more.as_object().unwrap() {
            eye[key] = value.clone();
        }
        json!({"eye": eye})
    };
    let whole = json!([0, 0, 0, 1]);
    for (params, words) in [
        (json!({"eye": 3}), "must be an object"),
        (json!({"eye": {"turn": [0, 0, 0, 1]}}), "\"eye.at\""),
        (json!({"eye": {"at": [0, 1], "turn": [0, 0, 0, 1]}}), "\"eye.at\""),
        (json!({"eye": {"at": [0, 1, 4]}}), "\"eye.turn\""),
        (eye(json!([0, 0, 0, 2]), json!({})), "one long"),
        (eye(json!([0, 0, 0, 0]), json!({})), "one long"),
        (eye(whole.clone(), json!({"fov": 0})), "\"eye.fov\""),
        (eye(whole.clone(), json!({"fov": 180})), "\"eye.fov\""),
        (eye(whole.clone(), json!({"near": 0})), "\"eye.near\""),
        (eye(whole.clone(), json!({"near": 1, "far": 0.5})), "\"eye.far\""),
        (eye(whole.clone(), json!({"far": -1})), "\"eye.far\""),
    ] {
        let (code, said) = refused(&mut server, "frame.view", params.clone());
        assert!(code == "E0413" && said.contains(words), "{params}: {said}");
    }
    // A turn a little off one long is made one long: the whole one's answer, to rounding.
    let exact = call(&mut server, "frame.view", eye(json!([0, 0.6, 0, 0.8]), json!({})));
    let rough = call(&mut server, "frame.view", eye(json!([0, 0.6003, 0, 0.8004]), json!({})));
    let numbers = |answer: &Value| -> Vec<f64> {
        answer["view_projection"].as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect()
    };
    let apart = numbers(&rough).iter().zip(numbers(&exact)).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    assert!(apart < 1e-6, "{apart}");
    // An eye and a rectangle of a 2D world are two things.
    let (code, said) =
        refused(&mut server, "frame.view", json!({"eye": {"at": [0, 0, 0], "turn": whole}, "view": {}}));
    assert!(code == "E0413" || code == "E0449", "{said}");
    // A 2D game has no eye to look through.
    let mut flat = served(Dialect::Protocol, Trust::Read);
    for method in ["frame.view", "frame.capture"] {
        let (code, said) =
            refused(&mut flat, method, json!({"eye": {"at": [0, 0, 0], "turn": [0, 0, 0, 1]}}));
        assert!(code == "E0449" && said.contains("3D"), "{said}");
    }
    let (code, _) = refused(
        &mut flat,
        "frame.at",
        json!({"x": 1, "y": 1, "eye": {"at": [0, 0, 0], "turn": [0, 0, 0, 1]}}),
    );
    assert_eq!(code, "E0449");
}

fn matrix(answer: &Value) -> Vec<f64> {
    answer["view_projection"].as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect()
}

/// The pixel a point of the world is at in a picture `size`, by a matrix answered.
fn pixel_in(matrix: &Value, point: [f64; 3], size: (f64, f64)) -> (f64, f64) {
    let (x, y) = pixel(matrix, point);
    (x / 320.0 * size.0, y / 180.0 * size.1)
}

#[test]
fn an_eye_s_picture_is_the_shape_asked_and_its_matrix_and_picks_are_that_picture_s() {
    let mut server = game();
    let wide = call(&mut server, "frame.view", json!({"eye": above()}));
    let tall = call(&mut server, "frame.view", json!({"eye": above(), "width": 200, "height": 400}));
    assert_eq!((&tall["width"], &tall["height"]), (&json!(200), &json!(400)));
    // The lens is held bottom to top: the same up, and across as the shape says.
    let (wide_m, tall_m) = (matrix(&wide), matrix(&tall));
    assert!((tall_m[9] - wide_m[9]).abs() < 1e-6, "{tall_m:?}");
    assert!((tall_m[0] - wide_m[0] * (320.0 / 180.0) / 0.5).abs() < 1e-5, "{tall_m:?} {wide_m:?}");
    // The crate under the eye is in the middle of that picture, and picked there; the
    // post, 3 to the right, is out of a picture half as wide as it is high.
    let (x, y) = pixel_in(&tall["view_projection"], [0.0, 1.05, 9.0], (200.0, 400.0));
    assert!((x - 100.0).abs() < 0.01 && (y - 200.0).abs() < 0.01, "{x}, {y}");
    let shape = |mut params: Value| {
        (params["eye"], params["width"], params["height"]) = (above(), json!(200), json!(400));
        params
    };
    let hits = call(&mut server, "frame.at", shape(json!({"x": 100, "y": 390})))["hits"].clone();
    assert_eq!(hits, json!([]), "row 390 is in the picture, and empty");
    let hits = call(&mut server, "frame.at", shape(json!({"x": 100, "y": 200})))["hits"].clone();
    assert_eq!(hits[0]["name"], "back", "{hits}");
    let all = call(&mut server, "frame.in", shape(json!({"x": 0, "y": 0, "w": 200, "h": 400})));
    assert_eq!(
        (&all["w"], &all["h"], all["hits"].as_array().unwrap().len()),
        (&json!(200), &json!(400), 1),
        "{all}"
    );
    let (code, said) = refused(&mut server, "frame.at", shape(json!({"x": 250, "y": 20})));
    assert!(code == "E0413" && said.contains("0 to 199"), "{said}");
    // A shape is an eye's: the game's own picture is the game's.
    let (code, said) = refused(&mut server, "frame.view", json!({"width": 200, "height": 400}));
    assert!(code == "E0413" && said.contains("eye"), "{said}");
    let (code, said) = refused(&mut server, "frame.view", json!({"eye": above(), "width": 0}));
    assert!(code == "E0413" && said.contains("\"width\""), "{said}");
    assert_eq!(call(&mut server, "frame.view", json!({}))["width"], 320);
    // The picture is that size, drawn with that matrix, and says no rectangle of a 2D world.
    let shot = reply(&mut server, "frame.capture", json!({"eye": above(), "width": 200, "height": 400}));
    if shot.get("error").is_some()
        && no_adapter("an_eye_s_picture_is_the_shape", &shot["error"]["data"]["code"])
    {
        return;
    }
    let shot = &shot["result"];
    assert_eq!((&shot["width"], &shot["height"], &shot["view"]), (&json!(200), &json!(400), &Value::Null));
    assert_eq!(shot["view_projection"], tall["view_projection"]);
    let (width, height, rgba) = decode(&unbase64(shot["png"].as_str().unwrap()));
    assert_eq!((width, height), (200, 400));
    let colour = |x: u32, y: u32| rgba[((y * width + x) * 4) as usize..][..3].to_vec();
    assert_ne!(colour(100, 200), [0, 0, 0], "the crate is drawn in the middle");
    assert_eq!(colour(100, 390), [0, 0, 0]);
    // The game's own picture is still its own size, only shrunk to fit.
    let plain = call(&mut server, "frame.capture", json!({"width": 200, "height": 400}));
    assert_eq!((&plain["width"], &plain["height"]), (&json!(200), &json!(113)));
}

#[test]
fn an_eye_with_no_perspective_draws_picks_and_measures_flat() {
    let mut server = game();
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let top = json!({"at": [0, 8, 9], "turn": [-half, 0, 0, half], "ortho": 4, "far": 50});
    let view = call(&mut server, "frame.view", json!({"eye": top}));
    // Four units of the world from the bottom of the picture to its top, whatever the
    // height: 45 pixels a unit, at the lid and on the floor alike.
    let m = matrix(&view);
    assert_eq!([m[3], m[7], m[11], m[15]], [0.0, 0.0, 0.0, 1.0], "{m:?}");
    for height in [0.0, 1.05] {
        let (x, y) = pixel(&view["view_projection"], [1.0, height, 9.5]);
        assert!((x - 205.0).abs() < 0.01 && (y - 112.5).abs() < 0.01, "{x}, {y}");
    }
    // The crate under it, its lid 6.95 below; and the post, 3 to the right, whose top is
    // 7 below however far to the side it is.
    let hits = call(&mut server, "frame.at", json!({"x": 160, "y": 90, "eye": top}))["hits"].clone();
    assert_eq!(hits[0]["name"], "back", "{hits}");
    assert!((hits[0]["distance"].as_f64().unwrap() - 6.95).abs() < 0.01, "{hits}");
    let hits = call(&mut server, "frame.at", json!({"x": 295, "y": 90, "eye": top}))["hits"].clone();
    assert_eq!(hits[0]["name"], "post", "{hits}");
    assert!((hits[0]["distance"].as_f64().unwrap() - 7.0).abs() < 0.001, "{hits}");
    assert!((hits[0]["point"][1].as_f64().unwrap() - 1.0).abs() < 0.001, "{hits}");
    // Its box is its own size, 45 pixels a side, and it is behind the crate's lid.
    let all = call(&mut server, "frame.in", json!({"x": 0, "y": 0, "w": 320, "h": 180, "eye": top}))["hits"]
        .clone();
    let names: Vec<&str> = all.as_array().unwrap().iter().map(|hit| hit["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["back", "post"], "{all}");
    let side = |name: &str| all[1]["box"][name].as_f64().unwrap();
    assert!((side("x") - 272.5).abs() < 0.01 && (side("w") - 45.0).abs() < 0.01, "{all}");
    assert!((side("y") - 67.5).abs() < 0.01 && (side("h") - 45.0).abs() < 0.01, "{all}");
    // What is past its far end is not seen.
    let mut short = top.clone();
    short["far"] = json!(5);
    assert_eq!(
        call(&mut server, "frame.in", json!({"x": 0, "y": 0, "w": 320, "h": 180, "eye": short}))["hits"],
        json!([])
    );
    for (more, words) in [
        (json!({"ortho": 4, "fov": 50}), "\"eye.ortho\""),
        (json!({"ortho": 0}), "\"eye.ortho\""),
        (json!({"ortho": -2}), "\"eye.ortho\""),
    ] {
        let mut eye = json!({"at": [0, 8, 9], "turn": [-half, 0, 0, half]});
        for (key, value) in more.as_object().unwrap() {
            eye[key] = value.clone();
        }
        let (code, said) = refused(&mut server, "frame.view", json!({"eye": eye}));
        assert!(code == "E0413" && said.contains(words), "{said}");
    }
    let shot = reply(&mut server, "frame.capture", json!({"eye": top}));
    if shot.get("error").is_some() && no_adapter("an_eye_with_no_perspective", &shot["error"]["data"]["code"])
    {
        return;
    }
    assert_eq!(shot["result"]["view_projection"], view["view_projection"]);
    let (width, _, rgba) = decode(&unbase64(shot["result"]["png"].as_str().unwrap()));
    let colour = |x: u32, y: u32| rgba[((y * width + x) * 4) as usize..][..3].to_vec();
    // The crate is a unit across: 45 pixels, and black just past its edge.
    assert_ne!(colour(160, 90), [0, 0, 0]);
    assert_ne!(colour(160 + 20, 90), [0, 0, 0]);
    assert_eq!(colour(160 + 26, 90), [0, 0, 0]);
}

#[test]
fn an_eye_is_not_for_a_graph_target_or_for_blame() {
    let mut server = game();
    let (code, said) = refused(&mut server, "frame.capture", json!({"eye": above(), "target": "depth"}));
    assert!(code == "E0413" && said.contains("\"target\"") && said.contains("eye"), "{said}");
    let (code, said) = refused(&mut server, "blame.pixel", json!({"x": 1, "y": 1, "eye": above()}));
    assert!(code == "E0413" && said.contains("eye"), "{said}");
}

#[test]
fn a_mesh_s_hit_says_the_part_of_its_model_the_ray_meets() {
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let top = json!({"at": [0, 8, 9], "turn": [-half, 0, 0, half], "ortho": 4, "far": 50});
    let named = |model: &mut Value| {
        model["materials"][0]["name"] = json!("wood");
        model["materials"][1]["name"] = json!("iron");
        model["meshes"][0]["name"] = json!("planks");
    };
    // As the model's file names them, or as the reader does where it names none.
    for (mut server, [body, lid]) in
        [(game(), ["material 0", "material 1"]), (game_of(named), ["wood", "iron"])]
    {
        // Under the eye, the crate's lid: its second primitive, in its second material.
        let hits = call(&mut server, "frame.at", json!({"x": 160, "y": 90, "eye": top}))["hits"].clone();
        let part = &hits[0]["part"];
        assert_eq!((&hits[0]["name"], &hits[0]["kind"]), (&json!("back"), &json!("Mesh")), "{hits}");
        assert_eq!(
            (&part["index"], &part["mesh"], &part["primitive"], &part["material"]),
            (&json!(1), &json!("crate"), &json!(1), &json!(lid)),
            "{hits}"
        );
        assert!((part["point"][1].as_f64().unwrap() - 1.05).abs() < 0.001, "{hits}");
        assert!((part["distance"].as_f64().unwrap() - 6.95).abs() < 0.001, "{hits}");
        // Past the lid's edge, the body's top: lower than the box around the model, which
        // the hit itself is still measured to.
        let hits = call(&mut server, "frame.at", json!({"x": 180, "y": 90, "eye": top}))["hits"].clone();
        let part = &hits[0]["part"];
        assert_eq!(
            (&part["index"], &part["mesh"], &part["primitive"], &part["material"]),
            (&json!(0), &json!("crate"), &json!(0), &json!(body)),
            "{hits}"
        );
        assert!((part["point"][1].as_f64().unwrap() - 1.0).abs() < 0.001, "{hits}");
        assert!((part["distance"].as_f64().unwrap() - 7.0).abs() < 0.001, "{hits}");
        assert!((hits[0]["point"][1].as_f64().unwrap() - 1.05).abs() < 0.001, "{hits}");
    }
    let mut server = game();
    // From the side, level with the lids and just past the far crate's: the ray is in
    // the box around that crate and meets none of it, then meets the near crate's lid.
    let side = json!({"at": [0, 1.03, 20], "turn": [0, 0, 0, 1], "ortho": 4, "far": 50});
    let hits = call(&mut server, "frame.at", json!({"x": 180, "y": 89, "eye": side}))["hits"].clone();
    assert_eq!((&hits[0]["name"], &hits[0]["part"]), (&json!("back"), &Value::Null), "{hits}");
    assert_eq!((&hits[1]["name"], &hits[1]["part"]["index"]), (&json!("near"), &json!(1)), "{hits}");
    // A collider is no part of a model, and a box of the frame asks no one ray.
    let hits = call(&mut server, "frame.at", json!({"x": 295, "y": 90, "eye": top}))["hits"].clone();
    assert_eq!((&hits[0]["kind"], &hits[0]["part"]), (&json!("Collider"), &Value::Null), "{hits}");
    assert!(hits[0].as_object().unwrap().contains_key("part"));
    let all = call(&mut server, "frame.in", json!({"x": 0, "y": 0, "w": 320, "h": 180}))["hits"].clone();
    assert!(!all[0].as_object().unwrap().contains_key("part"), "{all}");
}
