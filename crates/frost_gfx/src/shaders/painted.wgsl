// Owns painted; reads shared View/paint as needed. No clock or history.
// A painted ground (the assets crate's `ground::painted`): in a module of its own pipelines
// alone (`stage::module` with `PAINTED`), after the plain one. Its part's paint holds its
// weights, four layers a picture in base, normal, surface and glow, and its field in
// occlusion (variation in red and green, height in blue and alpha). Its layers are two
// atlases, a material's own pictures (group 3): `picture_0` each layer's colour with its
// surface's height in alpha, `picture_1` its normal's x and y, roughness and occlusion,
// layer `k` at column `k % columns`, row `k / columns`. Each layer's tile in tenths of a
// metre and whether it is triplanar is one whole number, two layers to each of the paint's
// surface and glow's x, y, z and the draw's own x; the own's y, z and w are how deep the
// heights blend, how much the colour varies and how many layers (`Painted::codes`), the
// last with 32 times how many times as wide the layers are read from afar (`wide`; 0: never).
// Its emission is its tints (`Painted::tints`): what its colour is multiplied by twice over,
// red, green and blue in hundredths, a byte each of one number, and the layers they
// colour, a bit each; 0: none. Its fourth is where the ground shows what is grown on it, the
// metres from the eye it begins at and 4096 times those it is all there from (0: never): the
// glow picture is then the cover's colour and how much of the ground it hides, not weights
// (`frost_render`'s `scatter/grown/afar.rs`).

// What a tint kept as one number multiplies red, green and blue by: a byte each, hundredths.
fn painted_colour(packed: f32) -> vec3<f32> {
    let n = u32(packed + 0.5);
    return vec3<f32>(vec3<u32>(n >> 16u, n >> 8u, n) & vec3<u32>(255u)) / 100.0;
}

// `colour` times the ground's tints: the first where its variation (`field`'s broad red,
// broken up by its finer green) is low, the second where it is high, mixed between;
// `share` of it (the tinted layers').
fn painted_tinted(colour: vec3<f32>, tints: vec2<f32>, field: vec2<f32>, share: f32) -> vec3<f32> {
    let mixed = field.x + (field.y - 0.5) * 0.3;
    let tone = mix(painted_colour(tints.x), painted_colour(tints.y), smoothstep(0.36, 0.64, mixed));
    return min(colour * mix(vec3<f32>(1.0), tone, share), vec3<f32>(1.0));
}

// A number from 0 to 1 at every whole place, smooth between.
fn painted_noise(at: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(at));
    let f = at - floor(at);
    var n = vec4<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let p = bitcast<vec2<u32>>(i + vec2<i32>(k & 1, k >> 1u));
        var h = (p.x * 0x8da6b343u) ^ (p.y * 0xd8163841u);
        h = (h ^ (h >> 16u)) * 0x7feb352du;
        h = (h ^ (h >> 15u)) * 0x846ca68bu;
        n[k] = f32((h ^ (h >> 16u)) & 1023u) / 1023.0;
    }
    let s = f * f * (3.0 - 2.0 * f);
    return mix(mix(n.x, n.y, s.x), mix(n.z, n.w, s.x), s.y);
}

// The grain of cover seen far off, about 0: tufts of 0.4 metres, or as much wider, by
// doubling, as one is at least twice what a pixel spans there (`wide` metres); none of it where
// even the widest are less.
fn painted_grain(at: vec2<f32>, wide: f32) -> f32 {
    var cell = 0.4;
    for (var i = 0; i < 5; i++) {
        if cell < 2.0 * wide {
            cell *= 2.0;
        }
    }
    let t = clamp(cell / max(2.0 * wide, 0.0001) - 1.0, 0.0, 1.0);
    let fine = mix(painted_noise(at / (2.0 * cell)), painted_noise(at / cell), t);
    let broad = painted_noise(at / (5.0 * cell) + 17.5);
    return (fine * 0.65 + broad * 0.35 - 0.5) * min(1.0, cell / max(2.0 * wide, 0.0001));
}

