//! A 3D collider on a thing under another is held where its parents put it, where its
//! mesh is drawn, and goes with them when they move.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const SCENE: &str = r#"
[eye]
Transform = { x = 0, y = 0, z = 0 }
Camera = { fov = 60 }

[plank]
Transform = { x = -2, y = 1, z = -8, turn = { x = 0, y = 30, z = 20 }, sx = 3, sy = 0.5, sz = 1 }
Mesh = { file = "art/crate.gltf" }

[knob]
Parent = { of = "plank" }
Transform = { x = 0.25, y = 3, z = 0, turn = { x = 0, y = 45, z = 0 }, sx = 0.2, sy = 1, sz = 0.5 }
Mesh = { file = "art/crate.gltf" }
Collider = { shape = "box", w = 0.6, h = 0.5, d = 0.5, sensor = true }
"#;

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

type Quat = [f64; 4];

/// The sine and the cosine of an eighth of a turn: a quarter turn's quaternion.
const HALF: f64 = std::f64::consts::FRAC_1_SQRT_2;

fn mul(a: Quat, b: Quat) -> Quat {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn rotate(q: Quat, v: [f64; 3]) -> [f64; 3] {
    let turned = mul(mul(q, [v[0], v[1], v[2], 0.0]), [-q[0], -q[1], -q[2], q[3]]);
    [turned[0], turned[1], turned[2]]
}

/// A thing's own `Transform`: its place, its turn and its scale.
fn own(server: &mut Server, name: &str) -> ([f64; 3], Quat, [f64; 3]) {
    let read = call(server, "world.get", json!({"entity": name, "component": "Transform"}));
    let field = |field: &str| read["components"]["Transform"][field].as_f64().unwrap();
    (["x", "y", "z"].map(field), ["qx", "qy", "qz", "qw"].map(field), ["sx", "sy", "sz"].map(field))
}

/// Where the knob is in the world and how it is turned, by the rule its mesh is drawn
/// by: the plank's place, plus the plank's turn of the knob's place scaled as the plank is.
fn knob_in_the_world(server: &mut Server) -> ([f64; 3], Quat) {
    let (at, turn, scale) = own(server, "plank");
    let (local, local_turn, _) = own(server, "knob");
    let moved = rotate(turn, [0, 1, 2].map(|k| local[k] * scale[k]));
    ([0, 1, 2].map(|k| at[k] + moved[k]), mul(turn, local_turn))
}

/// Where physics.read says the knob's collider is, and how it is turned.
fn collider(server: &mut Server) -> ([f64; 3], Quat) {
    let read = call(server, "physics.read", json!({}));
    let shape = read["shapes"].as_array().unwrap().first().expect("the knob's collider").clone();
    let numbers = |key: &str| -> Vec<f64> {
        shape[key].as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect()
    };
    (numbers("at").try_into().unwrap(), numbers("turn").try_into().unwrap())
}

fn near(a: &[f64], b: &[f64]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4)
}

#[track_caller]
fn held_where_drawn(server: &mut Server) {
    let (at, turn) = knob_in_the_world(server);
    let (held, held_turn) = collider(server);
    assert!(near(&held, &at), "the collider is at {held:?}, the knob at {at:?}");
    let same = near(&held_turn, &turn) || near(&held_turn, &turn.map(|n| -n));
    assert!(same, "the collider is turned {held_turn:?}, the knob {turn:?}");
}

/// The pixel a point of the world is drawn at, by frame.view's matrix.
fn pixel(server: &mut Server, point: [f64; 3]) -> (u32, u32) {
    let view = call(server, "frame.view", json!({}));
    let m: Vec<f64> =
        view["view_projection"].as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect();
    let clip: Vec<f64> =
        (0..4).map(|row| (0..3).map(|k| m[k * 4 + row] * point[k]).sum::<f64>() + m[12 + row]).collect();
    assert!(clip[3] > 0.0, "the point is in front of the camera");
    (((clip[0] / clip[3] + 1.0) / 2.0 * 320.0) as u32, ((1.0 - clip[1] / clip[3]) / 2.0 * 180.0) as u32)
}

#[test]
fn a_collider_under_a_turned_scaled_parent_is_held_where_its_mesh_is_drawn() {
    let mut server = game();
    held_where_drawn(&mut server);
    // A pick at that place meets the knob by its collider.
    let (at, _) = knob_in_the_world(&mut server);
    let (x, y) = pixel(&mut server, at);
    let hits = call(&mut server, "frame.at", json!({"x": x, "y": y}))["hits"].clone();
    assert_eq!((&hits[0]["name"], &hits[0]["kind"]), (&json!("knob"), &json!("Collider")), "{hits}");
    let point: Vec<f64> = hits[0]["point"].as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect();
    assert!(point.iter().zip(at).all(|(met, at)| (met - at).abs() < 0.5), "{hits}");
    // And it is still there after a step.
    call(&mut server, "game.step", json!({}));
    held_where_drawn(&mut server);
}

