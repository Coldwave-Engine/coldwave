// Owns fur; reads shared View/paint as needed, the step's clock and its wind. No history.
// A thing's fur (`frost_render`'s `fur.rs`), in a module of its own pipelines alone
// (`stage::module` with `FUR`). A draw is a model's tufts, all of them or the first by rank,
// each a ribbon of a few hairs rooted on the body, bent by its root's joints as the body is.
// It stands along the body's normal, leans the way it is combed, faces the eye about its own
// run, and its hairs are drawn across it: so a hair is as fine as a pixel shows, and nothing
// is drawn in layers.
//
// Each corner of a tuft is at its root on the body (`rest`), with the body's normal and the way
// it is combed, a packed number each (`fur_way`), and how the root's uv moves for a step along
// that way and across it; the tangent's `w` is which tuft it is, over 1,048,576; the root's
// colour with how long it grows there in alpha, and `uvs`: the root's uv, then which side of
// the ribbon it is on (its sign) and how far up it (one more than 0 to 1), then where the
// middle of its lock is from the root, along the comb and across it, twelve bits each of the
// lock's reach. The thing's own four numbers are the fur's length (metres), how flat it lies,
// how curly it is and how much it clumps; its look's first two how wet it is and half how wide
// a tuft is (metres); its tile's last three how thick a hair is and, in sixteens, which copy of
// the coat this is, how many tufts are drawn from its first on, and the lock's reach.

// Hair that covers less of a pixel than this is not drawn there: it would hide the hair
// behind it and show nothing itself.
const FUR_LEAST = 0.2;

// What differs from one end of a tuft to the other is not `flat`: WebGL2 takes a triangle's
// last corner for it, and the others its first.
struct Hair {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    // The way the body faces at its root.
    @location(1) body: vec3<f32>,
    // The way it runs here, root to tip.
    @location(2) run: vec3<f32>,
    // Across the tuft (-1 to 1), up it (0 to 1), how much of it shows (none where it points at
    // the eye) and how much of it a `distance` pass shows (`MeshDraw::ahead`).
    @location(3) at: vec4<f32>,
    // The body's colour at its root, linear, and how much of it covers what is behind it.
    @location(4) colour: vec4<f32>,
    // Its own four numbers, 0 to 1.
    @location(5) @interpolate(flat) random: vec4<f32>,
    // How wet it is, how thick a hair is, how deep the fur is there (short hair lies on the
    // skin and shades nothing under it) and how many hairs the tuft shows.
    @location(6) said: vec4<f32>,
    // The thing's own light (`Emission`).
    // And whether it is a guard hair at the body's outline (0 to 1).
    @location(7) glow: vec4<f32>,
    // The place in the body's picture its root is at, moved across the tuft as the skin is;
    // and how much of the way from its middle to its side a pixel spans there, below 0 on a
    // mirror image (`handed`). Worked out from
    // the ribbon and not asked of its neighbours (`fwidth`): a card answers that otherwise from
    // one drawing to the next where triangles are as thin as these, and other cards otherwise.
    @location(8) uv: vec3<f32>,
    // Where the whole tuft is asked whether a light reaches it, among its hairs over its root:
    // asked where each pixel is, hair would light up along the body's own outline.
    @location(9) shaded: vec3<f32>,
    // How much of the body's picture a pixel spans there, how long the tuft is beside half its
    // breadth, how much is drawn of what is fine, and half how wide its drop is beside the same.
    @location(10) shape: vec4<f32>,
}

// The strand the light falls on, for `light`: the way it runs, how far up it is, how wet, and
// a number of its own (-0.5 to 0.5) its highlights are moved by.
var<private> strand: vec3<f32>;
var<private> strand_up: f32;
var<private> strand_wet: f32;
var<private> strand_own: f32;
// How deep the fur is: hair as short as a mouse's hardly glints.
var<private> strand_deep: f32;
// The drop there: the way its skin faces, and how much of the pixel it is.
var<private> bead: vec4<f32>;

