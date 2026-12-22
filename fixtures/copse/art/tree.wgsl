// A tree in the wind: it leans with the one Wind by its height above its root, in its own
// time (`chance(origin)`), no point farther than a metre: the `reach` its material says.
fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let lot = chance(origin);
    let high = max(world.y - origin.y, 0.0);
    let wind = wind_at(origin.xz, clock() + lot.z * 4.0);
    let lean = clamp(wind * high * high * 0.002, vec2<f32>(-0.7), vec2<f32>(0.7));
    return world + vec3<f32>(lean.x, 0.0, lean.y);
}
