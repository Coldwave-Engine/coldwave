// A tree's leaves lit from both sides, and not its trunk: the engine's own light on the side
// that faces it, and what falls on the back coming through, yellower. `[render.materials]
// foliage` is on the part of the models whose material is called that.
fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let front = reflected(n, seen, towards, radiance * reach, base, 0.0, lit_rough);
    let back = max(-dot(n, towards), 0.0);
    return front + base * vec3<f32>(0.42, 0.36, 0.12) * radiance * reach * back;
}
