//! Spot lights and the sun's shadows leave every game that does not ask for them as it
//! was: `Light`'s `inner`, `outer` and `shadows` are left out of the checksum while they
//! hold their defaults, and a sun that says `shadows = false` draws the very pixels of one
//! that says nothing. A sun that casts shadows draws another picture, and put back draws
//! the first again. (Against the engine before them: every 3D fixture's last frame is the
//! same PNG, byte for byte, from r191 and from this; see the branch's report.)

mod common;

use std::path::Path;

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    let reply = common::send(server, &line);
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

fn set(server: &mut Server, field: &str, value: Value) {
    ask(server, "world.set", json!({"entity": "sun", "component": "Light", "field": field, "value": value}));
}

#[test]
fn a_sun_casts_shadows_only_when_it_says_so_and_nothing_else_moves() {
    let room = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/room/game.toml");
    let mut server = Server::new(Session::load(&room).unwrap(), Dialect::Protocol, Trust::Write);
    let checksum = |server: &mut Server| ask(server, "world.checksum", json!({}))["checksum"].clone();
    let picture = |server: &mut Server| {
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}}).to_string();
        common::send(server, &line)
    };
    let first = picture(&mut server);
    if first["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    let (sum, png) = (checksum(&mut server), first["result"]["png"].clone());

    // Written as they are by default: the same world's checksum, the same picture.
    set(&mut server, "shadows", json!(false));
    set(&mut server, "inner", json!(20.0));
    set(&mut server, "outer", json!(30.0));
    assert_eq!(checksum(&mut server), sum, "defaults written are as never written");
    assert_eq!(picture(&mut server)["result"]["png"], png, "a sun that casts no shadows draws as before");

    set(&mut server, "shadows", json!(true));
    assert_ne!(checksum(&mut server), sum, "a sun that casts shadows is another world");
    let shadowed = picture(&mut server)["result"]["png"].clone();
    assert_ne!(shadowed, png, "and another picture: the beam's and the crates' shadows");
    let passes = ask(&mut server, "render.passes", json!({}));
    println!("with shadows: {passes}");

    set(&mut server, "shadows", json!(false));
    assert_eq!(checksum(&mut server), sum);
    assert_eq!(picture(&mut server)["result"]["png"], png, "put back, the first picture again");
}

/// The Sky's own sun casts shadows when the Sky says so, around what the camera looks at
/// as a sun Light's do, and they move with the time of day; a Sky that says nothing, or
/// `shadows = false`, draws and sums as before.
#[test]
fn a_skys_sun_casts_shadows_that_move_with_the_time_of_day() {
    let sky = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sky/game.toml");
    let mut server = Server::new(Session::load(&sky).unwrap(), Dialect::Protocol, Trust::Write);
    let set = |server: &mut Server, field: &str, value: Value| {
        ask(server, "world.set", json!({"entity": "sky", "component": "Sky", "field": field, "value": value}))
    };
    let checksum = |server: &mut Server| ask(server, "world.checksum", json!({}))["checksum"].clone();
    let picture = |server: &mut Server| {
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}}).to_string();
        common::send(server, &line)
    };
    set(&mut server, "time", json!(10.0));
    let first = picture(&mut server);
    if first["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    let (sum, morning) = (checksum(&mut server), first["result"]["png"].clone());
    set(&mut server, "shadows", json!(false));
    set(&mut server, "reach", json!(30.0));
    assert_eq!(checksum(&mut server), sum, "defaults written are as never written");
    assert_eq!(picture(&mut server)["result"]["png"], morning, "a Sky that casts none draws as before");

    set(&mut server, "shadows", json!(true));
    assert_ne!(checksum(&mut server), sum, "a Sky that casts shadows is another world");
    let cast = picture(&mut server)["result"]["png"].clone();
    assert_ne!(cast, morning, "and another picture: the house's, the crates' and the pillars' shadows");
    set(&mut server, "time", json!(15.0));
    let later = picture(&mut server)["result"]["png"].clone();
    set(&mut server, "shadows", json!(false));
    let later_plain = picture(&mut server)["result"]["png"].clone();
    assert_ne!(later, later_plain, "in the afternoon too");
    set(&mut server, "time", json!(10.0));
    assert_eq!(picture(&mut server)["result"]["png"], morning, "put back, the first picture again");
}

