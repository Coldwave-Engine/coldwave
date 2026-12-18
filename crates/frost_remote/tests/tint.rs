//! `Tint` on a 3D thing: as on a 2D one, the colour what it draws is multiplied by, times
//! the `Tint` of every thing it is under (`Parent`), so a figure of parts flashes with one
//! write on its root. `Mesh.tint` stays for the games that have it, and the two multiply.

mod common;

use std::path::Path;

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// The middle of a 160 x 90 frame of `box` (a white box under plain light, `extra` beside
/// its Mesh and `above` the scene's text over it); None with no adapter.
fn middle(above: &str, mesh: &str, extra: &str) -> Option<[u8; 3]> {
    let scene = format!(
        "[camera]\nTransform = {{ x = 0, y = 0, z = 4 }}\nCamera = {{ fov = 40 }}\n\n\
         [air]\nLight = {{ kind = \"ambient\", energy = 1 }}\n\n{above}\n\n\
         [box]\nTransform = {{}}\nMesh = {{ file = \"box\"{mesh} }}\n{extra}\n"
    );
    let project = "space = \"3d\"\nscene = \"s.toml\"\n\n[window]\nsize = [160, 90]\n".to_owned();
    let files = [("game.toml".to_owned(), project), ("s.toml".to_owned(), scene)];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}}).to_string();
    let frame: Value = common::send(&mut server, &line)["result"].clone();
    let Some(png) = frame["png"].as_str() else {
        println!("SKIPPED the picture: {frame}");
        return None;
    };
    let (width, _, pixels) = common::decode(&common::unbase64(png));
    let at = ((45 * width + 80) * 4) as usize;
    Some([pixels[at], pixels[at + 1], pixels[at + 2]])
}

#[test]
fn a_mesh_takes_its_own_tint_and_its_parents_and_multiplies_them_with_mesh_tint() {
    let Some(white) = middle("", "", "") else { return };
    assert!(white.iter().all(|c| *c > 150), "a white box: {white:?}");
    assert_eq!(middle("", "", "Tint = {}"), Some(white), "a white Tint changes nothing");
    let [r, g, b] = middle("", "", "Tint = { color = 0xff0000 }").unwrap();
    assert!(r > 150 && g < 10 && b < 10, "its own Tint reddens it: {:?}", [r, g, b]);
    // Under a green rig, the box is green.
    let rig = "[rig]\nTransform = {}\nTint = { color = 0x00ff00 }";
    let [r, g, b] = middle(rig, "", "Parent = { of = \"rig\" }").unwrap();
    assert!(g > 150 && r < 10 && b < 10, "its parent's Tint greens it: {:?}", [r, g, b]);
    // Mesh.tint magenta times Tint cyan: blue alone is left.
    let [r, g, b] = middle("", ", tint = 0xff00ff", "Tint = { color = 0x00ffff }").unwrap();
    assert!(b > 150 && r < 10 && g < 10, "the two multiply: {:?}", [r, g, b]);
}
