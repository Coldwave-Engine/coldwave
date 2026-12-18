
// Pixel-perfect 2D (`[window] pixel`), appended to quad.wgsl in a program with the `pixel`
// feature: the world's quads drawn as at the frame's own pixels. The camera's units are
// the frame's, and a pixel-perfect frame is a whole number of target pixels to one of its
// own, from a whole pixel (`frost_render`'s `fit.rs`), so the frame pixel a target pixel
// is in is the whole part of its place in the camera's units, never on an edge. Each
// target pixel shows what the middle of its frame pixel shows: whether the quad covers that
// middle, and the image's texel there, read by its whole place (`textureLoad`, no filter),
// so a turned or scaled sprite steps at the frame's pixels as a picture drawn at the
// frame's size and scaled up would, the same bytes on every device. The quad is grown by a
// frame pixel each way, so every frame pixel whose middle it covers is drawn whole.

struct PixelCorner {
    @builtin(position) position: vec4<f32>,
    // The point in the camera's units.
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) color: vec4<f32>,
    @location(2) @interpolate(flat) middle: vec2<f32>,
    @location(3) @interpolate(flat) size: vec2<f32>,
    // The cosine and sine of its turn.
    @location(4) @interpolate(flat) turn: vec2<f32>,
    @location(5) @interpolate(flat) uv: vec4<f32>,
    @location(6) @interpolate(flat) add: f32,
    @location(7) @interpolate(flat) layer: u32,
}

@vertex
fn pixel_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) center: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) rotation: f32,
    @location(3) color: vec4<u32>,
    @location(4) uv: vec4<f32>,
    @location(5) add: f32,
    @location(14) layer: u32,
) -> PixelCorner {
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u));
    let local = (corner - 0.5) * (size + sign(size) * 2.0);
    let c = cos(rotation);
    let s = sin(rotation);
    let world = center + vec2<f32>(local.x * c - local.y * s, local.x * s + local.y * c);
    return PixelCorner(
        vec4<f32>(world * camera.scale + camera.offset, 0.0, 1.0), world, unorm8(color), center, size,
        vec2<f32>(c, s), uv, add, layer & LAYER,
    );
}

// The quad's colour, straight, at the middle of the frame pixel `corner` is in: clear
// where the quad does not cover that middle.
fn pixel_color(corner: PixelCorner) -> vec4<f32> {
    let d = floor(corner.at) + vec2<f32>(0.5) - corner.middle;
    let c = corner.turn.x;
    let s = corner.turn.y;
    // Where the frame pixel's middle is across the quad, 0 to 1 each way.
    let k = vec2<f32>(d.x * c + d.y * s, d.y * c - d.x * s) / corner.size + vec2<f32>(0.5);
    if !(all(k >= vec2<f32>(0.0)) && all(k < vec2<f32>(1.0))) {
        return vec4<f32>(0.0);
    }
    // uv is left, top, right, bottom; the top of the image is at the quad's +y edge.
    let uv = corner.uv;
    let at = vec2<f32>(uv.x + (uv.z - uv.x) * k.x, uv.w + (uv.y - uv.w) * k.y);
    let size = vec2<f32>(textureDimensions(image));
    // A 1024th of a texel on: a middle that falls on a texel's edge (a sprite scaled by
    // 1.5) is the same texel on every device, whatever the last bit of the sum.
    let t = floor(at * size + vec2<f32>(0.0009765625));
    let inside = all(at >= vec2<f32>(0.0)) && all(at <= vec2<f32>(1.0));
    let texel = select(t - floor(t / size) * size, clamp(t, vec2<f32>(0.0), size - 1.0), inside);
    return textureLoad(image, vec2<i32>(texel), corner.layer, 0) * corner.color;
}

@fragment
fn pixel_fragment(corner: PixelCorner) -> @location(0) vec4<f32> {
    let color = pixel_color(corner);
    return vec4<f32>(color.rgb * color.a, color.a * (1.0 - clamp(corner.add, 0.0, 1.0)));
}
