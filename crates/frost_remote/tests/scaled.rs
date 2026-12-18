//! A collider's shape is its written size times its thing's scale in the world (its own
//! scale times its parents'), in 2D and in 3D, when the game is loaded and whenever the
//! scale changes while it runs. A round shape under an uneven scale, and a scale of 0,
//! are refused in words (`E0471`).

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, RemoteError, Server, Session, Trust};
use serde_json::{json, Value};

fn session(project: &str, scene: &str, script: &str) -> Result<Session, RemoteError> {
    let project = format!("scene = \"s.toml\"\nscripts = [\"s.luau\"]\n{project}\n[physics]\n");
    let files = [("game.toml", project.as_str()), ("s.toml", scene), ("s.luau", script)]
        .map(|(name, text)| (name.to_owned(), text.to_owned()));
    Session::from_files(Path::new("game.toml"), files)
}

fn flat(scene: &str) -> Result<Session, RemoteError> {
    session("", scene, "")
}

fn deep(scene: &str) -> Result<Session, RemoteError> {
    session("space = \"3d\"\n", scene, "")
}

fn serve(session: Result<Session, RemoteError>) -> Server {
    Server::new(session.unwrap(), Dialect::Protocol, Trust::Trusted)
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params});
    send(server, &request.to_string())
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = ask(server, method, params);
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

fn set(server: &mut Server, entity: &str, part: &str, field: &str, value: Value) -> Value {
    ask(server, "world.set", json!({"entity": entity, "component": part, "field": field, "value": value}))
}

fn get(server: &mut Server, entity: &str, part: &str, field: &str) -> f64 {
    let read = call(server, "world.get", json!({"entity": entity, "component": part}));
    read["components"][part][field].as_f64().unwrap()
}

fn numbers(value: &Value) -> Vec<f64> {
    match value {
        Value::Array(values) => values.iter().flat_map(numbers).collect(),
        other => vec![other.as_f64().unwrap()],
    }
}

/// The shape physics.read gives for the thing with that entity id.
fn shape(server: &mut Server, name: &str) -> Value {
    let id = call(server, "world.get", json!({"entity": name}))["entity"].clone();
    let read = call(server, "physics.read", json!({}));
    let shapes = read["shapes"].as_array().unwrap();
    shapes.iter().find(|shape| shape["entity"] == id).unwrap_or_else(|| panic!("no shape of {name}")).clone()
}

/// A 2D shape's box: left, bottom, right, top.
fn bounds(server: &mut Server, name: &str) -> [f64; 4] {
    let points = numbers(&shape(server, name)["points"]);
    let (xs, ys): (Vec<f64>, Vec<f64>) = points.chunks(2).map(|point| (point[0], point[1])).unzip();
    let least = |of: &[f64]| of.iter().copied().fold(f64::INFINITY, f64::min);
    let most = |of: &[f64]| of.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    [least(&xs), least(&ys), most(&xs), most(&ys)]
}

fn size(server: &mut Server, name: &str) -> Vec<f64> {
    numbers(&shape(server, name)["size"])
}

fn near(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3)
}

/// What a scene that must be refused is refused with.
#[track_caller]
fn refused(loaded: Result<Session, RemoteError>, words: &[&str]) {
    let error = loaded.err().expect("the scene is refused");
    let said = error.to_string();
    assert_eq!(error.code(), "E0471", "{said}");
    assert!(words.iter().all(|word| said.contains(word)), "{said}");
}

// 2D.

const CRATE: &str =
    "[crate]\nTransform = { x = 100, y = 40 }\nScale = { x = 2, y = 3 }\nCollider = { w = 16, h = 16 }\n";

#[test]
fn a_2d_box_is_as_large_as_its_scale_makes_it() {
    let mut server = serve(flat(CRATE));
    assert!(near(&bounds(&mut server, "crate"), &[84.0, 16.0, 116.0, 64.0]));
    // A scale of 1 is the written size, to the bit.
    let plain = "[crate]\nTransform = { x = 100, y = 40 }\nScale = {}\nCollider = { w = 16, h = 16 }\n";
    assert_eq!(bounds(&mut serve(flat(plain)), "crate"), [92.0, 32.0, 108.0, 48.0]);
}

