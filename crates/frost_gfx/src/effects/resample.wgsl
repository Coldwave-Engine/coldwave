// `resample`: what the target read holds, at the size written, read smoothly between its
// pixels. Between targets of one size it is `copy` but for a device's rounding.
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    return one_soft(at / size);
}
