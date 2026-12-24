// A scanned rock: its own photographs, a little greyer (they were taken in the sun), dark and
// smooth where the water stands and a hand over it, with the same moss as the stones
// (stone.wgsl) where maker/rocks.py put it.
//
// `uv2`: the rock's own number, how much moss. `Material`: p0 how pale, p1 how much of its
// colour is kept, p2 how high the water's dark line stands, p4..p6 the moss's colour.
var<private> mossy: f32;
var<private> mossy_glow: vec3<f32>;

fn rock_noise(at: vec3<f32>, w: vec3<f32>) -> vec3<f32> {
    return textureSample(occlusion_picture, occlusion_sampler, at.zy).rgb * w.x + textureSample(occlusion_picture, occlusion_sampler, at.xz).rgb * w.y
        + textureSample(occlusion_picture, occlusion_sampler, at.xy).rgb * w.z;
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    var w = pow(abs(face_normal), vec3<f32>(5.0));
    w /= w.x + w.y + w.z;
    let near = rock_noise(world * 0.61 + uv2.x * 3.0, w);
    let fine = rock_noise(world * 3.7, w);
    let scan = linear(textureSample(base_picture, paint_sampler, uv).rgb);
    let grey = dot(scan, vec3<f32>(0.2126, 0.7152, 0.0722));
    var stone = mix(vec3<f32>(grey) * vec3<f32>(0.96, 1.0, 1.0), scan, p[0].y) * p[0].x;
    let line = p[0].z * (0.6 + 0.8 * near.r);
    let foot = 1.0 - smoothstep(line * 0.35, line, world.y);
    stone *= mix(vec3<f32>(1.0), vec3<f32>(0.46, 0.50, 0.44), foot);

    let moss = smoothstep(0.30, 0.62, uv2.y + (fine.g - 0.5) * 0.55 + (near.g - 0.5) * 0.25);
    let young = clamp(near.r * 0.8 + fine.g * 0.55 - 0.25, 0.0, 1.0);
    var green = mix(vec3<f32>(0.020, 0.034, 0.008), p[1].xyz, young);
    green = mix(vec3<f32>(0.050, 0.042, 0.016), green, smoothstep(0.35, 0.75, uv2.y)) * (0.45 + 1.1 * fine.g * fine.g);
    mossy = moss;
    mossy_glow = green;
    lit_normal = normalize(mix(lit_normal, face_normal, moss * 0.7) + (fine - 0.5) * 0.75 * moss);
    lit_rough = mix(mix(max(lit_rough, 0.5), 0.95, moss), 0.20 + 0.2 * near.g, foot * (1.0 - moss * 0.7));
    lit_metal = 0.0;
    return vec4<f32>(mix(stone, green, moss), 1.0);
}
