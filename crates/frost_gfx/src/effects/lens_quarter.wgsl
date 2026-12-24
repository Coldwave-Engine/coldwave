// The lens (`focused.rs`), second of seven: the half picture (`lens_half`) at half its size
// again, which wide discs are made from. Its spreads stay in pixels of the half picture.
//
// A spark brighter than white that is smaller than one of these pixels counts for less here:
// the looks that make a wide disc are farther apart than it is wide, and it would show as dots.
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let first = vec2<i32>(at) * 2;
    var under: array<vec4<f32>, 4>;
    for (var i = 0; i < 4; i++) {
        let c = one(first + vec2<i32>(i & 1, i >> 1u));
        under[i] = vec4<f32>(c.rgb / (1.0 + max(c.r, max(c.g, c.b))), c.a);
    }
    let mixed = lens_mixed(under);
    return vec4<f32>(mixed.rgb / max(1.0 - max(mixed.r, max(mixed.g, mixed.b)), 0.0001), mixed.a);
}
