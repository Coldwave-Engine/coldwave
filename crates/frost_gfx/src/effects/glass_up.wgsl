// `glass_up`: the first target read (this size), and the second (half of it) brought up to
// it by fixed weights of its four nearest pixels (9, 3, 3 and 1 sixteenths), mixed
// `strength` of the way from the first to the second: the last steps of a backdrop's blur
// (`glass.rs`), where `strength` says how far down the blur reaches. Whole levels, rounded
// once with the 4 by 4 ordered pattern: the same bytes on every device.
fn pattern(at: vec2<f32>) -> i32 {
    let p = vec2<u32>(at) & vec2<u32>(3u);
    let x = p.x ^ p.y;
    return i32(((x & 1u) << 3u) | ((p.y & 1u) << 2u) | (x & 2u) | ((p.y & 2u) >> 1u));
}

fn level(colour: vec4<f32>) -> vec3<i32> {
    return vec3<i32>(round(clamp(colour.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0));
}

fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let p = vec2<i32>(at);
    let base = (p - vec2<i32>(1)) >> vec2<u32>(1u);
    // The weights of the nearer and the further pixel each way: 3 and 1 quarters.
    let even = (p & vec2<i32>(1)) == vec2<i32>(0);
    let across = select(vec2<i32>(3, 1), vec2<i32>(1, 3), even.x);
    let down = select(vec2<i32>(3, 1), vec2<i32>(1, 3), even.y);
    var sum = vec3<i32>(0);
    for (var y = 0; y < 2; y++) {
        for (var x = 0; x < 2; x++) {
            sum += level(two(base + vec2<i32>(x, y))) * (across[x] * down[y]);
        }
    }
    let up = (sum + vec3<i32>(8)) >> vec3<u32>(4u);
    let k = i32(clamp(strength, 0.0, 1.0) * 256.0 + 0.5);
    let mixed = level(one(p)) * (256 - k) + up * k + vec3<i32>(pattern(at) * 16 + 8);
    return vec4<f32>(vec3<f32>(mixed >> vec3<u32>(8u)) / 255.0, 1.0);
}
