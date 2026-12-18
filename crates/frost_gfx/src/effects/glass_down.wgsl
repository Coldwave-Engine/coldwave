// `glass_down`: what it reads at half the size, each pixel the four by four pixels under
// and round it weighted 1 3 3 1 each way (a tent, 64 in all): the first steps of a
// backdrop's blur (`glass.rs`). In whole levels, rounded once with the 4 by 4 ordered
// pattern, so every device writes the same bytes and a soft slope shows no bands.
fn pattern(at: vec2<f32>) -> i32 {
    let p = vec2<u32>(at) & vec2<u32>(3u);
    let x = p.x ^ p.y;
    return i32(((x & 1u) << 3u) | ((p.y & 1u) << 2u) | (x & 2u) | ((p.y & 2u) >> 1u));
}

fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let corner = vec2<i32>(at) * 2 - vec2<i32>(1);
    let parts = array<i32, 4>(1, 3, 3, 1);
    var total = vec3<i32>(0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let level = vec3<i32>(round(clamp(one(corner + vec2<i32>(x, y)).rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0));
            total += level * (parts[x] * parts[y]);
        }
    }
    return vec4<f32>(vec3<f32>((total + vec3<i32>(pattern(at) * 4 + 2)) >> vec3<u32>(6u)) / 255.0, 1.0);
}
