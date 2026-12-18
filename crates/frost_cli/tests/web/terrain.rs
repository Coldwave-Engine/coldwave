//! Terrains in a browser: `fixtures/terrain`, maps written in terrain characters whose
//! tiles are picked by the cells round them (a 47-tile set on the cells, a 16-tile corner
//! set on the points between them, cut to the map; one seen through a mask; pixel-perfect),
//! is the native picture byte for byte in both web builds: at its first step, and after its
//! script has dug and filled cells, whose tiles and their neighbours' are picked again.

use super::browser::*;

#[test]
fn terrains_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("terrains_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    for step in [1, 150] {
        super::same_picture_three_ways(
            "terrain",
            step,
            (320, 192),
            &["game/dig.luau", "game/art/meadow.png"],
        );
    }
}
