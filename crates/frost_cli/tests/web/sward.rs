//! `fixtures/sward` in a browser: ground cover grown round the eye (`grown = true` in a
//! scatter), which the graphics card places from pages of the ground in the frame's floats.

use super::*;

/// One checksum and one picture natively and in both web builds at five steps of the walk, with
/// one sample a pixel (`one.toml`) and with four, by the lit bound. A blade is thinner than a
/// pixel, so where it lies is worked out alike on every backend (`@invariant`, `cover.rs`), and
/// one seen edge on is lit alike whichever side a backend takes it for (`grown.wgsl`).
///
/// With four samples WebGL2 has a check of its own (`bound::rounded_held`): it rounds the mean of
/// a pixel's samples down where the desktop and WebGPU round up. In a meadow nearly every pixel is
/// such a mean, more of them than the lit bound can tell from a wrong sum by their number alone.
#[test]
fn ground_cover_is_grown_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("ground_cover_is_grown_the_same_natively_and_in_both_web_builds") {
        return;
    }
    let shipped = ["game/art/sward.scatter.toml.vsct", "game/art/meadow.lod2.glb.vmsh"];
    for game in ["sward/one.toml", "sward/game.toml"] {
        for step in [30, 200, 480, 700, 900] {
            lit_pictures_three_ways(game, step, (640, 360), &shipped);
        }
    }
}