// Layer `k`'s tile in metres (x) and whether it is read from three sides (y).
fn layer_numbers(k: u32, own: vec4<f32>) -> vec2<f32> {
    let pairs = array<f32, 8>(paint.surface.x, paint.surface.y, paint.surface.z, paint.surface.w, paint.glow.x, paint.glow.y, paint.glow.z, own.x);
    // A whole number to 2^24, exact in an f32: rounded, not `+ 0.5`, which past 2^23 is
    // not one and rounds up to the next.
    let pair = u32(round(pairs[k / 2u]));
    let code = select(pair % 4096u, pair / 4096u, k % 2u == 1u);
    return vec2<f32>(f32(code / 2u) * 0.1, f32(code % 2u));
}

// The atlases' layers a side: the fewest whole squares for `count`.
fn painted_columns(count: u32) -> u32 {
    var c = 1u;
    for (var i = 0u; i < 3u; i++) {
        if c * c < count {
            c += 1u;
        }
    }
    return c;
}

// How many of its own pixels a picture `size` across, spanning `tile` metres, has to one
// of the screen's at `distance` from the eye.
fn painted_covered(size: f32, tile: f32, distance: f32) -> f32 {
    return size / tile * distance / max(view.eye.w, 0.0001);
}

// The level of a picture `size` pixels across, spanning `tile` metres, at `distance` from
// the eye, as `layer` in `terrain.wgsl` picks it: by doubling, no logarithm, smooth between
// whole levels, never finer than the screen.
fn painted_level(size: f32, tile: f32, distance: f32) -> f32 {
    let covered = painted_covered(size, tile, distance);
    var most = 0;
    var side = i32(size);
    for (var i = 0; i < 16; i++) {
        if side > 1 {
            most += 1;
            side /= 2;
        }
    }
    var level = 0;
    var step = 2.0;
    for (var i = 0; i < 16; i++) {
        if level < most && covered >= step {
            level += 1;
            step *= 2.0;
        }
    }
    let t = select(0.0, clamp(covered / (step * 0.5) - 1.0, 0.0, 1.0), level < most);
    return min(f32(level + 1) + t, f32(most));
}

// One layer's colour and surface where `at` (ground metres) and `world` are, from above or,
// when it is triplanar, from the three sides the normal `n` faces most.
struct Read {
    colour: vec4<f32>,
    // The normal's lean over the surface, in the world (x, y, z), and roughness, occlusion.
    lean: vec3<f32>,
    rough: f32,
    occluded: f32,
}

fn tangent(texel: vec4<f32>) -> vec2<f32> {
    return texel.xy * 2.0 - 1.0;
}

// Where `uv` (repeating) is in layer `k`'s square of an atlas `columns` a side, kept half
// a pixel of level `level` inside it so no neighbour's pixels are mixed in.
fn in_square(uv: vec2<f32>, k: u32, columns: u32, side: f32, level: f32) -> vec2<f32> {
    let half = 0.5 * exp2(ceil(level)) / side;
    let inside = clamp(fract(uv), vec2<f32>(half), vec2<f32>(1.0 - half));
    return (vec2<f32>(f32(k % columns), f32(k / columns)) + inside) / f32(columns);
}

// Its pictures span `wider` times the layer's tile.
fn read_layer(k: u32, own: vec4<f32>, at: vec2<f32>, world: vec3<f32>, n: vec3<f32>, level: f32, columns: u32, side: f32, wider: f32) -> Read {
    let numbers = layer_numbers(k, own);
    let tile = max(numbers.x, 0.0001) * wider;
    if numbers.y < 0.5 {
        let uv = in_square(at / tile, k, columns, side, level);
        let c = textureSampleLevel(picture_0, picture_sampler, uv, level);
        let s = textureSampleLevel(picture_1, picture_sampler, uv, level);
        // Green up: the picture's +v runs along -z.
        let t = tangent(s);
        return Read(c, vec3<f32>(t.x, 0.0, -t.y), s.z, s.w);
    }
    // From the three sides, each by how squarely the surface faces it.
    var share = pow(abs(n), vec3<f32>(4.0));
    share /= max(share.x + share.y + share.z, 0.0001);
    let ux = in_square(world.zy / tile, k, columns, side, level);
    let uy = in_square(at / tile, k, columns, side, level);
    let uz = in_square(world.xy / tile, k, columns, side, level);
    let cx = textureSampleLevel(picture_0, picture_sampler, ux, level);
    let cy = textureSampleLevel(picture_0, picture_sampler, uy, level);
    let cz = textureSampleLevel(picture_0, picture_sampler, uz, level);
    let sx = textureSampleLevel(picture_1, picture_sampler, ux, level);
    let sy = textureSampleLevel(picture_1, picture_sampler, uy, level);
    let sz = textureSampleLevel(picture_1, picture_sampler, uz, level);
    let tx = tangent(sx);
    let ty = tangent(sy);
    let tz = tangent(sz);
    // Each side's lean in the world, as its picture lies on it (whiteout's swizzle).
    let lean = vec3<f32>(0.0, tx.y, tx.x) * share.x + vec3<f32>(ty.x, 0.0, -ty.y) * share.y
        + vec3<f32>(tz.x, tz.y, 0.0) * share.z;
    let s = sx * share.x + sy * share.y + sz * share.z;
    return Read(cx * share.x + cy * share.y + cz * share.z, lean, s.z, s.w);
}

