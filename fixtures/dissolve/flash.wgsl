// A hit flash: the sprite's shape in one colour while `p0` is above a half, its colour
// `p1`, `p2`, `p3`; as it was otherwise.
fn fragment(uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let flashed = select(color.rgb, p[0].yzw, p[0].x > 0.5);
    return vec4<f32>(flashed, color.a);
}
