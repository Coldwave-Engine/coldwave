//! A 2D game's materials in a browser: `fixtures/dissolve`, a hit flash, a dissolve over a
//! picture of the material's own and an outline that blinks by the step's clock, drawn on
//! sprites and a rectangle through each material's `fragment`, then graded by an effect of the
//! game's own from the eight numbers a `Pass` gives it and a picture of its own (bound as its
//! group 1), is the native picture byte for byte in
//! both web builds: at its first step, in the flash with the outline lit and the grade at its
//! dimmest, and with both dissolves under way and the outline out.

use super::browser::*;

#[test]
fn sprite_materials_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("sprite_materials_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    let files = [
        "game/dissolve.luau",
        "game/flash.wgsl",
        "game/dissolve.wgsl",
        "game/outline.wgsl",
        "game/grade.wgsl",
        "game/art/hero.png",
        "game/art/noise.png",
        "game/art/edge.png",
    ];
    for step in [1, 32, 50] {
        super::same_picture_three_ways("dissolve", step, (160, 96), &files);
    }
}
