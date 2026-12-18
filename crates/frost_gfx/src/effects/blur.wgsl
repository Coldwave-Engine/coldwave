// `blur`: the target read softened with a 5 by 5 binomial kernel (1 4 6 4 1 each way).
//
// Between 8-bit targets (WHOLE_LEVELS) it counts in levels, 0 to 255, in whole numbers, so
// every device writes the same bytes (`bloom.rs` is this on the CPU, and says why): 25
// whole pixels by whole weights that sum to 256 (65,280 at most), rounded once.
fn levels(colour: vec4<f32>) -> vec4<i32> {
    return vec4<i32>(clamp(colour, vec4<f32>(0.0), vec4<f32>(1.0)) * 255.0 + 0.5);
}

fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let middle = under_one(at);
    if WHOLE_LEVELS {
        let parts = array<i32, 5>(1, 4, 6, 4, 1);
        var total = vec3<i32>(0);
        for (var y = 0; y < 5; y++) {
            for (var x = 0; x < 5; x++) {
                total += levels(one(middle + vec2<i32>(x - 2, y - 2))).rgb * (parts[x] * parts[y]);
            }
        }
        // A sum that is not below 0, shifted: the division by 256, on every device.
        return vec4<f32>(vec3<f32>((total + vec3<i32>(128)) >> vec3<u32>(8u)) / 255.0, 1.0);
    }
    let weights = array<f32, 5>(1.0, 4.0, 6.0, 4.0, 1.0);
    var sum = vec3<f32>(0.0);
    for (var y = 0; y < 5; y++) {
        var row = vec3<f32>(0.0);
        for (var x = 0; x < 5; x++) {
            row += one(middle + vec2<i32>(x - 2, y - 2)).rgb * weights[x];
        }
        sum += row * weights[y];
    }
    return vec4<f32>(sum / 256.0, 1.0);
}
