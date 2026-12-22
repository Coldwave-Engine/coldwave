// The set's ground: the scan's own pictures (art/ground.glb), darker and smoother where the
// earth is soaked, and standing water where make.py laid a sheet of it: flat, almost black,
// smooth enough for the picture's own reflections (`[render] ssr`), its rim as ragged as
// the stones it runs between.
//
// `Material`: p0 the water's height, p1 how dark the dry earth is kept, p2 how far over
// the water the earth is soaked (metres). The lantern's foot: p4 and p5 where it stands (x, z),
// p6 its radius, p7 1 once it stands. Neither the sky nor the lantern's own light reaches
// close in under it, so the ground is dark there.
fn speckle(p: vec2<f32>) -> f32 {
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
    let ragged = speckle(world.xz * 14.0) * 0.6 + speckle(world.xz * 37.0) * 0.4;
    // The scan's own light and dark stands in for its height: pale stones stick out.
    let stone = dot(color.rgb, vec3<f32>(0.3333));
    let rise = world.y - p[0].x + (ragged - 0.5) * 0.004 + (stone - 0.18) * 0.02;
    let pool = 1.0 - smoothstep(0.0015, 0.005, rise);
    let soaked = 1.0 - smoothstep(0.0, p[0].z, rise);
    let patches = smoothstep(0.35, 0.75, speckle(world.xz * 0.55) * 0.7 + speckle(world.xz * 2.3) * 0.3);
    let damp = max(soaked, patches * 0.75);
    lit_rough = mix(mix(lit_rough * 0.95, max(lit_rough * 0.6, 0.40), damp), 0.045, pool);
    lit_normal = normalize(mix(mix(lit_normal, normalize(lit_normal + face_normal), damp * 0.5), face_normal, pool));
    lit_metal = 0.0;
    let off = distance(world.xz, p[1].xy) - p[1].z + (ragged - 0.5) * 0.02;
    let under = p[1].w * (1.0 - smoothstep(0.02, 0.13, off));
    lit_rough = mix(lit_rough, 0.95, under * (1.0 - pool));
    let grey = vec3<f32>(dot(color.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)));
    let earth = mix(grey, color.rgb, 0.65) * p[0].y * mix(1.0, 0.45, damp);
    return vec4<f32>(mix(earth, earth * 0.18, pool) * (1.0 - 0.92 * under), color.a);
}
