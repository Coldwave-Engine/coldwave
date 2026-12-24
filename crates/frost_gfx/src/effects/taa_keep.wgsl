// `taa_keep`: what `taa` wrote, kept for the next frame with how far ahead each pixel's
// surface is in alpha (from the motion a `distance` pass writes, the second target: at most
// 60000 metres, which a half float holds; the sky's too); `taa` finds there whether a surface
// is the one it was. A thing's that moved by itself is kept as less than -2: -2 less how far.
// Where see-through things covered the pixel (the alpha of the frame `taa` read, the third
// target, below 1) it keeps -1 / (1 + how far) instead, from -1 to 0: what they left is not that
// surface, so the next frame holds none of it past the colours round it (a spark's path leaves
// no trail), and `ssr` still finds there what stands behind them (`ssr_ahead`). Fur is its own
// surface (its motion's `z` is below 0) and kept as one.
// The runner runs it into a target of its own after `taa` (`run/steady.rs`); no graph names it.
fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {
    let px = vec2<i32>(at);
    let motion = two(under_two(at));
    let ahead = select(select(motion.w, -2.0 + motion.w, motion.w < 0.0), 60000.0, motion.w == 0.0);
    let covered = textureLoad(third_read, px, 0).a < 0.999 && motion.z >= 0.0;
    let far = select(abs(motion.w), 60000.0, motion.w == 0.0);
    return vec4<f32>(one(px).rgb, select(ahead, -1.0 / (1.0 + far), covered));
}
