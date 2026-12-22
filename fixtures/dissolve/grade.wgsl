// The whole picture graded by a `Pass`'s numbers (`numbers()`): each channel times `p0`,
// `p1`, `p2`, in sixty-fourths, worked in whole levels so every device writes the same.
// Where the effect's own picture (`picture_0`, art/edge.png, a texel for each 16 by 16
// pixels of the frame) is black, the pixel is dimmed to half more: read whole, so every
// device reads the same texel.
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let colour = one(under_one(at));
    let levels = vec3<i32>(colour.rgb * 255.0 + 0.5);
    let by = vec3<i32>(numbers()[0].xyz * 64.0 + 0.5);
    let texel = vec2<i32>(at) * vec2<i32>(textureDimensions(picture_0)) / vec2<i32>(size);
    let half = select(1, 2, textureLoad(picture_0, texel, 0).r < 0.5);
    return vec4<f32>(vec3<f32>(levels * by / 64 / half) / 255.0, colour.a);
}