// Four numbers from 0 to 1 that are tuft `id`'s, in whole numbers: the same on every device.
fn fur_random(id: u32) -> vec4<f32> {
    var h = id * 0x9E3779B1u + 0x165667B1u;
    var out: vec4<f32>;
    for (var i = 0; i < 4; i++) {
        h ^= h >> 16u;
        h *= 0x7FEB352Du;
        h ^= h >> 15u;
        h *= 0x846CA68Bu;
        h ^= h >> 16u;
        out[i] = f32(h >> 8u) / 16777216.0;
    }
    return out;
}

// A way `coat.rs` packed.
fn fur_way(code: f32) -> vec3<f32> {
    let word = u32(code);
    let p = vec2<f32>(f32(word & 4095u), f32(word >> 12u)) / 4095.0 * 2.0 - 1.0;
    let z = 1.0 - abs(p.x) - abs(p.y);
    let fold = max(-z, 0.0);
    return normalize(vec3<f32>(p.x - select(-fold, fold, p.x >= 0.0), p.y - select(-fold, fold, p.y >= 0.0), z));
}

@vertex
fn fur_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) rest: vec3<f32>,
    @location(1) rest_normal: vec3<f32>,
    @location(2) color: vec4<u32>,
    @location(7) uvs: vec4<f32>,
    @location(9) rest_tangent: vec4<f32>,
    @location(3) row0: vec4<f32>,
    @location(4) row1: vec4<f32>,
    @location(5) row2: vec4<f32>,
    @location(6) tint: vec4<u32>,
    @location(8) own: vec4<f32>,
    @location(10) look: vec4<f32>,
    @location(11) emission: vec4<f32>,
    @location(12) more: vec4<f32>,
    @location(13) skin: u32,
    @location(15) shift: vec2<f32>,
) -> Hair {
    let copy = floor(more.y / 16.0);
    let thick = more.y - 16.0 * copy;
    let id = u32(rest_tangent.w * 1048576.0 + 0.5);
    let r = fur_random(id + u32(copy) * 65536u);
    let up = abs(uvs.z) - 1.0;
    let side = sign(uvs.z);
    // Laid on the body at rest, then bent with it, each corner by the joints of the skin it
    // lies over: so hair goes round a bend, and not into it.
    let stands = fur_way(rest_normal.x);
    let way = fur_way(rest_tangent.x);
    let beside = cross(stands, way);
    let scale = length(vec3<f32>(row0.x, row1.x, row2.x));
    let grown = unorm8(color);
    // How much there is of what is fine (guard hairs, drops, pale tips, dark roots), by how many
    // pixels long the coat's hair is: finer than a pixel it flickers as it moves.
    let ahead_of = (view.clip * vec4<f32>(row0.w, row1.w, row2.w, 1.0)).w;
    let near = smoothstep(60.0, 105.0, own.x * scale * view.frame_pixel.w / max(view.frame_pixel.z * ahead_of, 0.0001));
    // Short hair sheds the rain: a wet animal's face is nearly dry.
    let wet = look.x * mix(1.0, mix(0.35, 1.0, smoothstep(0.1, 0.26, grown.a)), near);
    let joined = fur_joined(wet);
    // Short hair, on a face or a paw, lies along the skin, fine and even, and stands nowhere.
    let short = 1.0 - smoothstep(0.12, 0.5, grown.a);

    // Fewer tufts are drawn the farther the eye, the first by rank; the last of them are on
    // their way in, thinner.
    let shown = more.z;
    let grow = clamp((shown - f32(id)) / (0.2 * shown), 0.0, 1.0);
    // Each its own length, one in eight a few guard hairs that stand past the rest, out of
    // their lock too; a third as many below, where they would hang in a row,
    // and none far off.
    let below = select(1.0, step(r.w, 0.33), stands.y < -0.35);
    let guard = smoothstep(0.86, 0.9, r.y) * (1.0 - short) * below * near;
    var long = own.x * grown.a * mix(0.42 + 0.75 * r.x, 0.65 + 0.65 * r.x, guard) * (1.0 - 0.2 * wet);
    long *= 1.0 + 0.5 * short;
    // It leans from where it stands toward the way it is combed, more to its tip, an arc of a
    // circle: `lean` how flat, each its own way a little; wet, flat and all one way.
    let flat_too = max(0.85 * joined, 0.8 * short) * (1.0 - 0.6 * guard);
    let lean = clamp(mix(own.y, 1.0, flat_too) * (1.0 - 0.3 * guard) + mix((r.y - 0.5) * 0.25, (r.w - 0.5) * 0.5, guard) * (1.0 - flat_too), 0.0, 1.0);
    let first = 1.2 * lean;
    let last = min(first + 0.3 + 0.5 * (1.0 - lean), 1.6);
    let turn = (r.z - 0.5) * 0.8 * (1.0 - 0.7 * joined);
    let go = way * cos(turn) + beside * sin(turn);
    let chord = mix(first, last, 0.5 * up);
    let angle = mix(first, last, up);
    var at = rest + (stands * cos(chord) + go * sin(chord)) * (long * up);
    var run = (stands * cos(angle) + go * sin(angle)) * long;
    // A copy of the coat has each root moved over the skin, about as far as to the next.
    var moved = vec2<f32>(0.0);
    // How far apart locks are there: closer where hair is short (`coat.rs`).
    let long_here = max(grown.a, 0.06);
    let apart = more.w * sqrt(long_here * sqrt(long_here));
    if copy > 0.5 {
        moved = (fract(r.xy * vec2<f32>(71.3, 53.7)) * 2.0 - 1.0) * (0.15 * apart);
        at += way * moved.x + beside * moved.y;
    }
    // Drawn to the middle of its lock, more to its tip, and wound about its own run.
    let code = u32(uvs.w);
    let middle = (vec2<f32>(f32(code & 4095u), f32(code >> 12u)) / 4095.0 * 2.0 - 1.0) * more.w - moved;
    // No farther than most of its length: a lock of short hair leaves no skin bare.
    let far = max(length(middle), 0.0000001);
    let pull = (1.0 - 0.85 * guard) * mix(own.w, 1.0, 0.95 * joined) * min(1.0, 0.7 * long / far) * (way * (middle.x * mix(1.0, 0.25, joined)) + beside * middle.y);
    at += pull * up * up;
    run += pull * 2.0 * up;
    let wound = 6.2831853 * (r.z + up * (0.5 + 1.5 * own.z));
    let radius = own.z * (1.0 - joined) * (1.0 - short) * 0.16 * long;
    at += (beside * cos(wound) + stands * sin(wound)) * (radius * up);
    run += (stands * cos(wound) - beside * sin(wound)) * (radius * up * 6.2831853 * (0.5 + 1.5 * own.z));
    var normal = stands;
    if SKIN {
        let skinned = bent(index, skin, at, stands, vec4<f32>(run, 1.0));
        at = skinned.position;
        normal = skinned.normal;
        run = skinned.tangent.xyz;
    }
    let p = vec4<f32>(at, 1.0);
    at = vec3<f32>(dot(row0, p), dot(row1, p), dot(row2, p));
    run = vec3<f32>(dot(row0.xyz, run), dot(row1.xyz, run), dot(row2.xyz, run));
    let out = normalize(turned_normal(row0.xyz, row1.xyz, row2.xyz, normal));
    long *= scale;
    // The wind lays it over, its tip most.
    let blown = wind_at(at.xz, clock());
    let push = blown * (0.05 / (1.0 + 0.12 * length(blown))) * (1.0 + 0.4 * sin(5.0 * clock() + 6.2831853 * r.w));
    at += vec3<f32>(push.x, 0.0, push.y) * (long * up * up * (1.0 - 0.8 * wet));
    // A long one is bent a little by its weight.
    at.y -= 0.16 * guard * long * up * up;
    run = normalize(run - vec3<f32>(0.0, 0.32 * guard * up, 0.0) * length(run));

    // A ribbon across the eye's line, never under a pixel and a half wide: what it is less
    // than that it covers less, so a far strand fades and does not crawl.
    let on_screen = view.clip * vec4<f32>(at, 1.0);
    let ahead = on_screen.w;
    let pixel = view.frame_pixel.z * ahead / max(view.frame_pixel.w, 0.0001);
    // Shorter hair grows in narrower tufts (`coat.rs`), and none is broad beside its length
    // but where it is a few pixels; one seen from its end is drawn a little broader.
    let seen = normalize(view.eye.xyz - at);
    let turned = cross(run, seen);
    let broad = mix(1.0, 0.26, guard) * min(look.y * sqrt(grown.a), max(0.18 * long, min(3.5 * pixel, mix(0.5, 0.25, short) * long)));
    // Wet, a tuft is a lock: narrow, and seen from its end a point and no leaf.
    let end = clamp(length(turned), mix(0.6, 0.8, joined), 1.0);
    let real = max(broad * mix(0.4, 1.0, grow) * mix(1.0, 0.5, joined) / end, 0.0000001);
    let wide = max(real, 0.75 * pixel);
    let hand = handed(row0.xyz, row1.xyz, row2.xyz);
    let across = hand * normalize(turned + vec3<f32>(0.0, 1e-9, 0.0));
    // How many pixels a metre across it is, over the picture and up it: on the picture its run
    // is square to that, so from pixel to pixel its breadth passes this way alone.
    let aside = view.clip * vec4<f32>(across, 0.0);
    let pixels = (aside.xy * ahead - on_screen.xy * aside.w) / (ahead * ahead) / view.frame_pixel.xy * view.frame_pixel.w;
    let spans = (abs(pixels.x) + abs(pixels.y)) / max(dot(pixels, pixels) * wide, 0.0000001);

    // What is rooted between locks lies in their shade, so a coat has its light and dark from
    // afar too.
    let between = smoothstep(0.2, 0.55, far / apart) * (1.0 - short) * mix(0.35, mix(0.6, 0.3, near), joined);
    let colour = linear(grown.rgb * unorm8(tint).rgb) * (1.0 - between);
    // Each hair is the colour of the skin under its own root, across the tuft too.
    let uv = uvs.xy + rest_normal.yz * moved.x + rest_tangent.yz * (moved.y - side * broad / max(scale, 0.000001));
    // Hair a few pixels long is what the body's own picture shows already, and seen from above
    // it would be a dot: it is drawn round the body's edge alone.
    let above = smoothstep(0.25, 0.7, dot(out, seen));
    let tall = smoothstep(2.0, 7.0, long * mix(1.0, mix(0.35, 0.7, near * (1.0 - short)), above) / pixel);
    let cover = look.w * (real / wide) * tall * smoothstep(0.0, 0.5, grow);
    // What is rooted on the far side of the body is behind it, but for the hair round its edge;
    // and what covers too little to be drawn is nowhere: neither has breadth, so no pixel.
    let none = dot(out, seen) < -0.45 || cover < FUR_LEAST;
    // Rain hangs in a drop at the tip of three in five of the coat's own long hairs round a wet
    // body's edge (some dozens in all), where it is two pixels wide or more: the ribbon there
    // is as wide as the drop.
    let edge = guard * smoothstep(0.75, 0.35, abs(dot(out, seen)));
    let hangs = joined * edge * step(copy, 0.5) * step(fract(r.w * 23.0), 0.6);
    let full = mix(0.021, 0.03, r.x) * own.x * scale;
    let drop = full * smoothstep(0.15, 0.4, hangs) * smoothstep(0.9, 1.5, full / pixel);
    let half_wide = max(wide, drop + select(0.0, pixel, drop > 0.0));
    let world = at + across * (side * select(half_wide, 0.0, none));
    return Hair(
        view.clip * vec4<f32>(world, 1.0),
        world,
        out,
        run,
        vec4<f32>(side * half_wide / wide, up, smoothstep(0.35, 0.75, length(turned)), more.x),
        vec4<f32>(colour, cover),
        r,
        vec4<f32>(wet, thick, smoothstep(0.1, 0.7, grown.a), clamp(1.6 * broad / pixel, 2.0, 8.0)),
        vec4<f32>(emission.rgb, edge),
        vec3<f32>(paint_uv(uv + shift), hand * spans),
        at + out * (0.4 * long),
        vec4<f32>(length(rest_normal.yz) * pixel / max(scale, 0.000001), long / wide, near, drop / wide),
    );
}

