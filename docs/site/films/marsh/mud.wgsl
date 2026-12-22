// The marsh's mud: the scan's own pictures, black and shining where the water has just
// left it, rotted leaves and moss higher up.
fn patch_(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = chance(vec3<f32>(i.x, 7.0, i.y) / 16.0 + 0.01).x;
    let b = chance(vec3<f32>(i.x + 1.0, 7.0, i.y) / 16.0 + 0.01).x;
    let c = chance(vec3<f32>(i.x, 7.0, i.y + 1.0) / 16.0 + 0.01).x;
    let d = chance(vec3<f32>(i.x + 1.0, 7.0, i.y + 1.0) / 16.0 + 0.01).x;
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let ragged = patch_(world.xz * 9.0) * 0.6 + patch_(world.xz * 31.0) * 0.4;
    let soaked = 1.0 - smoothstep(0.015, 0.20, world.y + (ragged - 0.5) * 0.08);
    let green = smoothstep(0.10, 0.34, world.y) * smoothstep(0.45, 0.70, patch_(world.xz * 1.7) * 0.6 + ragged * 0.4);
    var earth = color.rgb * mix(vec3<f32>(0.42, 0.38, 0.34), vec3<f32>(0.17, 0.165, 0.16), soaked);
    earth = mix(earth, vec3<f32>(0.026, 0.034, 0.012) * (0.5 + 1.3 * ragged), green * 0.8);
    lit_rough = mix(mix(lit_rough, 0.92, green), 0.24, soaked * 0.85);
    lit_metal = 0.0;
    return vec4<f32>(earth, color.a);
}
