// Owns brdf; reads shared View/paint as needed. No clock or history.
// What one light of `radiance` from `towards` (a unit vector) gives a surface of `base`
// colour, `metal` and `rough`ness, seen from `seen`, with the normal `n`.
fn reflected(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, base: vec3<f32>, metal: f32, rough: f32) -> vec3<f32> {
    let facing = max(dot(n, towards), 0.0);
    if facing <= 0.0 {
        return vec3<f32>(0.0);
    }
    let half_way = normalize(towards + seen);
    let looking = max(dot(n, seen), 0.0001);
    let a = max(rough * rough, 0.002);
    let along = max(dot(n, half_way), 0.0);
    let d = a * a / (PI * pow(along * along * (a * a - 1.0) + 1.0, 2.0));
    let k = (rough + 1.0) * (rough + 1.0) / 8.0;
    let g = facing / (facing * (1.0 - k) + k) * looking / (looking * (1.0 - k) + k);
    let f0 = mix(vec3<f32>(0.04), base, metal);
    let f = f0 + (1.0 - f0) * pow(1.0 - max(dot(seen, half_way), 0.0), 5.0);
    let shine = d * g * f / max(4.0 * facing * looking, 0.0001);
    // The diffuse part as the plain lit body drew it (no division by pi), the shine on
    // the same scale.
    let diffuse = (1.0 - f) * (1.0 - metal) * base;
    return (diffuse + PI * shine) * radiance * facing;
}

