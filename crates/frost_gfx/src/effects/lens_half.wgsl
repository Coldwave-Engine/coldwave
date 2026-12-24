// The lens (`focused.rs`), first of seven: the picture at half its size, in linear light, and in
// alpha how far each pixel spreads (`lens_spread`), in pixels of this target. Reads the meshes'
// target and how far ahead each surface is; `threshold` 1 says the first holds encoded colour.
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let first = vec2<i32>(at) * 2;
    let tall = f32(one_size().y);
    var under: array<vec4<f32>, 4>;
    for (var i = 0; i < 4; i++) {
        let px = min(first + vec2<i32>(i & 1, i >> 1u), one_size() - 1);
        let spread = 0.5 * lens_spread(ahead_at(px * two_size() / one_size()), tall);
        under[i] = vec4<f32>(lens_linear(one(px).rgb, threshold > 0.5), spread);
    }
    return lens_mixed(under);
}
