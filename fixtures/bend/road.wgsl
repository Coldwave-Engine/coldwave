// The road ahead bends off to one side: a curve that grows with the distance ahead,
// squared, and a slow snake, faded in over the first 60 units. p[0].x is how far the road
// has come, p[0].y the curve, p[0].z the snake's size.
fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let ahead = max(-world.z, 0.0);
    let fade = smoothstep(0.0, 1.0, ahead / 60.0);
    let side = p[0].y * ahead * ahead + p[0].z * sin((p[0].x + ahead) * 0.05) * fade;
    return world + vec3<f32>(side, 0.0, 0.0);
}
