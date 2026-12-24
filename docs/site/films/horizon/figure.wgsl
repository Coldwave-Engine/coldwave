// The skater and the lamps on the ice. `uv.y` over 0.5: it shines by itself, as pale as its
// colour says; else cloth in the dark, with a line of the moon's light round it.
fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    lit_rough = 1.0;
    lit_metal = 0.0;
    let seen = normalize(vec3<f32>(0.0, 1.6, 0.0) - world);
    // The side that is seen, whichever way round the copy in the ice counts its corners.
    let toward = cross(dpdx(world), dpdy(world));
    let out = face_normal * select(1.0, -1.0, dot(face_normal, toward) * dot(toward, seen) < 0.0);
    let facing = abs(dot(out, seen));
    if uv.y > 0.5 {
        return vec4<f32>(color.rgb * (0.80 + 0.20 * facing), 1.0);
    }
    let flip = select(1.0, -1.0, world.y < 0.0);
    let n = vec3<f32>(out.x, out.y * flip, out.z);
    let rim = pow(1.0 - facing, 3.0);
    let above = 0.5 + 0.5 * n.y;
    let light = color.rgb * (0.55 + 0.75 * above) + vec3<f32>(0.10, 0.135, 0.21) * rim * (0.3 + 0.7 * above) * thing.y;
    return vec4<f32>(light, 1.0);
}