/// A Sky's haze mixes the far meshes into its horizon's colour from `haze` to `haze_far`
/// units from the eye: off at its defaults (the same checksum and picture), another picture
/// when set, and the first again when put back.
#[test]
fn a_skys_haze_fades_the_far_field_into_its_horizon_and_is_off_by_default() {
    let sky = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sky/game.toml");
    let mut server = Server::new(Session::load(&sky).unwrap(), Dialect::Protocol, Trust::Write);
    let set = |server: &mut Server, field: &str, value: Value| {
        ask(server, "world.set", json!({"entity": "sky", "component": "Sky", "field": field, "value": value}))
    };
    let checksum = |server: &mut Server| ask(server, "world.checksum", json!({}))["checksum"].clone();
    let picture = |server: &mut Server| {
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}}).to_string();
        common::send(server, &line)
    };
    set(&mut server, "time", json!(10.0));
    let first = picture(&mut server);
    if first["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    let (sum, clear) = (checksum(&mut server), first["result"]["png"].clone());
    set(&mut server, "haze", json!(0.0));
    set(&mut server, "haze_far", json!(0.0));
    assert_eq!(checksum(&mut server), sum, "defaults written are as never written");
    assert_eq!(picture(&mut server)["result"]["png"], clear, "no haze: the picture as before");
    set(&mut server, "haze", json!(10.0));
    set(&mut server, "haze_far", json!(40.0));
    assert_ne!(checksum(&mut server), sum, "a hazy Sky is another world");
    assert_ne!(
        picture(&mut server)["result"]["png"],
        clear,
        "and another picture: the house and the far field fade"
    );
    set(&mut server, "haze", json!(0.0));
    set(&mut server, "haze_far", json!(0.0));
    assert_eq!(picture(&mut server)["result"]["png"], clear, "put back, the first picture again");
}

/// A lamp that says `night = true` shines as the Sky's sun goes down: off at noon (the
/// picture is the one with no lamp), on at nine at night; one that says nothing shines all
/// day, as before. Its `energy` stays as written: what a script reads does not move.
#[test]
fn a_night_lamp_follows_the_skys_sun_and_its_energy_stays_as_written() {
    let sky = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sky/game.toml");
    let mut server = Server::new(Session::load(&sky).unwrap(), Dialect::Protocol, Trust::Write);
    let picture = |server: &mut Server| {
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}}).to_string();
        common::send(server, &line)
    };
    let time = |server: &mut Server, hours: f64| {
        ask(
            server,
            "world.set",
            json!({"entity": "sky", "component": "Sky", "field": "time", "value": hours}),
        )
    };
    time(&mut server, 12.0);
    let first = picture(&mut server);
    if first["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    let noon_dark = first["result"]["png"].clone();
    time(&mut server, 21.0);
    let night_dark = picture(&mut server)["result"]["png"].clone();
    let lamp = json!({"Transform": {"x": 0, "y": 3, "z": -6}, "Light": {"kind": "point", "color": 0xffb060, "energy": 3.0, "range": 12.0, "night": true}});
    ask(&mut server, "world.spawn", json!({"name": "lamp", "components": lamp}));
    assert_ne!(picture(&mut server)["result"]["png"], night_dark, "by night the lamp shines");
    time(&mut server, 12.0);
    assert_eq!(picture(&mut server)["result"]["png"], noon_dark, "at noon it is out");
    let energy = ask(&mut server, "world.get", json!({"entity": "lamp", "component": "Light"}));
    assert_eq!(energy["components"]["Light"]["energy"], 3.0, "its energy as written");
    ask(
        &mut server,
        "world.set",
        json!({"entity": "lamp", "component": "Light", "field": "night", "value": false}),
    );
    assert_ne!(
        picture(&mut server)["result"]["png"],
        noon_dark,
        "a lamp that says nothing shines at noon too"
    );
}
