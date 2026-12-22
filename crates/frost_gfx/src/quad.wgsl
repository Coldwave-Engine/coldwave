// One instance per quad. The four corners come from the vertex index, so a run of quads
// whose pictures share a shelf is a single instanced draw with no vertex buffer of its own.
// A quad with no image samples a white pixel, so its colour comes out as it was given.

struct Camera {
    scale: vec2<f32>,
    offset: vec2<f32>,
}

@group(0) @binding(0) var<uniform> camera: Camera;
// The shelf: every picture on it a layer of its own size (`shelf.rs`); a quad's
// instance says which. A run that mixes shelves binds up to eight, each with its sampler,
// and is drawn by `mixed_fragment`; any other binds one, as `image`.
@group(2) @binding(0) var image: texture_2d_array<f32>;
@group(2) @binding(1) var image_sampler: sampler;
@group(2) @binding(2) var image1: texture_2d_array<f32>;
@group(2) @binding(3) var sampler1: sampler;
@group(2) @binding(4) var image2: texture_2d_array<f32>;
@group(2) @binding(5) var sampler2: sampler;
@group(2) @binding(6) var image3: texture_2d_array<f32>;
@group(2) @binding(7) var sampler3: sampler;
@group(2) @binding(8) var image4: texture_2d_array<f32>;
@group(2) @binding(9) var sampler4: sampler;
@group(2) @binding(10) var image5: texture_2d_array<f32>;
@group(2) @binding(11) var sampler5: sampler;
@group(2) @binding(12) var image6: texture_2d_array<f32>;
@group(2) @binding(13) var sampler6: sampler;
@group(2) @binding(14) var image7: texture_2d_array<f32>;
@group(2) @binding(15) var sampler7: sampler;

// A quad's word: its shelf's slot in its run's set in the top three bits, its layer below.
const LAYER: u32 = 0x1fffffffu;
// A glass box's backdrop (`frosted`), bound with it alone; the white pixel elsewhere.
@group(1) @binding(0) var backdrop: texture_2d<f32>;

struct Corner {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) add: f32,
    @location(3) @interpolate(flat) layer: u32,
    @location(4) @interpolate(flat) slot: u32,
}

@vertex
fn vertex(
    @builtin(vertex_index) index: u32,
    @location(0) center: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) rotation: f32,
    @location(3) color: vec4<u32>,
    @location(4) uv: vec4<f32>,
    @location(5) add: f32,
    @location(14) layer: u32,
) -> Corner {
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u));
    let local = (corner - 0.5) * size;
    let c = cos(rotation);
    let s = sin(rotation);
    let world = center + vec2<f32>(local.x * c - local.y * s, local.x * s + local.y * c);
    // uv is left, top, right, bottom; the top of the image is at the quad's +y edge.
    let at = vec2<f32>(mix(uv.x, uv.z, corner.x), mix(uv.w, uv.y, corner.y));
    let place = vec4<f32>(world * camera.scale + camera.offset, 0.0, 1.0);
    return Corner(place, unorm8(color), at, add, layer & LAYER, layer >> 29u);
}

@fragment
fn fragment(corner: Corner) -> @location(0) vec4<f32> {
    // The target blends colour + behind * (1 - alpha). Colour multiplied by its alpha
    // here makes that the usual "over"; an alpha taken away from what is written, and
    // not from the colour, leaves more of what is behind: at `add` 1 all of it, so the
    // quad's light is added to the picture.
    let color = textureSample(image, image_sampler, corner.uv, corner.layer) * corner.color;
    return vec4<f32>(color.rgb * color.a, color.a * (1.0 - clamp(corner.add, 0.0, 1.0)));
}

