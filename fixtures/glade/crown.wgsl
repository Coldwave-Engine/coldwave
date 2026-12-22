// A crown of leaf cards lit as the ball of leaves it is, not as its cards: each point's
// normal is bent from its card's own toward the way out of the crown's middle, so the
// crown has a lit side and a shaded one and its cards do not flicker light and dark.
//
// `thing` (a Mesh's p0..p3, a scatter kind's `p`): how far above where it stands the
// crown's middle is (in the model's metres times its size), how far the normal is bent (0
// the card's own, 1 the ball's), how far its top bends in the wind (`leaves_sway.wgsl`),
// how much light comes through a leaf (`leaves_light.wgsl`).
fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let out = normalize(world - origin - vec3<f32>(0.0, thing.x, 0.0));
    lit_normal = normalize(mix(normal, out, thing.y));
    return vec4<f32>(color.rgb * uv2.y, color.a);
}
