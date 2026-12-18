// `ao_blur`: what `ao` gave (the first target read, in sixteen bits, half the distance's
// size each way) softened over 5 by 5 of its pixels weighed 1, 2, 2, 2, 1 each way, under
// which a pattern every 2 or 4 pixels, such as the 4 by 4 square of turns `ao` looks round
// by, sums to nothing. Each pixel around counts less the further its surface is ahead of or
// behind the middle one's (the second target read, the `distance` pass's, at the pixel `ao`
// worked each out for, `2h`): a tenth of `threshold` and a fiftieth of the distance itself
// away it counts nothing, so a thing's shade does not spread onto what is behind it.
fn ao_blur_ahead(px: vec2<i32>) -> f32 {
    let b = vec4<u32>(two(px * 2) * 255.0 + 0.5);
    return bitcast<f32>(b.x | (b.y << 8u) | (b.z << 16u) | (b.w << 24u));
}

// How open `ao` found pixel `px`, from its sixteen bits.
fn ao_blur_open(px: vec2<i32>) -> f32 {
    let b = vec2<u32>(one(px).rg * 255.0 + 0.5);
    return f32((b.x << 8u) | b.y) / 65535.0;
}

fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let middle = vec2<i32>(at);
    let ahead = ao_blur_ahead(middle);
    let apart = max(threshold, 0.0001) * 0.1 + ahead * 0.02;
    let weights = array<f32, 5>(1.0, 2.0, 2.0, 2.0, 1.0);
    var sum = 0.0;
    var counted = 0.0;
    for (var y = 0; y < 5; y++) {
        for (var x = 0; x < 5; x++) {
            let px = middle + vec2<i32>(x - 2, y - 2);
            let alike = max(1.0 - abs(ao_blur_ahead(px) - ahead) / apart, 0.0);
            let weight = weights[x] * weights[y] * alike;
            sum += ao_blur_open(px) * weight;
            counted += weight;
        }
    }
    // The middle pixel always counts whole, so `counted` is 4 or more.
    let shade = sum / counted;
    return vec4<f32>(shade, shade, shade, 1.0);
}
