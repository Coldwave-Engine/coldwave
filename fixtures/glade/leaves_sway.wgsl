// Leaves in the wind: a bush's top leans with the one Wind in its own time (`chance(origin)`),
// each card fluttering by its rank (the model's second uvs). `thing.z`: metres its top
// bends a metre up in a wind of a metre a second.
fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let lot = chance(origin);
    let high = max(world.y - origin.y, 0.0);
    let wind = wind_at(origin.xz, clock() + lot.z * 4.0);
    // Each card flutters by its own rank (the model's second uvs).
    let flutter = sin(clock() * 6.0 + uv2.x * 40.0 + lot.w * 6.0) * 0.15 + 1.0;
    let lean = wind * high * high * thing.z * flutter;
    return world + vec3<f32>(lean.x, 0.0, lean.y);
}
