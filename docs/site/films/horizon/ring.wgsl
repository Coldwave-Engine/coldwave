// The ring: dark stone rubbed smooth, with one line of light along its outer edge. The shape
// is the model's (2048 pieces round); the line, the hairline at the inner edge and the dark
// of the wall are worked out here, each in pixels from its edge, so they are even all round.
// `uv`: how far round (0 to 1), and pixels in from the outer edge; on the wall, 1000 and
// more. `uv2.x`: pixels out from the inner edge.
fn cell(p: vec2<f32>, k: f32) -> f32 {
    return chance(vec3<f32>(p.x, k, p.y) / 16.0 + 0.01).x;
}

fn cloud(p: vec2<f32>, k: f32) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(cell(i, k), cell(i + vec2<f32>(1.0, 0.0), k), u.x), mix(cell(i + vec2<f32>(0.0, 1.0), k), cell(i + vec2<f32>(1.0, 1.0), k), u.x), u.y);
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    // Lengths in pixels of the picture, from the ring's own middle: the same in the mirror.
    let at = vec2<f32>(world.x, abs(world.y)) * 1000.0 / 64.0;
    let up = clamp((at.y - 20.0) / 240.0, 0.0, 1.0);
    let grain = cloud(at * 0.9, 71.0) * 0.4 + cloud(at * 0.21, 73.0) * 0.35 + cloud(at * 0.055, 75.0) * 0.25 - 0.5;
    var c = mix(vec3<f32>(18.0, 23.0, 39.0), vec3<f32>(22.6, 30.6, 50.6), smoothstep(0.0, 0.95, up)) + grain * vec3<f32>(3.4, 3.8, 4.6);
    if uv.y > 900.0 {
        // The wall of the opening, turned from the moon.
        c = vec3<f32>(7.0, 18.0, 41.0) + grain * vec3<f32>(3.0, 3.6, 5.0);
    } else {
        let near = uv2.x;
        c = mix(vec3<f32>(29.0, 36.0, 56.0), c, 1.0 - exp(-near / 5.0) * smoothstep(-0.4, 1.0, near) * 0.85);
        let soft = max(fwidth(uv.y), 0.02);
        let line = clamp((3.80 - uv.y) / soft + 0.5, 0.0, 1.0);
        let round = 1.0 - 0.10 * abs(uv.y - 2.1) / 2.1;
        c = mix(c, vec3<f32>(198.0, 211.0, 227.0) * round, line);
    }
    lit_rough = 1.0;
    lit_metal = 0.0;
    return vec4<f32>(linear(c / 255.0), 1.0);
}
