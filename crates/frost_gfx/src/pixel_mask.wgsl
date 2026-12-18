
// A `Mask`'s cut in a pixel-perfect game (`masks.rs`), appended in a program with both the
// `pixel` and the `masks` feature: where the mask's picture, times its colour, has half its
// alpha or more at the middle of the frame pixel (`pixel_color`), the stencil is written, so
// a cut's edge steps at the frame's pixels as the quads under it do.
@fragment
fn pixel_mask_fragment(corner: PixelCorner) -> @location(0) vec4<f32> {
    if pixel_color(corner).a < 0.5 {
        discard;
    }
    return vec4<f32>(0.0);
}
