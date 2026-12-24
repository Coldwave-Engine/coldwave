// A flake is all edges: it passes light on, most of it straight ahead, so one between the
// eye and a lamp shines and one with the lamp behind the eye hardly does.
fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let g = 0.42;
    let c = dot(seen, towards);
    let on = (1.0 - g * g) / pow(1.0 + g * g + 2.0 * g * c, 1.5);
    let own = through;
    through = vec3<f32>(0.0);
    return own + base * radiance * reach * (0.13 + 0.07 * on);
}
