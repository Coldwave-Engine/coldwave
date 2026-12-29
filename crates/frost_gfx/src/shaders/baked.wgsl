// Owns baked; reads shared View/paint as needed. No clock or history.
// Whether the game has baked light (`[render.baked]`): the backends replace this line, and a
// game with none draws with a module whose `lit` never reads the grid. Twin: `Baked::light`.
const BAKED: bool = false;
// The grids of probes (`baked.rs`): half floats `[a, bx, by, bz]` a texel, each grid at its
// own depth, red's probes, then green's above them, then blue's; one texel of nothing with
// none. Filtered by the card.
@group(0) @binding(9) var baked_volume: texture_3d<f32>;
@group(0) @binding(10) var baked_sampler: sampler;

// Whether a grid is bound: the view gives the whole one's spacing.
fn baked_ready() -> bool {
    return BAKED && view.baked[0].w > 0.0;
}

// The light grid `g` gives a surface at `world` facing `n`: read a quarter spacing off the
// surface, the eight probes round that point mixed by the card's trilinear filter, five
// reads (red, green, blue, each `[a, bx, by, bz]`, and the sky's shares facing +x, -x, +y,
// -y, then +z, -z) at a level the pass names, so anywhere; `baked_light` evaluates them.
struct BakedGrid {
    r: vec4<f32>,
    g: vec4<f32>,
    b: vec4<f32>,
    sky: vec4<f32>,
    more: vec4<f32>,
}

fn baked_grid(g: u32, world: vec3<f32>, n: vec3<f32>) -> BakedGrid {
    if view.baked[8].z > 0.0 {
        return baked_seen(g, world, n);
    }
    let head = view.baked[2u * g];
    let more = view.baked[2u * g + 1u];
    let size = vec3<f32>(textureDimensions(baked_volume));
    let p = clamp((world + n * (head.w * 0.25) - head.xyz) / head.w, vec3<f32>(0.0), more.yzw - 1.0);
    let at = vec3<f32>(p.x + 0.5, p.y + 0.5, p.z + 0.5 + more.x) / size;
    // How far up the texture one slab is: a fifth, or less where the reflection probes'
    // slices are taller than five slabs (`Baked::head`).
    let up = view.baked[8].x;
    let r = textureSampleLevel(baked_volume, baked_sampler, at, 0.0);
    let g1 = textureSampleLevel(baked_volume, baked_sampler, vec3<f32>(at.x, at.y + up, at.z), 0.0);
    let b = textureSampleLevel(baked_volume, baked_sampler, vec3<f32>(at.x, at.y + 2.0 * up, at.z), 0.0);
    let sky = textureSampleLevel(baked_volume, baked_sampler, vec3<f32>(at.x, at.y + 3.0 * up, at.z), 0.0);
    let sky2 = textureSampleLevel(baked_volume, baked_sampler, vec3<f32>(at.x, at.y + 4.0 * up, at.z), 0.0);
    return BakedGrid(r, g1, b, sky, sky2);
}

// Visibility (`[render.baked] visibility`, `visibility.rs`, whose names these share): the
// eight probes read one by one, each weighed by how near it is and how well it sees the
// point, the weights made to sum to one. Each probe's map is a tile of 10 by 10 texels, the
// 8 by 8 with the texel across the fold round it, the tiles side by side from the depth the
// view gives (`Baked::head`, `Baked::face_at`), after the reflection probes' slices, so the
// four texels round a way stand side by side. Twin: `Grid::mixed`.

// How far past the faces round its way probe `p`'s map holds the point `to` from it lies (x),
// and the share of the rays there that go on past them (y). Twin: `past`.
fn baked_past(p: u32, to: vec3<f32>) -> vec2<f32> {
    let size = textureDimensions(baked_volume);
    let across = size.x / 10u;
    let up = size.y / 10u;
    let row = p / across;
    let tile = vec3<u32>((p - row * across) * 10u, row % up * 10u, u32(view.baked[8].z) + row / up);
    let u = baked_fold(to) * 8.0 + 0.5;
    let base = floor(u);
    let f = u - base;
    var sum = vec3<f32>(0.0);
    for (var k = 0u; k < 4u; k++) {
        let o = vec2<u32>(k & 1u, k >> 1u);
        let near = select(1.0 - f, f, o == vec2<u32>(1u));
        let face = textureLoad(baked_volume, tile + vec3<u32>(vec2<u32>(base) + o, 0u), 0);
        let over = dot(face.xyz, to) - 1.0;
        if over > 0.0 {
            sum += vec3<f32>(over, face.w, 1.0) * (near.x * near.y);
        }
    }
    return vec2<f32>(sum.x, sum.y / max(sum.z, 1e-6));
}

