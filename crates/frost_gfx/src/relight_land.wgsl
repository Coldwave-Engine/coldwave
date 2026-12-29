// Light round the eye on the card, after `relight.wgsl` in the one module: what a ray meets of
// a ground, of the leaves over it and of what stands on it, and the grids that go with the eye.
//
// Twins (frost_render, `bake/`): `march` is `Land::march` (land.rs, which lays out the ground's
// words), `seek` and `clear` are `Tracer::cast` and `Tracer::clear` (trace.rs), `stand`
// `Outdoors::stand` (stands.rs), `round_eye` `Baked::round` (frost_gfx's baked.rs) and
// `settle_round` the loop of `Round::step` (round.rs, which says what each mode is for).

// How far off a surface a ray from it starts where there is a ground, in metres.
const LAND_LIFT: f32 = 0.02;
// How deep in leaves light is taken to have gone out.
const SHADE: f32 = 5.0;
// What a way over the ground met.
const CLEAR: u32 = 0u;
const GROUND: u32 = 1u;
const LEAVES: u32 = 2u;
// The ground's head (land.rs), from where it starts.
const L_SIZE: u32 = 3u;
const L_UNIT: u32 = 5u;
const L_SAMPLES: u32 = 6u;
const L_LEVELS: u32 = 7u;
const L_TALL: u32 = 8u;
const L_LEAVES: u32 = 10u;
const L_LEVEL_AT: u32 = 12u;
const L_HEAD: u32 = 32u;
const NUDGE: f32 = 1e-3;
const DENSE: f32 = 2.0;
// Words of a place of what stands (stands.rs).
const PLACE: u32 = 16u;

struct Marched {
    kind: u32,
    t: f32,
    depth: f32,
    normal: vec3<f32>,
    color: vec3<f32>,
}

// A colour in linear light from 16 bits: five, six and five of its square roots.
fn short_color(word: u32) -> vec3<f32> {
    let v = vec3<f32>(vec3<u32>(word & 31u, (word >> 5u) & 63u, (word >> 11u) & 31u)) / vec3<f32>(31.0, 63.0, 31.0);
    return v * v;
}

// The heights of a cell's corners: at its least x and z, along x, along z, along both.
fn land_corners(land: u32, cell: vec2<u32>) -> vec4<f32> {
    let n = scene[land + L_SAMPLES];
    let at = land + L_HEAD + cell.y * n + cell.x;
    let h = vec4<u32>(scene[at], scene[at + 1u], scene[at + n], scene[at + n + 1u]) & vec4<u32>(0xffffu);
    return vec4<f32>(h) * sf(land + L_UNIT);
}

fn land_leaves(land: u32, cell: vec2<u32>) -> u32 {
    let at = scene[land + L_LEAVES];
    if at == 0u {
        return 0u;
    }
    return scene[land + at + cell.y * (scene[land + L_SAMPLES] - 1u) + cell.x];
}

// A cell's leaves: how much of a metre's way they stop, and where they begin and end.
fn leafy(land: u32, word: u32, corners: vec4<f32>) -> vec3<f32> {
    let share = f32((word >> 16u) & 63u) / 63.0;
    let mean = (corners.x + corners.y + corners.z + corners.w) / 4.0;
    let tall = sf(land + L_TALL);
    return vec3<f32>(share * share * DENSE, mean + f32((word >> 22u) & 31u) * tall, mean + f32(word >> 27u) * tall);
}

// The most height of a square of `level`, its leaves' too.
fn land_most(land: u32, level: u32, cell: vec2<u32>) -> f32 {
    if level == 0u {
        let corners = land_corners(land, cell);
        let ground = max(max(corners.x, corners.y), max(corners.z, corners.w));
        let word = land_leaves(land, cell);
        if word == 0u {
            return ground;
        }
        return max(ground, leafy(land, word, corners).z);
    }
    let cells = scene[land + L_SAMPLES] - 1u;
    let side = (cells + (1u << level) - 1u) >> level;
    return sf(land + scene[land + L_LEVEL_AT + level] + cell.y * side + cell.x);
}

