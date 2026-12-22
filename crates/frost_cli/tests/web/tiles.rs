//! Tilemaps in a browser: `fixtures/tiles`, two maps on two layers of 128 kinds (most past
//! ASCII), tiles turned and mirrored by `turns` and water that plays a clip on the game's
//! clock, pixel-perfect, is the native picture byte for byte in both web builds: at its
//! first step, and once its script has turned a fan and put out the lamp and the water
//! has played on.

use super::browser::*;

#[test]
fn tilemaps_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("tilemaps_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    for step in [1, 40] {
        super::same_picture_three_ways("tiles", step, (160, 96), &["game/tiles.luau", "game/art/tiles.png"]);
    }
}
