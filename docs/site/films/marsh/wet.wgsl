// Wood that has stood in the mist all night: the scan's own pictures, darker and richer
// where the wood has drunk, smooth where water lies on it. Boards, piles, the boat and the
// landing are all drawn with it.
//
// `uv2` (make.py): along a board and across it, each 0 to 1 on its top; 2 on its sides and
// ends; round and along a pile in metres.
// `Material`: p0 how wet, p1 how much water lies on what faces up, p2 how high over the
// water the wood is always black, p3 how much moss.
// `thing`: p0 1 for boards, 0 for round timber; p1 a colour factor (0: 1).
fn hash_smooth(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = chance(vec3<f32>(i.x, 3.0, i.y) / 16.0 + 0.01).x;
    let b = chance(vec3<f32>(i.x + 1.0, 3.0, i.y) / 16.0 + 0.01).x;
    let c = chance(vec3<f32>(i.x, 3.0, i.y + 1.0) / 16.0 + 0.01).x;
    let d = chance(vec3<f32>(i.x + 1.0, 3.0, i.y + 1.0) / 16.0 + 0.01).x;
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let faces_up = smoothstep(0.55, 0.92, face_normal.y);
    let broad = hash_smooth(world.xz * 0.9 + world.y) * 0.62 + hash_smooth(world.xz * 3.1 + 7.0) * 0.38;
    let small = hash_smooth(world.xz * 13.0) * 0.6 + hash_smooth(world.xz * 41.0 + 3.0) * 0.4;
    let side = hash_smooth(vec2<f32>(world.x + world.z, world.y) * 9.0);
    let grain = dot(color.rgb, vec3<f32>(0.3333));

    // Along the grain and across it, in metres: a board's picture lies on its side.
    let at = select(vec2<f32>(uv.y, uv.x), uv * 2.3, thing.x > 0.5);
    let streak = hash_smooth(at * vec2<f32>(4.5, 58.0)) * 0.6 + hash_smooth(at * vec2<f32>(13.0, 150.0) + 5.0) * 0.4;
    let stain = smoothstep(0.50, 0.74, hash_smooth(at * vec2<f32>(2.6, 13.0) + 31.0) * 0.7 + streak * 0.3);

    // Drunk: darker, and its colour fuller, more so in streaks and round old stains.
    let drunk = p[0].x * mix(0.70, 1.0, broad);
    let grey = vec3<f32>(dot(color.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)));
    var wood = mix(grey, color.rgb, 1.0 + 0.30 * drunk) * mix(1.0, 0.56, drunk);
    wood *= mix(0.55, 1.45, smoothstep(0.22, 0.78, streak)) * mix(1.0, 0.42, stain);

    // Crusts of lichen, pale and dry, off the line where feet go.
    let off_path = smoothstep(0.08, 0.30, abs(uv2.x - 0.5) * thing.x + (1.0 - thing.x) * 0.3);
    let spots = hash_smooth(at * 46.0 + 17.0) * 0.58 + hash_smooth(at * 5.0 + 23.0) * 0.42;
    let crust = smoothstep(0.64, 0.70, spots) * off_path * mix(0.35, 1.0, thing.x);
    wood = mix(wood, vec3<f32>(0.175, 0.190, 0.150) * (0.7 + 0.6 * small), crust * 0.75);

    // Water lies where the board is hollow: down its middle, away from its edges, in patches.
    let edge = min(min(uv2.x, 1.0 - uv2.x) * 5.0, min(uv2.y, 1.0 - uv2.y) * 3.2);
    let board = thing.x * step(uv2.x, 1.0) * step(uv2.y, 1.0);
    let hollow = mix(0.5, clamp(edge, 0.0, 1.0), board);
    let level = broad * 0.62 + small * 0.16 + hollow * 0.34 - grain * 0.55;
    let film = p[0].y * faces_up * smoothstep(0.52, 0.60, level + (streak - 0.5) * 0.10) * (1.0 - crust);

    // The foot of a pile, and what is near the water, is black and slimed.
    let line = p[0].z * (0.75 + 0.5 * side);
    let slime = 1.0 - smoothstep(line * 0.35, line, world.y);
    wood *= mix(vec3<f32>(1.0), vec3<f32>(0.30, 0.34, 0.26), slime);

    // Moss and dirt in the edges and on the ends, never in a line.
    let rim = board * (1.0 - smoothstep(0.02, 0.34, edge * (0.55 + 0.9 * small)));
    let moss = p[0].w * clamp(rim * 1.1 + (1.0 - board) * 0.35 * faces_up, 0.0, 1.0) * smoothstep(0.42, 0.72, hash_smooth(world.xz * 5.0 + 11.0) * 0.6 + small * 0.4);
    wood = mix(wood, vec3<f32>(0.020, 0.026, 0.010) * (0.6 + 1.2 * small), moss * 0.85);
    wood = mix(wood, wood * 0.42, rim * 0.8);

    lit_rough = mix(lit_rough, lit_rough * mix(0.78, 0.46, small * 0.5 + broad * 0.5), drunk);
    lit_rough = mix(lit_rough, 0.9, max(moss, crust));
    lit_rough = mix(lit_rough, 0.30, slime * 0.7);
    lit_rough = clamp(mix(lit_rough, 0.055, film), 0.05, 1.0);
    lit_normal = normalize(mix(lit_normal, face_normal, film * 0.90));
    lit_metal = 0.0;
    wood *= mix(1.0, 0.72, film) * select(thing.y, 1.0, thing.y == 0.0);
    return vec4<f32>(wood, color.a);
}
