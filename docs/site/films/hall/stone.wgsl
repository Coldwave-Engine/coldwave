// Old stone: a scan of a lichened rock read from three sides, each stone its own part of it
// (`uv2.x`, a number of its own), darker where water has run and where it stands, with moss
// where maker/stone.py put moss (`uv.y`), which has a thickness of its own there.
//
// `uv`: how far from an edge (0 to 1 over a quarter of a metre), how much moss.
// `uv2`: the stone's own number, how deep in a joint.
// `Material`: p0 how large the scan lies (metres to 1), p1 how wet, p2 how high the water's
// dark line stands, p3 how much of the scan's own relief, p4..p6 the moss's colour, p7 how
// pale the stone is.
// The model's occlusion picture is ours: clouds, tufts, runs (maker/scans.py).
var<private> mossy: f32;
var<private> mossy_glow: vec3<f32>;

fn three_weights(n: vec3<f32>) -> vec3<f32> {
    let w = pow(abs(n), vec3<f32>(5.0));
    return w / (w.x + w.y + w.z);
}

fn stone_noise(at: vec3<f32>, w: vec3<f32>) -> vec3<f32> {
    return textureSample(occlusion_picture, occlusion_sampler, at.zy).rgb * w.x + textureSample(occlusion_picture, occlusion_sampler, at.xz).rgb * w.y
        + textureSample(occlusion_picture, occlusion_sampler, at.xy).rgb * w.z;
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let n = face_normal;
    let w = three_weights(n);
    let own = uv2.x;
    let deep = uv2.y;
    let at = world * p[0].x + vec3<f32>(own * 17.3, own * 9.7, own * 23.1);
    let scan = linear(textureSample(base_picture, paint_sampler, at.zy).rgb) * w.x + linear(textureSample(base_picture, paint_sampler, at.xz).rgb) * w.y
        + linear(textureSample(base_picture, paint_sampler, at.xy).rgb) * w.z;
    let orm = textureSample(surface_picture, surface_sampler, at.zy).rgb * w.x + textureSample(surface_picture, surface_sampler, at.xz).rgb * w.y
        + textureSample(surface_picture, surface_sampler, at.xy).rgb * w.z;
    let bx = (textureSample(normal_picture, normal_sampler, at.zy).xy * 2.0 - 1.0) * p[0].w;
    let by = (textureSample(normal_picture, normal_sampler, at.xz).xy * 2.0 - 1.0) * p[0].w;
    let bz = (textureSample(normal_picture, normal_sampler, at.xy).xy * 2.0 - 1.0) * p[0].w;
    let bump = vec3<f32>(0.0, bx.y, bx.x) * w.x + vec3<f32>(by.x, 0.0, by.y) * w.y + vec3<f32>(bz.x, bz.y, 0.0) * w.z;

    let broad = stone_noise(world * 0.11 + 0.37, w);
    let near = stone_noise(world * 0.61 + own * 3.0, w);
    let fine = stone_noise(world * 3.7, w);

    // Its own colour: some stones warmer, some paler; the scan's lichen on all.
    let warm = mix(vec3<f32>(0.88, 0.95, 1.05), vec3<f32>(1.16, 1.02, 0.84), fract(own * 7.13));
    var stone = scan * warm * linear(corner_color.rgb) * p[1].w;

    // Water has run down the walls: dark, long, softer than anything; darker low down.
    let side = 1.0 - abs(n.y);
    let run = smoothstep(0.52, 0.86, broad.b * 0.62 + near.b * 0.38) * side;
    let line = p[0].z * (0.72 + 0.75 * broad.r);
    let foot = 1.0 - smoothstep(line * 0.30, line, world.y);
    let wet = clamp(p[0].y * (0.35 * run + 0.25 * broad.r) + foot, 0.0, 1.0);
    let grey = dot(stone, vec3<f32>(0.2126, 0.7152, 0.0722));
    stone = mix(vec3<f32>(grey), stone, 1.0 + 0.25 * wet) * mix(1.0, 0.46, wet);
    stone *= mix(vec3<f32>(1.0), vec3<f32>(0.56, 0.62, 0.50), foot * 0.8);
    stone *= mix(1.0, 0.45, run * 0.6);
    // Old dirt in the joints, a paler bruise on an edge.
    stone *= mix(1.0, 0.34, deep * (0.6 + 0.6 * near.r));

    // Moss: in cushions, bright where it is young, brown at its thin rims.
    let moss = smoothstep(0.30, 0.62, uv.y + (fine.g - 0.5) * 0.55 + (near.g - 0.5) * 0.25);
    let young = clamp(near.r * 0.8 + fine.g * 0.55 - 0.25, 0.0, 1.0);
    var green = mix(vec3<f32>(0.020, 0.034, 0.008), p[1].xyz, young);
    green = mix(vec3<f32>(0.050, 0.042, 0.016), green, smoothstep(0.35, 0.75, uv.y)) * (0.45 + 1.1 * fine.g * fine.g);
    mossy = moss;
    mossy_glow = green;

    lit_normal = normalize(n + bump * mix(1.0, 0.25, moss) + (vec3<f32>(fine.r, fine.g, fine.b) - 0.5) * mix(0.10, 0.75, moss));
    lit_rough = mix(clamp(orm.g * 0.95, 0.35, 1.0), 0.95, moss);
    lit_rough = mix(lit_rough, 0.20 + 0.25 * near.g, clamp(foot * 0.9 + run * 0.35 * p[0].y, 0.0, 1.0) * (1.0 - moss * 0.7));
    lit_metal = 0.0;
    return vec4<f32>(mix(stone, green, moss) * mix(1.0, orm.r, 0.7), 1.0);
}
