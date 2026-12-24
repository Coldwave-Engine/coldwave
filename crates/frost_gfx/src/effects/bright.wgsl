// `bright`: what is brighter than `threshold`, as much brighter as it is, averaged over
// the pixels of the target read that each written pixel covers (up to 4 by 4).
//
// Between 8-bit targets (WHOLE_LEVELS) it counts in levels, 0 to 255, in whole numbers, so
// every device writes the same bytes (`bloom.rs` is this on the CPU, and says why):
// whole pixels are read and rounded to their level, the threshold is made whole by a
// power of two, the sum and its one rounding are `i32`, and the level is written as
// `k / 255`.
fn levels(colour: vec4<f32>) -> vec4<i32> {
    return vec4<i32>(clamp(colour, vec4<f32>(0.0), vec4<f32>(1.0)) * 255.0 + 0.5);
}

fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let block = clamp(one_size() / vec2<i32>(size), vec2<i32>(1), vec2<i32>(4));
    let corner = under_one(at);
    if WHOLE_LEVELS {
        // The threshold in 65536ths, and a level in 65536ths of a 255th: 16 pixels of
        // 255 * 65536 are 267,386,880 at most.
        let cut = i32(clamp(threshold, 0.0, 1.0) * 65536.0 + 0.5);
        var over = vec3<i32>(0);
        for (var y = 0; y < block.y; y++) {
            for (var x = 0; x < block.x; x++) {
                let level = levels(one(corner + vec2<i32>(x, y))).rgb;
                over += max(level * 65536 - vec3<i32>(cut * 255), vec3<i32>(0));
            }
        }
        // As bright above the threshold as it leaves room for, averaged, to the nearest level.
        let room = max(block.x * block.y * (65536 - cut), 1);
        return vec4<f32>(vec3<f32>((over + vec3<i32>(room / 2)) / room) / 255.0, 1.0);
    }
    var sum = vec3<f32>(0.0);
    for (var y = 0; y < block.y; y++) {
        for (var x = 0; x < block.x; x++) {
            let colour = one_finite(corner + vec2<i32>(x, y)).rgb;
            sum += max(colour - vec3<f32>(threshold), vec3<f32>(0.0));
        }
    }
    // Float targets keep radiance, with no finite upper end to normalize against.
    // The floor also keeps a script-tuned legacy threshold finite at one.
    let range = select(max(1.0 - threshold, 0.000001), 1.0, BRIGHT_FLOAT);
    let glow = sum / (f32(block.x * block.y) * range);
    return vec4<f32>(glow, 1.0);
}
