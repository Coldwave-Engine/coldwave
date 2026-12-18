// The sea's swell: three long waves and a chop, from the clock a script writes (p[0].x).
fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let t = p[0].x;
    let near = clamp(1.0 - length(world.xz - vec2<f32>(0.0, 0.0)) / 400.0, 0.0, 1.0);
    var y = 0.0;
    y += sin(world.x * 0.11 + world.z * 0.05 + t * 0.9) * 0.35;
    y += sin(world.x * -0.07 + world.z * 0.13 + t * 1.3) * 0.25;
    y += sin(world.x * 0.31 + world.z * 0.23 + t * 2.1) * 0.08;
    return vec3<f32>(world.x, world.y + y * near, world.z);
}
