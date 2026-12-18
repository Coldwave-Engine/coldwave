// A pane's cover is this function's alpha: `thing.x` at its foot, clearer towards its top.
fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let clear = clamp(world.y / 3.0, 0.0, 1.0);
    return vec4<f32>(color.rgb, thing.x * (1.0 - 0.6 * clear));
}