// The hairs of a tuft at `at` (across it and up it), `wide` how much of its breadth a pixel
// spans: how much of the pixel they cover, how bright the ones seen are beside each other, and
// how far up its own length each is. There are `count`, as many as are each more than a pixel
// wide, the last on its way in.
fn fur_hairs(at: vec2<f32>, wide: f32, r: vec4<f32>, thick: f32, wet: f32, count: f32, whole: f32) -> vec3<f32> {
    var cover = 0.0;
    var bright = 1.0;
    var along = at.y;
    // Thinner than it is made (`thick` under 1), a hair finer than a pixel would cover too
    // little of one to be drawn: it stays a pixel wide, and as many fewer are drawn.
    let drawn = max(thick, min(count * wide, 1.0));
    let kept = thick / drawn;
    for (var i = 0; i < 8 && f32(i) < count; i++) {
        let k = f32(i);
        let own = fract(r * (vec4<f32>(7.13, 11.71, 5.37, 13.93) * (k + 1.0)));
        // Each from its own place at the root to its own at the tip, all to one when wet.
        let foot = 1.8 * fract(r.x + k * 0.618034) - 0.9;
        let tip = mix(clamp(foot * 0.8 + (own.y - 0.5) * 0.9, -0.95, 0.95), 0.0, max(wet, whole));
        let middle = mix(foot, tip, at.y) + (own.w - 0.5) * 0.8 * at.y * (1.0 - at.y);
        // And to its own length, thinner all the way to its point: finer than a pixel, it
        // covers as much less of one.
        let part = at.y / mix(0.45, 1.0, max(own.z, whole));
        let left = clamp(1.0 - part, 0.0, 1.0);
        let half_wide = 0.5 / count * drawn * mix(sqrt(left), left, whole) * mix(1.0, 1.8, wet);
        let edge = clamp((half_wide + 0.5 * wide - abs(at.x - middle)) / wide, 0.0, 1.0);
        let stays = clamp((1.2 * kept - own.x) / 0.2, 0.0, 1.0);
        let one = edge * min(2.0 * half_wide / wide, 1.0) * clamp(count - k, 0.0, 1.0) * stays;
        bright = mix(bright, mix(0.62, 0.45, wet) + mix(0.76, 1.0, wet) * own.y, one);
        along = mix(along, min(part, 1.0), one);
        cover += one * (1.0 - cover);
    }
    return vec3<f32>(cover, bright, along);
}

