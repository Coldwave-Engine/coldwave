// The far shore: low hills in the dark. A corner's colour is the hill's own (make.py); here
// come the soft shapes of its slopes, spurs that run down from the crest, and the paler look
// it has in the ice. `uv`: the pixel across, and how high up the hill, 0 to 1.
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
    let high = uv.y;
    // Each spur leans, and widens on its way down.
    let lean = uv.x + (1.0 - high) * 26.0 * (cloud(vec2<f32>(uv.x / 70.0, 2.0), 61.0) - 0.5);
    let spur = cloud(vec2<f32>(lean / 17.0, high * 1.3), 63.0) * 0.6 + cloud(vec2<f32>(lean / 6.5, high * 2.2), 65.0) * 0.4;
    let depth = smoothstep(1.0, 0.72, high) * smoothstep(0.0, 0.25, high);
    var c = corner_color.rgb * 255.0 + (spur - 0.5) * depth * vec3<f32>(5.0, 7.0, 9.0);
    if world.y < 0.0 {
        c += vec3<f32>(4.0, 5.0, 6.0);
    }
    lit_rough = 1.0;
    lit_metal = 0.0;
    return vec4<f32>(linear(clamp(c / 255.0, vec3<f32>(0.0), vec3<f32>(1.0))), 1.0);
}