// `fragment` of a run whose quads' pictures are on several shelves of one size each
// (`shelf::Seen`): its shelf by the quad's slot, read at its one level, which with one filter
// near and far is the texel and the weights `textureSample` reads. Its own pipeline, so a
// run of one shelf is drawn as ever: the switch costs every pixel it draws a quarter more
// (Apple's cards), whichever way it goes.
@fragment
fn mixed_fragment(corner: Corner) -> @location(0) vec4<f32> {
    var picture: vec4<f32>;
    switch corner.slot {
        case 1u: { picture = textureSampleLevel(image1, sampler1, corner.uv, corner.layer, 0.0); }
        case 2u: { picture = textureSampleLevel(image2, sampler2, corner.uv, corner.layer, 0.0); }
        case 3u: { picture = textureSampleLevel(image3, sampler3, corner.uv, corner.layer, 0.0); }
        case 4u: { picture = textureSampleLevel(image4, sampler4, corner.uv, corner.layer, 0.0); }
        case 5u: { picture = textureSampleLevel(image5, sampler5, corner.uv, corner.layer, 0.0); }
        case 6u: { picture = textureSampleLevel(image6, sampler6, corner.uv, corner.layer, 0.0); }
        case 7u: { picture = textureSampleLevel(image7, sampler7, corner.uv, corner.layer, 0.0); }
        default: { picture = textureSampleLevel(image, image_sampler, corner.uv, corner.layer, 0.0); }
    }
    let color = picture * corner.color;
    return vec4<f32>(color.rgb * color.a, color.a * (1.0 - clamp(corner.add, 0.0, 1.0)));
}

// Shapes: a ring, a disc or a line inside the quad's rectangle, drawn by the shapes'
// pipeline from the same instance and one more of its own (`batch::pack_shapes`).
// Their edges are smoothed over one pixel by the distance to them, so a shape needs no
// multisampling. A field (kind 4) is a shape whose distance is not worked out but read
// from the image's alpha: a glyph, sharp at any size. A box (kind 5) has rounded corners,
// a border and a gradient; a shadow (6) and an inset shadow (7) are a box's, worked out
// from its distance with no pass that blurs. A triangle (8) is a part of its picture between
// corners of its own. Any of them may be cut by a rounded clip.

struct ShapeCorner {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    // The point in the rectangle's own units, from its middle, before it is turned.
    @location(1) local: vec2<f32>,
    @location(2) half: vec2<f32>,
    @location(3) add: f32,
    @location(4) shape: vec4<f32>,
    // The dash, two more numbers (a box's picture, a shadow's offset), a clip's radius.
    @location(5) more: vec4<f32>,
    // The point in the image, and in the camera's units.
    @location(6) at: vec4<f32>,
    @location(7) @interpolate(flat) corners: vec4<f32>,
    @location(8) @interpolate(flat) border: vec4<f32>,
    @location(9) @interpolate(flat) last: vec4<f32>,
    @location(10) @interpolate(flat) middle: vec4<f32>,
    // The clip's left, bottom, right and top, in the camera's units.
    @location(11) @interpolate(flat) clip: vec4<f32>,
    // A box's fill beyond its colours: a radial gradient's middle and radius (w 1), or how
    // saturated the glass it is shows its backdrop (z, w 2).
    @location(12) @interpolate(flat) fill: vec4<f32>,
    @location(13) @interpolate(flat) layer: u32,
}

@vertex
fn shape_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) center: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) rotation: f32,
    @location(3) color: vec4<u32>,
    @location(4) uv: vec4<f32>,
    @location(5) add: f32,
    @location(6) shape: vec4<f32>,
    @location(7) more: vec4<f32>,
    @location(8) corners: vec4<f32>,
    @location(9) border: vec4<u32>,
    @location(10) last: vec4<u32>,
    @location(11) middle: vec4<u32>,
    @location(12) clip: vec4<f32>,
    @location(13) fill: vec4<f32>,
    @location(14) layer: u32,
) -> ShapeCorner {
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u));
    var local = (corner - 0.5) * size;
    var at = vec2<f32>(mix(uv.x, uv.z, corner.x), mix(uv.w, uv.y, corner.y));
    if u32(shape.x + 0.5) == 8u {
        // A triangle (`triangle.rs`): the first three corners on its own, as parts of the
        // rectangle from its middle, the fourth on the third.
        let k = min(index, 2u);
        local = select(select(more.yz, vec2<f32>(shape.w, more.x), k == 1u), shape.yz, k == 0u) * size;
        at = select(select(fill.xy, corners.zw, k == 1u), corners.xy, k == 0u);
    }
    let c = cos(rotation);
    let s = sin(rotation);
    let world = center + vec2<f32>(local.x * c - local.y * s, local.x * s + local.y * c);
    let position = vec4<f32>(world * camera.scale + camera.offset, 0.0, 1.0);
    return ShapeCorner(
        position, unorm8(color), local, abs(size) * 0.5, add, shape, more, vec4<f32>(at, world), corners,
        unorm8(border), unorm8(last), unorm8(middle), clip, fill, layer & LAYER,
    );
}

