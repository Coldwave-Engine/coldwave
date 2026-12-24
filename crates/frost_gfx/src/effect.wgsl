// What every effect is run with: the engine's own (effects/*.wgsl) and a game's own. An
// effect is one function, written first in its module,
//
//     fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32>
//
// run for every pixel of the target its pass writes: `at` is the pixel's centre and `size`
// the target's, in pixels, and `threshold` and `strength` are the pass's numbers (its own,
// or this frame's from a `Pass` part), and `numbers()` the eight more a `Pass` gives it
// (`p0..p7`, 0 without one). It reads the targets the pass reads through the functions
// below, and gives the pixel's colour, in linear light. There is no clock: an effect that
// moves is moved by the numbers a script writes each frame.
//
// `one(px)` and `two(px)` are whole pixels of the first and second target read (a pass that
// reads one target has it as both), the same arithmetic on the same bytes on every backend;
// `one_soft(uv)` and `two_soft(uv)` read between pixels, smoothly, `uv` from 0 to 1 down
// from the top left, which backends may round a level apart.
//
// For one picture on every device (effects/bright.wgsl, blur.wgsl and add.wgsl do this
// between 8-bit targets, and `bloom.rs` is their arithmetic on the CPU): read whole pixels
// and round each to its level, `i32(v * 255.0 + 0.5)`; sum in `i32` with whole weights
// and round once; write `f32(level) / 255.0`. Two constants are written before this text
// for an effect to read: `WHOLE_LEVELS`, whether the targets read and the one written all
// hold 8-bit colour, and `BRIGHT_FLOAT`, whether the one written is a float target.

struct Pass {
    // The size of the target written, in pixels.
    size: vec2<f32>,
    threshold: f32,
    strength: f32,
    // What the 3D camera saw: half the frame across and up at one unit ahead (the tangents
    // of half its fields of view), how much `panini` scales in to fill the frame, and half
    // the frame up at one unit ahead again, right whichever way the camera is turned.
    lens: vec4<f32>,
    // A `Pass`'s `p0..p7`.
    more: array<vec4<f32>, 2>,
    // For `taa` (`steady.rs`), zeros for any other: a pixel's place now and its distance to
    // clip space the frame before; whether the lens has perspective and the frames kept.
    reproject: mat4x4<f32>,
    steady: vec4<f32>,
}

@group(0) @binding(0) var first_read: texture_2d<f32>;
@group(0) @binding(1) var second_read: texture_2d<f32>;
@group(0) @binding(2) var smooth_read: sampler;
@group(0) @binding(3) var<uniform> written: Pass;
// What `taa` kept the frame before (`steady.rs`), or the third target one of the
// lens's reads (`focused.rs`); for any other effect the first again.
@group(0) @binding(4) var third_read: texture_2d<f32>;

// The size of the first and second target read, in pixels.
fn one_size() -> vec2<i32> {
    return vec2<i32>(textureDimensions(first_read));
}

fn two_size() -> vec2<i32> {
    return vec2<i32>(textureDimensions(second_read));
}

// The pixel `px` of the first or second target read; one outside is the nearest edge's.
fn one(px: vec2<i32>) -> vec4<f32> {
    return textureLoad(first_read, clamp(px, vec2<i32>(0), one_size() - 1), 0);
}

// `one(px)` as numbers a half float holds: a channel that is not a number is 0, and one
// without end 60000. One such pixel (a light divided by nothing) would reach the whole
// picture with the first blur, and stay for good where a frame is read again the next. By
// its bits: a device may take it that no float is one.
fn one_finite(px: vec2<i32>) -> vec4<f32> {
    let c = one(px);
    let bits = bitcast<vec4<u32>>(c) & vec4<u32>(0x7fffffffu);
    let bright = select(min(c, vec4<f32>(60000.0)), vec4<f32>(60000.0), bits == vec4<u32>(0x7f800000u));
    return select(bright, vec4<f32>(0.0), bits > vec4<u32>(0x7f800000u));
}

fn two(px: vec2<i32>) -> vec4<f32> {
    return textureLoad(second_read, clamp(px, vec2<i32>(0), two_size() - 1), 0);
}

// The pixel of the first or second target read under the written pixel at `at`, for a
// target the size written or a whole multiple of it.
fn under_one(at: vec2<f32>) -> vec2<i32> {
    return vec2<i32>(at) * one_size() / vec2<i32>(written.size);
}

fn under_two(at: vec2<f32>) -> vec2<i32> {
    return vec2<i32>(at) * two_size() / vec2<i32>(written.size);
}

// The first or second target read at `uv`, between its pixels, smoothly.
fn one_soft(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(first_read, smooth_read, uv, 0.0);
}

fn two_soft(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(second_read, smooth_read, uv, 0.0);
}

// The third target read at `uv`, between its pixels, smoothly (see `third_read`).
fn three_soft(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(third_read, smooth_read, uv, 0.0);
}

// The eight numbers a `Pass` gives the pass beside its threshold and strength: `p0` to `p3`,
// then `p4` to `p7`; 0 without one.
fn numbers() -> array<vec4<f32>, 2> {
    return written.more;
}

// What the 3D camera saw (see `Pass.lens`); with no 3D camera, 1 across and up.
fn lens() -> vec4<f32> {
    return written.lens;
}

@vertex
fn cover(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    // (-1, -1), (3, -1), (-1, 3): one triangle over the whole target.
    let x = f32(i32(index & 1u) * 4 - 1);
    let y = f32(i32(index >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn run(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return effect(at.xy, written.size, written.threshold, written.strength);
}
