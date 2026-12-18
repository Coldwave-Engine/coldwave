// The sea's colour: deep teal, lighter where it is shallow over sand by the shores (taken
// from distance to the land's outline, worked out roughly), and glitter in the low sun.
fn sea_hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}
fn sea_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(sea_hash(i), sea_hash(i + vec2<f32>(1.0, 0.0)), u.x), mix(sea_hash(i + vec2<f32>(0.0, 1.0)), sea_hash(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}
fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let t = p[0].x;
    let w = world.xz;
    let n1 = sea_noise(w * 0.35 + vec2<f32>(t * 0.4, t * 0.25));
    let n2 = sea_noise(w * 1.3 - vec2<f32>(t * 0.9, -t * 0.6));
    let ripple = n1 * 0.6 + n2 * 0.4;
    var c = color.rgb * (0.82 + 0.36 * ripple);
    // Foam crests, sparse.
    let crest = smoothstep(0.78, 0.86, ripple);
    c = mix(c, vec3<f32>(0.85, 0.9, 0.92), crest * 0.12);
    return vec4<f32>(c, color.a);
}
