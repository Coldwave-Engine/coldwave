//! Shelves (`frost_gfx`'s shelf.rs) in a browser: each picture drawn from its own layer, and
//! runs of several sizes drawn together by the twin that reads each quad's shelf by its slot
//! (`quad.wgsl`'s `mixed_fragment`, `browser_shelf.h`'s `bind_shelves`), in both browsers as
//! natively, to the pixel.

use super::*;

/// fixtures/shelves: pictures of two sizes in turn, each size's on one shelf.
#[test]
fn pictures_of_two_sizes_on_shelves_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("pictures_of_two_sizes_on_shelves_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("shelves", 2, (320, 180), &[]);
}

/// fixtures/shelves/nine.toml: nine sizes in turn, one more than a draw binds (the eight
/// together and the ninth alone, a round at a time), and see-through squares of three sizes
/// over each other, drawn together in their order: in both browsers as natively.
#[test]
fn nine_sizes_and_see_through_squares_drawn_together_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed(
        "nine_sizes_and_see_through_squares_drawn_together_are_the_same_picture_natively_and_in_both_web_builds",
    ) {
        return;
    }
    same_picture_three_ways("shelves/nine.toml", 2, (320, 180), &[]);
}
