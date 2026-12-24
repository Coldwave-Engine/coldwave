// The skater's scarf and the hem of the cloak: the farther from where they are held
// (`corner_uv.x`, 0 to 1), the more the ride moves them. Whole waves in the 24 seconds.
fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let held = corner_uv.x;
    if held <= 0.0 {
        return world;
    }
    let flip = select(1.0, -1.0, world.y < 0.0);
    let wave = 6.2832 * (clock() * 1.25 - held * 1.1);
    return world + vec3<f32>(0.05 * sin(wave * 0.6), flip * 0.13 * sin(wave), 0.06 * sin(wave + 1.0)) * held * thing.x;
}
