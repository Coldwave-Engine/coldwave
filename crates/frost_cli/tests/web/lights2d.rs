//! 2D lights in a browser: `fixtures/lights2d`, a tile floor, a crate and a barrel lit by a
//! lamp going round, a torch's cone sweeping and a dim night (`Light` in a 2D game, summed
//! in whole numbers by the lit quads), is the native picture byte for byte in both web
//! builds, at three steps; and drawn pixel-perfect (`pixel.toml`), lit at the frame's pixels.
//! A frame pixel of several of the target's is held natively (frost_gfx's tests/draw/lit2d.rs).
//! With shadows too, from all three kinds of occluder, and with normal maps.

use super::browser::*;

#[test]
fn lit_2d_layers_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("lit_2d_layers_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    let files = ["game/lights.luau", "game/art/tiles.png"];
    for step in [1, 120, 240] {
        super::same_picture_three_ways("lights2d", step, (320, 192), &files);
        super::same_picture_three_ways("lights2d/pixel.toml", step, (320, 192), &files);
    }
}

/// Shadows (`shadows.toml`, and pixel-perfect `shadows_pixel.toml`): the lamp's and the
/// torch's maps made on the CPU in whole numbers from a crate's collider, a barrel's alpha and
/// a wall's solid tiles, read by the lit quads from a picture of floats, the same bytes in
/// both browsers as natively.
#[test]
fn shadows_in_2d_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("shadows_in_2d_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    let files = ["game/lights.luau", "game/art/tiles.png", "game/art/barrel.png"];
    for step in [1, 120, 240] {
        super::same_picture_three_ways("lights2d/shadows.toml", step, (320, 192), &files);
        super::same_picture_three_ways("lights2d/shadows_pixel.toml", step, (320, 192), &files);
    }
}

/// Normal maps (`normals.toml`, and pixel-perfect `normals_pixel.toml`): a tileset's and a
/// sprite's, each the picture beside it named `_n`, shipped with the game and read by the lit
/// quads from the layer after their picture's; a shield mirrored and one turned; the same
/// bytes in both browsers as natively.
#[test]
fn normal_maps_in_2d_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("normal_maps_in_2d_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    let files = ["game/lights.luau", "game/art/stones_n.png", "game/art/shield_n.png"];
    for step in [1, 120, 240] {
        super::same_picture_three_ways("lights2d/normals.toml", step, (320, 192), &files);
        super::same_picture_three_ways("lights2d/normals_pixel.toml", step, (320, 192), &files);
    }
}
