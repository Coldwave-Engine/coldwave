// 2D shadows (`shadows2d`), after lit.wgsl in the module of the lit quads of a program
// with them: what reads a shadowed light's map. `lit2d/shadows.rs` makes the maps and is
// this arithmetic on the CPU, line for line.

// The shadowed lights' maps (`lit2d/shadows.rs`): a row a light, 512 bins round it by
// diamond angle, each the squared distance in 1024ths of its reach at which the ray through
// the bin leaves the nearest occluder, a whole number below 2^24 held exactly as a float.
@group(0) @binding(2) var shadows2d: texture_2d<f32>;

// The bin of a direction (x, y), y up, by its diamond angle: 128 a quarter turn, one
// division of whole numbers that are not below 0.
fn shadow_bin(x: i32, y: i32) -> i32 {
    var quarter = 3;
    var along = x;
    var round = x - y;
    if y >= 0 && x > 0 {
        quarter = 0;
        along = y;
        round = x + y;
    } else if x <= 0 && y > 0 {
        quarter = 1;
        along = -x;
        round = y - x;
    } else if y <= 0 && x < 0 {
        quarter = 2;
        along = -y;
        round = -x - y;
    }
    if round == 0 {
        return 0;
    }
    return quarter * 128 + along * 128 / round;
}

// How much of a light reaches a pixel `u`, `v` from it (1024ths of its reach, `d2` their
// squares' sum) by its map in `row`, in 4096ths: 1 2 1 across the pixel's bin and its two
// neighbours, a share for each whose distance the pixel is not past.
fn shaded(u: i32, v: i32, d2: i32, row: i32) -> i32 {
    let at = shadow_bin(u, v);
    var lit = 0;
    for (var step = -1; step <= 1; step++) {
        let bin = (at + step) & 511;
        if d2 <= i32(textureLoad(shadows2d, vec2<i32>(bin, row), 0).r) {
            lit += 2 - abs(step);
        }
    }
    return lit * 1024;
}

// A light's `falloff` at `u`, `v` from it (`d2` their squares' sum), past its occluders
// when it casts shadows: `shadow` its row of the maps and one (0: none).
fn shadowed(falloff: i32, u: i32, v: i32, d2: i32, shadow: i32) -> i32 {
    if shadow > 0 {
        return (falloff * shaded(u, v, d2, shadow - 1) + 2048) >> 12u;
    }
    return falloff;
}
