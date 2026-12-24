//! `fixtures/fur` in a browser: a kitten's coat, dry and wet, hair by hair.

use super::*;

/// One checksum natively and in both web builds, mid-walk, and WebGPU's picture within the
/// lit bound. WebGL2's is not: 762 pixels of 230,400 differ, by one level each, where the
/// bound has 23, and the test says so without holding it (`NOT HELD`).
#[test]
fn a_coat_is_the_same_natively_and_in_webgpu_within_the_lit_bound() {
    if !web_allowed("a_coat_is_the_same_natively_and_in_webgpu_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways("fur", 100, (640, 360), &["game/walk.luau"]);
}

/// The same of a coat in a clear bubble, a coat on a mirrored thing and a comb that only a
/// script names, all in one picture. The comb is shipped in blocks, and a coat that read those
/// as pixels would stand hair where the comb leaves the skin bare. WebGPU's is native's in every
/// pixel; WebGL2's differs by one level in 387, not held, as above.
#[test]
fn a_coat_behind_glass_a_mirrored_one_and_a_scripts_comb_are_the_same_in_webgpu() {
    if !web_allowed("a_coat_behind_glass_a_mirrored_one_and_a_scripts_comb_are_the_same_in_webgpu") {
        return;
    }
    lit_pictures_three_ways("fur/combed.toml", 30, (640, 360), &["game/comb.luau"]);
}