#[test]
fn a_falling_body_stops_at_a_2d_box_s_scaled_face() {
    // The floor is 16 high as written and three times that scaled: its top is at 24.
    let scene = "[floor]\nTransform = { x = 0, y = 0 }\nScale = { x = 10, y = 3 }\nCollider = { w = 16, h = 16 }\n\n\
                 [ball]\nTransform = { x = 0, y = 60 }\nCollider = { shape = \"circle\", w = 8 }\nBody = {}\n";
    let mut server = serve(flat(scene));
    call(&mut server, "game.step", json!({"steps": 240}));
    let rests = get(&mut server, "ball", "Transform", "y");
    assert!((rests - 28.0).abs() < 0.5, "the ball rests at {rests}, and the floor's top is at 24");
}

#[test]
fn a_2d_collider_takes_its_parents_scale_too() {
    let scene = "[cart]\nTransform = { x = 100, y = 50 }\nScale = { x = 2, y = 2 }\n\n\
                 [knob]\nParent = { of = \"cart\" }\nTransform = { x = 10, y = 0 }\nScale = { x = 1.5, y = 1 }\n\
                 Collider = { w = 4, h = 2 }\n";
    let mut server = serve(flat(scene));
    // At 100 + 10 * 2, a box 4 * 2 * 1.5 wide and 2 * 2 high.
    assert!(near(&bounds(&mut server, "knob"), &[114.0, 48.0, 126.0, 52.0]));
    // The parent's scale set while the game runs remakes it.
    assert!(set(&mut server, "cart", "Scale", "x", json!(1)).get("error").is_none());
    call(&mut server, "game.step", json!({}));
    assert!(near(&bounds(&mut server, "knob"), &[107.0, 48.0, 113.0, 52.0]));
}

#[test]
fn a_round_2d_shape_takes_an_even_scale_and_refuses_an_uneven_one() {
    let ball = |scale: &str, shape: &str| {
        format!("[ball]\nTransform = {{ x = 50, y = 50 }}\nScale = {{ {scale} }}\nCollider = {{ {shape} }}\n")
    };
    let mut server = serve(flat(&ball("x = 2, y = 2", "shape = \"circle\", w = 8")));
    assert_eq!(shape(&mut server, "ball")["radius"], json!(8.0));
    // Mirrored, a circle is the same circle.
    let mut server = serve(flat(&ball("x = -2, y = 2", "shape = \"circle\", w = 8")));
    assert_eq!(shape(&mut server, "ball")["radius"], json!(8.0));
    let mut server = serve(flat(&ball("x = 2, y = 2", "shape = \"capsule\", w = 8, h = 20")));
    assert_eq!(shape(&mut server, "ball")["radius"], json!(8.0));
    assert!(near(&numbers(&shape(&mut server, "ball")["points"]), &[50.0, 38.0, 50.0, 62.0]));
    refused(
        flat(&ball("x = 2, y = 1", "shape = \"circle\", w = 8")),
        &["ball", "\"circle\"", "2 across and 1 up"],
    );
    refused(flat(&ball("x = 1, y = 1.5", "shape = \"capsule\", w = 8, h = 20")), &["\"capsule\"", "\"box\""]);
    // No shape takes a scale of 0.
    refused(flat(&ball("x = 0, y = 1", "w = 8, h = 8")), &["ball", "0 across", "not 0"]);
}

#[test]
fn a_mirrored_2d_box_is_the_same_box_and_a_mirrored_polygon_is_mirrored() {
    let scene = "[crate]\nTransform = { x = 100, y = 40 }\nScale = { x = -2, y = 3 }\nCollider = { w = 16, h = 16 }\n\n\
                 [wedge]\nTransform = { x = 0, y = 0 }\nScale = { x = -2, y = 1 }\n\
                 Collider = { shape = \"polygon\", points = \"0,0 10,0 0,5\" }\n";
    let mut server = serve(flat(scene));
    assert!(near(&bounds(&mut server, "crate"), &[84.0, 16.0, 116.0, 64.0]));
    assert!(near(&bounds(&mut server, "wedge"), &[-20.0, 0.0, 0.0, 5.0]));
}