const TURN: f32 = 6.2831853;

// A colour's four bytes (a `Uint8x4` attribute) from 0 to 1, as `shaders/color.wgsl`'s
// `unorm8` makes them, which says why it is one multiply and not a division.
fn unorm8(bytes: vec4<u32>) -> vec4<f32> {
    return vec4<f32>(bytes) * 0.003921568859368563;
}

// How much of a pixel is on the inside of an edge `distance` away (negative inside),
// a pixel being `pixel` units across.
fn covered(distance: f32, pixel: f32) -> f32 {
    return clamp(0.5 - distance / pixel, 0.0, 1.0);
}

// A coverage to the nearest 256th, a half up.
fn stepped(cover: f32) -> f32 {
    return floor(cover * 256.0 + 0.5) / 256.0;
}

// How far `p` is from the edge of a box `half` across each way from its middle, with its
// corners rounded by `r` (top-left, top-right, bottom-right, bottom-left; +y the top):
// negative inside.
fn rounded(p: vec2<f32>, half: vec2<f32>, r: vec4<f32>) -> f32 {
    let sides = select(vec2<f32>(r.w, r.z), vec2<f32>(r.x, r.y), p.y > 0.0);
    let radius = select(sides.x, sides.y, p.x > 0.0);
    let q = abs(p) - half + radius;
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - radius;
}

// How much of a shadow a point `distance` outside its box's edge has, the box's edge
// blurred by a Gaussian of `sigma`: half on the edge. The error function is Abramowitz
// and Stegun's 7.1.27, within 1/2000 of it with no exponential.
fn blurred(distance: f32, sigma: f32) -> f32 {
    let x = abs(distance) / (sigma * 1.4142135);
    let s = 1.0 + x * (0.278393 + x * (0.230389 + x * (0.000972 + x * 0.078108)));
    let s2 = s * s;
    return 0.5 - 0.5 * sign(distance) * (1.0 - 1.0 / (s2 * s2));
}

// A shadow's edge: blurred by `blur` (two sigmas), or over one pixel when that is less.
fn soft(distance: f32, blur: f32, pixel: f32) -> f32 {
    if blur < pixel {
        return covered(distance, pixel);
    }
    return blurred(distance, blur * 0.5);
}

// The 4 by 4 ordered pattern's level at a pixel, 0 to 15.
fn pattern(position: vec2<f32>) -> u32 {
    let p = vec2<u32>(position) & vec2<u32>(3u);
    let x = p.x ^ p.y;
    return ((x & 1u) << 3u) | ((p.y & 1u) << 2u) | (x & 2u) | ((p.y & 2u) >> 1u);
}

// The pattern's level as a part of a level of 8 bits, from -15/32 to 15/32: added to a
// shadow's alpha, it leaves no bands, and a level that is whole stays whole.
fn dither(position: vec2<f32>) -> f32 {
    return ((f32(pattern(position)) + 0.5) / 16.0 - 0.5) / 255.0;
}

// A colour as whole levels of 8 bits, its alpha multiplied in and rounded once.
fn levels(color: vec4<f32>) -> vec4<u32> {
    let c = vec4<u32>(round(color * 255.0));
    return vec4<u32>((c.rgb * c.a + vec3<u32>(127u)) / 255u, c.a);
}

// A gradient's colour `k` 256ths of the way from `first` to `last` (through `middle` at
// half way with three stops), multiplied by its alpha, in whole levels as the engine's
// bloom is: sums of whole numbers rounded once, with the pattern's level as the part of a
// level that rounds up, so the same pixel is the same bytes on every device.
fn graded(first: vec4<f32>, middle: vec4<f32>, last: vec4<f32>, stops: u32, k: u32, position: vec2<f32>) -> vec4<u32> {
    var start = levels(first);
    var end = levels(last);
    var j = k;
    if stops >= 3u {
        if k < 128u {
            end = levels(middle);
            j = k * 2u;
        } else {
            start = levels(middle);
            j = k * 2u - 256u;
        }
    }
    let sum = start * (256u - j) + end * j;
    let alpha = (sum.a + 128u) >> 8u;
    let rgb = min((sum.rgb + vec3<u32>(pattern(position) * 16u + 8u)) >> vec3<u32>(8u), vec3<u32>(alpha));
    return vec4<u32>(rgb, alpha);
}

