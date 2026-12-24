// The last pass, after the curve: a touch of sharpness back, which averaging many moments
// takes (`threshold`: how much), and noise of `strength` levels of 255, so that the mist's
// slow gradients show no bands. The same pattern the engine's reflections use.
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let c = one(under_one(at));
    let round_ = one(under_one(at + vec2<f32>(1.0, 0.0))).rgb + one(under_one(at - vec2<f32>(1.0, 0.0))).rgb
        + one(under_one(at + vec2<f32>(0.0, 1.0))).rgb + one(under_one(at - vec2<f32>(0.0, 1.0))).rgb;
    let sharp = c.rgb + clamp((c.rgb - round_ * 0.25) * threshold, vec3<f32>(-0.06), vec3<f32>(0.06));
    let n = fract(52.9829189 * fract(dot(floor(at), vec2<f32>(0.06711056, 0.00583715))));
    return vec4<f32>(sharp + (n - 0.5) * strength / 255.0, c.a);
}
