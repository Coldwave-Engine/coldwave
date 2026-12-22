// Cloth: held along its top edge (v = 0), freer the further down, pushed along the wind
// where it hangs (`wind_at`, the one wind) with a wave running down it. Its shadow moves
// with it: the sun's pass places its corners by the same function.
//
// `thing.x`: metres its foot moves in a wind of a metre a second. `thing.y`: the wave's part.
fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let free = corner_uv.y * corner_uv.y;
    let wind = wind_at(origin.xz, clock());
    let wave = sin(clock() * 5.0 - corner_uv.y * 7.0 + corner_uv.x * 2.0);
    let push = wind * free * thing.x * (1.0 + thing.y * wave);
    // What it swings out, it comes up by.
    let lift = length(push) * 0.35 * corner_uv.y;
    return world + vec3<f32>(push.x, lift, push.y);
}