// What a pixel shows of a tuft: `fur_hairs`' three with how much of the pixel is covered, and a
// drop at its end: where in the drop the pixel is and how much of it.
struct Shown {
    hairs: vec3<f32>,
    in_drop: vec2<f32>,
    drop: f32,
}

fn fur_shown(hair: Hair, joined: f32) -> Shown {
    let wide = max(abs(hair.uv.z), 0.0001);
    let held = hair.shape.w;
    var hairs: vec3<f32>;
    if held > 0.0 {
        // It holds a drop, and is not yet at its point where the drop is.
        hairs = fur_hairs(vec2<f32>(hair.at.x, 0.45 * hair.at.y), wide, hair.random, hair.said.y, joined, hair.said.w, 1.0);
    } else {
        // (Two calls, and not one of a value picked: with one, Chrome's WebGPU on Metal draws
        // hair up to 15 levels off the native picture.)
        hairs = fur_hairs(hair.at.xy, wide, hair.random, hair.said.y, joined, hair.said.w, hair.glow.w);
    }
    hairs.x *= smoothstep(0.0, 0.12, hair.at.y) * hair.colour.a * hair.at.z;
    if held <= 0.0 { return Shown(hairs, vec2<f32>(0.0), 0.0); }
    let in_drop = vec2<f32>(hair.at.x * sign(hair.uv.z), (hair.at.y - 1.0) * hair.shape.y + held) / held;
    let drop = clamp((1.0 - length(in_drop)) * held / wide + 0.5, 0.0, 1.0) * hair.at.z;
    hairs.x = max(hairs.x, drop);
    return Shown(hairs, in_drop, drop);
}

