// Rock read from three sides: its part's own pictures laid along the world's axes and mixed
// by the way the surface faces, so no side smears whatever uvs the model has; its normal
// picture bends the light the same way. Its tint is still its own.
//
// `thing.x`: metres a tile of its pictures. `thing.y`: how sharply the sides part.
fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let at = world / max(thing.x, 0.01);
    let from_x = textureSample(base_picture, paint_sampler, at.zy).rgb;
    let from_y = textureSample(base_picture, paint_sampler, at.xz).rgb;
    let from_z = textureSample(base_picture, paint_sampler, at.xy).rgb;
    let bump_x = textureSample(normal_picture, normal_sampler, at.zy).xy * 2.0 - 1.0;
    let bump_y = textureSample(normal_picture, normal_sampler, at.xz).xy * 2.0 - 1.0;
    let bump_z = textureSample(normal_picture, normal_sampler, at.xy).xy * 2.0 - 1.0;
    var share = pow(abs(face_normal), vec3<f32>(max(thing.y, 1.0)));
    share = share / (share.x + share.y + share.z);
    let bent = vec3<f32>(0.0, bump_x.y, bump_x.x) * share.x + vec3<f32>(bump_y.x, 0.0, bump_y.y) * share.y
        + vec3<f32>(bump_z.x, bump_z.y, 0.0) * share.z;
    lit_normal = normalize(face_normal + bent);
    let stone = linear(from_x) * share.x + linear(from_y) * share.y + linear(from_z) * share.z;
    return vec4<f32>(stone * linear(corner_color.rgb), color.a);
}