// The height at `at` of a cell of these corners, by its triangle along x (`lower`) or along z.
fn land_height(c: vec4<f32>, at: vec2<f32>, lower: bool) -> f32 {
    if lower {
        return c.x + (c.y - c.x) * at.x + (c.w - c.y) * at.y;
    }
    return c.x + (c.w - c.z) * at.x + (c.z - c.x) * at.y;
}

// Where the way (`p` in cells and `y` over the lowest at 0, `d` and `dy` a metre on) goes down
// through a cell's surface between `begin` and `end` (x), whether through its triangle along x
// (y > 0), and whether it does (z > 0).
fn land_crossed(c: vec4<f32>, p: vec2<f32>, d: vec2<f32>, y: f32, dy: f32, begin: f32, end: f32) -> vec3<f32> {
    var split = begin;
    if d.x != d.y {
        split = clamp((p.y - p.x) / (d.x - d.y), begin, end);
    }
    for (var k = 0u; k < 2u; k++) {
        let a = select(split, begin, k == 0u);
        let b = select(end, split, k == 0u);
        if b <= a {
            continue;
        }
        let middle = p + d * ((a + b) / 2.0);
        let lower = middle.x >= middle.y;
        let above = y + dy * a - land_height(c, p + d * a, lower);
        let below = y + dy * b - land_height(c, p + d * b, lower);
        if below < 0.0 && above >= -0.01 {
            let over = max(above, 0.0);
            return vec3<f32>(a + (b - a) * over / (over - below), select(0.0, 1.0, lower), 1.0);
        }
    }
    return vec3<f32>(0.0);
}

// The way from `at` along `dir` over the ground whose words start at `land`, up to `most`: what
// it meets of the ground from above, or in the leaves once it has gone `stop` deep into them.
fn march(land: u32, at: vec3<f32>, dir: vec3<f32>, most: f32, stop: f32) -> Marched {
    var out = Marched(CLEAR, 0.0, 0.0, vec3<f32>(0.0), vec3<f32>(0.0));
    let cells = scene[land + L_SAMPLES] - 1u;
    let top = scene[land + L_LEVELS];
    let size = vec2<f32>(sf(land + L_SIZE), sf(land + L_SIZE + 1u));
    let corner = sv(land);
    let p = (at.xz - corner.xz) / size;
    let d = dir.xz / size;
    let y = at.y - corner.y;
    let dy = dir.y;
    var t = 0.0;
    var end = most;
    for (var k = 0u; k < 2u; k++) {
        if d[k] == 0.0 {
            if p[k] < 0.0 || p[k] > f32(cells) {
                return out;
            }
            continue;
        }
        let a = -p[k] / d[k];
        let b = (f32(cells) - p[k]) / d[k];
        t = max(t, min(a, b));
        end = min(end, max(a, b));
    }
    let highest = land_most(land, top, vec2<u32>(0u));
    if dy > 0.0 {
        end = min(end, (highest - y) / dy);
    } else if y > highest {
        if dy == 0.0 {
            return out;
        }
        t = max(t, (highest - y) / dy);
    }
    let nudge = select(vec2<f32>(-NUDGE), vec2<f32>(NUDGE), d > vec2<f32>(0.0));
    let least = NUDGE * min(size.x, size.y);
    var level = top;
    for (var step = 0u; step < 512u && t < end; step++) {
        let wide = f32(1u << level);
        let last = f32(((cells + (1u << level) - 1u) >> level) - 1u);
        let cell = clamp(floor((p + d * t + nudge) / wide), vec2<f32>(0.0), vec2<f32>(last));
        var next = end;
        for (var k = 0u; k < 2u; k++) {
            if d[k] != 0.0 {
                let edge = select(cell[k], cell[k] + 1.0, d[k] > 0.0) * wide;
                next = min(next, (edge - p[k]) / d[k]);
            }
        }
        next = max(next, t + least);
        let square = vec2<u32>(cell);
        if min(y + dy * t, y + dy * next) >= land_most(land, level, square) {
            t = next;
            level = min(level + 1u, top);
            continue;
        }
        if level > 0u {
            level -= 1u;
            continue;
        }
        let corners = land_corners(land, square);
        let ground = land_crossed(corners, p - cell, d, y, dy, t, next);
        let word = land_leaves(land, square);
        if ((word >> 16u) & 63u) > 0u {
            let leaf = leafy(land, word, corners);
            var a = t;
            var b = select(next, ground.x, ground.z > 0.0);
            if dy == 0.0 {
                if y < leaf.y || y > leaf.z {
                    b = a;
                }
            } else {
                let low = (leaf.y - y) / dy;
                let high = (leaf.z - y) / dy;
                a = max(a, min(low, high));
                b = min(b, max(low, high));
            }
            let long = max(b - a, 0.0);
            if out.depth + leaf.x * long >= stop {
                return Marched(LEAVES, a + (stop - out.depth) / leaf.x, stop, -dir, short_color(word));
            }
            out.depth += leaf.x * long;
        }
        if ground.z > 0.0 {
            var slope = vec2<f32>(corners.w - corners.z, corners.z - corners.x);
            if ground.y > 0.0 {
                slope = vec2<f32>(corners.y - corners.x, corners.w - corners.y);
            }
            let near = vec2<u32>(select(vec2<f32>(0.0), vec2<f32>(1.0), p - cell + d * ground.x >= vec2<f32>(0.5)));
            let sample = land + L_HEAD + (square.y + near.y) * (cells + 1u) + square.x + near.x;
            out.kind = GROUND;
            out.t = ground.x;
            out.normal = normalize(vec3<f32>(-slope.x / size.x, 1.0, -slope.y / size.y));
            out.color = short_color(scene[sample] >> 16u);
            return out;
        }
        t = next;
    }
    return out;
}

