// Reeds and sedge lean with the `Wind`, more the higher up, and shiver each on its own.
fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let up = max(world.y - origin.y, 0.0);
    let own = chance(origin);
    let t = clock();
    let blow = wind_at(world.xz, t);
    let bend = up * up * 0.018;
    let shiver = sin(t * (1.7 + own.x) + world.x * 5.0 + own.y * 6.28) * 0.5 + sin(t * (3.1 + own.z) + world.z * 9.0) * 0.25;
    return world + vec3<f32>(blow.x * bend + shiver * up * 0.0045, 0.0, blow.y * bend + shiver * up * 0.0035);
}
