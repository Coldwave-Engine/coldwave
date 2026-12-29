// Owns grass; reads shared View/paint and the painted ground's reader. No history.
// A painted ground's grass (`frost_render`'s `grass.rs`): in a module of its own pipelines
// alone (`stage::module` with `GRASS`), after the painted ground's reader. A draw is a
// patch of blades, its rows the ground's matrix moved to the patch's corner, which is in
// its `shift` too (the ground's own metres from its middle); the paint is the ground's own
// (weights in base, normal, surface and glow, the field in occlusion, `grid`). Its own
// four numbers are the field's lowest and highest heights, how much the colour varies and
// which layers it grows on (one bit each) plus 65,536 times how many layers the ground
// has; its emission's first two are how tall a blade grows and how far grass is drawn. Its look's first is
// how its blades are lit (`Blades`: below 0 as they always were; else `soft` and `through`
// as bytes, the second times 256) and its tile's last three how large a flower's head is
// (metres) and the ground's two tints (`painted_tinted`; 0: none).
// Each corner of a blade is at its root's `rest.x` and `rest.z` in the patch (its `y` only
// makes the patch's box hold the ground's heights), faces along `normal`, is at `uv.x`
// across (-1 to 1) and `uv.y` up it (0 to 1), and the blade is `uv2.x` along the patch's
// blades by rank (0 to 1): the first ranks are kept farthest. Its colour's four bytes are
// its own height, brightness, lean and the way it leans. A flower (`Flowers`) is a stem, a
// blade whose `uv2.y` is its kind (1 and up), and a head of two squares whose `uv` is where
// each corner is in it (-1 to 1 both ways): one open to the sky and the sun (`uv2.y` the
// kind and a quarter), one standing through it as a cup (and a half), petals cut out of
// both by `grass_fragment`. Their colour's bytes are the kind's colour and its height (255:
// two metres), their normal's `y` how many metres across the kind's drifts are (0: it
// grows everywhere), and their four numbers come from their rank.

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

// A whole number mixed from three, as the assets crate's `painted::hash` mixes them.
fn grass_hash(a: u32, b: u32, seed: u32) -> u32 {
    var h = (a * 0x8da6b343u) ^ (b * 0xd8163841u) ^ (seed * 0xcb1ab31fu);
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return h;
}