// What a box of glass shows at its pixel: its backdrop (`backdrop`, what is behind
// it blurred at half the target's size) brought up to the pixel by fixed weights of its
// four nearest pixels, made `fill.z` times as saturated, and its own fill `over` (whole
// levels, multiplied by its alpha) laid over that. Whole levels throughout, rounded once
// with the ordered pattern, as the backdrop's blur is: the same bytes on every device.
fn frosted(corner: ShapeCorner, over: vec4<u32>) -> vec4<f32> {
    let p = vec2<i32>(corner.position.xy);
    let base = (p - vec2<i32>(1)) >> vec2<u32>(1u);
    // The weights of the nearer and the further pixel each way: 3 and 1 quarters.
    let even = (p & vec2<i32>(1)) == vec2<i32>(0);
    let across = select(vec2<i32>(3, 1), vec2<i32>(1, 3), even.x);
    let down = select(vec2<i32>(3, 1), vec2<i32>(1, 3), even.y);
    let most = vec2<i32>(textureDimensions(backdrop)) - vec2<i32>(1);
    var sum = vec3<i32>(0);
    for (var y = 0; y < 2; y++) {
        for (var x = 0; x < 2; x++) {
            let texel = textureLoad(backdrop, clamp(base + vec2<i32>(x, y), vec2<i32>(0), most), 0);
            sum += vec3<i32>(round(texel.rgb * 255.0)) * (across[x] * down[y]);
        }
    }
    let rgb = (sum + vec3<i32>(8)) >> vec3<u32>(4u);
    let s = i32(round(corner.fill.z * 256.0));
    let lum = (54 * rgb.r + 183 * rgb.g + 19 * rgb.b + 128) >> 8u;
    let lit = vec3<i32>(lum) + (((rgb - vec3<i32>(lum)) * s + vec3<i32>(128)) >> vec3<u32>(8u));
    let vivid = clamp(lit, vec3<i32>(0), vec3<i32>(255));
    let grain = vec3<i32>(i32(pattern(corner.position.xy)) * 16 + 7);
    let mixed = vec3<i32>(over.rgb) * 255 + vivid * (255 - i32(over.a)) + grain;
    return vec4<f32>(vec3<f32>(mixed / 255) / 255.0, 1.0);
}

// How much of the pixel a rounded clip keeps, a pixel being `pixel` of the camera's units.
fn clipped(corner: ShapeCorner, pixel: vec2<f32>) -> f32 {
    let middle = (corner.clip.xy + corner.clip.zw) * 0.5;
    let half = abs(corner.clip.zw - corner.clip.xy) * 0.5;
    let distance = rounded(corner.at.zw - middle, half, vec4<f32>(corner.more.w));
    return covered(distance, max((pixel.x + pixel.y) * 0.5, 1e-6));
}

// A colour with its alpha multiplied in.
fn times_alpha(color: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(color.rgb * color.a, color.a);
}

