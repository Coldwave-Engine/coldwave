//! `fixtures/glade` in a browser: a world's surfaces drawn by a game's own materials
//! (`crates/frost_gfx/src/shaders/surface.wgsl` says what their functions read and write).
//! Leaves on a scatter's kind (`material`, `p`) lit through from behind, each bush its own by
//! `chance(origin)`; a rock read from three sides by its part's own pictures, the light's
//! normal written; a pond coloured by the depth `behind` it, its waves bending the sky's
//! reflection; a fall's sheet with an Emitter's mist; a banner held by its top edge in the
//! one Wind, its shadow with it.

use super::*;

/// One checksum and one picture natively and in both web builds, at its first step and
/// ninety on (the wind, the waves and the fall have moved); lit bound.
#[test]
fn a_glade_of_a_game_s_own_materials_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "a_glade_of_a_game_s_own_materials_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    let shipped = ["game/art/glade.scatter.toml.vsct", "game/art/bush.gltf.vmsh", "game/water.wgsl"];
    lit_pictures_three_ways("glade", 1, (640, 360), &shipped);
    lit_pictures_three_ways("glade", 90, (640, 360), &shipped);
}

/// `woods.toml`: two rows of leaf cards going away, one a masked model as it always was,
/// one whose material keeps its picture's cover (`"extras": {"coverage": true}`, its levels
/// made as the picture beside the model loads) under a material that bends its normals to
/// the crown. One checksum and one picture natively and in both web builds; lit bound.
#[test]
fn leaves_that_keep_their_cover_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "leaves_that_keep_their_cover_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    lit_pictures_three_ways(
        "glade/woods.toml",
        2,
        (640, 360),
        &["game/art/crown.gltf.vmsh", "game/crown.wgsl"],
    );
}
