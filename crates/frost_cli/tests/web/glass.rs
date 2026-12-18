//! `fixtures/glass` in a browser: frosted glass, see-through sheets, the line of light along
//! glass's top edge and round glows added behind the interface, over a moving 2D scene and
//! a moving 3D one, held to the native picture in both web builds by the lit bound (one
//! level on at most 0.01% of pixels). The backdrop's blur and a glass box's colours under
//! its fill are whole-level arithmetic (`frost_gfx`'s `glass.rs`, held byte for byte to the
//! CPU natively by `tests/draw/glass.rs`), and the glass itself came out exact; what differs
//! is the edge of letters kept as fields over the glass, a float per pixel that rounds a
//! half level the other way on another compiler. Measured on the 2D scene: 4 of 230,400
//! pixels, one level each, all on letters ("Music", "Effects", "Hold the gate"), both
//! browsers alike.

use super::browser::*;

#[test]
fn frosted_glass_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("frosted_glass_is_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    let shipped = ["game/fonts/Fraunces-Text.ttf", "game/flat_scene.toml"];
    super::lit_pictures_three_ways("glass/flat.toml", 60, (640, 360), &shipped);
    // Over a lit 3D scene, whose own pixels each GPU rounds a level apart (the lit bound).
    super::lit_pictures_three_ways("glass", 60, (640, 360), &["game/scene.toml"]);
}