#[test]
fn the_collider_goes_with_its_parent_step_by_step_and_back_with_a_snapshot() {
    let mut server = game();
    call(&mut server, "game.step", json!({}));
    let kept = call(&mut server, "game.snapshot", json!({}));
    let before = collider(&mut server);
    let set = |field: &str, value: f64| json!({"entity": "plank", "component": "Transform", "field": field, "value": value});
    call(&mut server, "world.set", set("x", 1.5));
    call(&mut server, "world.set", set("sx", 2.0));
    for (field, value) in [("qx", 0.0), ("qy", 0.0), ("qz", HALF), ("qw", HALF)] {
        call(&mut server, "world.set", set(field, value));
    }
    call(&mut server, "game.step", json!({}));
    held_where_drawn(&mut server);
    // The plank stands on end now, so the knob's x = 0.25, twice as far, is 0.5 up, and
    // its y = 3, at half, 1.5 to the left.
    let (at, _) = collider(&mut server);
    assert!(near(&at, &[0.0, 1.5, -8.0]), "{at:?}");
    // Its own place moves it too, under the plank.
    call(
        &mut server,
        "world.set",
        json!({"entity": "knob", "component": "Transform", "field": "z", "value": 1.0}),
    );
    call(&mut server, "game.step", json!({}));
    held_where_drawn(&mut server);
    assert!(near(&collider(&mut server).0, &[0.0, 1.5, -7.0]));
    // Put back, it is where it was, and plays on from there the same.
    let again = call(&mut server, "game.restore", json!({"id": kept["id"]}));
    assert_eq!(again["checksum"], kept["checksum"]);
    assert_eq!(collider(&mut server), before);
    call(&mut server, "game.step", json!({}));
    held_where_drawn(&mut server);
    assert_eq!(collider(&mut server), before);
}

fn flat(scene: &str) -> Result<Session, frost_remote::RemoteError> {
    let files = [
        ("game.toml".to_owned(), b"scene = \"s.toml\"\n\n[physics]\n".to_vec()),
        ("s.toml".to_owned(), scene.as_bytes().to_vec()),
    ];
    Session::from_files(Path::new("game.toml"), files)
}

#[test]
fn a_2d_collider_under_a_parent_is_held_where_it_is_drawn_too() {
    let scene = "[cart]\nTransform = { x = 100, y = 50 }\nRotation = { angle = 90 }\n\n\
                 [knob]\nParent = { of = \"cart\" }\nTransform = { x = 10, y = 0 }\nCollider = { w = 4, h = 2 }\n";
    let mut server = Server::new(flat(scene).unwrap(), Dialect::Protocol, Trust::Trusted);
    let corners = |server: &mut Server| -> Vec<f64> {
        let read = call(server, "physics.read", json!({}));
        let points = read["shapes"][0]["points"].as_array().unwrap().clone();
        points.iter().flat_map(|point| [point[0].as_f64().unwrap(), point[1].as_f64().unwrap()]).collect()
    };
    // Ten along the cart's x is ten up, turned a quarter: a box 2 wide and 4 high at 100, 60.
    let found = corners(&mut server);
    assert!(near(&found, &[101.0, 58.0, 101.0, 62.0, 99.0, 62.0, 99.0, 58.0]), "{found:?}");
    call(
        &mut server,
        "world.set",
        json!({"entity": "cart", "component": "Transform", "field": "x", "value": 200}),
    );
    call(&mut server, "game.step", json!({}));
    let found = corners(&mut server);
    assert!(near(&found, &[201.0, 58.0, 201.0, 62.0, 199.0, 62.0, 199.0, 58.0]), "{found:?}");
}

#[test]
fn a_body_under_a_placed_parent_is_refused_in_3d_as_in_2d() {
    let files = |scene: &str| {
        [
            ("game.toml".to_owned(), b"space = \"3d\"\nscene = \"s.toml\"\n\n[physics]\n".to_vec()),
            ("s.toml".to_owned(), scene.as_bytes().to_vec()),
        ]
    };
    for kind in ["dynamic", "kinematic", "static"] {
        let scene = format!(
            "[cart]\nTransform = {{}}\n\n[crate]\nParent = {{ of = \"cart\" }}\nTransform = {{}}\nCollider = {{}}\nBody = {{ kind = \"{kind}\" }}\n"
        );
        let said = Session::from_files(Path::new("game.toml"), files(&scene)).err().unwrap().to_string();
        assert!(said.contains("E0455") && said.contains("`Body`") && said.contains("`Joint`"), "{said}");
    }
}
