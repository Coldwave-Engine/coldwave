//! The engine's effects in a browser: `fixtures/forge` (the `fire`, `embers` and `sparks`
//! presets, drawn from the effect sheet the engine makes, with a hot core, a dark halo and a
//! dissolve, blooming in rgba16f) and `fixtures/impact` (the `impact` flash, a `scorch`
//! lying across uneven stone by the distance pass, sparks streaked along their flight and a
//! shaken 3D camera) and `fixtures/ribbons` (a blade's streak between two things, a bolt's
//! soft tail and a covering, painted one, as the world's kept ends make them) and
//! `fixtures/decals` (marks on a ramp, steps and a rock by the distance pass), each held to
//! the native picture in both web builds by the lit bound.

use super::browser::*;

#[test]
fn a_forge_fire_of_presets_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("a_forge_fire_of_presets_is_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    super::lit_pictures_three_ways("forge", 120, (480, 270), &["game/scene.toml"]);
}

#[test]
fn a_heavy_blow_of_presets_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("a_heavy_blow_of_presets_is_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    super::lit_pictures_three_ways("impact", 13, (480, 270), &["game/scene.toml", "game/strike.luau"]);
}

#[test]
fn ribbons_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("ribbons_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    super::lit_pictures_three_ways("ribbons", 22, (480, 270), &["game/scene.toml", "game/swing.luau"]);
}

#[test]
fn decals_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("decals_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    super::lit_pictures_three_ways("decals", 24, (480, 270), &["game/scene.toml", "game/marks.luau"]);
}