#[test]
fn a_tilemap_s_collider_grows_with_its_tiles_and_is_not_mirrored() {
    let map = |scale: &str| {
        format!(
            "[ground]\nTransform = {{ x = 10, y = 100 }}\nScale = {{ {scale} }}\nTileCollider = {{ solid = \"#\" }}\n\n\
             [ground.Tilemap]\ntile = 8\nlegend = \"#\"\nrows = \"\"\"\n##\n\"\"\"\n"
        )
    };
    let mut plain = serve(flat(&map("")));
    let [left, bottom, right, top] = bounds(&mut plain, "ground");
    assert!(near(&[right - left, top - bottom], &[16.0, 8.0]));
    let mut grown = serve(flat(&map("x = 2, y = 3")));
    let [l, b, r, t] = bounds(&mut grown, "ground");
    assert!(near(&[r - l, t - b], &[32.0, 24.0]), "{:?}", [l, b, r, t]);
    // About its corner, where it is drawn from.
    assert!(near(&[l, t.max(b)], &[left, top.max(bottom)]) || near(&[l, b], &[left, bottom]));
    refused(flat(&map("x = -1, y = 1")), &["ground", "`TileCollider`", "not mirrored"]);
}

#[test]
fn a_2d_scale_set_while_the_game_runs_remakes_the_shape_or_is_refused() {
    let scene = format!(
        "{CRATE}\n[ball]\nTransform = {{ x = 200, y = 40 }}\nScale = {{}}\nCollider = {{ shape = \"circle\", w = 8 }}\n"
    );
    let mut server = serve(flat(&scene));
    call(&mut server, "game.step", json!({"steps": 2}));
    assert!(set(&mut server, "crate", "Scale", "x", json!(5)).get("error").is_none());
    call(&mut server, "game.step", json!({}));
    assert!(near(&bounds(&mut server, "crate"), &[60.0, 16.0, 140.0, 64.0]));
    // A set that would make a circle uneven is refused, and nothing changes.
    let before = call(&mut server, "game.info", json!({}))["checksum"].clone();
    let reply = set(&mut server, "ball", "Scale", "x", json!(2));
    let said = reply["error"]["message"].as_str().expect("the set is refused").to_owned();
    assert!(said.contains("E0471") && said.contains("ball") && said.contains("\"circle\""), "{said}");
    assert_eq!(get(&mut server, "ball", "Scale", "x"), 1.0);
    assert_eq!(call(&mut server, "game.info", json!({}))["checksum"], before);
    assert_eq!(shape(&mut server, "ball")["radius"], json!(4.0));
    // So is a box made a circle where it is scaled unevenly.
    let reply = set(&mut server, "crate", "Collider", "shape", json!("circle"));
    assert!(reply["error"]["message"].as_str().is_some_and(|said| said.contains("E0471")), "{reply}");
    call(&mut server, "game.step", json!({}));
    assert!(near(&bounds(&mut server, "crate"), &[60.0, 16.0, 140.0, 64.0]));
}

#[test]
fn a_script_s_scale_remakes_the_shape_and_an_uneven_one_on_a_circle_stops_the_step() {
    let scene = "[crate]\nTransform = { x = 100, y = 40 }\nScale = {}\nCollider = { w = 16, h = 16 }\n\n\
                 [ball]\nTransform = { x = 200, y = 40 }\nScale = {}\nCollider = { shape = \"circle\", w = 8 }\n";
    let script = "state.n = 0\nfunction step()\n  state.n += 1\n  if state.n == 2 then set(find(\"crate\"), \"Scale\", \"y\", 2) end\n  \
                  if state.n == 4 then set(find(\"ball\"), \"Scale\", \"x\", 3) end\nend\n";
    let mut session = session("", scene, script).unwrap();
    for _ in 0..4 {
        session.step().unwrap();
    }
    let error = session.step().unwrap_err();
    assert_eq!(error.code(), "E0471", "{error}");
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    assert!(near(&bounds(&mut server, "crate"), &[92.0, 24.0, 108.0, 56.0]));
}

