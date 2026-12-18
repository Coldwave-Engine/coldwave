//! `fixtures/uilook` in a browser: boxes with rounded corners, borders, shadows, glows,
//! inset shadows, focus rings and gradients, a view whose rounded corners cut its cards,
//! and text in styles kept finer than their size, at the frame's size, at twice it and on
//! a phone's: the same checksum natively and in both web builds, and the picture held to
//! the lit bound (one level, at most 0.01% of pixels; `web/bound.rs`).
//!
//! Not exactly: a field's edge is a float worked out per pixel, and where letters stand
//! over a gradient a pixel whose sum falls within a rounding of a half level rounds the
//! other way on another compiler. Measured: at the frame's size 8 of 230,400 pixels, each
//! one level, all on the edges of the letters of "1,240" and "Apply" over their chips'
//! gradients, both browsers agreeing with each other; at twice the size none. The boxes, shadows and gradients themselves came out
//! exact (a gradient is whole-level arithmetic, `quad.wgsl`'s `graded`), and the fixtures
//! of fields on flat colour stay held exactly.

use super::browser::*;

#[test]
fn boxes_and_fine_text_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("boxes_and_fine_text_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    let shipped = ["game/art/gem.png", "game/fonts/Fraunces-Text.ttf", "game/main.luau"];
    for (game, size) in
        [("uilook", (640, 360)), ("uilook/big.toml", (1280, 720)), ("uilook/phone.toml", (1440, 720))]
    {
        super::lit_pictures_three_ways(game, 150, size, &shipped);
    }
}
