// The great lamp's lens: rings cut in thick glass over a silvered dish. An eye in its beam
// sees all of it alight, just short of white; one beside it sees the wick's own light, white at its heart and
// amber toward the rim, broken by the rings.
//
// `thing`: p0 how bright it is; p1 0 to 1, how far the eye is in the beam.
var<private> through: vec3<f32>;

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let at = (world - origin).xy;
    // Beside the beam the bright spot in the dish lies a little toward the eye's side.
    let r = length(at);
    let hot = length(at - vec2<f32>(-0.045, -0.030) * (1.0 - thing.y));
    let rings = 0.72 + 0.28 * smoothstep(0.10, 0.45, abs(fract(r * 34.0) - 0.5) * 2.0) * step(0.075, r) + 0.28 * step(r, 0.075);
    let heart = exp(-hot * hot / 0.0052);
    let halo = exp(-hot * hot / 0.030);
    let rim = smoothstep(0.256, 0.236, r);
    let beside = vec3<f32>(1.0, 0.80, 0.52) * heart * 1.7 + vec3<f32>(1.0, 0.64, 0.30) * halo * 0.95 + vec3<f32>(1.0, 0.46, 0.15) * 0.28;
    let within = vec3<f32>(1.0, 0.86, 0.64) * (1.15 + 0.9 * halo) * mix(1.0, rings, 0.5) * rim;
    through = mix(beside * rings * rim, within, thing.y) * thing.x;
    lit_rough = 0.08;
    lit_metal = 0.0;
    return vec4<f32>(0.03, 0.03, 0.03, 1.0);
}
