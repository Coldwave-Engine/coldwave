// What the water takes of a light, and what is there without one: the sky, and the far sea,
// given once (the engine asks for the sun's light and for the moon's); and the sun's path,
// where the sun reaches.
fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let under = base * radiance * reach * clamp(dot(n, towards), 0.0, 1.0) * 0.32;
    let sun = dot(towards, view.sun.xyz) < -0.99999;
    return under + select(vec3<f32>(0.0), given + path * reach, sun);
}
