// How stone and its moss take a light: the stone as the engine has it; moss, which is all
// small leaves, takes some from behind and glows at its rim. With the sun comes a twentieth
// of it from all round, cool and a little from above: the sky in the open roof and the
// bright water, which the baked light, a point every 80 centimetres, loses in the low places.
fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let plain = reflected(n, seen, towards, radiance * reach, base, lit_metal, lit_rough);
    let soft = clamp((dot(n, towards) + 0.35) / 1.35, 0.0, 1.0);
    let rim = pow(1.0 - clamp(dot(n, seen), 0.0, 1.0), 3.0) * 0.6 + pow(clamp(dot(-seen, towards), 0.0, 1.0), 4.0) * 0.9;
    let leafy = mossy_glow * radiance * reach * (soft * 0.36 + rim * soft * 0.5);
    let sun = dot(towards, view.sun.xyz) < -0.99999;
    let round = select(0.0, 0.052, sun) * radiance.g * vec3<f32>(0.76, 1.0, 1.06) * (0.65 + 0.35 * n.y);
    return mix(plain, leafy, mossy) + mix(base, mossy_glow, mossy) * round;
}
