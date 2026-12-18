// ACES fitted curve (Narkowicz), applied to linear light after exposure.
// Presentation writes sRGB bytes, as every frame target expects. Alpha is coverage.
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let source = one(under_one(at));
    let x = clamp(source.rgb * max(strength, 0.0), vec3<f32>(0.0), vec3<f32>(16.0));
    let mapped = clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
    let srgb = select(1.055 * pow(mapped, vec3<f32>(1.0 / 2.4)) - 0.055, mapped * 12.92, mapped <= vec3<f32>(0.0031308));
    return vec4<f32>(srgb, source.a);
}