// A box, its shadow or its inset shadow (kinds 5 to 7), multiplied by its alpha: `picture`
// is its image where it has one.
fn boxed(corner: ShapeCorner, kind: u32, pixel: f32, picture: vec4<f32>) -> vec4<f32> {
    let p = corner.local;
    let r = corner.corners;
    let shape = corner.shape;
    let grain = dither(corner.position.xy);
    if kind == 5u {
        // The quad was grown by `more.z` for the outer half of the smoothed edge.
        let half = max(corner.half - vec2<f32>(corner.more.z), vec2<f32>(0.0));
        // How much of the pixel the box and its fill cover, in 256ths: a coverage worked out a
        // hair apart on another device (its derivatives, its last bits) is the same step.
        let outer = stepped(covered(rounded(p, half, r), pixel));
        // The border is inside the edge; inside it, the fill, whose corners are rounded
        // by what is left of the box's.
        let thick = shape.y;
        var inner = outer;
        if thick > 0.0 {
            let within = max(half - vec2<f32>(thick), vec2<f32>(0.0));
            inner = min(stepped(covered(rounded(p, within, max(r - vec4<f32>(thick), vec4<f32>(0.0))), pixel)), outer);
        }
        var fill = times_alpha(corner.color);
        var over = levels(corner.color);
        let stops = u32(corner.more.x + 0.5);
        if stops >= 2u {
            // From the quad's colour at one end of its rectangle along `shape.zw` to the last
            // at the other, through the middle one; each multiplied by its alpha, as CSS mixes.
            // Or round a point: from it out to the radius `fill.z`.
            let along = shape.zw;
            let reach = abs(along.x) * half.x + abs(along.y) * half.y;
            var t = clamp(0.5 + dot(p, along) / max(2.0 * reach, 1e-6), 0.0, 1.0);
            if corner.fill.w > 0.5 && corner.fill.w < 1.5 {
                t = clamp(length(p - corner.fill.xy) / max(corner.fill.z, 1e-6), 0.0, 1.0);
            }
            // A 64th of a step on: a pixel on a step (the box's middle, of a gradient's
            // middle colour) is rounded the same way on every device, whatever its last bit.
            let k = min(u32(t * 256.0 + 0.015625), 256u);
            over = graded(corner.color, corner.middle, corner.last, stops, k, corner.position.xy);
            fill = vec4<f32>(over) / 255.0;
        }
        if corner.fill.w > 1.5 {
            fill = frosted(corner, over);
        }
        if corner.more.y > 0.5 {
            // Its picture's colour is straight: its alpha multiplies both.
            fill = vec4<f32>(fill.rgb * picture.rgb * picture.a, fill.a * picture.a);
        }
        return times_alpha(corner.border) * (outer - inner) + fill * inner;
    }
    // A shadow: the box that casts it is `offset` from the shadow, whose own box is the
    // quad less `to` on every side (kind 6), or the box itself (kind 7).
    let half = corner.half;
    let offset = corner.more.yz;
    var alpha = 0.0;
    if kind == 6u {
        let shadow = max(half - vec2<f32>(shape.w), vec2<f32>(0.0));
        let spread = shape.z;
        let grown = select(vec4<f32>(0.0), r + vec4<f32>(spread), r > vec4<f32>(0.0));
        alpha = soft(rounded(p, shadow, max(grown, vec4<f32>(0.0))), shape.y, pixel);
        // Not under the box: what a see-through box shows behind it is not darkened.
        let caster = max(shadow - vec2<f32>(spread), vec2<f32>(0.0));
        alpha = alpha * (1.0 - covered(rounded(p + offset, caster, r), pixel));
    } else {
        // Inside the border, where the box moved by `offset` and shrunk by the spread does
        // not reach, blurred.
        let within = max(half - vec2<f32>(shape.w), vec2<f32>(0.0));
        let inner = max(r - vec4<f32>(shape.w), vec4<f32>(0.0));
        let inside = covered(rounded(p, within, inner), pixel);
        let hole = max(within - vec2<f32>(shape.z), vec2<f32>(0.0));
        let lit = soft(rounded(p - offset, hole, max(inner - vec4<f32>(shape.z), vec4<f32>(0.0))), shape.y, pixel);
        alpha = inside * (1.0 - lit);
    }
    alpha = alpha * corner.color.a;
    if alpha > 0.0 && alpha < 1.0 {
        alpha = clamp(alpha + grain, 0.0, 1.0);
    }
    return vec4<f32>(corner.color.rgb * alpha, alpha);
}

