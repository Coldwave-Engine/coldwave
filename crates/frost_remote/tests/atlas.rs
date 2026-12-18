//! Shadows from a point light in the shadow atlas, at a brazier's reach: a crate's shadow
//! begins at the crate (no gap under it, "peter-panning", over 2 cm) and the floor the
//! light reaches is lit as it was with no shadows, pixel for pixel (no "acne").
mod common;
use common::{decode, send, unbase64};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};
use std::path::Path;

/// Looked at from 4 m straight above (0.5, 0, 0), 40 degrees, 512 pixels: a pixel is
/// under 6 mm of the floor.
const SIDE: usize = 512;

fn game(shadows: bool) -> Server {
    let scene = format!(
        r#"
[eye]
Transform = {{ x = 0.5, y = 4, turn = {{ x = -90 }} }}
Camera = {{ fov = 40 }}
[air]
Light = {{ kind = "ambient", energy = 0.05 }}
[floor]
Transform = {{ y = -0.1, sx = 12, sy = 0.2, sz = 12 }}
Mesh = {{ file = "box" }}
[crate]
Transform = {{ y = 0.5 }}
Mesh = {{ file = "box" }}
[brazier]
Transform = {{ x = -2, y = 1.2 }}
Light = {{ kind = "point", color = 0xffb060, energy = 2, range = 6, shadows = {shadows} }}
"#
    );
    let files = vec![
        (
            "game.toml".into(),
            format!("space = '3d'\nscene = 'scene.toml'\n[window]\nsize = [{SIDE},{SIDE}]\nbackground = 0\n")
                .into_bytes(),
        ),
        ("scene.toml".into(), scene.into_bytes()),
    ];
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, Trust::Read)
}

fn picture(server: &mut Server) -> Option<Vec<u8>> {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}});
    let answer: Value = send(server, &request.to_string());
    if answer["error"]["message"].as_str().is_some_and(|s| s.starts_with("E0201")) {
        return None;
    }
    Some(decode(&unbase64(answer["result"]["png"].as_str().unwrap_or_else(|| panic!("{answer}")))).2)
}

/// The pixel the floor's point at `x`, `z` is drawn at.
fn pixel(x: f64, z: f64) -> usize {
    let half = 4.0 * 20f64.to_radians().tan();
    let column = ((x - 0.5) / half * 0.5 + 0.5) * SIDE as f64;
    let row = (0.5 + z / half * 0.5) * SIDE as f64;
    row as usize * SIDE + column as usize
}

#[test]
fn a_point_light_s_shadow_starts_at_its_caster_and_leaves_lit_floor_as_it_was() {
    let Some(off) = picture(&mut game(false)) else {
        println!("SKIPPED: no graphics adapter");
        return;
    };
    let on = picture(&mut game(true)).unwrap();
    let red = |picture: &[u8], at: usize| u32::from(picture[at * 4]);
    // Two centimetres behind the crate's far side, and further along its shadow: dark.
    for x in [0.52, 0.6, 1.0, 1.4] {
        let at = pixel(x, 0.0);
        assert!(
            red(&on, at) * 10 < red(&off, at) * 7,
            "shadowed at x {x}: {} against {}",
            red(&on, at),
            red(&off, at)
        );
    }
    // The floor between the brazier and the crate, beside the crate's shadow and out to
    // where the light grazes it: as it was.
    let mut changed = 0;
    let mut looked = 0;
    for step in 0..=40 {
        for (x, z) in [
            (-0.9 + step as f64 * 0.0075, 0.4),
            (0.7 + step as f64 * 0.02, 1.4),
            (-0.8, -1.0 + step as f64 * 0.05),
            // Out to four metres off, where the light grazes the floor.
            (-0.9 + step as f64 * 0.07, -1.4),
        ] {
            looked += 1;
            if on[pixel(x, z) * 4..][..3] != off[pixel(x, z) * 4..][..3] {
                changed += 1;
            }
        }
    }
    assert_eq!(changed, 0, "of {looked} lit pixels, {changed} changed: shadow acne");
}