#[test]
fn a_dynamic_2d_body_s_mass_follows_its_scaled_area() {
    let scene = |scale: f32| {
        format!(
            "[crate]\nTransform = {{ x = 100, y = 40 }}\nScale = {{ x = {scale}, y = {scale} }}\n\
             Collider = {{ w = 16, h = 16 }}\nBody = {{}}\n"
        )
    };
    let script = "function step() state.mass = physics.mass(find(\"crate\")) end\n";
    let mass = |scale: f32| {
        let mut server = serve(session("", &scene(scale), script));
        call(&mut server, "game.step", json!({}));
        call(&mut server, "script.state", json!({}))["states"]["s.luau"]["mass"].as_f64().unwrap()
    };
    let (one, two) = (mass(1.0), mass(2.0));
    assert!((two / one - 4.0).abs() < 1e-3, "{one} then {two}: the density stays, so four times the area");
}

#[test]
fn a_snapshot_puts_a_scaled_2d_shape_back() {
    let scene = "[floor]\nTransform = { x = 0, y = 0 }\nScale = { x = 10, y = 3 }\nCollider = { w = 16, h = 16 }\n\n\
                 [ball]\nTransform = { x = 0, y = 60 }\nCollider = { shape = \"circle\", w = 8 }\nBody = {}\n";
    let mut server = serve(flat(scene));
    call(&mut server, "game.step", json!({"steps": 20}));
    let kept = call(&mut server, "game.snapshot", json!({}));
    let floor = bounds(&mut server, "floor");
    let went = call(&mut server, "game.step", json!({"steps": 100}))["checksum"].clone();
    assert!(set(&mut server, "floor", "Scale", "y", json!(1)).get("error").is_none());
    call(&mut server, "game.step", json!({"steps": 30}));
    assert!(near(&bounds(&mut server, "floor"), &[-80.0, -8.0, 80.0, 8.0]));
    let again = call(&mut server, "game.restore", json!({"id": kept["id"]}));
    assert_eq!(again["checksum"], kept["checksum"]);
    assert_eq!(bounds(&mut server, "floor"), floor);
    assert_eq!(call(&mut server, "game.step", json!({"steps": 100}))["checksum"], went);
}

// 3D.

const BOX: &str = "[crate]\nTransform = { x = 0, y = 1, z = -8, sx = 2, sy = 3, sz = 4 }\nCollider = { w = 1, h = 1, d = 1 }\n";

#[test]
fn a_3d_box_is_as_large_as_its_scale_makes_it() {
    let mut server = serve(deep(BOX));
    assert!(near(&size(&mut server, "crate"), &[2.0, 3.0, 4.0]));
    // A scale of 1 is the written size, and a mirror the same box.
    let plain = "[crate]\nTransform = { sx = -1 }\nCollider = { w = 1, h = 2, d = 3 }\n";
    assert_eq!(size(&mut serve(deep(plain)), "crate"), [1.0, 2.0, 3.0]);
}

#[test]
fn a_falling_body_stops_at_a_3d_box_s_scaled_face() {
    // The floor is 1 high as written and 4 scaled: its top is at 2.
    let scene = "[floor]\nTransform = { sx = 20, sy = 4, sz = 20 }\nCollider = { w = 1, h = 1, d = 1 }\n\n\
                 [ball]\nTransform = { y = 5 }\nCollider = { shape = \"sphere\", w = 1 }\nBody = {}\n";
    let mut server = serve(deep(scene));
    call(&mut server, "game.step", json!({"steps": 240}));
    let rests = get(&mut server, "ball", "Transform", "y");
    assert!((rests - 2.5).abs() < 0.05, "the ball rests at {rests}, and the floor's top is at 2");
}

#[test]
fn a_3d_collider_takes_its_parents_scale_too_and_a_set_remakes_it() {
    let scene = "[cart]\nTransform = { x = 1, sx = 2, sy = 2, sz = 2 }\n\n\
                 [knob]\nParent = { of = \"cart\" }\nTransform = { x = 1, sx = 1.5 }\nCollider = { w = 1, h = 1, d = 1 }\n";
    let mut server = serve(deep(scene));
    assert!(near(&size(&mut server, "knob"), &[3.0, 2.0, 2.0]));
    assert!(near(&numbers(&shape(&mut server, "knob")["at"]), &[3.0, 0.0, 0.0]));
    call(&mut server, "game.step", json!({}));
    assert!(set(&mut server, "cart", "Transform", "sy", json!(5)).get("error").is_none());
    assert!(set(&mut server, "knob", "Transform", "sz", json!(0.5)).get("error").is_none());
    call(&mut server, "game.step", json!({}));
    assert!(near(&size(&mut server, "knob"), &[3.0, 5.0, 1.0]));
}