// `meet`, and the ground, or the leaves over it once the ray is `stop` deep in them.
fn seek(at: vec3<f32>, dir: vec3<f32>, stop: f32) -> Hit {
    let hit = meet(at, dir, BIG, false);
    let outdoors = scene[S_OUTDOORS];
    if outdoors == 0u || scene[outdoors] == 0u {
        return hit;
    }
    let met = march(scene[outdoors], at, dir, select(BIG, hit.t, hit.found), stop);
    if met.kind == CLEAR {
        return hit;
    }
    let leaves = met.kind == LEAVES;
    return Hit(true, met.t, true, met.normal, met.color, vec3<f32>(0.0), leaves, NONE, leaves);
}

// How much of the light that comes from `most` along `dir` reaches `at`: none past a surface,
// and what a wood's leaves let through.
fn clear(at: vec3<f32>, dir: vec3<f32>, most: f32) -> f32 {
    if meet(at, dir, most, true).found {
        return 0.0;
    }
    let outdoors = scene[S_OUTDOORS];
    if outdoors == 0u || scene[outdoors] == 0u {
        return 1.0;
    }
    let met = march(scene[outdoors], at, dir, most, SHADE);
    return select(0.0, exp(-met.depth), met.kind == CLEAR);
}

// A colour in linear light from 30 bits, ten of the square root of each.
fn long_color(word: u32) -> vec3<f32> {
    let v = vec3<f32>(vec3<u32>(word & 1023u, (word >> 10u) & 1023u, (word >> 20u) & 1023u)) / 1023.0;
    return v * v;
}

// A place's rows from the world (twelve words from `at`) by a point, or (`w` 0) a way.
fn place_rows(at: u32, p: vec3<f32>, w: f32) -> vec3<f32> {
    let p4 = vec4<f32>(p, w);
    let x = vec4<f32>(sv(at), sf(at + 3u));
    let y = vec4<f32>(sv(at + 4u), sf(at + 7u));
    let z = vec4<f32>(sv(at + 8u), sf(at + 11u));
    return vec3<f32>(dot(x, p4), dot(y, p4), dot(z, p4));
}

