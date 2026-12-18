// An outline pass's ring (`Work::Outline`, `run/rings.rs`): round what its layers drew,
// an ink line inside a rim, premultiplied, blended over the target written. The target
// read is the layers' alpha alone, drawn into a target `pad` pixels wider on every side
// than the one written, so a shape just past the frame's edge keeps its ring.
//
// `lens()` is (how far the ink reaches, how far the rim reaches, in the written target's
// pixels; the ink's colour and the rim's, 0xRRGGBB as a number), `threshold` the alpha
// below which a shape is too faint to ring, `strength` how much of the ring is drawn.
//
// For each pixel, the most alpha each width away in twelve directions 30 degrees apart,
// read between the four whole pixels round each point by weights in 256ths, eased from
// the threshold to 0.9 (smoothstep): the rim's white by its own, the ink over it by its.
// All of it in whole numbers, rounded where it is said, so every device writes the same
// bytes (as `bloom.rs` says of the bloom's effects).
fn alpha(px: vec2<i32>) -> i32 {
    return i32(clamp(one(px).a, 0.0, 1.0) * 255.0 + 0.5);
}

// The alpha at `p`, in 256ths of a pixel from the read target's corner pixel's centre,
// in 65536ths of a level: never below 0 there, so a shift is the division.
fn between(p: vec2<i32>) -> i32 {
    let low = p >> vec2<u32>(8u);
    let f = p - low * 256;
    let above = alpha(low) * (256 - f.x) + alpha(low + vec2<i32>(1, 0)) * f.x;
    let below = alpha(low + vec2<i32>(0, 1)) * (256 - f.x) + alpha(low + vec2<i32>(1, 1)) * f.x;
    return above * (256 - f.y) + below * f.y;
}

// The most alpha `reach` 256ths of a pixel from `middle` in twelve directions: the cosines
// of 30 and 60 degrees in 65536ths, 56756 and 32768, each step rounded.
fn most(middle: vec2<i32>, reach: i32) -> i32 {
    let a = reach;
    let b = (reach * 56756 + 32768) >> 16u;
    let c = (reach + 1) >> 1u;
    var ways = array<vec2<i32>, 12>(
        vec2<i32>(a, 0), vec2<i32>(b, c), vec2<i32>(c, b), vec2<i32>(0, a),
        vec2<i32>(-c, b), vec2<i32>(-b, c), vec2<i32>(-a, 0), vec2<i32>(-b, -c),
        vec2<i32>(-c, -b), vec2<i32>(0, -a), vec2<i32>(c, -b), vec2<i32>(b, -c),
    );
    var found = 0;
    for (var k = 0; k < 12; k++) {
        found = max(found, between(middle + ways[k]));
    }
    return found;
}

// An alpha in 65536ths of a level eased from `low` to 0.9, both in 256ths of a level, in
// 4096ths: t * t * (3 - 2t).
fn eased(found: i32, cut: i32) -> i32 {
    let high = 58752;
    let low = min(cut, high - 1);
    let v = (found + 128) >> 8u;
    let t = clamp((v - low) * 4096 / (high - low), 0, 4096);
    let square = (t * t + 2048) >> 12u;
    return (square * (12288 - 2 * t) + 2048) >> 12u;
}

fn rgb(packed: f32) -> vec3<i32> {
    let p = i32(packed);
    return vec3<i32>((p >> 16u) & 255, (p >> 8u) & 255, p & 255);
}

fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let numbers = lens();
    let pad = (one_size() - vec2<i32>(size)) / 2;
    // The written pixel's centre in the read target, in 256ths from its first centre.
    let middle = (vec2<i32>(at) + pad) * 256;
    let low = i32(clamp(threshold, 0.0, 1.0) * 65280.0 + 0.5);
    let ink = eased(most(middle, i32(numbers.x * 256.0 + 0.5)), low);
    let rim = eased(most(middle, i32(numbers.y * 256.0 + 0.5)), low);
    // Premultiplied, in levels: the rim, then the ink over it by its ease.
    let rim_colour = vec4<i32>((rgb(numbers.w) * rim + 2048) >> vec3<u32>(12u), (255 * rim + 2048) >> 12u);
    let ink_colour = vec4<i32>(rgb(numbers.z), 255);
    let ring = (rim_colour * (4096 - ink) + ink_colour * ink + 2048) >> vec4<u32>(12u);
    let share = i32(clamp(strength, 0.0, 1.0) * 4096.0 + 0.5);
    return vec4<f32>((ring * share + 2048) >> vec4<u32>(12u)) / 255.0;
}