// Smooth noise from 0 to 1 at `at` (in cells) of the lattice `seed` gives: what a kind of
// flower's drifts are cut from, in whole numbers and + - * alone, the same on every device.
fn grass_noise(at: vec2<f32>, seed: u32) -> f32 {
    let cell = floor(at);
    let f = at - cell;
    let s = f * f * (3.0 - 2.0 * f);
    let i = vec2<i32>(cell);
    let a = f32(grass_hash(u32(i.x), u32(i.y), seed) >> 8u);
    let b = f32(grass_hash(u32(i.x + 1), u32(i.y), seed) >> 8u);
    let c = f32(grass_hash(u32(i.x), u32(i.y + 1), seed) >> 8u);
    let d = f32(grass_hash(u32(i.x + 1), u32(i.y + 1), seed) >> 8u);
    return (a + (b - a) * s.x + (c - a) * s.y + (a - b - c + d) * s.x * s.y) / 16777216.0;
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
    @location(10) lit_as: vec4<f32>,
    @location(11) grown: vec4<f32>,
    @location(12) more: vec4<f32>,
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
    var grow = clamp((share - rank) / max(share * 0.3, 0.0001), 0.0, 1.0);
    var r = vec4<f32>(random) / 255.0;
    // How its blades are lit (`Blades`): none, as they always were.
    let styled = lit_as.x >= 0.0;
    let style = u32(max(lit_as.x, 0.0) + 0.5);
    let soft = select(0.0, f32(style & 255u) / 255.0, styled);
    let through = select(0.0, f32((style >> 8u) & 255u) / 255.0, styled);
    // A flower: its four numbers from its rank, shown only in its kind's drifts (a smooth
    // noise of the kind's own over the ground, thinned toward a drift's edge).
    let kind = u32(uvs.w);
    let flower = kind > 0u;
    let part = fract(uvs.w);
    let head = flower && part > 0.125;
    var tall = grown.x * (0.65 + 0.7 * r.x) * (0.6 + 0.4 * dense) * grow;
    var width = clamp(grown.x * 0.09, 0.008, 0.06) * grow / sqrt(keep);
    if styled {
        // Finer near the eye; wider as fewer are kept, so a far field is covered as a near one is, and shorter
        // over the last of its reach, so its far edge sinks into the ground and is no line.
        width = clamp(grown.x * 0.09, 0.008, 0.06) * (1.0 - 0.4 * soft) * grow / mix(sqrt(keep), keep, soft);
        tall *= mix(1.0, 0.35, soft * smoothstep(0.55, 1.0, distance / far));
    }
    if flower {
        r = fract(vec4<f32>(rank) * vec4<f32>(7919.31, 3571.77, 1291.13, 9973.57));
        // In its kind's drifts alone: thick inside one, none between two.
        if facing.y > 0.0 && grass_noise(at / facing.y, kind) < 0.6 + 0.1 * r.y {
            grow = 0.0;
        }
        tall = f32(random.a) / 255.0 * 2.0 * (0.8 + 0.4 * r.x) * (0.6 + 0.4 * dense) * grow;
        width = 0.012 * grow / sqrt(keep);
    }
    // Bent along its own lean and the wind's: the tip off its root by the lean times the
    // height, lower the more it leans.
    let way = r.w * 6.2831853;
    let lean = vec2<f32>(cos(way), sin(way)) * (0.12 + 0.3 * r.z) + grass_wind(root, row0.xyz, row2.xyz, way);
    let t = select(uvs.y, 1.0, head);
    let side = vec3<f32>(-facing.z, 0.0, facing.x);
    let local = side * (select(uvs.x, 0.0, head) * width * (1.0 - t)) + vec3<f32>(lean.x, 0.0, lean.y) * (tall * t * t);
    let off = vec3<f32>(dot(row0.xyz, local), dot(row1.xyz, local), dot(row2.xyz, local));
    var world = root + off + up * (tall * t * max(1.0 - 0.4 * dot(lean, lean), 0.3));
    let level = vec3<f32>(facing.x, 0.0, facing.z);
    var face = normalize(vec3<f32>(dot(row0.xyz, level), dot(row1.xyz, level), dot(row2.xyz, level)));
    // Its colour is its ground's (`grass_fragment`), each blade a little lighter or darker,
    // lighter to its tip, times the grass's own.
    var colour = linear(unorm8(tint).rgb) * (0.8 + 0.4 * r.y) * mix(0.85, 1.15, t);
    if styled {
        // Softer: blades nearer one brightness, their tips lighter and yellower.
        colour = linear(unorm8(tint).rgb) * (1.0 + (0.4 * r.y - 0.2) * (1.0 - 0.6 * soft)) * mix(vec3<f32>(0.8 - 0.35 * soft), vec3<f32>(1.0) + vec3<f32>(0.3, 0.28, 0.08) * soft, t);
    }
    var cut = -1.0;
    if head {
        // Its head, about its stem's tip: open to the sky, tilted its own way and toward
        // the sun; larger as fewer are kept. The cup stands along that, through its middle.
        let tilt = vec3<f32>(cos(way * 3.0), 0.0, sin(way * 3.0));
        let axis = normalize(vec3<f32>(0.0, 1.0, 0.0) + tilt * (0.25 + 0.5 * r.x) - view.sun.xyz * 0.4);
        let across = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), axis) + tilt * 0.001);
        let size = more.y * (0.8 + 0.4 * r.z) * grow / sqrt(sqrt(keep));
        if part < 0.375 {
            world += (across * uvs.x + cross(axis, across) * uvs.y) * size;
            face = axis;
            cut = 1.0 + 4.0 * f32(kind);
        } else {
            world += (across * (uvs.x * 0.85) + axis * (uvs.y * 0.5 + 0.3)) * size;
            face = cross(across, axis);
            cut = 2.0 + 4.0 * f32(kind);
        }
        colour = linear(vec3<f32>(random.rgb) / 255.0) * (0.85 + 0.3 * r.y);
    }
    let clip = view.clip * vec4<f32>(world, 1.0);
    // What the fragment reads beside: which square of a head of which kind it is (below 0:
    // a blade), how soft and how much light comes through, and how far along its reach it
    // is; and the ground's two tints.
    let reach = clamp(distance / far, 0.0, 1.0);
    let lit_so = vec4<f32>(cut, select(-1.0, soft, styled), through, reach);
    return Corner(clip, world, face, vec4<f32>(colour, 1.0), uvs.xy, own, vec4<f32>(n_ground, 0.0), lit_so, vec4<f32>(more.zw, 0.0, 0.0), at, world, vec4<f32>(row0.w, row1.w, row2.w, 1.0));
}

// Whether `at` (-1 to 1 both ways) is in a flower's open head of `petals` petals round its
// middle: each an oval from the middle outward.
fn grass_open(at: vec2<f32>, petals: u32) -> bool {
    var inside = dot(at, at) < 0.06;
    let wide = 2.2 / f32(petals);
    for (var i = 0u; i < petals; i++) {
        let turn = 6.2831853 * f32(i) / f32(petals);
        let along = vec2<f32>(cos(turn), sin(turn));
        let p = vec2<f32>((dot(at, along) - 0.52) / 0.46, (at.x * along.y - at.y * along.x) / wide);
        inside = inside || dot(p, p) < 1.0;
    }
    return inside;
}

