// What a material drawn on sprites is run with: in a game whose frame graph draws no meshes,
// a thing with a `Material` has each quad it draws (a sprite's, a rectangle's, a letter's,
// a tile's) drawn through its material's one function, written first in this module:
//
//     fn fragment(uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32>
//
// `uv` is the point on the quad, from 0, 0 at its top left to 1, 1 at its bottom right;
// `color` the quad's picture there times its tint and opacity, as the plain quad would draw
// it (straight alpha, 0 to 1); `p` the thing's `Material.p0` to `p7`. It gives the colour
// drawn, straight alpha, blended over what is behind as the plain quad is.
//
// `clock()` is the seconds of the step drawn: the step's, so a frame put back or a replay
// draws the same. `texel(dx, dy)` is the quad's picture `dx` texels right and `dy` down
// from the one under the pixel, read whole (its tint not applied), and clear outside the
// part of the picture the quad shows: what an outline reads. A material that names
// pictures reads them as `picture_0` and `picture_1`, through `picture_sampler`.
//
// Its corners are placed by the plain quad's arithmetic (`vertex` in quad.wgsl), so it
// covers the pixels the plain quad covers. The numbers and the clock come in the quad's
// entry of the shapes' buffer (`batch::pack_shapes`), which a quad with a material is not.

struct SpriteCamera {
    scale: vec2<f32>,
    offset: vec2<f32>,
}

@group(0) @binding(0) var<uniform> sprite_camera: SpriteCamera;
@group(2) @binding(0) var sprite_image: texture_2d_array<f32>;
@group(2) @binding(1) var sprite_sampler: sampler;

struct SpriteCorner {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) at: vec2<f32>,
    @location(2) own: vec2<f32>,
    @location(3) add: f32,
    @location(4) @interpolate(flat) layer: u32,
    @location(5) @interpolate(flat) part: vec4<f32>,
    @location(6) @interpolate(flat) p0: vec4<f32>,
    @location(7) @interpolate(flat) p1: vec4<f32>,
    @location(8) @interpolate(flat) seconds: f32,
}

// The pixel's texel of the picture, the part's texels (left, top, past the right, past
// the bottom), its layer on the shelf and the clock: set before `fragment` is called.
var<private> sprite_texel: vec2<i32>;
var<private> sprite_part: vec4<i32>;
var<private> sprite_layer: u32;
var<private> sprite_seconds: f32;

fn clock() -> f32 {
    return sprite_seconds;
}

fn texel(dx: i32, dy: i32) -> vec4<f32> {
    let at = sprite_texel + vec2<i32>(dx, dy);
    if any(at < sprite_part.xy) || any(at >= sprite_part.zw) {
        return vec4<f32>(0.0);
    }
    return textureLoad(sprite_image, at, sprite_layer, 0);
}

@vertex
fn sprite_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) center: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) rotation: f32,
    @location(3) color: vec4<u32>,
    @location(4) uv: vec4<f32>,
    @location(5) add: f32,
    @location(14) layer: u32,
    @location(6) p0: vec4<f32>,
    @location(7) p1: vec4<f32>,
    @location(8) seconds: vec4<f32>,
) -> SpriteCorner {
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u));
    let local = (corner - 0.5) * size;
    let c = cos(rotation);
    let s = sin(rotation);
    let world = center + vec2<f32>(local.x * c - local.y * s, local.x * s + local.y * c);
    let at = vec2<f32>(mix(uv.x, uv.z, corner.x), mix(uv.w, uv.y, corner.y));
    let place = vec4<f32>(world * sprite_camera.scale + sprite_camera.offset, 0.0, 1.0);
    let own = vec2<f32>(corner.x, 1.0 - corner.y);
    let tint = vec4<f32>(color) * 0.003921568859368563;
    return SpriteCorner(place, tint, at, own, add, layer & 0x1fffffffu, uv, p0, p1, seconds.x);
}

@fragment
fn sprite_fragment(corner: SpriteCorner) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(sprite_image));
    let a = corner.part.xy * size;
    let b = corner.part.zw * size;
    sprite_texel = vec2<i32>(floor(corner.at * size));
    sprite_part = vec4<i32>(vec2<i32>(round(min(a, b))), vec2<i32>(round(max(a, b))));
    sprite_layer = corner.layer;
    sprite_seconds = corner.seconds;
    let color = textureSample(sprite_image, sprite_sampler, corner.at, corner.layer) * corner.color;
    let drawn = fragment(corner.own, color, array<vec4<f32>, 2>(corner.p0, corner.p1));
    return vec4<f32>(drawn.rgb * drawn.a, drawn.a * (1.0 - clamp(corner.add, 0.0, 1.0)));
}
