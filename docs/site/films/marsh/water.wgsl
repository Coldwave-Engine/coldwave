// Still black water. Its colour is what little light comes back out of it; the rest is what
// it mirrors (`[render] ssr`, and the sky's), bent by slow, low swells that die out in the
// lee of the reeds, with a skin of dust and pollen here and there that dulls it.
//
// `Material`: p0 the swell's height, p1 how fast it goes, p2 how much skin lies on it; a ring
// that spreads where something stirred it: p3 and p4 its middle (x, z), p5 how far out it is,
// p6 how steep. director.luau sets these when the heron pushes off its pile.
fn cell(p: vec2<f32>, k: f32) -> f32 {
    return chance(vec3<f32>(p.x, k, p.y) / 16.0 + 0.01).x;
}

fn smooth_noise(p: vec2<f32>, k: f32) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(cell(i, k), cell(i + vec2<f32>(1.0, 0.0), k), u.x), mix(cell(i + vec2<f32>(0.0, 1.0), k), cell(i + vec2<f32>(1.0, 1.0), k), u.x), u.y);
}

fn swell(at: vec2<f32>, t: f32) -> f32 {
    let a = smooth_noise(at * 0.85 + vec2<f32>(0.11, 0.07) * t, 1.0);
    let b = smooth_noise(at * mat2x2<f32>(1.6, 1.2, -1.2, 1.6) + vec2<f32>(-0.13, 0.10) * t, 5.0);
    let c = smooth_noise(at * mat2x2<f32>(4.4, -2.1, 2.1, 4.4) + vec2<f32>(0.21, 0.24) * t, 9.0);
    return a * 1.0 + b * 0.34 + c * 0.09;
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let t = clock() * p[0].y;
    let e = 0.03;
    let here = world.xz;
    let calm = mix(0.35, 1.0, smooth_noise(here * 0.23 + 4.0, 13.0));
    let h = swell(here, t);
    let slope = vec2<f32>(swell(here + vec2<f32>(e, 0.0), t) - h, swell(here + vec2<f32>(0.0, e), t) - h) / e;
    var bent = slope * p[0].x * calm;
    if p[1].z > 0.0 {
        let out = here - vec2<f32>(p[0].w, p[1].x);
        let far = max(length(out), 0.02);
        let behind = p[1].y - far;
        let train = select(exp(-behind * 2.6), exp(behind * 14.0), behind < 0.0);
        bent += out / far * p[1].z * sin(behind * 34.0) * train * smoothstep(0.03, 0.10, far);
    }
    lit_normal = normalize(vec3<f32>(-bent.x, 1.0, -bent.y));

    // The skin: long pale streaks and specks, drawn out by whatever drift there is.
    let drift = here + 0.55 * vec2<f32>(smooth_noise(here * 0.5, 21.0), smooth_noise(here * 0.5 + 9.0, 23.0));
    let streak = smooth_noise(drift * vec2<f32>(0.55, 1.7), 17.0) * 0.6 + smooth_noise(drift * vec2<f32>(1.9, 4.6), 19.0) * 0.4;
    let speck = smooth_noise(here * 46.0, 27.0) * 0.55 + smooth_noise(here * 19.0, 29.0) * 0.45;
    let skin = p[0].z * smoothstep(0.52, 0.80, streak) * smoothstep(0.42, 0.75, speck);
    lit_rough = mix(0.045, 0.55, skin);
    lit_metal = 0.0;
    return vec4<f32>(mix(vec3<f32>(0.0060, 0.0072, 0.0064), vec3<f32>(0.060, 0.058, 0.044), skin), 1.0);
}
