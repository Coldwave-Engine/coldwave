// The first call adds what comes through the glass; every light then shines on its outside.
fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let out = through;
    through = vec3<f32>(0.0);
    return out + reflected(n, seen, towards, radiance, base, 0.0, 0.10) * reach;
}
