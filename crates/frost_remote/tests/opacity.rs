//! `Opacity` on a 3D thing: as on a 2D one, how much of what it draws covers what is behind
//! it, from 1 (whole, as ever) down to 0 (not drawn), times the `Opacity` of every thing it
//! is under (`Parent`), so a figure of parts fades with one write on its root. A thing
//! below 1 is drawn after everything whole, the farthest first, as a see-through model is,
//! so what is behind it shows through whatever order the scene wrote them in.

mod common;

use std::path::Path;

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn fading() -> Server {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/fading/game.toml");
    Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Write)
}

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

/// The red, green and blue of the pixel at `(x, y)`.
fn at((width, pixels): &(u32, Vec<u8>), (x, y): (u32, u32)) -> [u8; 3] {
    let at = ((y * width + x) * 4) as usize;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

/// The middle of the picture, where the fading box is in front of the ball, and the box
/// that stays whole, to the left.
const MIDDLE: (u32, u32) = (160, 90);
const WHOLE: (u32, u32) = (40, 90);

#[test]
fn a_thing_fading_by_its_opacity_shows_what_is_behind_it_though_written_first() {
    let mut server = fading();
    let first = picture(&mut server);
    let stepped = call(&mut server, "game.step", json!({"steps": 60}));
    assert!(stepped.get("checksum").is_some(), "{stepped}");
    let said = call(&mut server, "world.get", json!({"entity": "front", "component": "Opacity"}));
    assert!((said["components"]["Opacity"]["alpha"].as_f64().unwrap() - 0.25).abs() < 1e-6, "{said}");
    let faded = picture(&mut server);
    let (Some(first), Some(faded)) = (first, faded) else { return };
    let [r, _, b] = at(&first, MIDDLE);
    assert!(r > b + 60, "whole, the red box hides the ball: {:?}", at(&first, MIDDLE));
    let [r, _, b] = at(&faded, MIDDLE);
    assert!(b > r, "at a quarter, the blue ball shows through it: {:?}", at(&faded, MIDDLE));
    assert!(r > 40, "and the box is still there over it: {:?}", at(&faded, MIDDLE));
    assert_eq!(at(&first, WHOLE), at(&faded, WHOLE), "the box that does not fade is as it was");
}

/// The middle of a 320 x 180 frame of `front` (a red box, with `extra` beside its Mesh, and
/// `above` the scene's text over it) in front of a blue ball; None with no adapter.
fn middle(above: &str, extra: &str) -> Option<[u8; 3]> {
    let scene = format!(
        "[camera]\nTransform = {{ x = 0, y = 0, z = 4 }}\nCamera = {{ fov = 40 }}\n\n\
         [air]\nLight = {{ kind = \"ambient\", energy = 1 }}\n\n{above}\n\n\
         [front]\nTransform = {{ x = 0, y = 0, z = 1 }}\nMesh = {{ file = \"box\", tint = 0xe04030 }}\n{extra}\n\n\
         [behind]\nTransform = {{ x = 0, y = 0, z = -1 }}\nMesh = {{ file = \"sphere\", tint = 0x3070ff }}\n"
    );
    let project = "space = \"3d\"\nscene = \"s.toml\"\n\n[window]\nsize = [320, 180]\n".to_owned();
    let files = [("game.toml".to_owned(), project), ("s.toml".to_owned(), scene)];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    picture(&mut server).map(|picture| at(&picture, MIDDLE))
}

#[test]
fn an_opacity_of_1_draws_as_none_and_a_parent_s_opacity_fades_its_children() {
    let Some(none) = middle("", "") else { return };
    assert_eq!(middle("", "Opacity = {}"), Some(none), "alpha 1 is drawn as no Opacity");
    let [r, _, b] = none;
    assert!(r > b + 60, "the red box hides the ball: {none:?}");
    // Under a thing at a quarter, the box is at a quarter too, and the ball shows.
    let rig = "[rig]\nTransform = {}\nOpacity = { alpha = 0.25 }";
    let [r, _, b] = middle(rig, "Parent = { of = \"rig\" }").unwrap();
    assert!(b > r, "the parent's quarter fades its child: {:?}", [r, b]);
    // A child's own and its parent's multiply: at a half under a half, a quarter.
    let half = "[rig]\nTransform = {}\nOpacity = { alpha = 0.5 }";
    let both = middle(half, "Parent = { of = \"rig\" }\nOpacity = { alpha = 0.5 }").unwrap();
    assert_eq!([both[0], both[2]], [r, b], "a half of a half is the quarter");
}
