// Every other row of the picture darker by `strength` (0 none, 1 black), the dark rows
// moved down by `threshold` whole rows: an old screen's lines.
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let px = under_one(at);
    let colour = one(px);
    let dark = (px.y + i32(threshold)) % 2 == 0;
    let by = select(1.0, 1.0 - strength, dark);
    return vec4<f32>(colour.rgb * by, colour.a);
}
