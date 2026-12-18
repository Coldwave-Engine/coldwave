// A bloom in whole numbers: every step counts in levels (0 to 255), so it gives the same
// bytes natively and in both web builds, where `[render] bloom`'s blur between pixels may
// round a level apart. Four passes run it (see game.toml), told apart by `threshold`:
//   0 to 1  keep what is brighter than `threshold`, a quarter of the frame each way
//   -1, -2  soften that across, then down (weights 1 8 28 56 70 56 28 8 1, of 256)
//   -3      spread it back over the frame and add it `strength` times
fn level(colour: vec4<f32>) -> vec3<i32> {
    return vec3<i32>(colour.rgb * 255.0 + 0.5);
}

fn written_level(sum: vec3<i32>) -> vec4<f32> {
    return vec4<f32>(vec3<f32>(clamp(sum, vec3<i32>(0), vec3<i32>(255))) / 255.0, 1.0);
}

fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let px = vec2<i32>(at);
    if threshold >= 0.0 {
        let cut = i32(threshold * 255.0 + 0.5);
        var sum = vec3<i32>(0);
        for (var y = 0; y < 4; y++) {
            for (var x = 0; x < 4; x++) {
                sum += max(level(one(px * 4 + vec2<i32>(x, y))) - vec3<i32>(cut), vec3<i32>(0));
            }
        }
        // As bright above the cut as the cut leaves room for, averaged over the 16.
        return written_level((sum * 255 / (255 - cut) + 8) / 16);
    }
    if threshold > -2.5 {
        let weights = array<i32, 9>(1, 8, 28, 56, 70, 56, 28, 8, 1);
        let way = select(vec2<i32>(0, 1), vec2<i32>(1, 0), threshold > -1.5);
        var sum = vec3<i32>(0);
        for (var k = 0; k < 9; k++) {
            sum += level(one(px + way * (k - 4))) * weights[k];
        }
        return written_level((sum + 128) / 256);
    }
    // Each frame pixel's centre falls 1, 3, 5 or 7 eighths of the way between two of the
    // quarter's pixels; those are its weights, so the spread is exact too.
    let base = one(px);
    let p = px * 2 - 3;
    let low = vec2<i32>(floor(vec2<f32>(p) / 8.0));
    let f = p - low * 8;
    let a = level(two(low)) * (8 - f.x) + level(two(low + vec2<i32>(1, 0))) * f.x;
    let b = level(two(low + vec2<i32>(0, 1))) * (8 - f.x) + level(two(low + vec2<i32>(1, 1))) * f.x;
    let glow = (a * (8 - f.y) + b * f.y + 32) / 64;
    let added = level(base) + glow * i32(strength + 0.5);
    return vec4<f32>(written_level(added).rgb, base.a);
}
