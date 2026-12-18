// A pixel-perfect game's lit quads with normal maps (`normals2d` and `pixel`), after
// lit_pixel.wgsl: the normal map's texel the one `pixel_color` reads the picture's at.

// The texel `pixel_color` reads at the middle of the frame pixel `corner` is in.
fn pixel_texel(corner: PixelCorner) -> vec2<i32> {
    let d = floor(corner.at) + vec2<f32>(0.5) - corner.middle;
    let c = corner.turn.x;
    let s = corner.turn.y;
    let k = vec2<f32>(d.x * c + d.y * s, d.y * c - d.x * s) / corner.size + vec2<f32>(0.5);
    let uv = corner.uv;
    let at = vec2<f32>(uv.x + (uv.z - uv.x) * k.x, uv.w + (uv.y - uv.w) * k.y);
    return texel_at(at, vec2<f32>(textureDimensions(image)));
}

@fragment
fn lit_pixel_normal_fragment(corner: LitPixelCorner) -> @location(0) vec4<f32> {
    let plain = PixelCorner(
        corner.position, corner.at, vec4<f32>(1.0), corner.middle, corner.size, corner.turn, corner.uv, 0.0,
        corner.layer & NORMAL_LAYER,
    );
    let texel = pixel_color(plain);
    let p = vec2<i32>(floor(corner.at)) * 8 + 4;
    return lit_color(texel, corner.color, normal_sum(p, corner.lights, true, corner.layer, pixel_texel(plain)));
}