#[test]
fn round_3d_shapes_take_an_even_scale_and_refuse_an_uneven_one() {
    let thing =
        |scale: &str, shape: &str| format!("[ball]\nTransform = {{ {scale} }}\nCollider = {{ {shape} }}\n");
    let even = "sx = 2, sy = 2, sz = 2";
    assert!(near(&size(&mut serve(deep(&thing(even, "shape = \"sphere\", w = 1"))), "ball"), &[2.0; 3]));
    let capsule = "shape = \"capsule\", w = 1, h = 3";
    assert!(near(&size(&mut serve(deep(&thing(even, capsule))), "ball"), &[2.0, 6.0, 2.0]));
    // A cylinder may be taller or shorter, and must stay round.
    let cylinder = "shape = \"cylinder\", w = 1, h = 3";
    let tall = "sx = 2, sy = 0.5, sz = 2";
    assert!(near(&size(&mut serve(deep(&thing(tall, cylinder))), "ball"), &[2.0, 1.5, 2.0]));
    refused(deep(&thing("sx = 2", cylinder)), &["ball", "\"cylinder\"", "x and z"]);
    refused(
        deep(&thing("sy = 2", "shape = \"sphere\", w = 1")),
        &["\"sphere\"", "1, 2 and 1 along x, y and z"],
    );
    refused(deep(&thing(tall, capsule)), &["\"capsule\"", "\"box\""]);
    refused(deep(&thing("sz = 0", "w = 1, h = 1, d = 1")), &["ball", "not 0"]);
}

#[test]
fn a_3d_scale_set_while_the_game_runs_is_refused_where_a_shape_cannot_take_it() {
    let scene =
        format!("{BOX}\n[ball]\nTransform = {{ x = 9 }}\nCollider = {{ shape = \"sphere\", w = 1 }}\n");
    let mut server = serve(deep(&scene));
    call(&mut server, "game.step", json!({"steps": 2}));
    let before = call(&mut server, "game.info", json!({}))["checksum"].clone();
    let reply = set(&mut server, "ball", "Transform", "sy", json!(2));
    let said = reply["error"]["message"].as_str().expect("the set is refused").to_owned();
    assert!(said.contains("E0471") && said.contains("ball") && said.contains("\"sphere\""), "{said}");
    assert_eq!(get(&mut server, "ball", "Transform", "sy"), 1.0);
    assert_eq!(call(&mut server, "game.info", json!({}))["checksum"], before);
    assert!(near(&size(&mut server, "ball"), &[1.0; 3]));
    let reply = set(&mut server, "crate", "Transform", "sx", json!(0));
    assert!(reply["error"]["message"].as_str().is_some_and(|said| said.contains("E0471")), "{reply}");
    assert!(near(&size(&mut server, "crate"), &[2.0, 3.0, 4.0]));
}

#[test]
fn a_dynamic_3d_body_is_remade_where_it_is_and_a_snapshot_puts_its_shape_back() {
    let scene = "[floor]\nTransform = { sx = 20, sy = 4, sz = 20 }\nCollider = { w = 1, h = 1, d = 1 }\n\n\
                 [crate]\nTransform = { y = 6 }\nCollider = { w = 1, h = 1, d = 1 }\nBody = {}\n";
    let mut server = serve(deep(scene));
    call(&mut server, "game.step", json!({"steps": 30}));
    let kept = call(&mut server, "game.snapshot", json!({}));
    let went = call(&mut server, "game.step", json!({"steps": 200}))["checksum"].clone();
    let rests = get(&mut server, "crate", "Transform", "y");
    assert!((rests - 2.5).abs() < 0.05, "{rests}");
    // Twice the size where it lies, it is pushed out of the floor and rests a half higher.
    for field in ["sx", "sy", "sz"] {
        assert!(set(&mut server, "crate", "Transform", field, json!(2)).get("error").is_none());
    }
    call(&mut server, "game.step", json!({"steps": 200}));
    assert!(near(&size(&mut server, "crate"), &[2.0; 3]));
    let rests = get(&mut server, "crate", "Transform", "y");
    assert!((rests - 3.0).abs() < 0.05, "{rests}");
    let again = call(&mut server, "game.restore", json!({"id": kept["id"]}));
    assert_eq!(again["checksum"], kept["checksum"]);
    assert!(near(&size(&mut server, "crate"), &[1.0; 3]));
    assert_eq!(call(&mut server, "game.step", json!({"steps": 200}))["checksum"], went);
}

