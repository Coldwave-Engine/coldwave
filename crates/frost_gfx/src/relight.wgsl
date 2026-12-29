// Live light on the card (`[render.baked] live`, `relight.rs`): the bake's own tracer, ray
// for ray, run where the backend has compute. Each step `trace` gathers what each of the
// step's probes sees, one workgroup a probe, against the grid as the step began; `settle`
// moves each half way to it, fills the closed probes again from their open neighbours,
// and writes their texels into the grid's texture, the one the lit pass reads.
//
// Twins (frost_render, `bake/`): `walk` is `Bvh::cast` (bvh.rs), `meet` `Tracer::cast`,
// `direct`, `given_back` and `probe` the same names in trace.rs, `importance`, `choice`,
// `density` and `draw` the light tree's in glow.rs, `grid_light` `Baked::light`
// (frost_gfx's baked.rs), `settle` `Live::step` and `fill_closed` (live.rs, trace.rs).
// Only `f32` here where the processor sums in `f64`: a frame agrees with the processor's
// to a few parts in ten thousand, not to the bit (tests/relight.rs in frost_render).
//
// Every buffer is words (`relight.rs` lays them out): the scene, made once (and again when
// a moving thing brings a shape not seen before); the frame's light and moving things; the
// step's probes, bound at the step's own offset; the grid as the card keeps it, twenty
// floats a probe; and what each probe of the step gathered.

@group(0) @binding(0) var<storage, read> scene: array<u32>;
@group(0) @binding(1) var<storage, read> frame: array<u32>;
@group(0) @binding(2) var<storage, read> taken: array<u32>;
@group(0) @binding(3) var<storage, read_write> grid: array<f32>;
@group(0) @binding(4) var<storage, read_write> traced: array<f32>;
@group(0) @binding(5) var volume: texture_storage_3d<rgba16float, write>;

const LIFT: f32 = 0.002;
const ALBEDO: f32 = 0.95;
const FOUR_PI: f32 = 12.566371;
const RAY: f32 = 0.07957747;
const Y0: f32 = 0.282095;
const Y1: f32 = 0.488603;
const NONE: u32 = 0xffffffffu;
const STEADY: f32 = 0.5;
const BIG: f32 = 0x1.fffffep+127f;
// Floats a probe in `grid`: red, green, blue `[a, bx, by, bz]`, then its eight shares.
const PROBE: u32 = 20u;
// Floats a probe of the step in `traced`: twelve harmonics, six shares of sky, and three for
// each ray that met a back less, round the eye, one for each that met nothing.
const GATHERED: u32 = 20u;
const THREADS: u32 = 64u;

// The scene's head (`relight::scene`).
const S_NODES: u32 = 0u;
const S_TRIS: u32 = 1u;
const S_INFO: u32 = 2u;
const S_SURFACES: u32 = 3u;
const S_GLOW: u32 = 4u;
const S_GLOWS: u32 = 5u;
const S_GLOW_TRIS: u32 = 6u;
const S_LEVELS: u32 = 7u;
const S_CLOSED: u32 = 8u;
const S_LEVEL_AT: u32 = 9u;
const S_FACES: u32 = 14u;
const S_OUTDOORS: u32 = 15u;
// The frame's head (`relight::frame`).
const F_AMBIENT: u32 = 0u;
const F_SUN: u32 = 3u;
const F_SUN_COLOR: u32 = 6u;
const F_LIGHTS: u32 = 9u;
const F_RAYS: u32 = 10u;
const F_GLOWS: u32 = 11u;
const F_GRIDS: u32 = 12u;
const F_INSTANCES: u32 = 13u;
const F_SLAB: u32 = 14u;
const F_SKY: u32 = 15u;
const F_WHOLE: u32 = 16u;
const F_SH: u32 = 22u;
const F_LIGHTS_AT: u32 = 49u;
const F_RAYS_AT: u32 = 50u;
const F_GLOWS_AT: u32 = 51u;
const F_INSTANCES_AT: u32 = 52u;
const F_STOPS_AT: u32 = 53u;
const F_EYE_AT: u32 = 54u;
const F_HEADS: u32 = 56u;
const HEAD: u32 = 12u;
const LIGHT: u32 = 14u;
const INSTANCE: u32 = 33u;

// A still triangle's record: its normal, its surface, its leaf in the light tree (NONE
// when it does not glow) and its three corners.
const INFO: u32 = 14u;
fn info(triangle: u32) -> u32 {
    return scene[S_INFO] + INFO * triangle;
}

fn sf(i: u32) -> f32 {
    return bitcast<f32>(scene[i]);
}
fn sv(i: u32) -> vec3<f32> {
    return vec3<f32>(sf(i), sf(i + 1u), sf(i + 2u));
}
fn ff(i: u32) -> f32 {
    return bitcast<f32>(frame[i]);
}
fn fv(i: u32) -> vec3<f32> {
    return vec3<f32>(ff(i), ff(i + 1u), ff(i + 2u));
}

// What a ray met in one tree: how far, the triangle by its number, and
// whether it met the side its corners wind round anticlockwise.
struct Met {
    found: bool,
    t: f32,
    triangle: u32,
    front: bool,
    // The word its corners start at: a tree keeps its triangles in its own order, not by number.
    corners: u32,
}

