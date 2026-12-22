// A waterfall's sheet: its part's picture read twice, running down at two speeds (red how
// white the water is, alpha how much of it there is), thin at its sides, foam at its foot.
//
// `thing.x`: how fast it falls, pictures a second. `thing.y`: where its foot's foam starts (v).
fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let fallen = clock() * thing.x;
    let slow = textureSample(base_picture, paint_sampler, vec2<f32>(uv.x, uv.y * 0.6 - fallen));
    let fast = textureSample(base_picture, paint_sampler, vec2<f32>(uv.x * 2.3 + 0.31, uv.y * 0.9 - fallen * 1.7));
    let foot = smoothstep(thing.y, 1.0, uv.y);
    let white = clamp(slow.r * 0.8 + fast.r * 0.5 + foot, 0.0, 1.0);
    let sides = smoothstep(0.0, 0.18, uv.x) * (1.0 - smoothstep(0.82, 1.0, uv.x));
    lit_rough = 0.25;
    let water = linear(corner_color.rgb);
    return vec4<f32>(mix(water, vec3<f32>(0.95), white), clamp(slow.a * fast.a + foot, 0.0, 1.0) * sides * color.a);
}
