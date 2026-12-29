// Owns what grows round the eye (`cover.rs`): in the skinned modules of a game that grows
// any alone (`stage::specialize`). A draw is a patch of ground with many copies of a
// model's part in one mesh, copy after copy; its word of joints is GROWN and more, its
// rows are the ground's, and its `shift` is which patch of which page it is. What a copy
// is grown by lies in the last rows of the frame's floats, counted up from the lowest:
// seven texels a kind's part at a level (`Growth` in `cover.rs`), and pages of the
// ground, 17 by 17 samples each: its height, its tone (a byte a channel, sRGB), its normal
// (12 bits each of x and z) and how much of each kind stands there (a byte each, three
// a number). All are whole numbers an f32 holds, so every device reads the same.
//
// A copy's place is its number in a sequence that spreads any first part of it evenly
// over the patch, so fewer are as even as all; one whose rank is past the share that stands
// there, or that the eye is too near or too far for, is shrunk to its root (no area,
// nothing drawn), and grows as its share does: nothing pops.
//
// Where a corner's place is worked out, two products summed are written as a `dot`: of
// `a * b + c * d` a compiler rounds the one product or the other away, each its own, and a
// blade is thinner than a pixel, so a last digit moves its edge past a sample.

const GROWN: u32 = 520192u;

var<private> grown_at: vec2<f32>;
var<private> grown_rows: array<vec4<f32>, 3>;

fn is_grown(word: u32) -> bool {
    return (word & 0x7ffffu) >= GROWN;
}

fn grown_texel(at: u32) -> vec4<f32> {
    return textureLoad(frame_floats, vec2<u32>(at % SKIN_ROW, textureDimensions(frame_floats).y - 1u - at / SKIN_ROW), 0);
}

fn grown_hash(a: u32, b: u32, seed: u32) -> u32 {
    var h = (a * 0x8da6b343u) ^ (b * 0xd8163841u) ^ (seed * 0xcb1ab31fu);
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return h;
}

// 0 to 1 of a whole number's upper bits.
fn grown_part(n: u32) -> f32 {
    return f32(n >> 8u) / 16777216.0;
}

// The byte `at` (0 to 2) of a whole number an f32 holds, 0 to 1.
fn grown_byte(whole: f32, at: u32) -> f32 {
    return f32((u32(whole) >> (at * 8u)) & 255u) / 255.0;
}

// `v` turned about up by the sine and cosine `turn`, then as up is turned to `up`.
fn grown_turned(v: vec3<f32>, turn: vec2<f32>, up: vec3<f32>) -> vec3<f32> {
    let p = vec3<f32>(dot(turn.yx, v.xz), v.y, dot(turn.yx, vec2<f32>(v.z, -v.x)));
    let axis = vec3<f32>(up.z, 0.0, -up.x);
    let across = cross(axis, p);
    return p + across + cross(axis, across) / (1.0 + up.y);
}

fn grown_in_world(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(grown_rows[0].xyz, v), dot(grown_rows[1].xyz, v), dot(grown_rows[2].xyz, v));
}

