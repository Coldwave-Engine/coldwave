// A dissolve over a noise picture: a pixel whose noise is below `p0` (0 to 1) is gone,
// and one within a sixteenth above it burns in the colour `p1`, `p2`, `p3`. The noise is
// read whole, a texel for each sixteenth of the quad, so every device reads the same.
fn fragment(uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let noise = textureLoad(picture_0, vec2<i32>(uv * 16.0), 0).r;
    if noise < p[0].x {
        return vec4<f32>(0.0);
    }
    let burning = noise < p[0].x + 0.0625 && p[0].x > 0.0;
    return vec4<f32>(select(color.rgb, p[0].yzw, burning), color.a);
}