@fragment
fn painted_fragment(corner: Corner) -> @location(0) vec4<f32> {
    let geometric = normalize(corner.normal);
    let sun_reaches = sunlit(corner.world + geometric * view.shadowed.y, corner.world, geometric);
    let spot_reaches = spotlit(corner.world, geometric);
    let at = corner.uv;
    let distance = length(corner.world - view.eye.xyz);
    // Its weights at the sample under the point, mixed between the four round it: the
    // sample `i` is at `i * grid` from the ground's corner.
    let samples = vec2<f32>(textureDimensions(base_picture, 0));
    let weighed = ((at + paint.grid.zw) / paint.grid.xy + 0.5) / samples;
    let wlevel = painted_level(samples.x, samples.x * paint.grid.x, distance);
    var w: array<vec4<f32>, 4>;
    w[0] = textureSampleLevel(base_picture, paint_sampler, weighed, wlevel);
    w[1] = textureSampleLevel(normal_picture, paint_sampler, weighed, wlevel);
    w[2] = textureSampleLevel(surface_picture, paint_sampler, weighed, wlevel);
    w[3] = textureSampleLevel(glow_picture, paint_sampler, weighed, wlevel);
    let field = textureSampleLevel(occlusion_picture, paint_sampler, weighed, wlevel);
    let own = corner.own;
    let code = u32(own.w + 0.5);
    let count = min(code % 32u, 16u);
    let wide = f32(code / 32u);
    let columns = painted_columns(count);
    // The four strongest layers there, strongest first.
    var best = array<u32, 4>(0u, 0u, 0u, 0u);
    var most = vec4<f32>(-1.0);
    for (var k = 0u; k < count; k++) {
        let weight = w[k / 4u][k % 4u];
        if weight > most.w {
            var slot = 3u;
            for (var j = 0u; j < 3u; j++) {
                if slot == 3u && weight > most[j] {
                    slot = j;
                }
            }
            for (var j = 3u; j > slot; j--) {
                most[j] = most[j - 1u];
                best[j] = best[j - 1u];
            }
            most[slot] = weight;
            best[slot] = k;
        }
    }
    // One layer's side in the atlas, and the coarsest level that keeps a square four pixels.
    let side = f32(textureDimensions(picture_0, 0).x) / f32(columns);
    var reads: array<Read, 4>;
    var score = vec4<f32>(0.0);
    let blend = own.y;
    for (var j = 0u; j < 4u; j++) {
        if most[j] > 0.0 {
            let k = best[j];
            let tile = layer_numbers(k, own).x;
            let coarsest = max(log2(side) - 2.0, 0.0);
            // Read `wide` times as wide from afar: none of it where a pixel holds one of the
            // picture's own or less, all of it from where it holds `wide`, and from there
            // again by the same rule (to four times over), so what repeats across a far
            // hillside is many tiles apart and as sharp as the near ground.
            var wider = 1.0;
            var afar = 0.0;
            if wide > 1.0 {
                var covered = painted_covered(side, tile, distance);
                for (var i = 0; i < 3; i++) {
                    if covered >= wide {
                        covered /= wide;
                        wider *= wide;
                    }
                }
                afar = clamp((covered - 1.0) / (wide - 1.0), 0.0, 1.0);
            }
            if afar < 1.0 {
                let level = min(painted_level(side, tile * wider, distance), coarsest);
                reads[j] = read_layer(k, own, at, corner.world, geometric, level, columns, side, wider);
            }
            if afar > 0.0 {
                let level = min(painted_level(side, tile * wider * wide, distance), coarsest);
                let far = read_layer(k, own, at, corner.world, geometric, level, columns, side, wider * wide);
                if afar < 1.0 {
                    reads[j] = Read(mix(reads[j].colour, far.colour, afar), mix(reads[j].lean, far.lean, afar), mix(reads[j].rough, far.rough, afar), mix(reads[j].occluded, far.occluded, afar));
                } else {
                    reads[j] = far;
                }
            }
            score[j] = most[j] + reads[j].colour.a * blend;
        }
    }
    // By the pictures' heights: a stone stands out of the grass round it before the grass
    // takes over. With no blend, by the weights alone.
    var share = max(most, vec4<f32>(0.0));
    if blend > 0.0 {
        let top = max(max(score.x, score.y), max(score.z, score.w));
        share = max(score - vec4<f32>(top - blend), vec4<f32>(0.0)) * select(vec4<f32>(0.0), vec4<f32>(1.0), most > vec4<f32>(0.0));
    }
    share /= max(share.x + share.y + share.z + share.w, 0.0001);
    var colour = vec3<f32>(0.0);
    var lean = vec3<f32>(0.0);
    var rough = 0.0;
    var occluded = 0.0;
    for (var j = 0u; j < 4u; j++) {
        colour += reads[j].colour.rgb * share[j];
        lean += reads[j].lean * share[j];
        rough += reads[j].rough * share[j];
        occluded += reads[j].occluded * share[j];
    }
    // Varied over tens of metres and a few, a little warmer where it is lighter.
    let v = own.z * ((field.r - 0.5) * 0.9 + (field.g - 0.5) * 0.35);
    colour = clamp(colour * vec3<f32>(1.0 + v, 1.0 + v * 0.85, 1.0 + v * 0.6), vec3<f32>(0.0), vec3<f32>(1.0));
    // Its tints, on the share of the point that is its tinted layers'.
    if corner.emission.x > 0.5 {
        let which = u32(corner.emission.z + 0.5);
        var tinted = 0.0;
        for (var j = 0u; j < 4u; j++) {
            tinted += share[j] * f32((which >> best[j]) & 1u);
        }
        colour = painted_tinted(colour, corner.emission.xy, field.rg, tinted);
    }
    // What is grown on it, from where that thins out: the cover's colour, in grains that hide
    // more and less of it and are lighter and darker.
    if corner.emission.w > 0.5 {
        let reach = u32(corner.emission.w + 0.5);
        let first = f32(reach % 4096u);
        let come = clamp((distance - first) / max(f32(reach / 4096u) - first, 1.0), 0.0, 1.0);
        if come > 0.0 {
            let size = f32(textureDimensions(glow_picture, 0).x);
            let level = painted_level(size, samples.x * paint.grid.x, distance);
            let there = textureSampleLevel(glow_picture, paint_sampler, weighed, level);
            let facing = clamp(dot(geometric, view.eye.xyz - corner.world) / max(distance, 0.0001), 0.05, 1.0);
            let grain = painted_grain(at, distance / (max(view.eye.w, 0.0001) * facing)) * come;
            colour = mix(colour, there.rgb, clamp(there.a * (1.0 + 1.2 * grain), 0.0, 1.0) * come);
            colour = clamp(colour * (1.0 + 0.7 * there.a * grain), vec3<f32>(0.0), vec3<f32>(1.0));
        }
    }
    // The lean laid over the surface: what is along it, kept square to it.
    let n = normalize(geometric + lean - geometric * dot(lean, geometric));
    let base = near_linear(floor(colour * 255.0 + 0.5) / 255.0);
    var shade = occluded;
    if AO { shade *= open(corner.position, corner.world); }
    return lit(corner.world, n, base, shade, clamp(rough, 0.04, 1.0), 0.0, vec3<f32>(0.0), sun_reaches, spot_reaches);
}
