// Owns grass; reads shared View/paint and the painted ground's reader. No history.
// A painted ground's grass (`frost_render`'s `grass.rs`): in a module of its own pipelines
// alone (`stage::module` with `GRASS`), after the painted ground's reader. A draw is a
// patch of blades, its rows the ground's matrix moved to the patch's corner, which is in
// its `shift` too (the ground's own metres from its middle); the paint is the ground's own
// (weights in base, normal, surface and glow, the field in occlusion, `grid`). Its own
// four numbers are the field's lowest and highest heights, how much the colour varies and
// which layers it grows on (one bit each) plus 65,536 times how many layers the ground
// has; its emission's first two are how tall a blade grows and how far grass is drawn.
// Each corner of a blade is at its root's `rest.x` and `rest.z` in the patch (its `y` only
// makes the patch's box hold the ground's heights), faces along `normal`, is at `uv.x`
// across (-1 to 1) and `uv.y` up it (0 to 1), and the blade is `uv2.x` along the patch's
// blades by rank (0 to 1): the first ranks are kept farthest. Its colour's four bytes are
// its own height, brightness, lean and the way it leans.

// A height of the field's sample `at`, from its blue and alpha.
fn field_height(at: vec2<i32>, low: f32, high: f32) -> f32 {
    let texel = textureLoad(occlusion_picture, at, 0);
    let whole = floor(texel.b * 255.0 + 0.5) * 256.0 + floor(texel.a * 255.0 + 0.5);
    return low + (high - low) * whole / 65535.0;
}

// The ground at `at` (its own metres from its middle): the height of the triangle its mesh
// draws there (each cell split from its corner nearest -x and -z, as `Ground::at`) in `w`,
// that triangle's normal in `xyz`.
fn grass_ground(at: vec2<f32>, low: f32, high: f32) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(occlusion_picture, 0));
    let cell = clamp((at + paint.grid.zw) / paint.grid.xy, vec2<f32>(0.0), vec2<f32>(size - 1));
    let i = min(vec2<i32>(floor(cell)), size - 2);
    let f = cell - vec2<f32>(i);
    let h00 = field_height(i, low, high);
    let h10 = field_height(i + vec2<i32>(1, 0), low, high);
    let h01 = field_height(i + vec2<i32>(0, 1), low, high);
    let h11 = field_height(i + vec2<i32>(1, 1), low, high);
    var along = vec2<f32>(h11 - h01, h01 - h00);
    if f.x >= f.y {
        along = vec2<f32>(h10 - h00, h11 - h10);
    }
    let height = h00 + along.x * f.x + along.y * f.y;
    let n = normalize(vec3<f32>(-along.x / paint.grid.x, 1.0, -along.y / paint.grid.y));
    return vec4<f32>(n, height);
}

// Which of four layers the four bits `nibble` name, as ones and zeros.
fn grass_bits(nibble: u32) -> vec4<f32> {
    return vec4<f32>((vec4<u32>(nibble) >> vec4<u32>(0u, 1u, 2u, 3u)) & vec4<u32>(1u));
}

// How much the layers `mask` names weigh at `at`, together: four layers a picture.
fn grass_weight(at: vec2<f32>, mask: u32) -> f32 {
    let samples = vec2<f32>(textureDimensions(base_picture, 0));
    let uv = ((at + paint.grid.zw) / paint.grid.xy + 0.5) / samples;
    var sum = 0.0;
    if (mask & 0xfu) != 0u {
        sum += dot(textureSampleLevel(base_picture, paint_sampler, uv, 0.0), grass_bits(mask & 0xfu));
    }
    if (mask & 0xf0u) != 0u {
        sum += dot(textureSampleLevel(normal_picture, paint_sampler, uv, 0.0), grass_bits((mask >> 4u) & 0xfu));
    }
    if (mask & 0xf00u) != 0u {
        sum += dot(textureSampleLevel(surface_picture, paint_sampler, uv, 0.0), grass_bits((mask >> 8u) & 0xfu));
    }
    if (mask & 0xf000u) != 0u {
        sum += dot(textureSampleLevel(glow_picture, paint_sampler, uv, 0.0), grass_bits((mask >> 12u) & 0xfu));
    }
    return min(sum, 1.0);
}

// How far the wind leans a blade at `root` over, a share of its height, in the ground's own
// x and z (`row0` and `row2` its matrix's rows): less than the wind the harder it blows,
// fluttering by the blade's own `phase`.
fn grass_wind(root: vec3<f32>, row0: vec3<f32>, row2: vec3<f32>, phase: f32) -> vec2<f32> {
    let wind = wind_at(root.xz, clock());
    let push = wind * (0.12 / (1.0 + 0.1 * length(wind))) * (1.0 + 0.3 * sin(4.0 * clock() + phase));
    let local = vec2<f32>(row0.x * push.x + row2.x * push.y, row0.z * push.x + row2.z * push.y);
    return local / max(length(row0), 0.0001);
}

