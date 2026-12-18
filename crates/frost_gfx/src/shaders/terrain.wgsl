// Owns terrain; reads shared View/paint as needed. No clock or history.
// 0 to 1 from `low` to `high`, smoothly; a step at `low` when they are equal (as
// the assets crate's `ground` has it).
fn ramp(value: f32, low: f32, high: f32) -> f32 {
    var t = select(0.0, 1.0, value >= low);
    if high > low {
        t = clamp((value - low) / (high - low), 0.0, 1.0);
    }
    return t * t * (3.0 - 2.0 * t);
}

// sRGB (0 to 1) to linear light by a cubic, within a hundredth of `linear` everywhere:
// sums and products only, where `pow` is each backend's own.
fn near_linear(c: vec3<f32>) -> vec3<f32> {
    return c * (c * (c * 0.305306011 + 0.682171111) + 0.012522878);
}

// A layer's picture at `at` metres over the ground's x and z, tiled every `tile`, read
// smoothly at one whole level (no blending of two): the one whose pixels are nearest one of the target's at
// `distance` from the eye, picked by doubling with no logarithm. Not the device's own
// choice of level, which each backend works out its own way from the derivatives.
fn layer(picture: texture_2d<f32>, at: vec2<f32>, tile: f32, distance: f32) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(picture, 0));
    // How many of its pixels one of the target's covers there.
    let covered = size.x / tile * distance / max(view.eye.w, 0.0001);
    // Its levels go down to one pixel (the cook makes every one): as many as its longer
    // side halves (WebGL2 cannot ask a texture how many levels it has).
    var most = 0;
    var side = max(i32(size.x), i32(size.y));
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
    // Between the two levels coarser than it, smoothly with the distance (`t` 0 where the
    // band of `level` begins, 1 where the next begins): no edge between levels for two
    // backends to put a pixel either side of, and no grain from a level finer than the screen.
    let t = select(0.0, clamp(covered / (step * 0.5) - 1.0, 0.0, 1.0), level < most);
    // The device's own filter between the levels too, at a level that is not whole.
    let lod = min(f32(level + 1) + t, f32(most));
    return textureSampleLevel(picture, paint_sampler, at / tile, lod).rgb;
}


// A ground in its picture layers (the assets crate's `ground`): a part's four pictures are its
// four layers, each tiled every `thing[i]` metres over the ground's own x and z; the paint's
// eight numbers are layers 1 to 3's rules, from and to each, then which of them are by
// slope (bits 1 to 3; the others are by height) and how many layers there are. From the
// last layer down, each covers what is left by its rule, the first all of the rest: what
// `Ground::weights` works out for `ground.at`. Rough, not metal, unshaded.
@fragment
fn ground_fragment(corner: Corner) -> @location(0) vec4<f32> {
    let tiles = max(corner.own, vec4<f32>(0.0001));
    // The corner's own x and z on the ground (its uv), as the mesh hands them: what the
    // interpolation makes of an attribute is the same on every backend, where a place
    // worked out in the world is not, to the last bit.
    let at = corner.uv;
    let distance = length(corner.world - view.eye.xyz);
    let one = layer(base_picture, at, tiles.x, distance);
    let two = layer(normal_picture, at, tiles.y, distance);
    let three = layer(surface_picture, at, tiles.z, distance);
    let four = layer(glow_picture, at, tiles.w, distance);
    let sun_reaches = sunlit(corner.world + normalize(corner.normal) * view.shadowed.y, corner.world, normalize(corner.normal));
    let spot_reaches = spotlit(corner.world, normalize(corner.normal));
    let n = normalize(corner.normal);
    let steep = 1.0 - n.y;
    let froms = vec3<f32>(paint.surface.x, paint.surface.z, paint.glow.x);
    let tos = vec3<f32>(paint.surface.y, paint.surface.w, paint.glow.y);
    let kinds = u32(paint.glow.z);
    let count = u32(paint.glow.w);
    var cover = vec3<f32>(0.0);
    for (var i = 0u; i < 3u; i++) {
        let by_slope = (kinds >> (i + 1u)) & 1u;
        let value = select(corner.world.y, steep, by_slope == 1u);
        cover[i] = select(0.0, ramp(value, froms[i], tos[i]), i + 1u < count);
    }
    // Each cover in 256ths, and the mixed colour in 255ths before it is lit: a weight or a
    // colour two backends round a hair apart lands on the same step.
    let q = floor(cover * 256.0 + 0.5) / 256.0;
    let w3 = q.z;
    let w2 = (1.0 - q.z) * q.y;
    let w1 = (1.0 - q.z) * (1.0 - q.y) * q.x;
    let w0 = (1.0 - q.z) * (1.0 - q.y) * (1.0 - q.x);
    let mixed = one * w0 + two * w1 + three * w2 + four * w3;
    let base = near_linear(floor(mixed * 255.0 + 0.5) / 255.0);
    var shade = 1.0;
    if AO { shade = open(corner.position, corner.world); }
    return lit(corner.world, n, base, shade, 1.0, 0.0, vec3<f32>(0.0), sun_reaches, spot_reaches);
}
