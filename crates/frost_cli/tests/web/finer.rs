//! A view ring in a browser: `fixtures/finer`, three boards whose large pictures are on the
//! device only as fine as the frame reads them. The page holds a step, which is a still: it
//! waits for the settled view and draws what the native picture is drawn from, held to the
//! lit bound, near the first board and near the second, each of which is flat a level coarser
//! than its view reads. The third's picture is inside its model, so the export packs it as a
//! PNG: whole there, more than the game's `device`, and the page plays all the same.

use super::browser::*;

#[test]
fn pictures_by_level_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("pictures_by_level_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    for step in [0, 33] {
        super::lit_pictures_three_ways("finer", step, (640, 360), &["game/walk.luau"]);
    }
}
