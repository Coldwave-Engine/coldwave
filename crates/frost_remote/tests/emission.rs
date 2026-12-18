//! `Emission = { color, strength }` on a 3D thing: light of its own, its colour times its
//! strength added to what the thing's surface gives back, whatever lights it, and that of
//! every thing it is under (`Parent`) added too, so a figure of parts flashes with one
//! write on its root. Strength 0, the default, adds nothing. A graph that blooms what is
//! bright spreads a strong one into a halo. 2D does not read it yet.

mod common;

use std::path::Path;

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    let reply = common::send(server, &line);
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

/// The frame's pixels now, or None with no adapter.
fn picture(server: &mut Server) -> Option<(u32, Vec<u8>)> {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}}).to_string();
    let frame = common::send(server, &line);
    if frame.get("error").is_some() {
        assert!(common::no_adapter("the picture", &frame["error"]["data"]["code"]), "{frame}");
        return None;
    }
    let (width, _, pixels) = common::decode(&common::unbase64(frame["result"]["png"].as_str().unwrap()));
    Some((width, pixels))
}

fn at((width, pixels): &(u32, Vec<u8>), (x, y): (u32, u32)) -> [u8; 3] {
    let at = ((y * width + x) * 4) as usize;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

/// The middle of a 160 x 90 frame of a dark grey box under dim light, `extra` beside its
/// Mesh and `above` the scene's text over it; None with no adapter.
fn middle(above: &str, extra: &str) -> Option<[u8; 3]> {
    let scene = format!(
        "[camera]\nTransform = {{ x = 0, y = 0, z = 4 }}\nCamera = {{ fov = 40 }}\n\n\
         [air]\nLight = {{ kind = \"ambient\", energy = 0.3 }}\n\n{above}\n\n\
         [box]\nTransform = {{}}\nMesh = {{ file = \"box\", tint = 0x404040 }}\n{extra}\n"
    );
    let project = "space = \"3d\"\nscene = \"s.toml\"\n\n[window]\nsize = [160, 90]\n".to_owned();
    let files = [("game.toml".to_owned(), project), ("s.toml".to_owned(), scene)];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    picture(&mut server).map(|picture| at(&picture, (80, 45)))
}

#[test]
fn a_thing_s_emission_and_its_parents_add_light_of_its_own() {
    let Some(dark) = middle("", "") else { return };
    assert!(dark.iter().all(|c| *c < 80), "a dark box: {dark:?}");
    assert_eq!(middle("", "Emission = {}"), Some(dark), "strength 0 adds nothing");
    let red = middle("", "Emission = { color = 0xff0000, strength = 2 }").unwrap();
    assert!(red[0] == 255 && red[1] < 80 && red[2] < 80, "red light of its own, to the brim: {red:?}");
    let rig = "[rig]\nTransform = {}\nEmission = { color = 0x00ff00, strength = 1 }";
    let green = middle(rig, "Parent = { of = \"rig\" }").unwrap();
    assert!(green[1] > 200 && green[0] < 80, "its parent's emission lights it: {green:?}");
}

#[test]
fn a_flashing_warden_blooms_into_a_halo_and_the_other_stays_as_it_was() {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/flash/game.toml");
    let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Write);
    call(&mut server, "game.step", json!({"steps": 5}));
    let calm = picture(&mut server);
    call(&mut server, "game.step", json!({"steps": 10}));
    let said = call(&mut server, "world.get", json!({"entity": "flashing", "component": "Emission"}));
    assert_eq!(said["components"]["Emission"]["strength"], json!(2.0), "{said}");
    let flash = picture(&mut server);
    let (Some(calm), Some(flash)) = (calm, flash) else { return };
    let (width, height) = (calm.0, (calm.1.len() / 4) as u32 / calm.0);
    let row = height / 2;
    let background = at(&calm, (width - 1, row));
    // The flashing warden's right edge on the middle row, calm: the first pixel in from
    // the right that is not the background.
    let edge = (0..width).rev().find(|x| at(&calm, (*x, row)) != background).unwrap();
    let inside = at(&flash, (edge - 4, row));
    assert_eq!(inside[0], 255, "lit twice over, whole to the brim: {inside:?}");
    let (before, after) = (at(&calm, (edge + 3, row)), at(&flash, (edge + 3, row)));
    assert!(after[0] > before[0] + 20, "a halo outside it: {before:?} then {after:?}");
    // The calm warden, on the left, is drawn as it was.
    let left = (width / 4, row);
    let (a, b) = (at(&calm, left), at(&flash, left));
    assert!(a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2), "{a:?} then {b:?}");
}