// How hard hair gathers in points that is `wet`: long before it is soaked.
fn fur_joined(wet: f32) -> f32 {
    return smoothstep(0.0, 0.6, wet);
}

// How far ahead the coat is, where the lit pass draws it: what a `distance` pass writes of it.
// A small one goes from there by its thin hair first.
fn fur_ahead(hair: Hair) -> vec4<f32> {
    if fur_shown(hair, fur_joined(hair.said.x)).hairs.x < mix(1.01, FUR_LEAST, hair.at.w) { discard; }
    return ahead_bytes(hair.world);
}

@fragment
fn fur_distance_fragment(hair: Hair) -> @location(0) vec4<f32> {
    return fur_ahead(hair);
}

@fragment
fn fur_fragment(hair: Hair) -> @location(0) vec4<f32> {
    let body = normalize(hair.body);
    let wet = hair.said.x;
    let joined = fur_joined(wet);
    let edge = hair.glow.w;
    let shows = fur_shown(hair, joined);
    let hairs = shows.hairs;
    let cover = hairs.x;
    let up = hairs.z;
    let drop = shows.drop;
    // It hides what is drawn after it and lies behind it, but where a hair hardly covers.
    if cover < FUR_LEAST { discard; }
    let sun_reaches = sunlit(hair.shaded + body * view.shadowed.y, hair.shaded, body);
    let spot_reaches = spotlit(hair.shaded, body);

    strand = normalize(hair.run);
    let height = mix(1.0, up, hair.said.z);
    strand_up = height;
    strand_wet = wet;
    strand_own = hair.random.x - 0.5;
    strand_deep = mix(0.25, 1.0, hair.said.z);
    // Its normal: the body's, turned a little to the eye about its own run, as a round hair's.
    let seen = normalize(view.eye.xyz - hair.world);
    let round = normalize(seen - strand * dot(seen, strand) + body * 0.001);
    let n = normalize(body * 0.8 + round * 0.35);
    // Dark at the root, where the fur above shades it, and lighter to its tip.
    var shade = mix(mix(0.38, 0.2, joined * hair.shape.z), 1.0, smoothstep(0.0, mix(0.6, 0.75, joined * hair.shape.z), height));
    if AO { shade *= mix(1.0, open(hair.position, hair.world), 0.7); }
    // The body's picture where it is rooted, at the level two pixels span of it.
    let size = vec2<f32>(textureDimensions(base_picture, 0));
    let level = log2(max(max(size.x, size.y) * hair.shape.x * 2.0, 1.0));
    let picture = linear(textureSampleLevel(base_picture, paint_sampler, hair.uv.xy, level).rgb);
    // Its own shade, and lighter to its point, where light has gone through less of it.
    let own = hair.colour.rgb * picture;
    let pale = mix(own, sqrt(own), mix(0.38 * height, mix(0.11 * height, 0.75 * height * height * height, hair.shape.z), joined));
    let base = min(pale * mix(1.0, hairs.y, strand_deep), vec3<f32>(0.95)) * mix(vec3<f32>(1.0), mix(vec3<f32>(0.62, 0.5, 0.4), mix(vec3<f32>(0.5, 0.4, 0.32), vec3<f32>(0.95, 0.88, 0.8), height * height), hair.shape.z), wet);
    let ridge = smoothstep(0.55, 0.0, abs(hair.at.x) / max(1.0 - hair.at.y, 0.15)) * smoothstep(0.35, 0.8, fract(hair.random.w * 7.0));
    var glow = hair.glow.rgb + fur_rim(seen, body, base, height) * mix(1.0, 2.8, edge);
    // Wet, the sky lies along each lock's own ridge, a streak and no film.
    if joined > 0.0 {
        let facing = normalize(body * 0.7 + round * 0.7);
        let grazing = 1.0 - clamp(dot(facing, seen), 0.0, 1.0);
        glow += fur_sky(reflect(-seen, facing)) * (joined * height * ridge * (0.10 + 0.6 * grazing * grazing * grazing));
    }
    // The drop is clear: dark in its middle, the sky behind gathered along its lower side, and
    // one bright point of each lamp (`light`), or of the sky above.
    bead = vec4<f32>(0.0);
    if drop > 0.0 {
        let in_drop = shows.in_drop;
        let bulge = normalize(cross(strand, seen) * in_drop.x + strand * in_drop.y + seen * sqrt(max(1.0 - dot(in_drop, in_drop), 0.02)));
        bead = vec4<f32>(bulge, drop);
        let point = smoothstep(0.9, 0.985, dot(bulge, normalize(seen + vec3<f32>(0.0, 0.9, 0.0))));
        let below = smoothstep(0.0, 0.9, -bulge.y) * smoothstep(0.3, 0.9, length(in_drop));
        glow = mix(glow, fur_sky(vec3<f32>(0.0, 1.0, 0.0)) * (2.6 * point + 0.9 * below + 0.04), drop);
    }
    let shown = lit(hair.world, n, base * (1.0 - 0.94 * drop), shade, mix(0.75, 0.35, wet), 0.0, glow, sun_reaches, spot_reaches);
    return vec4<f32>(shown.rgb * cover, cover * (1.0 - 0.55 * drop));
}

