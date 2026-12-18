//! `fixtures/toon`: a material's own `light`. Its ball is two flat bands, the
//! light one and the dark, where the same ball lit by the engine's own shades smoothly.

mod common;

use std::path::Path;

use common::no_adapter;
use frost_remote::Session;
use serde_json::json;

#[test]
fn a_material_s_light_bands_what_the_engine_s_own_shades() {
    let test = "a_material_s_light_bands_what_the_engine_s_own_shades";
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/toon/game.toml");
    let mut session = Session::load(&game).unwrap();
    session.step().unwrap();
    let (width, _, rgba) = match session.pixels() {
        Err(error) if no_adapter(test, &json!(error.code())) => return,
        picture => picture.unwrap(),
    };
    let at = |x: u32, y: u32| {
        let pixel = ((y * width + x) * 4) as usize;
        [rgba[pixel], rgba[pixel + 1], rgba[pixel + 2]]
    };
    // The toon ball, towards the sun: one colour wherever the light reaches it.
    let light = at(140, 185);
    assert_eq!([at(150, 200), at(160, 190)], [light; 2], "the light band is flat");
    // Turned from the sun: the dark band, as flat, at the share the material's numbers say.
    let dark = at(188, 222);
    assert_eq!(at(192, 215), dark, "the dark band is flat");
    assert!(dark.iter().zip(light).all(|(dark, light)| *dark < light), "{dark:?} is darker than {light:?}");
    // The same ball with no material goes from light to dark by degrees.
    let plain = [at(80, 165), at(90, 180), at(112, 198)];
    assert!(plain[0] != plain[1] && plain[1] != plain[2], "the engine's own shades: {plain:?}");
}
