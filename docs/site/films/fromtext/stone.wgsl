// The set's stones, over the shade stones.py gives their cracks: two greys in patches and
// grain, flecks as in granite, a little lichen where rain falls on them, and dark and
// shining where the ground's damp climbs. Up close the grain stands out of the surface;
// far off, where a pixel covers more than a grain, it is left out.
//
// `thing`: x the ground's height at the stone, y how high the damp climbs (metres), z how
// rough the damp leaves it: far off, less than 0.6 would sparkle.

fn cell(i: vec3<f32>) -> f32 {
    let at = bitcast<vec3<u32>>(vec3<i32>(i));
    var h = (at.x * 0x9E3779B1u) ^ (at.y * 0x85EBCA77u) ^ (at.z * 0xC2B2AE3Du);
    h = (h ^ (h >> 15u)) * 0x2C1B3C6Du;
    h = (h ^ (h >> 12u)) * 0x297A2D39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777216.0;
}

fn noise(at: vec3<f32>) -> f32 {
    let i = floor(at);
    let f = fract(at);
    let u = f * f * (3.0 - 2.0 * f);
    let o = vec2<f32>(0.0, 1.0);
    let low = mix(mix(cell(i), cell(i + o.yxx), u.x), mix(cell(i + o.xyx), cell(i + o.yyx), u.x), u.y);
    let high = mix(mix(cell(i + o.xxy), cell(i + o.yxy), u.x), mix(cell(i + o.xyy), cell(i + o.yyy), u.x), u.y);
    return mix(low, high, u.z);
}

fn cloud(at: vec3<f32>) -> f32 {
    return noise(at) * 0.55 + noise(at * 2.3 + 5.0) * 0.3 + noise(at * 5.1 + 9.0) * 0.15;
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let covers = length(fwidth(world));
    let near = 1.0 - smoothstep(0.004, 0.014, covers);
    let patches = cloud(world * 3.1);
    let grain = mix(0.5, cloud(world * 52.0), near);
    let tone = patches * 0.62 + grain * 0.38;
    var base = mix(vec3<f32>(0.036, 0.034, 0.033), vec3<f32>(0.128, 0.121, 0.112), smoothstep(0.22, 0.80, tone));
    base = mix(base, vec3<f32>(0.21, 0.20, 0.19), smoothstep(0.70, 0.80, noise(world * 190.0)) * 0.4 * near);
    let lichen = smoothstep(0.56, 0.68, cloud(world * 9.0 + 7.0)) * smoothstep(0.15, 0.75, face_normal.y);
    base = mix(base, vec3<f32>(0.165, 0.170, 0.135), lichen * 0.55);
    base *= color.rgb;
    let damp = 1.0 - smoothstep(0.15, 1.0, (world.y - thing.x) / max(thing.y, 0.001) + (patches - 0.5) * 0.9);
    base *= mix(1.0, 0.45, damp);
    lit_metal = 0.0;
    lit_rough = clamp(mix(0.82, thing.z, damp) + (grain - 0.5) * 0.3, 0.2, 1.0);
    let relief = vec3<f32>(noise(world * 74.0), noise(world * 74.0 + 17.0), noise(world * 74.0 + 41.0)) - 0.5
        + (vec3<f32>(noise(world * 21.0), noise(world * 21.0 + 17.0), noise(world * 21.0 + 41.0)) - 0.5) * 0.7;
    lit_normal = normalize(lit_normal + relief * 0.42 * near);
    return vec4<f32>(base, color.a);
}
