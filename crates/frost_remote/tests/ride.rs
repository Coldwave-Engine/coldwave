//! A mover riding a thing a script moves and turns (`fixtures/ride`): the collider on the
//! beast's back is under it by `Parent`, with no `Body`, so only the carry after the
//! scripts takes the rider along. Standing, it keeps its spot on the back and its facing
//! to the beast at every step; walking, it gets where its own walk takes it; its `Gait`
//! plays idle while it stands.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

fn get(server: &mut Server, name: &str, component: &str, field: &str) -> Value {
    let read = call(server, "world.get", json!({"entity": name, "component": component}));
    read["components"][component][field].clone()
}

fn place(server: &mut Server, name: &str) -> [f64; 7] {
    ["x", "y", "z", "qx", "qy", "qz", "qw"]
        .map(|field| get(server, name, "Transform", field).as_f64().unwrap())
}

/// Where `p` is in the frame of a thing at `of`, and its turn there.
fn local(of: [f64; 7], p: [f64; 7]) -> [f64; 7] {
    let q = frost_core::quat::unit([-of[3], -of[4], -of[5], of[6]]);
    let at = frost_core::quat::rotate(q, [p[0] - of[0], p[1] - of[1], p[2] - of[2]]);
    let turn = frost_core::quat::unit(frost_core::quat::mul(q, [p[3], p[4], p[5], p[6]]));
    // The same turn either sign: the one with w at least 0.
    let s = if turn[3] < 0.0 { -1.0 } else { 1.0 };
    [at[0], at[1], at[2], turn[0] * s, turn[1] * s, turn[2] * s, turn[3] * s]
}

fn server() -> Server {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ride/game.toml");
    Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Trusted)
}

#[test]
fn a_rider_keeps_its_spot_on_a_moving_turning_beast_and_walks_on_it() {
    let mut server = server();
    // Landed on the back by step 40; from then on it stands until step 180.
    call(&mut server, "game.step", json!({"steps": 40}));
    let first = local(place(&mut server, "beast"), place(&mut server, "rider"));
    let mut far = 0.0f64;
    for _ in 40..180 {
        call(&mut server, "game.step", json!({"steps": 1}));
        let now = local(place(&mut server, "beast"), place(&mut server, "rider"));
        far = now.iter().zip(&first).map(|(a, b)| (a - b).abs()).fold(far, f64::max);
    }
    assert!(far < 2e-3, "the rider stays on its spot, facing the same way on the beast: off by {far}");
    let beast = place(&mut server, "beast");
    assert!((beast[0] - 5.0).abs() > 0.5, "the beast went a good way round: {beast:?}");
    assert_eq!(get(&mut server, "rider_look", "Pose", "clip"), json!("idle"), "standing, it is idle");
    // A second along the back towards the head at a metre a second, then standing.
    call(&mut server, "game.step", json!({"steps": 70}));
    let walked = local(place(&mut server, "beast"), place(&mut server, "rider"));
    let along = walked[2] - first[2];
    assert!((along - 1.0).abs() < 0.1, "it walked a metre along the beast: {along}");
    assert!((walked[0] - first[0]).abs() < 0.05, "and not across it: {walked:?}");
}

#[test]
fn a_ride_restored_from_a_snapshot_plays_on_as_straight_play() {
    let mut straight = server();
    call(&mut straight, "game.step", json!({"steps": 200}));
    let expected = call(&mut straight, "world.checksum", json!({}))["checksum"].clone();
    let mut restored = server();
    call(&mut restored, "game.step", json!({"steps": 100}));
    let saved = call(&mut restored, "game.snapshot", json!({}))["id"].clone();
    call(&mut restored, "game.step", json!({"steps": 37}));
    call(&mut restored, "game.restore", json!({"id": saved}));
    call(&mut restored, "game.step", json!({"steps": 100}));
    assert_eq!(call(&mut restored, "world.checksum", json!({}))["checksum"], expected);
}
