// The stag's coat: rough hair, the grain of it along the body, wet and dark where the water
// has been. `uv`: along and up its body.
fn tuft(at: vec2<f32>) -> f32 {
    return chance(vec3<f32>(at.x, 3.0, at.y) / 16.0 + 0.01).x;
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    // Locks that lie along it, each fading into the next.
    let at = uv * vec2<f32>(34.0, 170.0);
    let i = floor(at);
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), at - i);
    let lock = mix(mix(tuft(i), tuft(i + vec2<f32>(1.0, 0.0)), f.x), mix(tuft(i + vec2<f32>(0.0, 1.0)), tuft(i + 1.0), f.x), f.y);
    let wet = 1.0 - smoothstep(0.02, 0.24, world.y);
    lit_rough = mix(0.9, 0.35, wet);
    lit_metal = 0.0;
    return vec4<f32>(linear(corner_color.rgb) * p[0].x * mix(0.80, 1.20, lock) * mix(1.0, 0.4, wet), 1.0);
}