#[test]
fn scaled_3d_bodies_fall_the_same_on_any_number_of_threads() {
    let mut scene =
        "[floor]\nTransform = { sx = 40, sy = 2, sz = 40 }\nCollider = { w = 1, h = 1, d = 1 }\n".to_owned();
    for n in 0..40 {
        let (x, y, by) =
            (f64::from(n % 5) * 0.7 - 1.4, 2.0 + f64::from(n) * 0.8, 0.5 + f64::from(n % 4) * 0.4);
        scene += &format!(
            "\n[b{n}]\nTransform = {{ x = {x}, y = {y}, turn = {{ x = {n}, z = 7 }}, sx = {by}, sy = 1, sz = {by} }}\n\
             Collider = {{ w = 1, h = 0.6, d = 1 }}\nBody = {{}}\n"
        );
    }
    let run = |threads: u32| {
        let project = format!("space = \"3d\"\n\n[physics]\nthreads = {threads}\n");
        let files = [
            ("game.toml".to_owned(), format!("scene = \"s.toml\"\n{project}")),
            ("s.toml".to_owned(), scene.clone()),
        ];
        let mut server = serve(Session::from_files(Path::new("game.toml"), files));
        call(&mut server, "game.step", json!({"steps": 240}))["checksum"].clone()
    };
    assert_eq!(run(0), run(4));
}

#[test]
fn a_pick_meets_a_3d_collider_at_its_scaled_face() {
    // Six wide scaled, one as written: a pixel left of the middle meets it only scaled.
    let scene = "[eye]\nTransform = {}\nCamera = { fov = 60 }\n\n\
                 [wall]\nTransform = { z = -8, sx = 6 }\nCollider = { w = 1, h = 1, d = 1 }\n";
    let project = "space = \"3d\"\n\n[window]\nsize = [320, 180]\n";
    let mut server = serve(session(project, scene, ""));
    let hits = call(&mut server, "frame.at", json!({"x": 110, "y": 90}))["hits"].clone();
    assert_eq!((&hits[0]["name"], &hits[0]["kind"]), (&json!("wall"), &json!("Collider")), "{hits}");
    let inside = call(&mut server, "frame.in", json!({"x": 100, "y": 85, "w": 10, "h": 10}))["hits"].clone();
    assert_eq!(inside[0]["name"], json!("wall"), "{inside}");
}

#[test]
fn a_scaled_sensor_reports_what_is_inside_its_scaled_shape() {
    // The zone is 16 wide as written and reaches the crate, 60 away, only scaled by 8.
    let scene = "[zone]\nTransform = { x = 0, y = 0 }\nScale = { x = 8, y = 8 }\nCollider = { w = 16, h = 16, sensor = true }\n\n\
                 [crate]\nTransform = { x = 60, y = 0 }\nCollider = { w = 8, h = 8 }\nBody = { gravity = 0 }\n";
    let mut server = serve(flat(scene));
    call(&mut server, "game.step", json!({"steps": 2}));
    let events = call(&mut server, "events.since", json!({"step": 0}))["events"].clone();
    let entered = events.as_array().unwrap().iter().any(|event| event["name"] == "sensor_enter");
    assert!(entered, "{events}");
}

