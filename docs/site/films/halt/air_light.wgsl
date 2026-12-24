// The surface is no surface: the first call hands over what `fragment` found.
fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let out = radiance_;
    radiance_ = vec3<f32>(0.0);
    return out;
}