fn grown(corner: u32, code: u32, rest: vec3<f32>, normal: vec3<f32>, tangent: vec4<f32>) -> Bent {
    let kind = code * 7u;
    let many = grown_texel(kind);
    let land = grown_texel(kind + 1u);
    let seen = grown_texel(kind + 2u);
    let copy = corner / u32(many.x);
    // Which share is its kind's, how many texels a sample has, and patches a page's side.
    let packed = u32(land.x);
    let own = packed & 15u;
    let texels = (packed >> 4u) & 15u;
    let across = (packed >> 8u) & 31u;
    // The patch, and its lot: the same whichever page of the picture its ground lies in.
    let page = u32(grown_at.x);
    let patch_at = vec2<u32>(u32(grown_at.y) % across, u32(grown_at.y) / across);
    let head = grown_texel(page);
    let side = head.zw * 16.0 / f32(across);
    let whose = vec2<u32>(round((head.xy + land.yz) / side)) + patch_at;
    let lot = grown_hash(whose.x, whose.y, u32(many.w));
    let h = grown_hash(copy, lot, 7u);
    let r = vec4<f32>(vec4<u32>(h, h >> 8u, h >> 16u, h >> 24u) & vec4<u32>(255u)) / 255.0;
    // The sequence, begun at the patch's own place in it and laid its own way round.
    var spread = vec2<f32>(grown_part(copy * 3242174889u + lot), grown_part(copy * 2447445413u + (lot * 0x9e3779b1u)));
    if (lot & 1u) != 0u { spread = spread.yx; }
    if (lot & 2u) != 0u { spread.x = 1.0 - spread.x; }
    let jitter = (r.xy - 0.5) * 0.7 / sqrt(max(many.y, 1.0));
    var at = head.xy + (vec2<f32>(patch_at) + fract(spread + jitter)) * side;
    let sizes = grown_texel(kind + 3u);
    let stands = grown_texel(kind + 4u);
    let last = grown_texel(kind + 6u);
    if last.w > 0.0 {
        // In lines along the way its turn begins at: put over to the nearest.
        let over_to = vec2<f32>(cos(stands.x), -sin(stands.x));
        let line = dot(at, over_to) / last.w;
        at += over_to * ((round(line) - line) * last.w);
    }
    // The triangle of the ground it stands on, each cell split as the ground's mesh is.
    let cell = clamp((at - head.xy) / head.zw, vec2<f32>(0.0), vec2<f32>(16.0));
    let i = min(vec2<u32>(floor(cell)), vec2<u32>(15u));
    let f = cell - vec2<f32>(i);
    let first = page + 1u + (i.y * 17u + i.x) * texels;
    let over = f.x >= f.y;
    let a = first;
    let b = first + select(17u, 1u, over) * texels;
    let c = first + 18u * texels;
    let by = vec3<f32>(1.0 - max(f.x, f.y), abs(f.x - f.y), min(f.x, f.y));
    let ta = grown_texel(a);
    let tb = grown_texel(b);
    let tc = grown_texel(c);
    var shares = vec3<f32>(ta.w, tb.w, tc.w);
    if own > 2u {
        let word = own / 3u - 1u;
        shares = vec3<f32>(grown_texel(a + 1u)[word], grown_texel(b + 1u)[word], grown_texel(c + 1u)[word]);
    }
    let share = dot(by, vec3<f32>(grown_byte(shares.x, own % 3u), grown_byte(shares.y, own % 3u), grown_byte(shares.z, own % 3u)));
    let root = vec3<f32>(at.x, dot(by, vec3<f32>(ta.x, tb.x, tc.x)), at.y);
    let there = vec3<f32>(grown_rows[0].w, grown_rows[1].w, grown_rows[2].w) + grown_in_world(root);
    origin = there;
    let far = length(there - view.eye.xyz) / length(grown_rows[0].xyz);
    // How much of its kind stands here, seen from this far.
    var fade = clamp((seen.y - far) / max(seen.y - seen.x, 0.001), 0.0, 1.0);
    if seen.w > 0.0 {
        fade *= clamp((far - seen.z) / max(seen.w - seen.z, 0.001), 0.0, 1.0);
    }
    let rank = (f32(copy) + r.z) / (many.y * many.z);
    let grow = clamp(dot(vec2<f32>(share, rank), vec2<f32>(fade, -1.0)) / 0.12, 0.0, 1.0);
    // Where its patch goes from one level of its model to the next, some copies are of each:
    // the first part of a whole says how many are of the finer, then those of the coarser.
    let more = grown_hash(copy, lot, 11u);
    let q = vec4<f32>(vec4<u32>(more, more >> 8u, more >> 16u, more >> 24u) & vec4<u32>(255u)) / 256.0;
    let door = fract(grown_at.y) * 2.0;
    let other = door > 0.0 && ((door < 1.0) != (q.w < fract(door)));
    if other || grow <= 0.0 || abs(at.x) > land.y || abs(at.y) > land.z {
        return Bent(root, vec3<f32>(0.0, 1.0, 0.0), tangent);
    }
    let looks = grown_texel(kind + 5u);
    // As large as its kind is, lower where less of it stands, wider where fewer are kept.
    let size = mix(sizes.x, sizes.y, q.x) * grow;
    let wide = size * looks.w;
    let tall = size * mix(sizes.z, sizes.w, q.y) * mix(looks.x, 1.0, share);
    let angle = mix(stands.x, stands.y, q.z);
    let turn = vec2<f32>(sin(angle), cos(angle));
    // The ground's own normal there, smooth, and the way the copy is up.
    let packed_normals = vec3<u32>(vec3<f32>(ta.z, tb.z, tc.z));
    let nx = dot(by, vec3<f32>(packed_normals % vec3<u32>(4096u))) / 2047.0 - 1.0;
    let nz = dot(by, vec3<f32>(packed_normals / vec3<u32>(4096u))) / 2047.0 - 1.0;
    let ground = vec3<f32>(nx, sqrt(max(1.0 - dot(vec2<f32>(nx, nz), vec2<f32>(nx, nz)), 0.0001)), nz);
    let up = normalize(mix(vec3<f32>(0.0, 1.0, 0.0), ground, stands.z));
    var stood = grown_turned(rest * vec3<f32>(wide, tall, wide), turn, up) - up * (land.w * size);
    if stands.w > 0.0 {
        // As a placed kind leans (`swayed` in `frost_render`'s `scatter.rs`), by its height.
        let wind = wind_at(there.xz, clock());
        let flutter = 1.0 + 0.25 * sin(2.7 * clock() + 0.7 * (there.x + there.z) + 6.0 * q.w);
        let push = wind * (stands.w * 0.02 * flutter / (1.0 + 0.05 * length(wind)) * max(rest.y * tall, 0.0));
        let row0 = grown_rows[0].xyz;
        let row2 = grown_rows[2].xyz;
        stood += (row0 * push.x + row2 * push.y) / dot(row0, row0);
    }
    var faces = one_long(grown_turned(normal * vec3<f32>(tall, wide, tall), turn, up));
    let placed = root + stood;
    if (packed >> 13u) != 0u {
        // Both its sides are drawn: lit as the one the eye sees, and near edge on, where a hair
        // would turn it over, as the ground.
        let seen_from = view.eye.xyz - there - grown_in_world(stood);
        let facing = dot(grown_in_world(faces), seen_from) / max(length(seen_from) * length(grown_rows[0].xyz), 0.000001);
        let side = clamp(facing * 16.0, -1.0, 1.0);
        faces = faces * side + ground * (1.0 - abs(side));
    }
    faces = one_long(mix(faces, ground, looks.y));
    // The ground's colour, more of it to the root and with distance, as its own average is
    // to the ground's there; and each a little lighter or darker than the next.
    let tone = linear(vec3<f32>(
        dot(by, vec3<f32>(grown_byte(ta.y, 0u), grown_byte(tb.y, 0u), grown_byte(tc.y, 0u))),
        dot(by, vec3<f32>(grown_byte(ta.y, 1u), grown_byte(tb.y, 1u), grown_byte(tc.y, 1u))),
        dot(by, vec3<f32>(grown_byte(ta.y, 2u), grown_byte(tb.y, 2u), grown_byte(tc.y, 2u)))));
    // The part's average: its corners' times its picture's, which is its smallest level.
    let mean = last.rgb * linear(textureSampleLevel(base_picture, paint_sampler, vec2<f32>(0.5), 16.0).rgb);
    let told = tone.r + tone.g + tone.b > 0.0;
    let along = clamp(rest.y / max(looks.z, 0.001), 0.0, 1.0);
    let takes = looks.y * mix(1.0 - 0.6 * along, 1.0, smoothstep(0.3, 0.9, far / seen.y));
    let light = linear(corner_color.rgb) * mix(vec3<f32>(1.0), tone / max(mean, vec3<f32>(0.001)), select(0.0, takes, told)) * (0.9 + 0.2 * r.w);
    corner_color = vec4<f32>(encoded(light), corner_color.a);
    let run = one_long(grown_turned(tangent.xyz, turn, up));
    return Bent(placed, faces, vec4<f32>(select(tangent.xyz, run, tangent.w != 0.0), tangent.w));
}
