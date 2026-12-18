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
    let head = view.baked[2u * g];
    let more = view.baked[2u * g + 1u];
    let size = vec3<f32>(textureDimensions(baked_volume));
    let p = clamp((world + n * (head.w * 0.25) - head.xyz) / head.w, vec3<f32>(0.0), more.yzw - 1.0);
    let at = vec3<f32>(p.x + 0.5, p.y + 0.5, p.z + 0.5 + more.x) / size;
    let up = 0.2;
    let r = textureSampleLevel(baked_volume, baked_sampler, at, 0.0);
    let g1 = textureSampleLevel(baked_volume, baked_sampler, vec3<f32>(at.x, at.y + up, at.z), 0.0);
    let b = textureSampleLevel(baked_volume, baked_sampler, vec3<f32>(at.x, at.y + 2.0 * up, at.z), 0.0);
    let sky = textureSampleLevel(baked_volume, baked_sampler, vec3<f32>(at.x, at.y + 3.0 * up, at.z), 0.0);
    let sky2 = textureSampleLevel(baked_volume, baked_sampler, vec3<f32>(at.x, at.y + 4.0 * up, at.z), 0.0);
    return BakedGrid(r, g1, b, sky, sky2);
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

// What the grids say for a surface at `world` facing `n`: the light the scene gives it (rgb)
// and the share of the light that is everywhere and the sky's it sees (w, 0 to 1). The first
// denser box it is inside answers, mixed into the whole grid over the box's outer spacing of
// the whole grid; elsewhere the whole grid; and past the whole grid's box (half a spacing
// past its outer probes), over one of its spacings, nothing of the scene's and all of the sky: the light as it is with no bake.
// And beside it (the second), the scene's light the same probes give facing `r` (rgb; w 0):
// a glossy surface's reflected way, read from the same texels. Twin: `Baked::light_toward`.
fn baked_light(world: vec3<f32>, n: vec3<f32>, r: vec3<f32>) -> array<vec4<f32>, 2> {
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
