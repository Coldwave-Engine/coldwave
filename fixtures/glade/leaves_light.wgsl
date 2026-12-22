// A leaf lit from both sides: the engine's own light on the side that faces it, and what
// falls on its back coming through, tinted by the leaf. `thing.w`: how much comes through.
fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let front = reflected(n, seen, towards, radiance * reach, base, 0.0, lit_rough);
    // What falls on the back: most looking at the light through the leaf.
    let back = max(-dot(n, towards), 0.0) * (0.4 + 0.6 * max(-dot(seen, towards), 0.0));
    return front + base * vec3<f32>(1.1, 1.0, 0.5) * radiance * reach * back * thing.w;
}
