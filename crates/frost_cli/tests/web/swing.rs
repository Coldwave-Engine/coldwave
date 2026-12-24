//! `fixtures/swing` in a browser: hair, ears, a cape and a belly swung by themselves
//! (`frost_core`'s `swing.rs`, drawing alone, so no checksum holds it: the picture does).
//! Every step from the start is in where they hang, so one sum of another machine's would
//! show. Held to the native picture in both web builds by the lit bound, just after a hop
//! and in a run.

use super::browser::*;

#[test]
fn what_swings_hangs_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("what_swings_hangs_the_same_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    let shipped = ["game/art/imp.shape.toml.vmsh"];
    super::lit_pictures_three_ways("swing", 74, (960, 540), &shipped);
    super::lit_pictures_three_ways("swing", 195, (960, 540), &shipped);
}
