//! `fixtures/copse` in a browser: pines of three levels under a sun's four cascades, each
//! map drawing a pine at the level its size in that map asks for (`[lods] shadows`), and a
//! pine out of a view by more than its material's `reach` left out of it.

use super::*;

/// One checksum and one picture natively and in both web builds, near the start of the
/// eye's walk and far along it (pines have crossed from one map into the next); lit bound.
#[test]
fn a_scatter_s_shadows_by_its_size_in_each_map_are_the_same_natively_and_in_both_web_builds() {
    if !web_allowed(
        "a_scatter_s_shadows_by_its_size_in_each_map_are_the_same_natively_and_in_both_web_builds",
    ) {
        return;
    }
    let shipped =
        ["game/art/copse.scatter.toml.vsct", "game/art/pine.lod1.gltf.vmsh", "game/art/pine.lod2.gltf.vmsh"];
    lit_pictures_three_ways("copse", 30, (640, 360), &shipped);
    lit_pictures_three_ways("copse", 240, (640, 360), &shipped);
}
