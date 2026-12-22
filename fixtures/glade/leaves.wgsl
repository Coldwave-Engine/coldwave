// Leaves: cards of a masked picture, lit from both sides. Each bush is its own by where it
// stands (`chance(origin)`): warmer or cooler, brighter or darker.
//
// `thing` (a Mesh's p0..p3, a scatter kind's `p`): how far its hue spreads, how far its
// brightness, how far its top bends in the wind (metres at a metre a second, a metre up),
// how much light comes through a leaf.
fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let lot = chance(origin);
    let warm = (lot.x - 0.5) * thing.x;
    let bright = (1.0 + (lot.y - 0.5) * thing.y) * uv2.y;
    return vec4<f32>(color.rgb * vec3<f32>(1.0 + warm, 1.0, 1.0 - warm) * bright, color.a);
}
