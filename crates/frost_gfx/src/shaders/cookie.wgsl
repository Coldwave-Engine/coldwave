// Owns cookie; reads shared View/paint as needed. No clock or history.
// The unlifted spot projection, with the picture's top at the cone's +y. RGB is
// decoded to linear light; alpha is coverage. Explicit level permits divergent fragments.
fn cookie(world: vec3<f32>) -> vec3<f32> {
    let clip = view.spot_shadow * vec4<f32>(world, 1.0);
    if clip.w <= 0.0 { return vec3<f32>(0.0); }
    let p = clip.xyz / clip.w;
    if abs(p.x) > 1.0 || abs(p.y) > 1.0 || p.z < 0.0 || p.z > 1.0 {
        return vec3<f32>(0.0);
    }
    let texel = textureSampleLevel(cookie_picture, cookie_sampler, p.xy * vec2<f32>(0.5, -0.5) + 0.5, 0.0);
    return linear(texel.rgb) * texel.a;
}

