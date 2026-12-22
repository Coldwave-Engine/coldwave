// The lantern's and the carrier's surfaces, over the colours and metals their files give:
// paint gone at the edges, rust where iron stood wet, mud from the ground up, and nothing
// quite even in how it shines.
//
// `thing`: x the way the thing faces (radians about y), y how high mud is splashed
// (metres), z how worn it is (0 to 1), w whether what is not metal is paint (1) or glass (0).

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
    // How sharply the surface turns, one over metres: high along an edge.
    let turns = length(fwidth(face_normal)) / max(length(fwidth(world)), 0.00001);
    let c = cos(thing.x);
    let s = sin(thing.x);
    let off = world - origin;
    let at = vec3<f32>(c * off.x - s * off.z, off.y, s * off.x + c * off.z);
    // Glass stays clean.
    let worn = thing.z * max(thing.w, step(0.2, lit_metal));
    let wide = cloud(at * 9.0);
    let small = cloud(at * 46.0 + 3.0);
    let runs = cloud(vec3<f32>(at.x * 60.0, at.y * 5.0, at.z * 60.0));
    var base = color.rgb * mix(1.0, mix(0.72, 1.24, wide) * mix(0.86, 1.12, small), worn);
    // Paint, worn through to iron at its edges.
    let paint = thing.w * (1.0 - lit_metal) * step(lit_rough, 0.6);
    let bare = paint * worn * smoothstep(12.0, 26.0, turns) * smoothstep(0.44, 0.62, small * 0.6 + wide * 0.4);
    base = mix(base, vec3<f32>(0.115, 0.105, 0.098), bare);
    lit_metal = mix(lit_metal, 0.75, bare);
    // Rust, in runs down dark iron.
    let dark = 1.0 - smoothstep(0.05, 0.16, dot(color.rgb, vec3<f32>(0.3333)));
    let rust = dark * worn * smoothstep(0.52, 0.72, runs * 0.55 + wide * 0.45);
    base = mix(base, vec3<f32>(0.105, 0.043, 0.018) * mix(0.6, 1.5, small), rust * 0.8);
    lit_metal = mix(lit_metal, 0.1, rust);
    // Mud, thinner the higher.
    let mud = worn * smoothstep(0.0, 0.5, 1.0 - at.y / max(thing.y, 0.001) + (wide - 0.5) * 1.1 + (small - 0.5) * 0.7);
    base = mix(base, vec3<f32>(0.062, 0.047, 0.035) * mix(0.7, 1.3, small), mud * 0.85);
    lit_metal = mix(lit_metal, 0.0, mud);
    lit_rough = clamp(mix(lit_rough + worn * ((wide - 0.5) * 0.35 + (small - 0.5) * 0.25), 0.85, max(rust * 0.8, mud)), 0.12, 1.0);
    // Dents and grit, too shallow to see but in what shines.
    let grit = vec3<f32>(noise(at * 70.0), noise(at * 70.0 + 17.0), noise(at * 70.0 + 41.0)) - 0.5;
    lit_normal = normalize(lit_normal + grit * 0.10 * worn);
    // Glass, unlit: smoked, and what is seen in it is the sky and the ground, not itself.
    let glass = (1.0 - thing.w) * (1.0 - step(0.2, lit_metal));
    base = mix(base, vec3<f32>(0.135, 0.114, 0.094), glass);
    lit_metal = mix(lit_metal, 0.74, glass);
    return vec4<f32>(base, color.a);
}