@fragment
fn shape_fragment(corner: ShapeCorner) -> @location(0) vec4<f32> {
    let p = corner.local;
    let half = max(corner.half, vec2<f32>(1e-6));
    // A pixel's size in the rectangle's units: the mean of its two sides, so an edge on
    // a whole pixel is sharp and a turned one smooth over about one pixel.
    let size = fwidth(p);
    let pixel = max((size.x + size.y) * 0.5, 1e-6);
    let kind = u32(corner.shape.x + 0.5);
    let width = corner.shape.y;
    // A field's distance and how many of the image's pixels a pixel of the frame is
    // across there, read here, before any branch: a sample and a slope are taken from
    // the pixel's neighbours. Every other shape is given the white pixel. And a pixel's
    // size in the camera's units, for a clip.
    let sampled = textureSample(image, image_sampler, corner.at.xy, corner.layer);
    let field = sampled.a;
    let across = fwidth(corner.at.xy) * vec2<f32>(textureDimensions(image));
    let seen = fwidth(corner.at.zw);
    if kind == 8u {
        // A triangle: its picture times its colour, as a quad's, in whole levels as a box's.
        var drawn = times_alpha(sampled * corner.color);
        if corner.more.w > 0.0 {
            drawn = drawn * clipped(corner, seen);
        }
        let out = vec4<f32>(drawn.rgb, drawn.a * (1.0 - clamp(corner.add, 0.0, 1.0)));
        return floor(out * 255.0 + vec4<f32>(0.5)) / 255.0;
    }
    if kind >= 5u {
        var drawn = boxed(corner, kind, pixel, sampled);
        if corner.more.w > 0.0 {
            drawn = drawn * clipped(corner, seen);
        }
        // In whole levels: blended over a whole level, a whole level of light and of alpha
        // never lands on a half, which each device would round its own way (an edge at a
        // pixel's middle, half covered, was a level apart between a desktop and a browser).
        // A half rounds up here, by floor: `round` takes a half to the even level on one
        // compiler and up on another.
        let drawn_out = vec4<f32>(drawn.rgb, drawn.a * (1.0 - clamp(corner.add, 0.0, 1.0)));
        return floor(drawn_out * 255.0 + vec4<f32>(0.5)) / 255.0;
    }
    if kind == 0u {
        // A flat quad, drawn here after a shape (`batch::runs`): `fragment`'s formula with
        // the white pixel it reads there, which multiplies by exactly 1. The same bytes by
        // either pipeline.
        let color = corner.color;
        return vec4<f32>(color.rgb * color.a, color.a * (1.0 - clamp(corner.add, 0.0, 1.0)));
    }
    var cover = 0.0;
    var along = 0.0;
    if kind == 4u {
        // Alpha 0.5 is the edge and reaches `to` (shape.w) pixels of the image either
        // way; the edge is drawn `width` further out, over a pixel of the frame or over
        // `from` (shape.z) of the image's when that is more.
        let distance = (0.5 - field) * 2.0 * corner.shape.w - width;
        cover = covered(distance, max(max((across.x + across.y) * 0.5, corner.shape.z), 1e-6));
    } else if kind == 3u {
        // A line along x through the middle, `width` thick, ends square.
        cover = covered(abs(p.y) - width * 0.5, pixel) * covered(abs(p.x) - half.x, pixel);
        along = p.x + half.x;
    } else {
        // The ellipse: its distance, nearly, from how far out the point is and how fast
        // that grows there.
        let q = p / half;
        let r = length(q);
        let grows = length(p / (half * half)) / max(r, 1e-6);
        let distance = (r - 1.0) / max(grows, 1e-6);
        cover = covered(distance, pixel);
        if kind == 1u {
            cover = min(cover, covered(-distance - width, pixel));
        }
        // From `from` to `to`, anticlockwise; a whole turn or more is all of it.
        let start = corner.shape.z;
        let span = corner.shape.w - start;
        var angle = atan2(q.y, q.x) - start;
        angle = angle - floor(angle / TURN) * TURN;
        if span < TURN {
            // The distance to the nearer of the two edges of the slice, as an arc.
            let outside = min(angle - span, TURN - angle);
            let edge = select(-min(angle, span - angle), outside, angle > span);
            cover = cover * covered(edge * length(p), pixel);
        }
        along = angle * (half.x + half.y) * 0.5;
    }
    let dash = corner.more.x;
    if dash > 0.0 {
        let place = along - floor(along / (2.0 * dash)) * 2.0 * dash;
        cover = cover * covered(place - dash, pixel) * covered(-place, pixel);
    }
    if corner.more.w > 0.0 {
        cover = cover * clipped(corner, seen);
    }
    let color = vec4<f32>(corner.color.rgb, corner.color.a * cover);
    return vec4<f32>(color.rgb * color.a, color.a * (1.0 - clamp(corner.add, 0.0, 1.0)));
}
