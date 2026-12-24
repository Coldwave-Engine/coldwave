// The standing stones: dark weathered rock at night. The model carries the stone's real
// shape, chips and all; this gives it a surface finer than the model's points and works out
// its light: a little from the sky, more from above, and the moon's, which comes past the
// ring and catches the edges that face it.
//
// `corner_color`: r how proud or sunk the surface is there (0.5: neither), g how sharp an
// edge it is. `thing`: x how much of the moon's light the stone gets, y how pale the rock is.
fn cell(p: vec3<f32>) -> f32 {
    return chance(p / 16.0 + 0.01).x;
}

fn rock(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let e = vec2<f32>(0.0, 1.0);
    let low = mix(mix(cell(i), cell(i + e.yxx), u.x), mix(cell(i + e.xyx), cell(i + e.yyx), u.x), u.y);
    let high = mix(mix(cell(i + e.xxy), cell(i + e.yxy), u.x), mix(cell(i + e.xyy), cell(i + e.yyy), u.x), u.y);
    return mix(low, high, u.z);
}

fn worn(p: vec3<f32>) -> f32 {
    let grain = rock(p * 6.0) * 0.5 + rock(p * 13.3 + 7.0) * 0.3 + rock(p * 29.0 + 13.0) * 0.2;
    // Weather runs down a stone.
    let run = rock(p * vec3<f32>(5.4, 0.6, 5.4) + 29.0);
    return grain * 0.65 + run * 0.35;
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    // In the mirror the stone is lit as it is over the ice.
    let flip = select(1.0, -1.0, world.y < 0.0);
    let at = vec3<f32>(world.x, world.y * flip, world.z) + origin * 3.0;
    // The side that is seen, whichever way round the copy in the ice counts its corners.
    let toward = cross(dpdx(world), dpdy(world));
    let turned = dot(face_normal, toward) * dot(toward, vec3<f32>(0.0, 1.6, 0.0) - world);
    let out = face_normal * select(1.0, -1.0, turned < 0.0);
    var n = vec3<f32>(out.x, out.y * flip, out.z);
    let e = 0.03;
    let h = worn(at);
    let slope = vec3<f32>(worn(at + vec3<f32>(e, 0.0, 0.0)), worn(at + vec3<f32>(0.0, e, 0.0)), worn(at + vec3<f32>(0.0, 0.0, e))) - h;
    n = normalize(n - 0.060 * slope / e);
    let proud = corner_color.r;
    let sharp = corner_color.g;
    // The rock's own grey: worn places paler, hollows and pits darker, a bloom of lichen.
    let pale = (0.55 + 0.9 * h) * (0.55 + 0.9 * proud) * (1.0 + 0.45 * smoothstep(0.56, 0.80, rock(at * 1.6 + 53.0)) * smoothstep(0.35, 0.65, rock(at * 7.0 + 61.0)));
    // The sky's faint light, from over the eye's left shoulder and from above.
    let sky = 0.40 + 0.60 * max(dot(n, vec3<f32>(-0.30, 0.52, 0.80)), 0.0);
    var light = vec3<f32>(0.0046, 0.0078, 0.0156) * sky * pale * thing.y;
    // The moon's: along the side that faces the ring, and on what looks up to it.
    let side = vec3<f32>(-sign(origin.x + world.x) * 0.93, 0.12, -0.34);
    let faces = smoothstep(0.30, 0.95, dot(n, side));
    let lies = smoothstep(0.30, 0.90, n.y);
    light += vec3<f32>(0.056, 0.076, 0.120) * thing.x * faces * pale * (0.70 + 2.2 * sharp);
    light += vec3<f32>(0.190, 0.245, 0.320) * thing.x * lies * pale * (0.12 + 1.10 * sharp);
    lit_rough = 1.0;
    lit_metal = 0.0;
    return vec4<f32>(light, 1.0);
}
