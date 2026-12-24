// The last pass: noise of `strength` levels of 255 in cells as large as a pixel of the
// picture 1280 wide, so that it is still there when the frame is made smaller, and the dark
// sky's slow gradients show no bands. It stands still, so a film spends nothing on it.
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let c = one(under_one(at));
    let cell = floor(at / max(size.x / 1280.0, 1.0));
    let n = fract(52.9829189 * fract(dot(cell, vec2<f32>(0.06711056, 0.00583715))));
    return vec4<f32>(c.rgb + (n - 0.5) * strength / 255.0, 1.0);
}