// Where the ray enters a node's box before `most` (`x`), and whether it does (`y` > 0).
fn enters(node: u32, at: vec3<f32>, inverse: vec3<f32>, most: f32) -> vec2<f32> {
    let a = (sv(node) - at) * inverse;
    let b = (sv(node + 3u) - at) * inverse;
    let low = min(a, b);
    let high = max(a, b);
    let near = max(0.0, max(low.x, max(low.y, low.z)));
    let far = min(most, min(high.x, min(high.y, high.z)));
    return vec2<f32>(near, select(0.0, 1.0, near <= far));
}

// Möller and Trumbore's test against the triangle at word `tri`: how far (`x`, 0 for none)
// and from which side (`y` > 0 the front).
fn meets(tri: u32, at: vec3<f32>, dir: vec3<f32>) -> vec2<f32> {
    let a = sv(tri);
    let e1 = sv(tri + 3u) - a;
    let e2 = sv(tri + 6u) - a;
    let p = cross(dir, e2);
    let det = dot(e1, p);
    if abs(det) < 1e-12 {
        return vec2<f32>(0.0);
    }
    let inv = 1.0 / det;
    let s = at - a;
    let u = dot(s, p) * inv;
    if u < 0.0 || u > 1.0 {
        return vec2<f32>(0.0);
    }
    let q = cross(s, e1);
    let v = dot(dir, q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return vec2<f32>(0.0);
    }
    let t = dot(e2, q) * inv;
    return vec2<f32>(select(0.0, t, t > 0.0), select(0.0, 1.0, det > 0.0));
}

// The first triangle of the tree whose nodes start at word `nodes` and triangles at `tris`
// that the ray from `at` along `dir` meets before `most`; with `early`, the first found.
fn walk(nodes: u32, tris: u32, at: vec3<f32>, dir: vec3<f32>, most_in: f32, early: bool) -> Met {
    var best = Met(false, 0.0, 0u, false, 0u);
    var most = most_in;
    let inverse = vec3<f32>(
        select(1.0 / dir.x, BIG, dir.x == 0.0),
        select(1.0 / dir.y, BIG, dir.y == 0.0),
        select(1.0 / dir.z, BIG, dir.z == 0.0),
    );
    var stack: array<u32, 64>;
    stack[0] = 0u;
    // A tree of nothing starts at 0.
    var depth = select(0u, 1u, nodes != 0u);
    while depth > 0u {
        depth -= 1u;
        let node = nodes + 8u * stack[depth];
        if enters(node, at, inverse, most).y == 0.0 {
            continue;
        }
        let first = scene[node + 6u];
        let count = scene[node + 7u];
        if count > 0u {
            for (var k = first; k < first + count; k++) {
                let tri = tris + 10u * k;
                let hit = meets(tri, at, dir);
                if hit.x > 0.0 {
                    let id = scene[tri + 9u];
                    if hit.x < most || (hit.x == most && best.found && id < best.triangle) {
                        most = hit.x;
                        best = Met(true, hit.x, id, hit.y > 0.0, tri);
                        if early {
                            return best;
                        }
                    }
                }
            }
            continue;
        }
        let l = enters(nodes + 8u * first, at, inverse, most);
        let r = enters(nodes + 8u * (first + 1u), at, inverse, most);
        // The farther first onto the stack, so the nearer is walked first.
        var near = first;
        var far = NONE;
        if l.y > 0.0 && r.y > 0.0 {
            if r.x < l.x {
                near = first + 1u;
                far = first;
            } else {
                far = first + 1u;
            }
        } else if r.y > 0.0 {
            near = first + 1u;
        } else if l.y == 0.0 {
            continue;
        }
        if far != NONE && depth < 64u {
            stack[depth] = far;
            depth += 1u;
        }
        if depth < 64u {
            stack[depth] = near;
            depth += 1u;
        }
    }
    return best;
}

// What a ray met, still or moving: how far, on which side, the surface's normal, colour,
// glow and whether both its sides are lit, and the still triangle (NONE for a moving one,
// which no glow is drawn on).
struct Hit {
    found: bool,
    t: f32,
    front: bool,
    normal: vec3<f32>,
    albedo: vec3<f32>,
    glow: vec3<f32>,
    both: bool,
    triangle: u32,
    // Among leaves, which are lit from every side.
    leaves: bool,
}

fn surface_hit(met: Met, normal: vec3<f32>, surface: u32, triangle: u32) -> Hit {
    let s = surface;
    return Hit(true, met.t, met.front, normal, sv(s), sv(s + 3u), scene[s + 6u] != 0u, triangle, false);
}

// An instance's affine rows (twelve words from `at`) applied to a point, or (`w` 0) a way.
fn rows(at: u32, p: vec3<f32>, w: f32) -> vec3<f32> {
    let p4 = vec4<f32>(p, w);
    let x = vec4<f32>(ff(at), ff(at + 1u), ff(at + 2u), ff(at + 3u));
    let y = vec4<f32>(ff(at + 4u), ff(at + 5u), ff(at + 6u), ff(at + 7u));
    let z = vec4<f32>(ff(at + 8u), ff(at + 9u), ff(at + 10u), ff(at + 11u));
    return vec3<f32>(dot(x, p4), dot(y, p4), dot(z, p4));
}

