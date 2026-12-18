// A pixel-perfect game's lit quads (`[window] pixel` with 2D lights), appended after
// pixel.wgsl and lit.wgsl: the picture read as `pixel_fragment` reads it, and the light
// worked out at the middle of the frame pixel the target pixel is in, so it steps at the
// frame's pixels as the art does, in the frame's units (eighths), y up.

struct LitPixelCorner {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) color: vec4<u32>,
    @location(2) @interpolate(flat) middle: vec2<f32>,
    @location(3) @interpolate(flat) size: vec2<f32>,
    @location(4) @interpolate(flat) turn: vec2<f32>,
    @location(5) @interpolate(flat) uv: vec4<f32>,
    @location(6) @interpolate(flat) lights: u32,
    @location(7) @interpolate(flat) layer: u32,
}

@vertex
fn lit_pixel_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) center: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) rotation: f32,
    @location(3) color: vec4<u32>,
    @location(4) uv: vec4<f32>,
    @location(5) lights: u32,
    @location(14) layer: u32,
) -> LitPixelCorner {
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u));
    let local = (corner - 0.5) * (size + sign(size) * 2.0);
    let c = cos(rotation);
    let s = sin(rotation);
    let world = center + vec2<f32>(local.x * c - local.y * s, local.x * s + local.y * c);
    return LitPixelCorner(
        vec4<f32>(world * camera.scale + camera.offset, 0.0, 1.0), world, color, center, size,
        vec2<f32>(c, s), uv, lights, layer & LAYER,
    );
}

@fragment
fn lit_pixel_fragment(corner: LitPixelCorner) -> @location(0) vec4<f32> {
    // The texel alone: `pixel_color` with a white colour, which multiplies by exactly 1.
    let plain = PixelCorner(
        corner.position, corner.at, vec4<f32>(1.0), corner.middle, corner.size, corner.turn, corner.uv, 0.0,
        corner.layer,
    );
    let texel = pixel_color(plain);
    let p = vec2<i32>(floor(corner.at)) * 8 + 4;
    return lit_color(texel, corner.color, lit_sum(p, corner.lights, true));
}
