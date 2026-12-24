// Owns shadow; reads shared View/paint as needed. No clock or history.
// How much of the sun reaches `world`, on a surface facing `normal`: 1 where nothing is
// nearer the sun in the map, 0 where something is, between at a shadow's edge (four looks
// half a pixel apart, each smoothed); 1 outside the map. Each look is lifted off the
// surface first, by a pixel and a half of the map it reads: `at` is the point lifted for
// the one map, worked out by the caller as it always was, so a game with one map draws
// the same bits.
fn sunlit(at: vec3<f32>, world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let one = one_map(at);
    if view.cascades[0].tile.z == 0.0 {
        return one;
    }
    // The nearest cascade that holds the point, and the next one, which its edge fades into
    // (none past the last) and which is read only there.
    var count = 0u;
    var k = 4u;
    for (var i = 3; i >= 0; i--) {
        if view.cascades[i].tile.z > 0.0 {
            count = max(count, u32(i) + 1u);
            if held(cascade_at(u32(i), world, normal)) { k = u32(i); }
        }
    }
    let first = min(k, count - 1u);
    let next = min(first + 1u, count - 1u);
    let a = cascade_at(first, world, normal);
    let b = cascade_at(next, world, normal);
    let near = cascade_lit(first, a);
    // How far out to its edge the point is, 0 at the middle to 1 at the edge: over the
    // last tenth it fades into the next cascade, which is read only there.
    let out = max(abs(a.x * 2.0 - 1.0), abs(a.y * 2.0 - 1.0));
    let fade = smoothstep(0.9, 1.0, out);
    // Past the last, the sun is whole; beside a next that does not hold the point, this one
    // goes on.
    let beyond = select(near, 1.0, next == first);
    var far = beyond;
    if fade > 0.0 && next != first && held(b) { far = cascade_lit(next, b); }
    return select(mix(near, far, fade), 1.0, k == 4u);
}

// The sun's one map: how much of it reaches `at`.
fn one_map(at: vec3<f32>) -> f32 {
    let p = view.shadow * vec4<f32>(at, 1.0);
    let uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    let near = p.z + view.shadowed.w;
    let d = view.shadowed.z * 0.5;
    let seen = textureSampleCompare(shadow_map, shadow_sampler, uv + vec2<f32>(-d, -d), near)
        + textureSampleCompare(shadow_map, shadow_sampler, uv + vec2<f32>(d, -d), near)
        + textureSampleCompare(shadow_map, shadow_sampler, uv + vec2<f32>(-d, d), near)
        + textureSampleCompare(shadow_map, shadow_sampler, uv + vec2<f32>(d, d), near);
    let outside = any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || p.z < 0.0 || p.z > 1.0;
    return select(seen * 0.25, 1.0, outside);
}

// Where `world`, lifted off its surface along `normal` by cascade `k`'s lift, is in that
// cascade: across and down its square from 0 to 1, and its depth there.
fn cascade_at(k: u32, world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let f = view.cascades[k];
    let p = f.clip * vec4<f32>(world + normal * f.tile.w, 1.0);
    return vec3<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5, p.z);
}

// Whether a point `cascade_at` placed is in its cascade's square and depth.
fn held(at: vec3<f32>) -> bool {
    return all(at >= vec3<f32>(0.0)) && all(at <= vec3<f32>(1.0));
}

// How much of the sun reaches the point `at` of cascade `k` (`cascade_at`): the four looks
// half a texel apart that the one map takes, each mixing the four texels round it, which
// come to these weights on the three by three texels round the point: (1 - g, 1, g) / 2
// each way, g how far the point is past a texel's middle. Worked out here, with each texel
// read at its very middle, so that no device's rounding of where a look falls between two
// texels decides a pixel (a near cascade's texel spans many). The point is kept a texel and
// a half inside the cascade's square, so every texel read is the cascade's own. The map has
// one level, and a look that names it may follow a branch that differs between pixels, as
// a plain comparison may not.
fn cascade_lit(k: u32, at: vec3<f32>) -> f32 {
    let f = view.cascades[k];
    let side = 1.0 / f.numbers.y;
    let corner = f.tile.xy * side;
    let square = f.tile.z * side;
    let p = clamp(corner + clamp(at.xy, vec2<f32>(0.0), vec2<f32>(1.0)) * square, corner + 1.5, corner + square - 1.5);
    let first = floor(p - 1.0);
    let g = p - 1.0 - first;
    let near = at.z + f.numbers.x;
    var seen = 0.0;
    for (var row = 0; row < 3; row++) {
        for (var column = 0; column < 3; column++) {
            let texel = (first + vec2<f32>(f32(column), f32(row)) + 0.5) * f.numbers.y;
            let wx = select(select(g.x, 1.0, column == 1), 1.0 - g.x, column == 0);
            let wy = select(select(g.y, 1.0, row == 1), 1.0 - g.y, row == 0);
            seen += wx * wy * textureSampleCompareLevel(shadow_map, shadow_sampler, texel, near);
        }
    }
    return seen * 0.25;
}