// What a ray from `at` along `dir` meets first within `most` but the ground and its leaves
// (`seek`); with `early`, the first found. A moving thing is its shape's tree, the ray
// taken into its own space.
fn meet(at: vec3<f32>, dir: vec3<f32>, most: f32, early: bool) -> Hit {
    var hit = Hit(false, 0.0, false, vec3<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), false, NONE, false);
    let still = walk(scene[S_NODES], scene[S_TRIS], at, dir, most, early);
    var reach = most;
    if still.found {
        let info = info(still.triangle);
        let surface = scene[S_SURFACES] + 7u * scene[info + 3u];
        hit = surface_hit(still, sv(info), surface, still.triangle);
        if early {
            return hit;
        }
        reach = still.t;
    }
    let count = frame[F_INSTANCES];
    for (var i = 0u; i < count; i++) {
        let base = frame[F_INSTANCES_AT] + INSTANCE * i;
        let met = walk(frame[base + 24u], frame[base + 25u], rows(base, at, 1.0), rows(base, dir, 0.0), reach, early);
        if met.found {
            // Its normal from its corners placed in the world, as the processor makes it.
            let tri = met.corners;
            let a = rows(base + 12u, sv(tri), 1.0);
            let n = cross(rows(base + 12u, sv(tri + 3u), 1.0) - a, rows(base + 12u, sv(tri + 6u), 1.0) - a);
            let normal = n / max(sqrt(dot(n, n)), 1e-30);
            // Its front in the world too: a thing scaled by a negative turns its winding.
            let front = dot(dir, n) < 0.0;
            let s = base + 26u;
            hit = Hit(true, met.t, front, normal, fv(s), fv(s + 3u), frame[s + 6u] != 0u, NONE, false);
            if early {
                return hit;
            }
            reach = met.t;
        }
    }
    let outdoors = scene[S_OUTDOORS];
    if outdoors != 0u && scene[outdoors + 3u] != 0u {
        let stood = stand(at, dir, reach, early);
        if stood.found {
            return stood;
        }
    }
    return hit;
}

// The light of the sun and the lights that reaches a surface at `at` facing `n`, each only
// where nothing stands between, but for what is as near a lamp as its bulb. Among `leaves`
// half of it, whichever way it comes.
fn direct(at: vec3<f32>, n: vec3<f32>, leaves: bool) -> vec3<f32> {
    let lift = select(LIFT, LAND_LIFT, scene[S_OUTDOORS] != 0u);
    let source = select(at + n * lift, at, leaves);
    var sum = vec3<f32>(0.0);
    let towards = -fv(F_SUN);
    let color = fv(F_SUN_COLOR);
    let facing = select(dot(n, towards), 0.5, leaves);
    if facing > 0.0 && any(color != vec3<f32>(0.0)) {
        sum += color * (facing * clear(source, towards, BIG));
    }
    let lights = frame[F_LIGHTS];
    for (var i = 0u; i < lights; i++) {
        let l = frame[F_LIGHTS_AT] + LIGHT * i;
        let to = fv(l) - at;
        let distance = sqrt(dot(to, to));
        let fade = max(1.0 - distance / ff(l + 3u), 0.0);
        if fade <= 0.0 || distance <= 0.0001 {
            continue;
        }
        let from_lamp = to / distance;
        let lit = select(dot(n, from_lamp), 0.5, leaves);
        if lit <= 0.0 {
            continue;
        }
        var strength = fade * fade * lit;
        if frame[l + 7u] != 0u {
            let x = -dot(from_lamp, fv(l + 8u));
            let t = clamp((x - ff(l + 12u)) / (ff(l + 11u) - ff(l + 12u)), 0.0, 1.0);
            strength *= t * t * (3.0 - 2.0 * t);
        }
        if strength <= 0.0 {
            continue;
        }
        sum += fv(l + 4u) * (strength * clear(source, from_lamp, distance - ff(l + 13u)));
    }
    return sum;
}

// The light that is everywhere and the sky's that reaches a surface facing `n` with nothing
// in the way: the sky's nine harmonics (the frame's, blended), each colour at least 0.
fn everywhere(n: vec3<f32>) -> vec3<f32> {
    var light = fv(F_AMBIENT);
    if frame[F_SKY] != 0u {
        let b = array<f32, 9>(
            0.282095,
            0.488603 * n.y,
            0.488603 * n.z,
            0.488603 * n.x,
            1.092548 * n.x * n.y,
            1.092548 * n.y * n.z,
            0.315392 * (3.0 * n.z * n.z - 1.0),
            1.092548 * n.x * n.z,
            0.546274 * (n.x * n.x - n.y * n.y),
        );
        var seen = vec3<f32>(0.0);
        for (var i = 0u; i < 9u; i++) {
            seen += fv(F_SH + 3u * i) * b[i];
        }
        light += max(seen, vec3<f32>(0.0));
    }
    return light;
}