// The first triangle of what stands that the way from `at` along `dir` meets before `most`;
// with `early`, any it meets.
fn stand(at: vec3<f32>, dir: vec3<f32>, most_in: f32, early: bool) -> Hit {
    let outdoors = scene[S_OUTDOORS];
    let nodes = scene[outdoors + 1u];
    let places = scene[outdoors + 2u];
    var best = Met(false, 0.0, 0u, false, 0u);
    var mine = 0u;
    var most = most_in;
    let inverse = vec3<f32>(
        select(1.0 / dir.x, BIG, dir.x == 0.0),
        select(1.0 / dir.y, BIG, dir.y == 0.0),
        select(1.0 / dir.z, BIG, dir.z == 0.0),
    );
    var stack: array<u32, 32>;
    stack[0] = 0u;
    var depth = 1u;
    while depth > 0u {
        depth -= 1u;
        let node = nodes + 8u * stack[depth];
        if enters(node, at, inverse, most).y == 0.0 {
            continue;
        }
        let first = scene[node + 6u];
        let count = scene[node + 7u];
        if count == 0u {
            // The farther first onto the stack, so the nearer is walked first.
            let l = enters(nodes + 8u * first, at, inverse, most);
            let r = enters(nodes + 8u * (first + 1u), at, inverse, most);
            let right = r.y > 0.0 && (l.y == 0.0 || r.x < l.x);
            if l.y > 0.0 && r.y > 0.0 && depth < 32u {
                stack[depth] = first + select(1u, 0u, right);
                depth += 1u;
            }
            if (l.y > 0.0 || r.y > 0.0) && depth < 32u {
                stack[depth] = first + select(0u, 1u, right);
                depth += 1u;
            }
            continue;
        }
        for (var k = first; k < first + count; k++) {
            let place = places + PLACE * k;
            let met = walk(scene[place + 12u], scene[place + 13u], place_rows(place, at, 1.0), place_rows(place, dir, 0.0), most, early);
            if met.found && met.t < most {
                best = met;
                mine = place;
                most = met.t;
                if early {
                    break;
                }
            }
        }
        if early && best.found {
            break;
        }
    }
    if !best.found {
        return Hit(false, 0.0, false, vec3<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), false, NONE, false);
    }
    let a = sv(best.corners);
    let own = cross(sv(best.corners + 3u) - a, sv(best.corners + 6u) - a);
    let turned = scene[mine + 15u] != 0u;
    // A normal goes to the world by the rows back, turned over.
    let n = sv(mine) * own.x + sv(mine + 4u) * own.y + sv(mine + 8u) * own.z;
    let normal = n / max(sqrt(dot(n, n)), 1e-30) * select(1.0, -1.0, turned);
    let color = long_color(best.triangle) * long_color(scene[mine + 14u]);
    return Hit(true, best.t, best.front != turned, normal, color, vec3<f32>(0.0), ((best.triangle >> 30u) & 1u) == 1u, NONE, false);
}

// How much grid `g` of those round the eye counts at `world` over the next wider one.
fn round_share(g: u32, world: vec3<f32>) -> f32 {
    let reach = vec3<f32>(counts(g) / 2u) - 1.0;
    let left = (reach - abs(world - fv(frame[F_EYE_AT])) / ff(head(g) + 3u)) / 3.0;
    return clamp(min(left.x, min(left.y, left.z)), 0.0, 1.0);
}

fn wider(g: u32) -> u32 {
    return select(0u, g + 1u, g + 1u < frame[F_GRIDS]);
}

