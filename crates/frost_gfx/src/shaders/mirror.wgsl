// Owns mirror; reads shared View/paint as needed. No clock or history.
// A flat mirror's target (`[render] mirror`, `mirror.rs`), in the module of a pass that reads
// one alone: what the mirrored pass drew there, its alpha 0 where it drew nothing. Group 3,
// where a material's own pictures are bound in the same layout (`stage::Owned`), read through
// the effects' sampler: linear, held to the edges.
@group(3) @binding(0) var mirror_map: texture_2d<f32>;
@group(3) @binding(2) var mirror_sampler: sampler;

// How far from the mirror's plane, in metres, a surface may lie and still be in it.
const PLANE_NEAR: f32 = 0.02;

// What the flat mirror shows a part painted with one of its materials, at `world` facing
// `n`: the light it sends that way (rgb) and how much of the sky's reflection that stands for
// (a); alpha below 0 for a part that does not lie in the plane (within 2 cm, the plane's
// height in `view.clock.z` where `w` is 1) facing up (`n.y` at least 0.7): a material may
// paint a wall too. The part lies in the plane, where the mirrored eye sees what the eye
// sees, so the mirror is read at the place the eye's own matrix puts the pixel, turned left
// for right as it was drawn (`mirror.rs`). A rougher part reads it softer: the middle and
// four reads around it, each the card's mix of four pixels, as far apart as the roughness's
// alpha (its square) times 300 pixels of the mirror, at most 3; under alpha 0.0034
// (roughness 0.06) that is under a pixel of the mirror. Every read is at level 0, so none
// asks how the pixel's neighbours read. The lit pass weighs it by the part's reflection
// (`lights.wgsl`).
fn mirrored(world: vec3<f32>, n: vec3<f32>, rough: f32) -> vec4<f32> {
    if view.clock.w < 0.5 || abs(world.y - view.clock.z) > PLANE_NEAR || n.y < 0.7 {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    let c = view.clip * vec4<f32>(world, 1.0);
    let at = vec2<f32>(0.5 - 0.5 * c.x / c.w, 0.5 - 0.5 * c.y / c.w);
    let pixel = 1.0 / vec2<f32>(textureDimensions(mirror_map));
    let spread = min(rough * rough * 300.0, 3.0) * pixel;
    var shown = textureSampleLevel(mirror_map, mirror_sampler, at, 0.0) * 0.36;
    shown += textureSampleLevel(mirror_map, mirror_sampler, at + vec2<f32>(spread.x, 0.5 * spread.y), 0.0) * 0.16;
    shown += textureSampleLevel(mirror_map, mirror_sampler, at - vec2<f32>(spread.x, 0.5 * spread.y), 0.0) * 0.16;
    shown += textureSampleLevel(mirror_map, mirror_sampler, at + vec2<f32>(-0.5 * spread.x, spread.y), 0.0) * 0.16;
    shown += textureSampleLevel(mirror_map, mirror_sampler, at + vec2<f32>(0.5 * spread.x, -spread.y), 0.0) * 0.16;
    // What an 8-bit pass drew is encoded: its light back in linear terms.
    return vec4<f32>(select(linear(min(shown.rgb, vec3<f32>(1.0))), shown.rgb, HDR), shown.a);
}