#[test]
fn a_mover_s_capsule_is_scaled_in_2d_and_in_3d() {
    // Twice the size, the hero stands with its middle 32 over the floor's top, not 16.
    let scene = "[floor]\nTransform = { x = 0, y = 0 }\nCollider = { w = 400, h = 20 }\n\n\
                 [hero]\nTransform = { x = 0, y = 80 }\nScale = { x = 2, y = 2 }\n\
                 Collider = { shape = \"capsule\", w = 16, h = 32 }\nMover = {}\n";
    let script = "function step() local hero = find(\"hero\") set(hero, \"Mover\", \"vy\", get(hero, \"Mover\", \"vy\") - 20) end\n";
    let mut server = serve(session("", scene, script));
    call(&mut server, "game.step", json!({"steps": 120}));
    let stands = get(&mut server, "hero", "Transform", "y");
    assert!((stands - 42.0).abs() < 1.0, "the hero stands at {stands}");
    assert_eq!(shape(&mut server, "hero")["radius"], json!(16.0));

    let scene = "[hero]\nTransform = { y = 3, sx = 2, sy = 2, sz = 2 }\nCollider = { shape = \"capsule\", w = 0.5, h = 1.5 }\nMover = {}\n";
    let mut server = serve(deep(scene));
    assert!(near(&size(&mut server, "hero"), &[1.0, 3.0, 1.0]));
    let uneven =
        "[hero]\nTransform = { sy = 2 }\nCollider = { shape = \"capsule\", w = 0.5, h = 1.5 }\nMover = {}\n";
    refused(deep(uneven), &["hero", "\"capsule\""]);
}

#[test]
fn a_car_s_body_is_scaled_and_its_wheels_are_as_written() {
    let car = |scale: &str| {
        format!(
            "[floor]\nTransform = {{ y = -1, sx = 100, sz = 100 }}\nCollider = {{ w = 1, h = 1, d = 1 }}\n\n\
             [car]\nTransform = {{ y = 2{scale} }}\nCollider = {{ w = 1.8, h = 0.6, d = 4, density = 280 }}\nBody = {{}}\nVehicle = {{}}\n"
        )
    };
    let wheels = |server: &mut Server| -> Vec<f64> {
        let read = call(server, "physics.read", json!({}));
        let wheels = read["vehicles"][0]["wheels"].as_array().expect("a car").clone();
        wheels.iter().flat_map(|wheel| [wheel["x"].as_f64().unwrap(), wheel["z"].as_f64().unwrap()]).collect()
    };
    let mut plain = serve(deep(&car("")));
    let mut wide = serve(deep(&car(", sx = 1.5")));
    assert!(near(&size(&mut wide, "car"), &[2.7, 0.6, 4.0]));
    assert!(near(&size(&mut plain, "car"), &[1.8, 0.6, 4.0]));
    // The wheels stand where `track`, `front` and `back` put them, whatever the scale.
    assert!(near(&wheels(&mut wide), &wheels(&mut plain)), "{:?}", wheels(&mut wide));
}

#[test]
fn world_apply_scales_a_ball_evenly_in_one_change_and_refuses_an_uneven_end() {
    let mut server = serve(deep("[ball]\nTransform = {}\nCollider = { shape = \"sphere\", w = 1 }\n"));
    let write = |field: &str, value: f64| json!({"op": "set", "entity": "ball", "component": "Transform", "field": field, "value": value});
    // One field at a time each set would be refused; together they are one even scale.
    let all = json!({"writes": [write("sx", 3.0), write("sy", 3.0), write("sz", 3.0)]});
    call(&mut server, "world.apply", all);
    call(&mut server, "game.step", json!({}));
    assert!(near(&size(&mut server, "ball"), &[3.0; 3]));
    let before = call(&mut server, "game.info", json!({}))["checksum"].clone();
    let reply = ask(&mut server, "world.apply", json!({"writes": [write("sx", 2.0), write("sy", 2.0)]}));
    let said = reply["error"]["message"].as_str().expect("the writes are refused").to_owned();
    assert!(said.contains("E0471") && said.contains("writes[1]"), "{said}");
    assert_eq!(call(&mut server, "game.info", json!({}))["checksum"], before);
    assert_eq!(get(&mut server, "ball", "Transform", "sx"), 3.0);
    // And a set alone is held to it again afterwards.
    assert!(set(&mut server, "ball", "Transform", "sx", json!(1)).get("error").is_some());
}
