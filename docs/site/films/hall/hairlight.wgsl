// How a coat takes a light: soft on its own side; and with the light behind it, a bright rim
// where the hair at its outline lets it through.
fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let soft = clamp((dot(n, towards) + 0.25) / 1.25, 0.0, 1.0);
    let edge = pow(1.0 - clamp(abs(dot(n, seen)), 0.0, 1.0), 2.5);
    let ahead = clamp(dot(-seen, towards), 0.0, 1.0);
    return base * radiance * reach * (0.32 * soft + p[0].y * edge * (0.15 + ahead * ahead) * clamp(dot(n, towards) + 0.75, 0.0, 1.0));
}
