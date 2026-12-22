// Banks of mist over the water: upright sheets, each a drift of noise that is thickest at
// the water and gone at its own edges, and that fades out before whatever it would cut
// through (`behind`). The Sky's fog is even; this is what makes the air uneven.
//
// `Material`: p0 how fast it drifts (metres a second), p1 how high it reaches (metres),
// p2 how thick it is at most (0 to 1).
fn cloud_cell(p: vec2<f32>, k: f32) -> f32 {
    return chance(vec3<f32>(p.x, k, p.y) / 16.0 + 0.01).x;
}

fn cloud(p: vec2<f32>, k: f32) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(cloud_cell(i, k), cloud_cell(i + vec2<f32>(1.0, 0.0), k), u.x), mix(cloud_cell(i + vec2<f32>(0.0, 1.0), k), cloud_cell(i + vec2<f32>(1.0, 1.0), k), u.x), u.y);
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let own = floor(chance(origin).x * 64.0);
    let run = clock() * p[0].x * (0.7 + 0.6 * chance(origin).y);
    let at = vec2<f32>(world.x + world.z * 0.35 - run, world.y);
    let slow = cloud(at * vec2<f32>(0.16, 0.55), own);
    let curl = cloud(at * vec2<f32>(0.42, 1.25) + vec2<f32>(run * 0.25, slow * 1.6), own + 3.0);
    let wisp = cloud(at * vec2<f32>(1.15, 3.1) + vec2<f32>(run * 0.5, curl * 2.2), own + 7.0);
    let body = smoothstep(0.34, 0.86, slow * 0.52 + curl * 0.33 + wisp * 0.15);
    let top = p[0].y * (0.55 + 0.9 * slow);
    let low = 1.0 - smoothstep(0.0, top, world.y);
    let sides = smoothstep(0.0, 0.22, uv.x) * smoothstep(1.0, 0.78, uv.x);
    lit_rough = 1.0;
    lit_metal = 1.0;
    let clear = smoothstep(0.0, 1.3, behind(world)) * smoothstep(-0.01, 0.10, world.y);
    return vec4<f32>(0.0, 0.0, 0.0, p[0].z * body * low * low * sides * clear);
}
