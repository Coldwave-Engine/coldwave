// 2D lights (`lights2d`), appended to quad.wgsl in the module of the lit quads: a quad of
// a lit layer is drawn by its twin here, which sums the lights its word names and
// multiplies its picture by them once. `lit2d.rs` is this arithmetic on the CPU, line for
// line, and says why each step is one number on every GPU: whole numbers in `i32`, each
// rounding written once, no float but the reads of 8-bit texels and the written level.
//
// A light is four rows of the block (`lit2d::block`): its place and reach in eighths of
// the target's pixels (y down) and its kind; the same in eighths of the frame's units (y
// up, for a pixel-perfect game) and its height; its colour times its energy in 4096ths of
// a level a channel and its row of the shadow maps and one (0: none); a spot's axis
// (cosine and sine in 4096ths) and the signed squared cosines of its outer and inner
// edges, in 1024ths.

struct Lights2d {
    at: array<vec4<i32>, 128>,
}

@group(0) @binding(1) var<uniform> lights2d: Lights2d;

struct LitCorner {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) color: vec4<u32>,
    @location(2) @interpolate(flat) lights: u32,
    @location(3) @interpolate(flat) layer: u32,
}

@vertex
fn lit_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) center: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) rotation: f32,
    @location(3) color: vec4<u32>,
    @location(4) uv: vec4<f32>,
    @location(5) lights: u32,
    @location(14) layer: u32,
) -> LitCorner {
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u));
    let local = (corner - 0.5) * size;
    let c = cos(rotation);
    let s = sin(rotation);
    let world = center + vec2<f32>(local.x * c - local.y * s, local.x * s + local.y * c);
    let at = vec2<f32>(mix(uv.x, uv.z, corner.x), mix(uv.w, uv.y, corner.y));
    let place = vec4<f32>(world * camera.scale + camera.offset, 0.0, 1.0);
    return LitCorner(place, at, color, lights, layer & LAYER);
}

// A colour read from an 8-bit picture, made its level: exact (`bloom.rs` says why).
fn level(v: f32) -> i32 {
    return i32(clamp(v, 0.0, 1.0) * 255.0 + 0.5);
}

// `a / b` for `b` above 0, cut towards 0: written so, since a backend may not divide a
// number below 0 as WGSL does (GLSL ES leaves it to the device).
fn quot(a: i32, b: i32) -> i32 {
    return select(1, -1, a < 0) * (abs(a) / b);
}

// How much of a cone's light reaches a signed squared cosine `c` between its outer edge
// `low` and its inner `high`, in 4096ths: eased as the outline's ring is (t * t * (3 - 2t)).
fn coned(c: i32, low: i32, high: i32) -> i32 {
    if high <= low {
        return select(0, 4096, c >= low);
    }
    let t = min(max(c - low, 0) * 4096 / (high - low), 4096);
    let square = (t * t + 2048) >> 12u;
    return (square * (12288 - 2 * t) + 2048) >> 12u;
}

// What light `i` gives a point `dx`, `dy` (y up) from it, within `reach`, all in eighths:
// its colour times (1 - d²/r²)², times its cone for a spot, in 4096ths of a level.
fn shine(dx: i32, dy: i32, reach: i32, i: u32) -> vec3<i32> {
    let colour = lights2d.at[i * 4u + 2u].xyz;
    let kind = lights2d.at[i * 4u].w;
    if kind == 2 {
        return colour;
    }
    if reach <= 0 || abs(dx) >= reach || abs(dy) >= reach {
        return vec3<i32>(0);
    }
    // In 1024ths of the reach: at most 1023 each way, so a square is under 2^20.
    let u = quot(dx * 1024, reach);
    let v = quot(dy * 1024, reach);
    let d2 = u * u + v * v;
    if d2 >= 1048576 {
        return vec3<i32>(0);
    }
    let t = 4096 - (d2 >> 8u);
    var falloff = (t * t + 2048) >> 12u;
    // Past a shadowed light's occluders (`shadows2d.wgsl`; `unshadowed.wgsl` without them).
    falloff = shadowed(falloff, u, v, d2, lights2d.at[i * 4u + 2u].w);
    if kind == 1 && d2 > 0 {
        let cone = lights2d.at[i * 4u + 3u];
        let along = (u * cone.x + v * cone.y) >> 12u;
        let c = quot(along * abs(along) * 1024, d2);
        falloff = (falloff * coned(c, cone.z, cone.w) + 2048) >> 12u;
    }
    return (colour * falloff + 2048) >> vec3<u32>(12u);
}

// The light the lights of `word` give a pixel at `p` (eighths), the target's own pixels
// (`pixel` false) or the frame's units: at most four times a level's whole.
fn lit_sum(p: vec2<i32>, word: u32, pixel: bool) -> vec3<i32> {
    var sum = vec3<i32>(0);
    for (var i = 0u; i < 32u; i++) {
        if ((word >> i) & 1u) == 0u {
            continue;
        }
        let drawn = lights2d.at[i * 4u];
        let framed = lights2d.at[i * 4u + 1u];
        if pixel {
            sum += shine(p.x - framed.x, p.y - framed.y, framed.z, i);
        } else {
            sum += shine(p.x - drawn.x, drawn.y - p.y, drawn.z, i);
        }
    }
    return min(sum, vec3<i32>(16384));
}

// A texel times the quad's colour, in whole levels, times the light, premultiplied by its
// alpha: one level written for each channel.
fn lit_color(texel: vec4<f32>, color: vec4<u32>, sum: vec3<i32>) -> vec4<f32> {
    let t = vec4<i32>(level(texel.r), level(texel.g), level(texel.b), level(texel.a));
    let own = (t * vec4<i32>(color) + 127) / 255;
    let rgb = min((own.rgb * sum + 2048) >> vec3<u32>(12u), vec3<i32>(255));
    let covered = (rgb * own.a + 127) / 255;
    return vec4<f32>(vec3<f32>(covered), f32(own.a)) / 255.0;
}

@fragment
fn lit_fragment(corner: LitCorner) -> @location(0) vec4<f32> {
    let texel = textureSample(image, image_sampler, corner.uv, corner.layer);
    // The pixel's centre, made whole exactly, in eighths.
    let p = vec2<i32>(corner.position.xy) * 8 + 4;
    return lit_color(texel, corner.color, lit_sum(p, corner.lights, false));
}