fn bright(light: vec3<f32>) -> f32 {
    return 0.2126 * light.x + 0.7152 * light.y + 0.0722 * light.z;
}

// The grid as the step began, read as the lit pass reads it (`Baked::light`).
struct Mix {
    r: vec4<f32>,
    g: vec4<f32>,
    b: vec4<f32>,
    sky: vec4<f32>,
    more: vec4<f32>,
}

fn head(g: u32) -> u32 {
    return F_HEADS + HEAD * g;
}
fn counts(g: u32) -> vec3<u32> {
    let h = head(g);
    return vec3<u32>(frame[h + 4u], frame[h + 5u], frame[h + 6u]);
}

fn probe_texels(p: u32) -> Mix {
    let at = PROBE * p;
    return Mix(
        vec4<f32>(grid[at], grid[at + 1u], grid[at + 2u], grid[at + 3u]),
        vec4<f32>(grid[at + 4u], grid[at + 5u], grid[at + 6u], grid[at + 7u]),
        vec4<f32>(grid[at + 8u], grid[at + 9u], grid[at + 10u], grid[at + 11u]),
        vec4<f32>(grid[at + 12u], grid[at + 13u], grid[at + 14u], grid[at + 15u]),
        vec4<f32>(grid[at + 16u], grid[at + 17u], grid[at + 18u], grid[at + 19u]),
    );
}

// The number of the probe of grid `g` at `cell`: its first, then its own `counts` wrapped round
// where the device keeps the one at its corner.
fn number(g: u32, cell: vec3<u32>, c: vec3<u32>) -> u32 {
    let h = head(g);
    var at = cell + vec3<u32>(frame[h + 9u], frame[h + 10u], frame[h + 11u]);
    at -= select(vec3<u32>(0u), c, at >= c);
    return frame[h + 7u] + at.x + c.x * (at.y + c.y * at.z);
}

// Where the way `d` lies on an octahedral map, 0 to 1 each way (`reflection::fold`).
fn fold(d: vec3<f32>) -> vec2<f32> {
    let o = d / (abs(d.x) + abs(d.y) + abs(d.z));
    var xz = o.xz;
    if d.y < 0.0 {
        xz = (1.0 - abs(o.zx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), o.xz >= vec2<f32>(0.0));
    }
    return xz * 0.5 + 0.5;
}

// Visibility (`visibility.rs`, whose names these are): the texel of an eight-a-side map at
// `t`, one past an edge being the one across the fold.
fn wrapped(t: vec2<i32>) -> u32 {
    var x = t.x;
    var y = t.y;
    if x < 0 {
        x = 0;
        y = 7 - y;
    } else if x >= 8 {
        x = 7;
        y = 7 - y;
    }
    if y < 0 {
        x = 7 - x;
        y = 0;
    } else if y >= 8 {
        x = 7 - x;
        y = 7;
    }
    return u32(x + 8 * y);
}

// How far past the faces round its way probe `p`'s map holds the point `to` from it lies (x),
// and the share of the rays there that go on past them (y).
fn past(p: u32, to: vec3<f32>) -> vec2<f32> {
    let u = fold(to) * 8.0 - 0.5;
    let base = floor(u);
    let f = u - base;
    var sum = vec3<f32>(0.0);
    for (var k = 0u; k < 4u; k++) {
        let o = vec2<u32>(k & 1u, k >> 1u);
        let near = select(1.0 - f, f, o == vec2<u32>(1u));
        let at = scene[S_FACES] + 4u * (64u * p + wrapped(vec2<i32>(base) + vec2<i32>(o)));
        let over = dot(sv(at), to) - 1.0;
        if over > 0.0 {
            sum += vec3<f32>(over, sf(at + 3u), 1.0) * (near.x * near.y);
        }
    }
    return vec2<f32>(sum.x, sum.y / max(sum.z, 1e-6));
}

// How much probe `p` at `probe` counts for a surface at `world` facing `n`, read at `read`.
fn weight(p: u32, probe: vec3<f32>, world: vec3<f32>, n: vec3<f32>, read: vec3<f32>) -> f32 {
    let toward = probe - world;
    let near = length(toward);
    let facing = select(1.0, dot(toward, n) / near, near > 1e-6);
    let back = max((facing + 1.0) * 0.5, 1e-4);
    var w = back * back + 0.2;
    let to = read - probe;
    if dot(to, to) > 1e-12 {
        let over = past(p, to);
        // A hundredth of the way to a face is on it (`visibility::ON_FACE`).
        let on = 1e-4 / (1e-4 + over.x * over.x);
        w *= over.y + (1.0 - over.y) * on;
    }
    w = max(w, 1e-6);
    if w < 0.2 {
        w *= w * w / 0.04;
    }
    return w;
}

