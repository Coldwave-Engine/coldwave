// What hangs or stands thin moves a little with the air off the sea: `uv2.y` says how far, in
// metres.
fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let t = clock();
    let slow = sin(t * 0.85 + world.x * 0.9 + world.y * 0.6 + world.z * 0.7);
    let quick = sin(t * 1.9 + world.x * 2.7 + world.z * 3.3 + uv2.x * 6.28);
    return world + vec3<f32>(slow * 0.6 + quick * 0.35, quick * 0.12, 0.45 * slow - quick * 0.4) * uv2.y;
}