// How much probe `p` at `probe` counts for a surface at `world` facing `n`, read at `read`,
// before how near it is. Twin: `weight`.
fn baked_weight(p: u32, probe: vec3<f32>, world: vec3<f32>, n: vec3<f32>, read: vec3<f32>) -> f32 {
    let toward = probe - world;
    let near = length(toward);
    let facing = select(1.0, dot(toward, n) / near, near > 1e-6);
    let back = max((facing + 1.0) * 0.5, 1e-4);
    var w = back * back + 0.2;
    let to = read - probe;
    if dot(to, to) > 1e-12 {
        let over = baked_past(p, to);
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

fn baked_seen(g: u32, world: vec3<f32>, n: vec3<f32>) -> BakedGrid {
    let head = view.baked[2u * g];
    let more = view.baked[2u * g + 1u];
    let c = vec3<u32>(more.yzw);
    let read = world + n * (head.w * 0.25);
    let p = clamp((read - head.xyz) / head.w, vec3<f32>(0.0), more.yzw - 1.0);
    let base = min(vec3<u32>(floor(p)), max(c, vec3<u32>(2u)) - 2u);
    let f = p - vec3<f32>(base);
    let slab = u32(round(view.baked[8].x * f32(textureDimensions(baked_volume).y)));
    // The grid's first probe in the list of every grid's.
    var first = 0u;
    for (var k = 0u; k < g; k++) {
        let counts = vec3<u32>(view.baked[2u * k + 1u].yzw);
        first += counts.x * counts.y * counts.z;
    }
    var sum = BakedGrid(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
    var total = 0.0;
    for (var k = 0u; k < 8u; k++) {
        let o = vec3<u32>(k & 1u, (k >> 1u) & 1u, (k >> 2u) & 1u);
        let cell = min(base + o, c - 1u);
        let near = select(1.0 - f, f, o == vec3<u32>(1u));
        let i = first + cell.x + c.x * (cell.y + c.y * cell.z);
        let w = near.x * near.y * near.z * baked_weight(i, head.xyz + vec3<f32>(cell) * head.w, world, n, read);
        let at = vec3<u32>(cell.x, cell.y, cell.z + u32(more.x));
        sum.r += textureLoad(baked_volume, at, 0) * w;
        sum.g += textureLoad(baked_volume, at + vec3<u32>(0u, slab, 0u), 0) * w;
        sum.b += textureLoad(baked_volume, at + vec3<u32>(0u, 2u * slab, 0u), 0) * w;
        sum.sky += textureLoad(baked_volume, at + vec3<u32>(0u, 3u * slab, 0u), 0) * w;
        sum.more += textureLoad(baked_volume, at + vec3<u32>(0u, 4u * slab, 0u), 0) * w;
        total += w;
    }
    return BakedGrid(sum.r / total, sum.g / total, sum.b / total, sum.sky / total, sum.more / total);
}

fn baked_mix(a: BakedGrid, b: BakedGrid, w: f32) -> BakedGrid {
    return BakedGrid(mix(a.r, b.r, w), mix(a.g, b.g, w), mix(a.b, b.b, w), mix(a.sky, b.sky, w), mix(a.more, b.more, w));
}

// The share of the sky a surface facing `n` sees: each way's share weighed by the square
// of `n`'s part along it (an ambient cube).
fn baked_cube(a: vec4<f32>, b: vec4<f32>, n: vec3<f32>) -> f32 {
    let x = select(a.y, a.x, n.x >= 0.0);
    let y = select(a.w, a.z, n.y >= 0.0);
    let z = select(b.y, b.x, n.z >= 0.0);
    return clamp(n.x * n.x * x + n.y * n.y * y + n.z * n.z * z, 0.0, 1.0);
}

fn baked_at(c: vec4<f32>, n: vec3<f32>) -> f32 {
    return c.x + c.y * n.x + c.z * n.y + c.w * n.z;
}

// How far inside denser box `g` a surface at `world` is, in spacings of the whole grid
// from its nearest edge, from 0 to 1.
fn baked_inside(g: u32, world: vec3<f32>) -> f32 {
    let head = view.baked[2u * g];
    let low = world - head.xyz;
    let high = head.xyz + (view.baked[2u * g + 1u].yzw - 1.0) * head.w - world;
    let edge = min(low, high) / view.baked[0].w;
    return clamp(min(edge.x, min(edge.y, edge.z)), 0.0, 1.0);
}

// The scene's light of a grid's mix for a surface facing `n`.
fn baked_scene(grid: BakedGrid, n: vec3<f32>) -> vec3<f32> {
    return max(vec3<f32>(baked_at(grid.r, n), baked_at(grid.g, n), baked_at(grid.b, n)), vec3<f32>(0.0));
}

// How much grid `g` of those round the eye counts at `world` over the next wider one, by the
// way from the eye alone. Twin: `Grid::round`.
fn baked_share(g: u32, world: vec3<f32>) -> f32 {
    let reach = floor(view.baked[2u * g + 1u].yzw * 0.5) - 1.0;
    let left = (reach - abs(world - view.baked[9].xyz) / view.baked[2u * g].w) / 3.0;
    return clamp(min(left.x, min(left.y, left.z)), 0.0, 1.0);
}

// What grids that go with the eye say (`view.baked[8].w`): the finest that counts at `world`
// mixed into the next wider where it ends, and the widest into the light with no bake: at
// most two grids are read. Twin: `Baked::round`.
fn baked_round(world: vec3<f32>, n: vec3<f32>) -> BakedGrid {
    var g = 0u;
    var wider = 4u;
    var w = 0.0;
    for (var k = 1u; k < 4u; k++) {
        if view.baked[2u * k].w > 0.0 {
            let share = baked_share(k, world);
            if g == 0u && share > 0.0 {
                g = k;
                w = share;
                wider = 0u;
            } else if g != 0u && wider == 0u {
                wider = k;
            }
        }
    }
    if g == 0u {
        w = baked_share(0u, world);
    }
    let open = vec4<f32>(1.0);
    var fine = BakedGrid(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), open, open);
    var coarse = fine;
    if w > 0.0 {
        fine = baked_grid(g, world, n);
    }
    if w < 1.0 && wider < 4u {
        coarse = baked_grid(wider, world, n);
    }
    return baked_mix(coarse, fine, w);
}

// What the grids say for a surface at `world` facing `n`: the light the scene gives it (rgb)
// and the share of the light that is everywhere and the sky's it sees (w, 0 to 1). The first
// denser box it is inside answers, mixed into the whole grid over the box's outer spacing of
// the whole grid; elsewhere the whole grid; and past the whole grid's box (half a spacing
// past its outer probes), over one of its spacings, nothing of the scene's and all of the sky: the light as it is with no bake.
// And beside it (the second), the scene's light the same probes give facing `r` (rgb; w 0):
// a glossy surface's reflected way, read from the same texels. Twin: `Baked::light_toward`.
fn baked_light(world: vec3<f32>, n: vec3<f32>, r: vec3<f32>) -> array<vec4<f32>, 2> {
    if view.baked[8].w > 0.0 {
        let round = baked_round(world, n);
        return array<vec4<f32>, 2>(vec4<f32>(baked_scene(round, n), baked_cube(round.sky, round.more, n)), vec4<f32>(baked_scene(round, r), 0.0));
    }
    var w = 0.0;
    var box = 0u;
    for (var g = 1u; g < 4u; g++) {
        if w == 0.0 && view.baked[2u * g].w > 0.0 {
            w = baked_inside(g, world);
            box = g;
        }
    }
    var grid: BakedGrid;
    if w >= 1.0 {
        grid = baked_grid(box, world, n);
    } else if w <= 0.0 {
        grid = baked_grid(0u, world, n);
    } else {
        grid = baked_mix(baked_grid(0u, world, n), baked_grid(box, world, n), w);
    }
    let seen = baked_cube(grid.sky, grid.more, n);
    let whole = view.baked[0];
    let far = whole.xyz + (view.baked[1].yzw - 1.0) * whole.w;
    let out = max(max(whole.xyz - world, world - far) / whole.w - 0.5, vec3<f32>(0.0));
    let inside = clamp(1.0 - max(out.x, max(out.y, out.z)), 0.0, 1.0);
    let scene = max(vec3<f32>(baked_at(grid.r, n), baked_at(grid.g, n), baked_at(grid.b, n)), vec3<f32>(0.0));
    let toward = max(vec3<f32>(baked_at(grid.r, r), baked_at(grid.g, r), baked_at(grid.b, r)), vec3<f32>(0.0));
    return array<vec4<f32>, 2>(vec4<f32>(scene * inside, 1.0 - (1.0 - seen) * inside), vec4<f32>(toward * inside, 0.0));
}

// Where the way `d` lies on a reflection probe's octahedral map, 0 to 1 each way.
// Twin: `reflection::fold`.
fn baked_fold(d: vec3<f32>) -> vec2<f32> {
    let o = d / (abs(d.x) + abs(d.y) + abs(d.z));
    var xz = o.xz;
    if d.y < 0.0 {
        xz = (1.0 - abs(o.zx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), o.xz >= vec2<f32>(0.0));
    }
    return xz * 0.5 + 0.5;
}

// Level `level` of the reflection probe in slice `slice`, read along `d` between its four
// nearest texels, held a half texel in from the level's edge. The levels stand side by
// side in the slice, 64, 32, 16 and 8 texels a side. Twin: `Reflection::sample`.
fn baked_level(slice: f32, level: u32, d: vec3<f32>) -> vec3<f32> {
    let side = f32(64u >> level);
    let left = select(select(select(112.0, 96.0, level == 2u), 64.0, level == 1u), 0.0, level == 0u);
    let size = vec3<f32>(textureDimensions(baked_volume));
    let p = clamp(baked_fold(d) * side - 0.5, vec2<f32>(0.0), vec2<f32>(side - 1.0));
    let at = vec3<f32>(left + p.x + 0.5, p.y + 0.5, slice + 0.5) / size;
    return textureSampleLevel(baked_volume, baked_sampler, at, 0.0).rgb;
}

// What the reflection probes show a surface at `world` of roughness `rough` reflecting along
// `r`: the light (rgb) and how much of its reflection they stand for (a, 0 to 1). Each probe
// whose box holds the point, smallest box first, over what those before it left, counting
// fully a fade in from its box's edge; its way followed to its box's wall and seen from the
// probe (box projection), turned back towards `r` as the surface is rougher; its two levels
// round `rough * 3` mixed. Twin: `reflection::reflected`.
fn baked_reflected(world: vec3<f32>, r: vec3<f32>, rough: f32) -> vec4<f32> {
    let count = u32(view.baked[8].y);
    var sum = vec3<f32>(0.0);
    var left = 1.0;
    for (var i = 0u; i < count; i++) {
        let head = view.baked[9u + 3u * i];
        let low = view.baked[10u + 3u * i];
        let high = view.baked[11u + 3u * i];
        let edge = min(world - low.xyz, high.xyz - world) / low.w;
        let w = clamp(min(edge.x, min(edge.y, edge.z)), 0.0, 1.0) * left;
        if w > 0.0 {
            let tiny = select(vec3<f32>(-1e-6), vec3<f32>(1e-6), r >= vec3<f32>(0.0));
            let safe = select(r, tiny, abs(r) < vec3<f32>(1e-6));
            let far = max((high.xyz - world) / safe, (low.xyz - world) / safe);
            let leave = max(min(far.x, min(far.y, far.z)), 0.0);
            let hit = world + r * leave - head.xyz;
            let way = hit / max(length(hit), 1e-6);
            let d = way + (r - way) * (rough * rough);
            let level = min(clamp(rough, 0.0, 1.0) * 3.0, 3.0);
            let below = u32(floor(level));
            let above = min(below + 1u, 3u);
            let light = mix(baked_level(head.w, below, d), baked_level(head.w, above, d), level - f32(below));
            sum += light * w;
            left -= w;
        }
    }
    return vec4<f32>(sum, 1.0 - left);
}
