// `copy`: what the target read holds, pixel for pixel.
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    return one(under_one(at));
}
