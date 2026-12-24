// How a leaf takes a light: from its own side as any thing, and from behind it glows, a
// brighter, yellower green, the more so the nearer one looks towards the light.
fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let front = reflected(n, seen, towards, radiance * reach, base, lit_metal, lit_rough);
    let behind_ = clamp(0.15 - dot(n, towards) * 0.85, 0.0, 1.0);
    let ahead = pow(clamp(dot(-seen, towards), 0.0, 1.0), 5.0);
    let through = base * vec3<f32>(1.55, 1.45, 0.45) * radiance * reach * behind_ * (0.34 + 0.55 * ahead);
    return front + through * leafy;
}
