// What one light gives it. Light goes into snow and comes out beside where it went in: the
// edge of its shade is soft, and a flat crystal here and there throws it straight back.
// What the sky does not reach a lamp still may: `fragment` darkened both, so the lamp's
// part gets half of that back.
fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    if snowy < 0.5 {
        // Ice and polished steel throw a lamp back many hundred times as bright as white, from
        // less than a pixel: held to what the bloom can take without a flash.
        let given = reflected(n, seen, towards, radiance, base, own_metal, own_rough) * reach;
        return given / max(1.0, max(given.r, max(given.g, given.b)) / 2.5);
    }
    // A lamp that lies low over it would show every grain as a ridge; the light that has
    // been through the snow evens them out.
    let low = 1.0 - smoothstep(0.02, 0.42, dot(smooth_, towards));
    let facing = dot(normalize(mix(n, smooth_, 0.72 * low)), towards);
    let round_ = clamp((facing + 0.16) / 1.16, 0.0, 1.0);
    let half_way = normalize(seen + towards);
    let flash = pow(max(dot(facet, half_way), 0.0), 420.0) * glints * 7.0 * step(0.0, facing);
    // Low light over snow comes on toward the eye: a cold sheen, not a mirror's.
    let graze = pow(1.0 - max(dot(seen, half_way), 0.0), 4.0) * 0.55 * smoothstep(0.0, 0.12, facing);
    return base * mix(1.4, 1.0, open_) * radiance * reach * (round_ + flash + graze);
}
