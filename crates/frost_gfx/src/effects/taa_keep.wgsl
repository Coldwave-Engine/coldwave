// `taa_keep`: what `taa` wrote, kept for the next frame with how far ahead each pixel's
// surface is (a `distance` pass's four bytes, the second target) in alpha, held to 60000
// metres, which a half float holds; `taa` finds there whether a surface is the one it was.
// Where see-through things covered the pixel (the alpha of the frame `taa` read, the third
// target, below 1) it keeps -1 instead: what they left is not that surface, so the next
// frame holds none of it past the colours round it (a spark's path leaves no trail).
// The runner runs it into a target of its own after `taa` (`run/steady.rs`); no graph names it.
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let px = vec2<i32>(at);
    let b = vec4<u32>(two(under_two(at)) * 255.0 + 0.5);
    let ahead = bitcast<f32>(b.x | (b.y << 8u) | (b.z << 16u) | (b.w << 24u));
    let covered = textureLoad(third_read, px, 0).a < 0.999;
    return vec4<f32>(one(px).rgb, select(min(ahead, 60000.0), -1.0, covered));
}
