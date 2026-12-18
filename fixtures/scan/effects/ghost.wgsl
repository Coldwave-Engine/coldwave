// The first target read, and over it a copy of the second 6 pixels to the right,
// `strength` as bright, where it is brighter.
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let base = one(under_one(at));
    let ghost = two(under_two(at) - vec2<i32>(6, 0)).rgb * strength;
    return vec4<f32>(max(base.rgb, ghost), base.a);
}