// Whether `at` is in a flower's cup: three petals fanning up from the foot of its square.
fn grass_cup(at: vec2<f32>) -> bool {
    var inside = false;
    for (var i = -1; i < 2; i++) {
        let turn = 0.6 * f32(i);
        let along = vec2<f32>(sin(turn), cos(turn));
        let from_foot = at + vec2<f32>(0.0, 1.0);
        let p = vec2<f32>((dot(from_foot, along) - 0.95) / 0.95, (from_foot.x * along.y - from_foot.y * along.x) / 0.42);
        inside = inside || dot(p, p) < 1.0;
    }
    return inside;
}

// A blade lit mostly as the ground under it is (so a field reads as its ground from afar),
// a little by its own face, darker to its root; in the colour of the first layer it grows
// on as its picture looks from a few metres off, varied as the painted ground varies it.
@fragment
fn grass_fragment(corner: Corner, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let ground = normalize(corner.tangent.xyz);
    // Whether a head's square is under some six pixels across: no petals are cut then.
    let small = fwidth(corner.uv.x) + fwidth(corner.uv.y) > 0.6;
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
    var varied = clamp(picture.rgb * vec3<f32>(1.0 + v, 1.0 + v * 0.85, 1.0 + v * 0.6), vec3<f32>(0.0), vec3<f32>(1.0));
    // The ground's tints, as the painted ground tints itself (`painted_tinted`).
    if corner.emission.x > 0.5 {
        varied = painted_tinted(varied, corner.emission.xy, field.rg, 1.0);
    }
    // How far up its blade it is, and its colour, held to what they are at its corners: a pixel
    // `msaa` smooths may have its middle outside a blade finer than it.
    let up = saturate(corner.uv.y);
    let tinted = max(corner.color.rgb, vec3<f32>(0.0));
    var base = near_linear(floor(varied * 255.0 + 0.5) / 255.0) * tinted;
    let face = select(-corner.normal, corner.normal, front);
    var n = normalize(ground + normalize(face) * 0.4);
    var shade = mix(0.45, 1.0, up);
    var glow = vec3<f32>(0.0);
    let soft = corner.look.y;
    if soft >= 0.0 {
        // Soft blades: lit as their ground the more the softer and the farther, dark at
        // the root only near the eye, so a field's far edge is its ground's colour; and
        // the sun behind a blade comes through it, yellow-green, most at its tip.
        let far = smoothstep(0.25, 0.85, corner.look.w);
        n = normalize(ground + normalize(face) * 0.4 * (1.0 - soft) * (1.0 - far));
        shade = mix(mix(1.0 - 0.55 * (1.0 - 0.35 * soft), 1.0, up), 1.0, far);
        let seen = normalize(view.eye.xyz - corner.world);
        var sun = view.sun_color.rgb;
        if PHYSICAL && view.atmosphere.x > 0.5 { sun *= sky_sunlit(corner.world); }
        if view.shadowed.x > 0.5 { sun *= sun_reaches; }
        let back = max(dot(seen, view.sun.xyz), 0.0);
        glow = base * vec3<f32>(1.1, 1.0, 0.45) * sun * (corner.look.z * (0.08 + 0.7 * back * back) * up * (1.0 - far));
    }
    if corner.look.x > 0.0 {
        // A flower's head: petals cut out of its square while it is some pixels across (a
        // round fleck of its colour when it is fewer), a warm eye at its middle, lit by its
        // own face and its ground's, the sun coming through its petals.
        let code = u32(corner.look.x + 0.5);
        let cup = (code & 3u) == 2u;
        let kind = code >> 2u;
        var inside = dot(corner.uv, corner.uv) < 0.7;
        if !small {
            if cup {
                inside = grass_cup(corner.uv);
            } else {
                inside = grass_open(corner.uv, 4u + (kind * 3u) % 5u);
            }
        }
        if !inside {
            discard;
        }
        let eye = !cup && dot(corner.uv, corner.uv) < 0.05;
        base = select(corner.color.rgb * mix(0.75, 1.0, min(length(corner.uv), 1.0)), mix(corner.color.rgb, vec3<f32>(0.85, 0.55, 0.06), 0.75), eye);
        n = normalize(ground + normalize(face) * 0.8);
        shade = 1.0;
        let seen = normalize(view.eye.xyz - corner.world);
        var sun = view.sun_color.rgb;
        if PHYSICAL && view.atmosphere.x > 0.5 { sun *= sky_sunlit(corner.world); }
        if view.shadowed.x > 0.5 { sun *= sun_reaches; }
        let back = max(dot(seen, view.sun.xyz), 0.0);
        glow = base * sun * (max(corner.look.z, 0.3) * (0.15 + 0.6 * back * back));
    }
    if AO { shade *= open(corner.position, corner.world); }
    return lit(corner.world, n, base, shade, 0.9, 0.0, glow, sun_reaches, spot_reaches);
}