// The same four comparison samples for a perspective map, after dividing by w. A pixel
// of this map widens with the distance along the cone, so the point at `world` is lifted
// along `normal` by `spot_shadowed.y` for each unit of that distance (the sun's lift is
// one length because its pixels are one size): a far floor does not shadow itself.
fn spotlit(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    if view.spot_shadowed.x < 0.5 { return 1.0; }
    let along = max((view.spot_shadow * vec4<f32>(world, 1.0)).w, 0.0);
    let at = world + normal * (view.spot_shadowed.y * along);
    let clip = view.spot_shadow * vec4<f32>(at, 1.0);
    let p = clip.xyz / max(clip.w, 0.000001);
    let uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    let near = p.z + view.spot_shadowed.w;
    let d = view.spot_shadowed.z * 0.5;
    let seen = textureSampleCompare(spot_shadow_map, shadow_sampler, uv + vec2<f32>(-d, -d), near)
        + textureSampleCompare(spot_shadow_map, shadow_sampler, uv + vec2<f32>(d, -d), near)
        + textureSampleCompare(spot_shadow_map, shadow_sampler, uv + vec2<f32>(-d, d), near)
        + textureSampleCompare(spot_shadow_map, shadow_sampler, uv + vec2<f32>(d, d), near);
    let outside = any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || clip.w <= 0.0 || p.z < 0.0 || p.z > 1.0;
    return select(seen * 0.25, 1.0, outside);
}

// How much of light `i` (at `lamp`) reaches `world`, of the faces it has in the atlas:
// a point's the one its way from the light leans most along (+x, -x, +y, -y, +z, -z), a
// spot's its one; read as the spot's map is, inside the face's square. 1 for a light with
// none, and drawn only as much as its shadow's strength.
fn atlaslit(world: vec3<f32>, normal: vec3<f32>, i: u32, lamp: vec3<f32>) -> f32 {
    let has = view.light_shadows[i];
    if has.x < 0.5 { return 1.0; }
    var face = u32(has.x) - 1u;
    if has.y > 1.5 {
        let way = world - lamp;
        let size = abs(way);
        if size.x >= size.y && size.x >= size.z {
            face += select(1u, 0u, way.x >= 0.0);
        } else if size.y >= size.z {
            face += select(3u, 2u, way.y >= 0.0);
        } else {
            face += select(5u, 4u, way.z >= 0.0);
        }
    }
    let f = view.faces[face];
    let along = max((f.clip * vec4<f32>(world, 1.0)).w, 0.0);
    let at = world + normal * (f.tile.w * along);
    let clip = f.clip * vec4<f32>(at, 1.0);
    let p = clip.xyz / max(clip.w, 0.000001);
    let inside = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    let outside = any(inside < vec2<f32>(0.0)) || any(inside > vec2<f32>(1.0)) || clip.w <= 0.0 || p.z < 0.0 || p.z > 1.0;
    // Kept half a pixel inside the square, so a look never reads its neighbour.
    let d = f.numbers.y * 0.5;
    let uv = f.tile.xy + clamp(inside, vec2<f32>(0.0), vec2<f32>(1.0)) * f.tile.z;
    let low = f.tile.xy + vec2<f32>(d * 2.0);
    let high = f.tile.xy + vec2<f32>(f.tile.z) - vec2<f32>(d * 2.0);
    let near = p.z + f.numbers.x;
    let seen = textureSampleCompare(atlas_map, shadow_sampler, clamp(uv + vec2<f32>(-d, -d), low, high), near)
        + textureSampleCompare(atlas_map, shadow_sampler, clamp(uv + vec2<f32>(d, -d), low, high), near)
        + textureSampleCompare(atlas_map, shadow_sampler, clamp(uv + vec2<f32>(-d, d), low, high), near)
        + textureSampleCompare(atlas_map, shadow_sampler, clamp(uv + vec2<f32>(d, d), low, high), near);
    let reaches = select(seen * 0.25, 1.0, outside);
    return mix(1.0, reaches, has.z);
}
