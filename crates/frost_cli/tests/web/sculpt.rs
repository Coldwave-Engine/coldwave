//! `fixtures/sculpt` in a browser: three models written as `.shape.toml` text and cooked by
//! `frost_assets`' `shape.rs` (64-bit sums of + - * / and square roots, so the export ships
//! each as the same `.vmsh` a desktop cooks, with its levels, colours, bones and the clips a
//! rig file fitted), one playing a library's clip, one with its wheels turned by bones.
//! Held to the native picture in both web builds by the lit bound, mid-amble and mid-trot,
//! and to the native run's checksum.

use super::browser::*;

#[test]
fn models_written_as_text_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "models_written_as_text_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    let shipped = [
        "game/art/lantern.shape.toml.vmsh",
        "game/art/fox.shape.toml.vmsh",
        "game/art/rover.shape.toml.vmsh",
    ];
    super::lit_pictures_three_ways("sculpt", 90, (960, 540), &shipped);
    super::lit_pictures_three_ways("sculpt", 200, (960, 540), &shipped);
}
