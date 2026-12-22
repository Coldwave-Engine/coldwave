// The fox's coat, over the colours its file gives it: hairs that run from the nose to the
// tail and down the legs, break those colours where two meet, and lie in tufts. The nose
// and the eyes, smooth in the file, are left as they are.
//
// `Material`: p0..p2 the eye's place, p3 1 once every part has its colour. `thing.x`: the way the fox faces, so that its hairs
// turn with it (radians about y). Until then a part whose colour is not written yet is
// the cook's plain grey, and has no hair.

// How much of this pixel is hair, for coat_light.wgsl to read.
var<private> coat: f32;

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

// Noise drawn out along `way`: hairs `wide` metres across and twelve times as long. Turned
// off the axes, so that its cells never line up with the hair.
fn hairs(at: vec3<f32>, way: vec3<f32>, wide: f32) -> f32 {
    let turn = mat3x3<f32>(0.36, 0.48, -0.8, -0.8, 0.6, 0.0, 0.48, 0.64, 0.6);
    let here = turn * at / wide;
    let along = turn * way;
    var sum = 0.0;
    for (var k = -6; k <= 6; k++) {
        sum += noise(here + along * f32(k) * 0.93);
    }
    return clamp((sum / 13.0 - 0.5) * 3.2 + 0.5, 0.0, 1.0);
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    // How much of the fox a pixel covers: hairs thinner than that are drawn as their mean.
    let covers = length(fwidth(world));
    let clay = linear(vec3<f32>(0.690));
    coat = max(p[0].w, smoothstep(0.02, 0.09, distance(sqrt(color.rgb), sqrt(clay)))) * step(0.3, lit_rough);
    if coat <= 0.0 {
        return color;
    }
    // The place and the normal as the fox has them, and the way its hair lies there.
    let c = cos(thing.x);
    let s = sin(thing.x);
    let off = world - origin;
    let at = vec3<f32>(c * off.x - s * off.z, off.y, s * off.x + c * off.z);
    let n = vec3<f32>(c * face_normal.x - s * face_normal.z, face_normal.y, s * face_normal.x + c * face_normal.z);
    let lies = normalize(vec3<f32>(0.0, -mix(3.0, 0.35, smoothstep(0.17, 0.30, at.y)), -1.0));
    let way = normalize(lies - n * dot(lies, n) + vec3<f32>(0.0, -0.0001, 0.0));
    let across = cross(n, way);
    let near = 1.0 - smoothstep(0.7, 2.2, covers / 0.0028);
    let fine = mix(0.5, hairs(at, way, 0.0028), near);
    let lock = hairs(at + 3.7, way, 0.0075);
    let tuft = hairs(at + 9.1, way, 0.019);
    // Its colours: where the file blends two, hairs of the one lie over the other.
    let rust = linear(vec3<f32>(0.749, 0.400, 0.196));
    let dark = linear(vec3<f32>(0.518, 0.267, 0.137));
    let black = linear(vec3<f32>(0.200, 0.153, 0.122));
    let pale = linear(vec3<f32>(0.902, 0.863, 0.796));
    let sharp = (fine - 0.5) * 0.16 + (lock - 0.5) * 0.24 + (tuft - 0.5) * 0.2;
    let seen_as = sqrt(color.rgb);
    let far = vec4<f32>(
        distance(seen_as, sqrt(rust)) + 0.4 * sharp,
        distance(seen_as, sqrt(dark)) - 0.2 * sharp,
        distance(seen_as, sqrt(black)) + 0.7 * sharp,
        distance(seen_as, sqrt(pale)) - sharp,
    );
    let weight = exp(-far * 20.0);
    let mixed = (rust * weight.x + dark * weight.y + black * weight.z + pale * weight.w) / dot(weight, vec4<f32>(1.0));
    // Deep between the hairs, light at their tips; a tuft a little lighter than the next.
    let deep = mix(0.55, 1.35, fine) * mix(0.66, 1.26, lock) * mix(0.8, 1.16, tuft);
    let tips = mixed * deep + vec3<f32>(0.022, 0.015, 0.010) * fine * lock;
    // Each hair is round, and so is each lock: the normal leans across them.
    let lean = (hairs(at + across * 0.0011, way, 0.0028) - hairs(at - across * 0.0011, way, 0.0028)) * near;
    let roll = hairs(at + 3.7 + across * 0.003, way, 0.0075) - hairs(at + 3.7 - across * 0.003, way, 0.0075);
    let bent = n - across * (lean * 0.45 + roll * 0.55) + way * 0.10;
    let to = normalize(vec3<f32>(c * bent.x + s * bent.z, bent.y, -s * bent.x + c * bent.z));
    lit_normal = normalize(mix(face_normal, to, coat));
    lit_rough = 0.85;
    // Light comes through the hairs at the edge.
    let facing = clamp(dot(face_normal, normalize(p[0].xyz - world)), 0.0, 1.0);
    let edge = pow(1.0 - facing, 2.5);
    return vec4<f32>(mix(color.rgb, tips * (1.0 + 1.1 * edge), coat), color.a);
}
