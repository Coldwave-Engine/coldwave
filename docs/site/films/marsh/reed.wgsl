// The colour of reeds and sedge: no two clumps the same, each wet at its foot.
fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let own = chance(origin);
    let tone = mix(vec3<f32>(1.00, 1.06, 0.96), vec3<f32>(1.42, 1.28, 1.05), own.x) * mix(0.70, 1.20, own.y);
    // Wet at the foot, where the mist has run down it.
    let foot = 1.0 - smoothstep(0.0, 0.45, world.y);
    lit_rough = mix(lit_rough, 0.40, 0.5 + 0.5 * foot);
    return vec4<f32>(color.rgb * tone * mix(1.0, 0.45, foot), color.a);
}