// The eight probes of grid `g` round the point, mixed by how near each is, and with
// visibility by how well each sees it, the weights made to sum to one.
fn mixed(g: u32, world: vec3<f32>, n: vec3<f32>) -> Mix {
    let h = head(g);
    let spacing = ff(h + 3u);
    let c = counts(g);
    let read = world + n * (spacing * 0.25);
    let p = clamp((read - fv(h)) / spacing, vec3<f32>(0.0), vec3<f32>(c - 1u));
    let base = min(vec3<u32>(floor(p)), max(c, vec3<u32>(2u)) - 2u);
    let f = p - vec3<f32>(base);
    let seen = scene[S_FACES] != 0u;
    var m = Mix(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
    var total = 0.0;
    for (var k = 0u; k < 8u; k++) {
        let o = vec3<u32>(k & 1u, (k >> 1u) & 1u, (k >> 2u) & 1u);
        let cell = min(base + o, c - 1u);
        let near = select(1.0 - f, f, o == vec3<u32>(1u));
        var w = near.x * near.y * near.z;
        let i = number(g, cell, c);
        if seen {
            w *= weight(i, fv(h) + vec3<f32>(cell) * spacing, world, n, read);
            total += w;
        }
        let t = probe_texels(i);
        m.r += t.r * w;
        m.g += t.g * w;
        m.b += t.b * w;
        m.sky += t.sky * w;
        m.more += t.more * w;
    }
    if seen {
        m = Mix(m.r / total, m.g / total, m.b / total, m.sky / total, m.more / total);
    }
    return m;
}

// How far inside grid `g` a point is, in the whole grid's spacings from its nearest edge.
fn inside(g: u32, world: vec3<f32>) -> f32 {
    let h = head(g);
    let spacing = ff(h + 3u);
    let far = fv(h) + vec3<f32>(counts(g) - 1u) * spacing;
    let edge = min(world - fv(h), far - world) / ff(head(0u) + 3u);
    return clamp(min(edge.x, min(edge.y, edge.z)), 0.0, 1.0);
}

fn at_n(c: vec4<f32>, n: vec3<f32>) -> f32 {
    return c.x + c.y * n.x + c.z * n.y + c.w * n.z;
}

// The share of the sky a surface facing `n` sees by a mix of probes.
fn sky_seen(m: Mix, n: vec3<f32>) -> f32 {
    let x = select(m.sky.y, m.sky.x, n.x >= 0.0);
    let y = select(m.sky.w, m.sky.z, n.y >= 0.0);
    let z = select(m.more.y, m.more.x, n.z >= 0.0);
    return clamp(n.x * n.x * x + n.y * n.y * y + n.z * n.z * z, 0.0, 1.0);
}

// What the grids say for a surface at `world` facing `n`: the scene's light (rgb) and the
// share of the sky it sees (w).
fn grid_light(world: vec3<f32>, n: vec3<f32>) -> vec4<f32> {
    if frame[F_EYE_AT] != 0u {
        let m = round_eye(world, n);
        let light = max(vec3<f32>(at_n(m.r, n), at_n(m.g, n), at_n(m.b, n)), vec3<f32>(0.0));
        return vec4<f32>(light, sky_seen(m, n));
    }
    var w = 0.0;
    var box = 0u;
    let grids = frame[F_GRIDS];
    for (var g = 1u; g < grids; g++) {
        if w <= 0.0 {
            w = inside(g, world);
            box = g;
        }
    }
    var m: Mix;
    if w >= 1.0 {
        m = mixed(box, world, n);
    } else if w > 0.0 {
        let fine = mixed(box, world, n);
        let coarse = mixed(0u, world, n);
        m = Mix(
            coarse.r + (fine.r - coarse.r) * w,
            coarse.g + (fine.g - coarse.g) * w,
            coarse.b + (fine.b - coarse.b) * w,
            coarse.sky + (fine.sky - coarse.sky) * w,
            coarse.more + (fine.more - coarse.more) * w,
        );
    } else {
        m = mixed(0u, world, n);
    }
    let seen = sky_seen(m, n);
    let h = head(0u);
    let spacing = ff(h + 3u);
    let far = fv(h) + vec3<f32>(counts(0u) - 1u) * spacing;
    let out = max(max(fv(h) - world, world - far) / spacing - 0.5, vec3<f32>(0.0));
    let within = clamp(1.0 - max(out.x, max(out.y, out.z)), 0.0, 1.0);
    let light = max(vec3<f32>(at_n(m.r, n), at_n(m.g, n), at_n(m.b, n)), vec3<f32>(0.0));
    return vec4<f32>(light * within, 1.0 - (1.0 - seen) * within);
}

// What the surface `hit` met by a ray from `at` along `dir` gives back towards `at`, glow
// aside.
fn given_back(at: vec3<f32>, dir: vec3<f32>, hit: Hit) -> vec3<f32> {
    let point = at + dir * hit.t;
    let n = select(hit.normal, -hit.normal, dot(hit.normal, dir) > 0.0);
    let before = grid_light(point, n);
    let reaching = direct(point, n, hit.leaves) + before.xyz + everywhere(n) * before.w;
    // Leaves take in the light of both their sides, so they give back half as much at most.
    return min(hit.albedo, vec3<f32>(select(ALBEDO, ALBEDO / 2.0, hit.leaves))) * reaching;
}

// The light tree (glow.rs): a node is sixteen words, its middle, the square of half its
// box's diagonal, its light, its cone's axis, the cosine and sine of its half-angle, its
// parent, its first child (or its leaf's triangle) and whether it is a leaf.
fn importance(node: u32, p: vec3<f32>) -> f32 {
    let to = p - sv(node);
    let d2 = dot(to, to);
    let reach = sf(node + 3u);
    let power = sf(node + 4u);
    let cos_o = sf(node + 8u);
    if cos_o > -1.0 {
        let sin_o = sf(node + 9u);
        let d = sqrt(d2);
        let cos_w = select(1.0, clamp(dot(sv(node + 5u), to) / d, -1.0, 1.0), d > 0.0);
        let sin_w = sqrt(max(1.0 - cos_w * cos_w, 0.0));
        var cos_x = 1.0;
        var sin_x = 0.0;
        if cos_w < cos_o {
            cos_x = cos_w * cos_o + sin_w * sin_o;
            sin_x = sin_w * cos_o - cos_w * sin_o;
        }
        var facing = 1.0;
        if d2 > reach {
            let sin2 = reach / d2;
            let cos_b = sqrt(1.0 - sin2);
            let sin_b = sqrt(sin2);
            if cos_x < cos_b {
                facing = cos_x * cos_b + sin_x * sin_b;
            }
        }
        if facing <= 0.0 {
            return 0.0;
        }
        return power * facing / max(d2, reach);
    }
    return power / max(d2, reach);
}

fn glow_node(i: u32) -> u32 {
    return scene[S_GLOW] + 16u * i;
}

// How likely each child of `node` is for `p`.
fn choice(node: u32, p: vec3<f32>) -> vec2<f32> {
    let first = scene[node + 11u];
    let a = importance(glow_node(first), p);
    let b = importance(glow_node(first + 1u), p);
    if a + b > 0.0 {
        return vec2<f32>(a / (a + b), b / (a + b));
    }
    return vec2<f32>(0.0);
}

// How likely a point drawn for `from` is on still triangle `triangle`, per square metre.
fn density(source: vec3<f32>, triangle: u32) -> f32 {
    let leaf = scene[info(triangle) + 4u];
    if leaf == NONE {
        return 0.0;
    }
    var likely = 1.0;
    var at = leaf;
    for (var depth = 0u; depth < 128u && at != 0u; depth++) {
        let parent = scene[glow_node(at) + 10u];
        let node = glow_node(parent);
        let c = choice(node, source);
        likely *= select(c.y, c.x, at == scene[node + 11u]);
        at = parent;
    }
    let area = sf(scene[S_GLOW_TRIS] + 2u * scene[glow_node(leaf) + 11u] + 1u);
    return likely / area;
}

// A point on a glowing surface and its triangle (NONE for none).
struct Drawn {
    at: vec3<f32>,
    triangle: u32,
}

// A point drawn on the glowing surfaces for `from` by `u`. The triangle is kept as itself, not
// as an f32's bits: a card may flush or change those, and Chrome refuses a constant NaN.
fn draw(source: vec3<f32>, u: vec3<f32>) -> Drawn {
    var at = 0u;
    var pick = u.x;
    for (var depth = 0u; depth < 128u && scene[glow_node(at) + 12u] == 0u; depth++) {
        let node = glow_node(at);
        let c = choice(node, source);
        if c.x + c.y <= 0.0 {
            return Drawn(vec3<f32>(0.0), NONE);
        }
        if pick < c.x {
            pick /= c.x;
            at = scene[node + 11u];
        } else {
            pick = min((pick - c.x) / c.y, 1.0);
            at = scene[node + 11u] + 1u;
        }
    }
    let triangle = scene[scene[S_GLOW_TRIS] + 2u * scene[glow_node(at) + 11u]];
    let corners = info(triangle) + 5u;
    let root = sqrt(u.y);
    let w = vec3<f32>(1.0 - root, root * (1.0 - u.z), root * u.z);
    let p = sv(corners) * w.x + sv(corners + 3u) * w.y + sv(corners + 6u) * w.z;
    return Drawn(p, triangle);
}

fn showing(n: vec3<f32>, towards: vec3<f32>, both: bool) -> f32 {
    let c = dot(n, towards);
    return select(max(c, 0.0), abs(c), both);
}

// Which grid probe `p` (its place in the list of every grid's probes) is in, and its cell.
struct Cell {
    g: u32,
    at: vec3<u32>,
}

fn cell_of(p: u32) -> Cell {
    var g = 0u;
    for (var k = 1u; k < frame[F_GRIDS]; k++) {
        if p >= frame[head(k) + 7u] {
            g = k;
        }
    }
    let c = counts(g);
    let h = head(g);
    let i = p - frame[h + 7u];
    var at = vec3<u32>(i % c.x, i / c.x % c.y, i / (c.x * c.y)) + c - vec3<u32>(frame[h + 9u], frame[h + 10u], frame[h + 11u]);
    at -= select(vec3<u32>(0u), c, at >= c);
    return Cell(g, at);
}

fn place(cell: Cell) -> vec3<f32> {
    let h = head(cell.g);
    return fv(h) + vec3<f32>(cell.at) * ff(h + 3u);
}

// What the threads of a probe's workgroup gathered, added up: twelve harmonics, six shares
// of sky and the backs, a thread each.
var<workgroup> sums: array<f32, 1216>;

// One probe of the step a workgroup: `Tracer::probe` with the grid as the step began, its
// rays and its points on the glowing surfaces mixed_in out among the threads.
@compute @workgroup_size(64)
fn trace(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let k = group.x;
    // A step of light round the eye has eight words a probe, with where it sees from.
    let nested = taken[1] != 0u;
    let entry = 4u + select(4u, 8u, nested) * k;
    var at: vec3<f32>;
    var fringe = 0.0;
    if nested {
        at = vec3<f32>(bitcast<f32>(taken[entry + 4u]), bitcast<f32>(taken[entry + 5u]), bitcast<f32>(taken[entry + 6u]));
        fringe = bitcast<f32>(taken[entry + 7u]);
    } else {
        at = place(cell_of(taken[entry]));
    }
    let shift = vec3<f32>(bitcast<f32>(taken[entry + 1u]), bitcast<f32>(taken[entry + 2u]), bitcast<f32>(taken[entry + 3u]));
    var sh = array<f32, 12>();
    var sky = array<f32, 6>();
    var backs = 0.0;
    let rays = frame[F_RAYS];
    let glows = frame[F_GLOWS];
    let weight = FOUR_PI / f32(rays);
    let sent = f32(rays);
    let drawn = f32(glows);
    let lit = scene[S_GLOWS] != 0u;
    for (var r = lid; r < rays; r += THREADS) {
        let ray = frame[F_RAYS_AT] + 6u * r;
        let dir = fv(ray);
        var stop = SHADE;
        if frame[F_STOPS_AT] != 0u {
            stop = ff(frame[F_STOPS_AT] + r) + fringe;
        }
        let hit = seek(at, dir, stop);
        var light = vec3<f32>(0.0);
        if !hit.found {
            if nested {
                backs -= 1.0;
            }
            let b = bright(fv(ray + 3u));
            sky[0] += b * max(dir.x, 0.0);
            sky[1] += b * max(-dir.x, 0.0);
            sky[2] += b * max(dir.y, 0.0);
            sky[3] += b * max(-dir.y, 0.0);
            sky[4] += b * max(dir.z, 0.0);
            sky[5] += b * max(-dir.z, 0.0);
        } else if !hit.front && !hit.both {
            backs += 3.0;
        } else {
            if nested && !hit.front {
                backs += 3.0;
            }
            // Its glow weighed against the points drawn on the glowing surfaces; a moving
            // surface's is never drawn, so its rays bring all of it.
            var mixed_in = 0.0;
            if lit && hit.triangle != NONE {
                let cosine = showing(hit.normal, -dir, hit.both);
                if cosine > 0.0 {
                    mixed_in = density(at, hit.triangle) * hit.t * hit.t / cosine;
                }
            }
            let own = sent * RAY / (sent * RAY + drawn * mixed_in);
            light = hit.glow * own + given_back(at, dir, hit);
        }
        let basis = vec4<f32>(Y0, Y1 * dir.y, Y1 * dir.z, Y1 * dir.x) * weight;
        for (var c = 0u; c < 3u; c++) {
            for (var b = 0u; b < 4u; b++) {
                sh[4u * c + b] += light[c] * basis[b];
            }
        }
    }
    if lit {
        for (var i = lid; i < glows; i += THREADS) {
            let s = frame[F_GLOWS_AT] + 3u * i;
            let u = fract(fv(s) + shift);
            let point = draw(at, u);
            let triangle = point.triangle;
            if triangle == NONE {
                continue;
            }
            let to = point.at - at;
            let distance = sqrt(dot(to, to));
            if distance <= LIFT * 4.0 {
                continue;
            }
            let towards = to / distance;
            let record = info(triangle);
            let surface = scene[S_SURFACES] + 7u * scene[record + 3u];
            let cosine = showing(sv(record), -towards, scene[surface + 6u] != 0u);
            if cosine <= 0.0 {
                continue;
            }
            let through = clear(at, towards, distance - LIFT * 2.0);
            if through <= 0.0 {
                continue;
            }
            let likely = density(at, triangle) * distance * distance / cosine;
            let glow = sv(surface + 3u) * through / (drawn * likely + sent * RAY);
            let basis = vec4<f32>(Y0, Y1 * towards.y, Y1 * towards.z, Y1 * towards.x);
            for (var c = 0u; c < 3u; c++) {
                for (var b = 0u; b < 4u; b++) {
                    sh[4u * c + b] += glow[c] * basis[b];
                }
            }
        }
    }
    if fringe > 0.0 {
        // What lights a leaf: the light on its back beside that on its front.
        for (var c = 0u; c < 3u; c++) {
            sh[4u * c] *= 2.0;
            for (var b = 1u; b < 4u; b++) {
                sh[4u * c + b] = 0.0;
            }
            let both = sky[2u * c] + sky[2u * c + 1u];
            sky[2u * c] = both;
            sky[2u * c + 1u] = both;
        }
    }
    let mine = 19u * lid;
    for (var j = 0u; j < 12u; j++) {
        sums[mine + j] = sh[j];
    }
    for (var j = 0u; j < 6u; j++) {
        sums[mine + 12u + j] = sky[j];
    }
    sums[mine + 18u] = backs;
    workgroupBarrier();
    for (var span = THREADS / 2u; span > 0u; span /= 2u) {
        if lid < span {
            for (var j = 0u; j < 19u; j++) {
                sums[mine + j] += sums[19u * (lid + span) + j];
            }
        }
        workgroupBarrier();
    }
    if lid < 19u {
        traced[GATHERED * k + lid] = sums[lid];
    }
}

// `f32` to the nearest half float and back, held to the largest: what the texture keeps
// (`baked.rs`'s `half`).
fn to_half(v: f32) -> f32 {
    return quantizeToF16(clamp(select(v, 0.0, v != v), -65504.0, 65504.0));
}

// Puts probe `p`'s twenty numbers, made half floats, in the grid and its texels.
fn keep(p: u32, values: array<f32, 20>) {
    var v = values;
    for (var j = 0u; j < PROBE; j++) {
        v[j] = to_half(v[j]);
        grid[PROBE * p + j] = v[j];
    }
    picture(p, v);
}

// Puts probe `p`'s five texels in the texture where the lit pass reads them.
fn picture(p: u32, values: array<f32, 20>) {
    var v = values;
    let cell = cell_of(p);
    let deep = frame[head(cell.g) + 8u];
    let slab = frame[F_SLAB];
    for (var c = 0u; c < 5u; c++) {
        let texel = vec4<f32>(v[4u * c], v[4u * c + 1u], v[4u * c + 2u], v[4u * c + 3u]);
        textureStore(volume, vec3<u32>(cell.at.x, cell.at.y + c * slab, deep + cell.at.z), texel);
    }
}

// The step's probes moved half way to what they gathered, then the closed probes filled
// again from their open neighbours, four rounds outwards (`Live::step`, `fill_closed`): one
// workgroup, so a round reads the one before it whole.
@compute @workgroup_size(256)
fn settle(@builtin(local_invocation_index) lid: u32) {
    if taken[1] != 0u {
        settle_round(lid);
    } else {
        settle_still(lid);
    }
}

// What probe `p` moves to, `steady` of the way from what it has to what the step's `k`th
// gathered.
fn moved(p: u32, k: u32, steady: f32) -> array<f32, 20> {
    let t = GATHERED * k;
    var v: array<f32, 20>;
    // Irradiance over pi: the constant band times Y0, the linear ones Y1 * 2/3, the
    // basis (named y, z, x) read x, y, z.
    for (var c = 0u; c < 3u; c++) {
        let s = t + 4u * c;
        let fresh = vec4<f32>(traced[s] * Y0, traced[s + 3u] * Y1 * 2.0 / 3.0, traced[s + 1u] * Y1 * 2.0 / 3.0, traced[s + 2u] * Y1 * 2.0 / 3.0);
        for (var b = 0u; b < 4u; b++) {
            let old = grid[PROBE * p + 4u * c + b];
            v[4u * c + b] = old + (fresh[b] - old) * steady;
        }
    }
    for (var j = 0u; j < 8u; j++) {
        var share = 0.0;
        if j < 6u {
            let whole = ff(F_WHOLE + j);
            share = select(1.0, clamp(traced[t + 12u + j] / whole, 0.0, 1.0), whole > 0.0);
        }
        let old = grid[PROBE * p + 12u + j];
        v[12u + j] = old + (share - old) * steady;
    }
    return v;
}

fn settle_still(lid: u32) {
    let count = taken[0];
    for (var k = lid; k < count; k += 256u) {
        let p = taken[4u + 4u * k];
        keep(p, moved(p, k, STEADY));
    }
    storageBarrier();
    workgroupBarrier();
    let levels = scene[S_LEVELS];
    for (var level = 1u; level <= 4u; level++) {
        let source = scene[S_LEVEL_AT + level - 1u];
        let to = scene[S_LEVEL_AT + level];
        for (var j = source + lid; j < to; j += 256u) {
            let p = scene[scene[S_CLOSED] + j];
            let cell = cell_of(p);
            let c = vec3<i32>(counts(cell.g));
            let first = frame[head(cell.g) + 7u];
            var sum: array<f32, 20>;
            var n = 0.0;
            for (var dz = -1; dz <= 1; dz++) {
                for (var dy = -1; dy <= 1; dy++) {
                    for (var dx = -1; dx <= 1; dx++) {
                        let a = vec3<i32>(cell.at) + vec3<i32>(dx, dy, dz);
                        if any(a < vec3<i32>(0)) || any(a >= c) {
                            continue;
                        }
                        let q = first + u32(a.x + c.x * (a.y + c.y * a.z));
                        if scene[levels + q] < level {
                            n += 1.0;
                            for (var i = 0u; i < PROBE; i++) {
                                sum[i] += grid[PROBE * q + i];
                            }
                        }
                    }
                }
            }
            if n > 0.0 {
                for (var i = 0u; i < PROBE; i++) {
                    sum[i] /= n;
                }
                keep(p, sum);
            }
        }
        storageBarrier();
        workgroupBarrier();
    }
}
