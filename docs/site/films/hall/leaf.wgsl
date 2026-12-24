// A leaf: its tint is its own (the model's), darker at its foot, with pale veins that go out
// from the stalk; old ones spotted. `uv`: across and along the leaf; `uv2.x`: a number of its
// own, under 1 ivy, under 2 a blade, over 2 a stem.
var<private> leafy: f32;

fn vein(at: vec2<f32>, way: vec2<f32>) -> f32 {
    let along = max(dot(at, way), 0.0);
    return length(at - way * along);
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let own = fract(uv2.x);
    let kind = floor(uv2.x);
    var tint = linear(corner_color.rgb);
    let wide = max(fwidth(uv.x) + fwidth(uv.y), 0.0001);
    if kind < 0.5 {
        let at = vec2<f32>(abs(uv.x), uv.y - 0.03);
        let d = min(min(at.x, vein(at, vec2<f32>(0.94, 0.34))), min(vein(at, vec2<f32>(0.53, 0.848)), vein(at, vec2<f32>(0.90, -0.43))));
        let line = (1.0 - smoothstep(0.008, 0.022 + wide, d)) * clamp(0.05 / wide, 0.0, 1.0);
        tint = mix(tint, tint * 1.7 + vec3<f32>(0.030, 0.034, 0.018), line * 0.7);
    } else if kind < 1.5 {
        tint *= 1.0 + 0.35 * (1.0 - smoothstep(0.02, 0.10 + wide, abs(uv.x)));
    }
    // Damp gathers in the shade under the old leaves.
    let low = smoothstep(0.0, 0.5, world.y);
    leafy = select(1.0, 0.0, kind > 1.5);
    lit_rough = mix(0.62, 0.34, own * leafy);
    lit_metal = 0.0;
    return vec4<f32>(tint * mix(0.6, 1.0, low), 1.0);
}
