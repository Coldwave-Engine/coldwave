// Sways a thing's top sideways by a cubic in its height, with no transcendental: p[0].x
// and p[0].y are the sway's two coefficients, worked out by the script each step.
fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let h = max(world.y, 0.0);
    return world + vec3<f32>((p[0].x + p[0].y * h) * h * h, 0.0, 0.0);
}
