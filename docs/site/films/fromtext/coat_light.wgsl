// What one light gives the fox: past the edge of its shade, since hairs pass light on, and
// a bright line where a light is behind it. The nose and the eyes shine as anything smooth.
fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let hard = reflected(n, seen, towards, radiance, base, lit_metal, lit_rough) * reach;
    if coat <= 0.0 {
        return hard;
    }
    let round = max((dot(n, towards) + 0.45) / 1.45, 0.0);
    let soft = base * radiance * round * round * mix(0.25, 1.0, reach);
    let behind_it = max(dot(-seen, towards), 0.0);
    let edge = pow(1.0 - clamp(dot(face_normal, seen), 0.0, 1.0), 3.0);
    return mix(hard, soft + (base + 0.06) * radiance * edge * (0.35 + 1.6 * behind_it) * reach, coat);
}
