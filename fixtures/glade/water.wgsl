// Water: a see-through sheet whose colour deepens with the water under it (`behind`), with
// foam where it meets the shore, and waves from its part's normal picture read twice and
// carried by the wind (`wind_at`), which bend what the light and the sky's reflection read.
//
// `thing`: how tall the waves are, how fast the water darkens with depth (a metre),
// how deep the foam reaches (metres), how fast the waves run (of the wind).
fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let run = wind_at(vec2<f32>(0.0), 0.0) * clock() * thing.w;
    let near = textureSample(normal_picture, normal_sampler, world.xz * 0.31 - run).xyz * 2.0 - 1.0;
    let wide = textureSample(normal_picture, normal_sampler, world.zx * 0.13 + run * 0.6 + vec2<f32>(0.37, 0.11)).xyz * 2.0 - 1.0;
    let wave = (near.xy + wide.xy) * thing.x;
    lit_normal = normalize(vec3<f32>(wave.x, 1.0, wave.y));
    lit_rough = 0.06;
    lit_metal = 0.0;
    let deep = behind(world);
    let cover = 1.0 - exp(-deep * thing.y);
    let foam = (1.0 - smoothstep(0.0, max(thing.z, 0.001), deep)) * (0.55 + 0.45 * wide.x);
    let water = mix(color.rgb * 2.4, color.rgb, cover);
    return vec4<f32>(mix(water, vec3<f32>(0.9, 0.94, 0.96), foam), max(cover * color.a, foam));
}
