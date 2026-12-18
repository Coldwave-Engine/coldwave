//! Aseprite files in a browser: `fixtures/aseprite`, two Aseprite files taken as atlases
//! and three tags played as clips with no `[clips]` line. The export ships each file as the
//! atlas the cook made of it and its tags as clips in the shipped project; both web builds
//! draw the native picture byte for byte.

use super::browser::*;

#[test]
fn aseprite_tags_play_as_clips_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("aseprite_tags_play_as_clips_the_same_natively_and_in_both_web_builds") {
        return;
    }
    super::same_picture_three_ways("aseprite", 75, (200, 112), &["game/art/hero.aseprite.vatl"]);
}
