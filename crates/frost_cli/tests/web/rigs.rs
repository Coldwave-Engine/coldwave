//! `fixtures/rigs` in a browser: bodies playing a library's clips that the cook fitted to
//! them (`frost_assets`' `rig/fit.rs`: turns from rest, the feet placed by two-bone IK, all
//! by + - * / and square roots), so the export ships each model with its fitted clips in
//! it and neither the rig files nor anything that fits. Held to the native picture in both
//! web builds by the lit bound, mid-walk and mid-run, and to the native run's checksum.

use super::browser::*;

#[test]
fn clips_fitted_by_the_cook_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "clips_fitted_by_the_cook_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    let shipped = ["game/art/tall.gltf.vmsh", "game/art/stout.gltf.vmsh", "game/art/pony.gltf.vmsh"];
    super::lit_pictures_three_ways("rigs", 100, (960, 540), &shipped);
    super::lit_pictures_three_ways("rigs", 225, (960, 540), &shipped);
}
