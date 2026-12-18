// 2D normal maps (`normals2d`), after lit.wgsl in the module of the lit quads of a program
// with them: a lit quad's picture's normal map, on the layer after its picture's (a shelf
// of pairs), mirrored and turned as the quad is, lights it by Lambert's rule in whole
// numbers. `lit2d/normals.rs` is this arithmetic on the CPU, line for line, and says why
// each step is one number on every GPU.

// A lit quad's last word: its layer below bit 12, its normal word above it (whether it has a
// normal map, its two mirrors, its turn's cosine and sine in 63rds).
const NORMAL_LAYER: u32 = 0xfffu;

// The floor of the square root of `x` (0 to 2^30), exactly: the float root made right by
// steps of one, so how a GPU rounds `sqrt` does not reach the answer.
fn isqrt(x: i32) -> i32 {
    var s = i32(sqrt(f32(x)));
    for (var k = 0; k < 4; k++) {
        if s * s > x {
            s -= 1;
        } else if (s + 1) * (s + 1) <= x {
            s += 1;
        }
    }
    return s;
}

// The normal of a normal map's texel (levels, 128 flat), mirrored and turned by `word`, in
// 1024ths of one long; a normal of no length is flat.
fn normal2d(texel: vec3<i32>, word: u32) -> vec3<i32> {
    var n = texel - vec3<i32>(128);
    if (word & 2u) != 0u {
        n.x = -n.x;
    }
    if (word & 4u) != 0u {
        n.y = -n.y;
    }
    let c = i32((word >> 3u) & 127u) - 63;
    let s = i32((word >> 10u) & 127u) - 63;
    // Each at most 63 * 256: the squares' sum under 2^30.
    let t = vec3<i32>(c * n.x - s * n.y, s * n.x + c * n.y, 63 * n.z);
    let length = isqrt(t.x * t.x + t.y * t.y + t.z * t.z);
    if length == 0 {
        return vec3<i32>(0, 0, 1024);
    }
    return vec3<i32>(quot(t.x * 1024, length), quot(t.y * 1024, length), quot(t.z * 1024, length));
}

// How much of a light at `u`, `v` (1024ths of its reach, from it to the pixel, y up) and
// `hz` above the plane a pixel facing `n` takes, in 4096ths: the cosine between them.
fn lambert(n: vec3<i32>, u: i32, v: i32, hz: i32) -> i32 {
    // At most 2 * 1023² + 4096².
    let length = isqrt(u * u + v * v + hz * hz);
    if length == 0 {
        return 4096;
    }
    // Each product at most 2048 * 4096.
    let dot = n.z * hz - n.x * u - n.y * v;
    return min(max(dot, 0) * 4 / length, 4096);
}

// `lit_sum` for a pixel facing `n`: each light's share times its Lambert, an ambient one's
// as it is.
fn lit_normal_sum(p: vec2<i32>, word: u32, pixel: bool, n: vec3<i32>) -> vec3<i32> {
    var sum = vec3<i32>(0);
    for (var i = 0u; i < 32u; i++) {
        if ((word >> i) & 1u) == 0u {
            continue;
        }
        let drawn = lights2d.at[i * 4u];
        let framed = lights2d.at[i * 4u + 1u];
        var d = vec3<i32>(p.x - drawn.x, drawn.y - p.y, drawn.z);
        if pixel {
            d = vec3<i32>(p.x - framed.x, p.y - framed.y, framed.z);
        }
        var given = shine(d.x, d.y, d.z, i);
        if drawn.w != 2 && abs(d.x) < d.z && abs(d.y) < d.z {
            let share = lambert(n, quot(d.x * 1024, d.z), quot(d.y * 1024, d.z), framed.w);
            given = (given * share + 2048) >> vec3<u32>(12u);
        }
        sum += given;
    }
    return min(sum, vec3<i32>(16384));
}

// The texel of a picture `size` at `at` (its uv) as its nearest read takes it: wrapped
// where it repeats, else clamped (`pixel.wgsl`'s rule, a 1024th of a texel on).
fn texel_at(at: vec2<f32>, size: vec2<f32>) -> vec2<i32> {
    let t = floor(at * size + vec2<f32>(0.0009765625));
    let inside = all(at >= vec2<f32>(0.0)) && all(at <= vec2<f32>(1.0));
    return vec2<i32>(select(t - floor(t / size) * size, clamp(t, vec2<f32>(0.0), size - 1.0), inside));
}

// The light a lit quad's pixel at `p` takes: through its normal map's `texel` when its last
// word `layer` says it has one.
fn normal_sum(p: vec2<i32>, lights: u32, pixel: bool, layer: u32, texel: vec2<i32>) -> vec3<i32> {
    let word = layer >> 12u;
    if (word & 1u) == 0u {
        return lit_sum(p, lights, pixel);
    }
    let read = textureLoad(image, texel, (layer & NORMAL_LAYER) + 1u, 0);
    let n = normal2d(vec3<i32>(level(read.r), level(read.g), level(read.b)), word);
    return lit_normal_sum(p, lights, pixel, n);
}

@fragment
fn lit_normal_fragment(corner: LitCorner) -> @location(0) vec4<f32> {
    let texel = textureSample(image, image_sampler, corner.uv, corner.layer & NORMAL_LAYER);
    let p = vec2<i32>(corner.position.xy) * 8 + 4;
    let at = texel_at(corner.uv, vec2<f32>(textureDimensions(image)));
    return lit_color(texel, corner.color, normal_sum(p, corner.lights, false, corner.layer, at));
}