@vertex
fn grass_vertex(
    @location(0) rest: vec3<f32>,
    @location(1) facing: vec3<f32>,
    @location(2) random: vec4<u32>,
    @location(7) uvs: vec4<f32>,
    @location(3) row0: vec4<f32>,
    @location(4) row1: vec4<f32>,
    @location(5) row2: vec4<f32>,
    @location(6) tint: vec4<u32>,
    @location(8) own: vec4<f32>,
    @location(11) grown: vec4<f32>,
    @location(15) corner_at: vec2<f32>,
) -> Corner {
    let code = u32(own.w + 0.5);
    let mask = code & 0xffffu;
    let at = corner_at + rest.xz;
    let ground = grass_ground(at, own.x, own.y);
    let root_p = vec4<f32>(rest.x, ground.w, rest.z, 1.0);
    let root = vec3<f32>(dot(row0, root_p), dot(row1, root_p), dot(row2, root_p));
    // Turned into the world as the ground is: a blade's metres are the ground's own.
    let up = vec3<f32>(row0.y, row1.y, row2.y);
    let n_ground = normalize(vec3<f32>(dot(row0.xyz, ground.xyz), dot(row1.xyz, ground.xyz), dot(row2.xyz, ground.xyz)));
    // Fewer blades with distance, each wider; none past `far`, thinning over its last
    // quarter; none off the ground; and as many as the layers it grows on weigh. A blade below its share is
    // shrunk to its root (no area, nothing drawn); one near it grows as the eye comes.
    let far = max(grown.y, 0.001);
    let distance = length(root - view.eye.xyz);
    let keep = min(1.0, far * 0.25 / max(distance, 0.001));
    let edge = clamp((far - distance) / (far * 0.25), 0.0, 1.0);
    let dense = smoothstep(0.2, 0.7, grass_weight(at, mask));
    // None off the ground's edge (a last patch may reach past it).
    let on = select(0.0, 1.0, all(abs(at) <= paint.grid.zw));
    let share = keep * dense * edge * on;
    let rank = uvs.z;
    let grow = clamp((share - rank) / max(share * 0.3, 0.0001), 0.0, 1.0);
    let r = vec4<f32>(random) / 255.0;
    let tall = grown.x * (0.65 + 0.7 * r.x) * (0.6 + 0.4 * dense) * grow;
    let width = clamp(grown.x * 0.09, 0.008, 0.06) * grow / sqrt(keep);
    // Bent along its own lean and the wind's: the tip off its root by the lean times the
    // height, lower the more it leans.
    let way = r.w * 6.2831853;
    let lean = vec2<f32>(cos(way), sin(way)) * (0.12 + 0.3 * r.z) + grass_wind(root, row0.xyz, row2.xyz, way);
    let t = uvs.y;
    let side = vec3<f32>(-facing.z, 0.0, facing.x);
    let local = side * (uvs.x * width * (1.0 - t)) + vec3<f32>(lean.x, 0.0, lean.y) * (tall * t * t);
    let off = vec3<f32>(dot(row0.xyz, local), dot(row1.xyz, local), dot(row2.xyz, local));
    let world = root + off + up * (tall * t * max(1.0 - 0.4 * dot(lean, lean), 0.3));
    let face = normalize(vec3<f32>(dot(row0.xyz, facing), dot(row1.xyz, facing), dot(row2.xyz, facing)));
    // Its colour is its ground's (`grass_fragment`), each blade a little lighter or darker,
    // lighter to its tip, times the grass's own.
    let colour = linear(unorm8(tint).rgb) * (0.8 + 0.4 * r.y) * mix(0.85, 1.15, t);
    let clip = view.clip * vec4<f32>(world, 1.0);
    return Corner(clip, world, face, vec4<f32>(colour, 1.0), uvs.xy, own, vec4<f32>(n_ground, 0.0), vec4<f32>(-1.0, -1.0, 0.0, 1.0), vec4<f32>(0.0), at, world);
}

// A blade lit mostly as the ground under it is (so a field reads as its ground from afar),
// a little by its own face, darker to its root; in the colour of the first layer it grows
// on as its picture looks from a few metres off, varied as the painted ground varies it.
@fragment
fn grass_fragment(corner: Corner, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let ground = normalize(corner.tangent.xyz);
    let sun_reaches = sunlit(corner.world + ground * view.shadowed.y, corner.world, ground);
    let spot_reaches = spotlit(corner.world, ground);
    let at = corner.uv2;
    let code = u32(corner.own.w + 0.5);
    let columns = painted_columns(code >> 16u);
    let side = f32(textureDimensions(picture_0, 0).x) / f32(columns);
    let level = max(log2(side) - 3.0, 0.0);
    // The first layer it grows on, counted out (WebGL2's shading language has no bit scan).
    var first = 0u;
    while first < 15u && ((code >> first) & 1u) == 0u {
        first += 1u;
    }
    let picture = textureSampleLevel(picture_0, picture_sampler, in_square(at / 4.0, first, columns, side, level), level);
    let samples = vec2<f32>(textureDimensions(occlusion_picture, 0));
    let field = textureSampleLevel(occlusion_picture, paint_sampler, ((at + paint.grid.zw) / paint.grid.xy + 0.5) / samples, 0.0);
    let v = corner.own.z * ((field.r - 0.5) * 0.9 + (field.g - 0.5) * 0.35);
    let varied = clamp(picture.rgb * vec3<f32>(1.0 + v, 1.0 + v * 0.85, 1.0 + v * 0.6), vec3<f32>(0.0), vec3<f32>(1.0));
    let base = near_linear(floor(varied * 255.0 + 0.5) / 255.0) * corner.color.rgb;
    let face = select(-corner.normal, corner.normal, front);
    let n = normalize(ground + normalize(face) * 0.4);
    var shade = mix(0.45, 1.0, corner.uv.y);
    if AO { shade *= open(corner.position, corner.world); }
    return lit(corner.world, n, base, shade, 0.9, 0.0, vec3<f32>(0.0), sun_reaches, spot_reaches);
}
