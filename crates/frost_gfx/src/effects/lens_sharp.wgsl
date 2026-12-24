// The lens (`focused.rs`), last of seven: the picture as the meshes left it where it is in focus,
// and the blurred one where it is not or something before the focus covers it. Reads the meshes'
// target, how far ahead each surface is, and the blur (`lens_blur`) at half the size.
//
// A pixel is out of focus by a whole pixel's spread. At the edge of what is in focus it is a
// little less so, by how many of its four neighbours are in focus: the picture there is already
// a mix of the two (its samples, or a hair thinner than a pixel).
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let px = vec2<i32>(at);
    let sharp = one(px);
    let blurred = three_soft(at / size);
    let own = lens_out(px, size);
    var out = own;
    if own > 0.0 {
        let round = lens_out(px + vec2<i32>(1, 0), size) + lens_out(px - vec2<i32>(1, 0), size)
            + lens_out(px + vec2<i32>(0, 1), size) + lens_out(px - vec2<i32>(0, 1), size);
        out = min(own, 0.5 + 0.125 * round);
    }
    // Under what is before the focus the blur has the sharp picture too, at half its size: it
    // is given whole but where next to nothing covers it.
    let share = max(out, min(4.0 * blurred.a, 1.0));
    if share <= 0.0 {
        return sharp;
    }
    let light = mix(lens_linear(sharp.rgb, !BRIGHT_FLOAT), blurred.rgb, share);
    // Its alpha is what `taa` reads there, as the meshes left it.
    return vec4<f32>(lens_coded(light, !BRIGHT_FLOAT), sharp.a);
}

// How far out of focus pixel `px` is: 0 not at all, 1 by a pixel or more.
fn lens_out(px: vec2<i32>, size: vec2<f32>) -> f32 {
    let there = clamp(px, vec2<i32>(0), vec2<i32>(size) - 1) * two_size() / vec2<i32>(size);
    return clamp(abs(lens_spread(ahead_at(there), size.y)) - 0.5, 0.0, 1.0);
}
