
// A `Mask`'s cut (`masks.rs`), appended to quad.wgsl in a program with the `masks` feature:
// where the mask's picture, times its colour, has half its alpha or more, the stencil is
// written (the pipeline writes no colour); elsewhere nothing is.
@fragment
fn mask_fragment(corner: Corner) -> @location(0) vec4<f32> {
    let color = textureSample(image, image_sampler, corner.uv, corner.layer) * corner.color;
    if color.a < 0.5 {
        discard;
    }
    return vec4<f32>(0.0);
}