// What the grids round the eye say at `world` for a surface facing `n`.
fn round_eye(world: vec3<f32>, n: vec3<f32>) -> Mix {
    var g = wider(0u);
    var w = round_share(g, world);
    while g != 0u && w <= 0.0 {
        g = wider(g);
        w = round_share(g, world);
    }
    let all = vec4<f32>(1.0);
    var fine = Mix(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), all, all);
    var coarse = fine;
    if w > 0.0 {
        fine = mixed(g, world, n);
    }
    if w >= 1.0 {
        return fine;
    }
    if g != 0u {
        coarse = mixed(wider(g), world, n);
    }
    return Mix(
        coarse.r + (fine.r - coarse.r) * w,
        coarse.g + (fine.g - coarse.g) * w,
        coarse.b + (fine.b - coarse.b) * w,
        coarse.sky + (fine.sky - coarse.sky) * w,
        coarse.more + (fine.more - coarse.more) * w,
    );
}

// Whether what the step's `k`th probe gathered says it is inside a wall (`Tracer::inside`).
fn walled(k: u32) -> bool {
    return traced[GATHERED * k + 18u] * 16.0 >= f32(frame[F_RAYS]) * 3.0;
}

// A step of light round the eye: its probes moved to what they gathered (1 half way, 2 whole),
// those inside a wall given the mean of what is round them; or (3) given what the next wider
// grid says; or (4) a grid's texels laid again from its probes, the grid having moved. A
// probe's last number is 1 inside a wall.
fn settle_round(lid: u32) {
    let mode = taken[1];
    let g = taken[2];
    let count = taken[3];
    if mode == 4u {
        let c = counts(g);
        let first = frame[head(g) + 7u];
        for (var i = lid; i < c.x * c.y * c.z; i += 256u) {
            var v: array<f32, 20>;
            for (var j = 0u; j < PROBE; j++) {
                v[j] = grid[PROBE * (first + i) + j];
            }
            picture(first + i, v);
        }
        return;
    }
    for (var k = lid; k < count; k += 256u) {
        let entry = 4u + 8u * k;
        let p = taken[entry];
        var v: array<f32, 20>;
        if mode == 3u {
            let at = vec3<f32>(bitcast<f32>(taken[entry + 4u]), bitcast<f32>(taken[entry + 5u]), bitcast<f32>(taken[entry + 6u]));
            let all = vec4<f32>(1.0);
            var m = Mix(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), all, vec4<f32>(1.0, 1.0, 0.0, 0.0));
            if g != 0u {
                m = mixed(wider(g), at, vec3<f32>(0.0));
            }
            for (var j = 0u; j < 4u; j++) {
                v[j] = m.r[j];
                v[4u + j] = m.g[j];
                v[8u + j] = m.b[j];
                v[12u + j] = m.sky[j];
                v[16u + j] = m.more[j];
            }
        } else if walled(k) {
            grid[PROBE * p + 19u] = 1.0;
            continue;
        } else {
            v = moved(p, k, select(1.0, STEADY, mode == 1u));
        }
        v[19] = 0.0;
        keep(p, v);
    }
    storageBarrier();
    workgroupBarrier();
    if mode == 3u {
        return;
    }
    for (var k = lid; k < count; k += 256u) {
        if !walled(k) {
            continue;
        }
        let p = taken[4u + 8u * k];
        let cell = cell_of(p);
        let size = counts(cell.g);
        let c = vec3<i32>(size);
        var sum: array<f32, 20>;
        var n = 0.0;
        for (var o = 0; o < 27; o++) {
            let a = vec3<i32>(cell.at) + vec3<i32>(o % 3, o / 3 % 3, o / 9) - 1;
            if any(a < vec3<i32>(0)) || any(a >= c) {
                continue;
            }
            let q = PROBE * number(cell.g, vec3<u32>(a), size);
            if grid[q + 19u] > 0.0 {
                continue;
            }
            n += 1.0;
            for (var i = 0u; i < PROBE; i++) {
                sum[i] += grid[q + i];
            }
        }
        if n > 0.0 {
            for (var i = 0u; i < PROBE; i++) {
                sum[i] /= n;
            }
            sum[19] = 1.0;
            keep(p, sum);
        }
    }
}