// The sky a wet thing mirrors toward `towards`.
fn fur_sky(towards: vec3<f32>) -> vec3<f32> {
    if PHYSICAL && view.atmosphere.x > 0.5 { return sky_reflection(towards, 0.25); }
    if view.sky[0].w > 0.5 { return sky_seen(towards); }
    return view.ambient.rgb;
}

// The sky's light through a strand's fine end round the body's edge, from behind: its rim.
fn fur_rim(seen: vec3<f32>, body: vec3<f32>, base: vec3<f32>, up: f32) -> vec3<f32> {
    let edge = 1.0 - clamp(dot(body, seen), 0.0, 1.0);
    let behind = normalize(vec3<f32>(0.0, 0.35, 0.0) - seen);
    let through = sqrt(base) * (edge * edge * edge * up * up * 1.8 * strand_deep);
    if PHYSICAL && view.atmosphere.x > 0.5 { return sky_ambient(behind) * through; }
    return fur_sky(behind) * through;
}

// What one light gives a strand, in place of `reflected`: a hair is lit across its run and
// not along it, the light goes some way round the body among the hairs and less far down to
// the root, two highlights lie along it (the light's own colour off its scales, then the
// hair's own from inside it, moved toward the tip), and light from behind comes through.
fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let along = dot(strand, towards);
    let across = sqrt(max(1.0 - along * along, 0.0));
    let facing = dot(n, towards);
    let round = smoothstep(-0.4, 1.0, facing);
    let through = exp(-1.7 * (1.0 - strand_up) / max(facing + 0.4, 0.25));
    let diffuse = base * (mix(across, 1.0, 0.3) * round * through);
    let half_way = normalize(towards + seen);
    let first = normalize(strand + n * (strand_own * 0.3 - 0.12));
    let second = normalize(strand + n * (strand_own * 0.3 + 0.18));
    let a = dot(first, half_way);
    let b = dot(second, half_way);
    let sharp = pow(max(1.0 - a * a, 0.0), mix(45.0, 70.0, strand_wet));
    let broad = pow(max(1.0 - b * b, 0.0), mix(9.0, 24.0, strand_wet));
    let shine = (vec3<f32>(sharp * mix(0.10, 0.28, strand_wet)) + base * (broad * mix(0.45, 0.6, strand_wet)))
        * (smoothstep(-0.1, 0.6, facing) * mix(0.3, 1.0, strand_up) * strand_deep);
    let behind = max(dot(-seen, towards), 0.0);
    let edge = 1.0 - abs(dot(n, seen));
    let lit_through = sqrt(base) * (behind * behind * edge * edge * strand_up * across * (1.0 - 0.4 * strand_wet));
    // A drop bends what is behind it to its other side: a lamp there is a point in it.
    let bent_to = dot(normalize(-seen - bead.xyz * 0.7), towards);
    let point = bead.w * 6.0 * smoothstep(0.965, 0.995, bent_to);
    return (diffuse + shine) * radiance * reach + (lit_through + point) * radiance * mix(reach, 1.0, 0.3);
}
