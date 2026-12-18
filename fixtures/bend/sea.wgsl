// Bands across the floor that run towards the viewer: p[0].x is how far they have come,
// p[0].y the distance from one bright band to the next.
fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let band = 0.5 + 0.5 * cos(6.2831853 * (world.z - p[0].x) / p[0].y);
    return vec4<f32>(mix(vec3<f32>(0.06, 0.1, 0.33), vec3<f32>(0.82, 0.84, 1.0), band), 1.0);
}
