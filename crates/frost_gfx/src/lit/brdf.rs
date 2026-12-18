//! Twin of shaders/brdf.wgsl: GGX direct light and Schlick Fresnel.
use super::{dot, normalize, PI};
/// What one light of `radiance` from `towards` (one long) gives a surface of `base` colour,
/// `metal` and `rough`ness seen from `seen`, with the normal `n`: `shaders/brdf.wgsl`'s
/// `reflected` (GGX, Schlick's Fresnel; the diffuse part with no division by pi).
pub fn reflected(
    n: [f32; 3],
    seen: [f32; 3],
    towards: [f32; 3],
    radiance: [f32; 3],
    base: [f32; 3],
    metal: f32,
    rough: f32,
) -> [f32; 3] {
    let facing = dot(n, towards).max(0.0);
    if facing <= 0.0 {
        return [0.0; 3];
    }
    let half_way = normalize([0, 1, 2].map(|k| towards[k] + seen[k]));
    let looking = dot(n, seen).max(0.0001);
    let a = (rough * rough).max(0.002);
    let along = dot(n, half_way).max(0.0);
    let d = a * a / (PI * (along * along * (a * a - 1.0) + 1.0).powf(2.0));
    let k = (rough + 1.0) * (rough + 1.0) / 8.0;
    let g = facing / (facing * (1.0 - k) + k) * looking / (looking * (1.0 - k) + k);
    let fresnel = (1.0 - dot(seen, half_way).max(0.0)).powf(5.0);
    let mut out = [0.0; 3];
    for c in 0..3 {
        let f0 = 0.04 * (1.0 - metal) + base[c] * metal;
        let f = f0 + (1.0 - f0) * fresnel;
        let shine = d * g * f / (4.0 * facing * looking).max(0.0001);
        let diffuse = (1.0 - f) * (1.0 - metal) * base[c];
        out[c] = (diffuse + PI * shine) * radiance[c] * facing;
    }
    out
}
