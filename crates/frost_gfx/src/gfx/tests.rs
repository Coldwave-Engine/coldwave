use super::eight_bits;

#[test]
fn a_half_float_channel_is_cut_to_a_byte() {
    let cases =
        [(0x0000, 0), (0x3c00, 255), (0x3800, 128), (0x4000, 255), (0xbc00, 0), (0x7c00, 255), (0x2e66, 25)];
    for (half, byte) in cases {
        assert_eq!(eight_bits(half), byte, "{half:#06x}");
    }
}

/// A colour's bytes reach a shader as `Uint8x4` and become 0 to 1 by one multiply by the f32
/// nearest 1/255 (`unorm8` in `shaders/color.wgsl` and `quad.wgsl`): what Metal computes
/// natively for wgpu's own unpacking under fast math, and one rounding on any device. A
/// division, or a `Unorm8x4` attribute that a browser's device fetch divides exactly, is
/// a last bit apart for 126 of the 256 bytes, which the lit pass rounds to a level apart.
#[test]
fn a_colours_bytes_become_light_by_the_one_multiply_on_every_device() {
    let nearest = (1.0_f64 / 255.0) as f32;
    assert_eq!(nearest.to_bits(), 0x3b80_8081);
    assert_eq!("0.003921568859368563".parse::<f32>().unwrap(), nearest);
    let apart = (0..=255u8).filter(|b| f32::from(*b) * nearest != f32::from(*b) / 255.0).count();
    assert_eq!(apart, 126, "the multiply and the division differ in these bytes' last bit");
    for (file, text) in [
        ("shaders/color.wgsl", include_str!("../shaders/color.wgsl")),
        ("quad.wgsl", include_str!("../quad.wgsl")),
    ] {
        assert!(
            text.contains("return vec4<f32>(bytes) * 0.003921568859368563;"),
            "{file}: unorm8 is the one multiply"
        );
    }
}

/// No vertex attribute is a normalised byte or short format, natively or in the browser
/// backend: a device would divide it exactly, and native and the browsers would be a last
/// bit apart (see the test above). `Snorm16x2` (a ground's folded normal) is held: Metal's
/// fetch and wgpu's own unpacking agree on all 65,536 values.
#[test]
fn no_vertex_attribute_is_a_normalised_byte() {
    for (file, text) in [("gfx.rs", include_str!("../gfx.rs")), ("mesh.rs", include_str!("../mesh.rs"))] {
        for format in ["=> Unorm8", "=> Snorm8", "=> Unorm16", "=> Unorm10"] {
            assert!(!text.contains(format), "{file} has an attribute {format}");
        }
    }
    let browser = include_str!("../browser.c");
    for format in [
        "WGPUVertexFormat_Unorm8",
        "WGPUVertexFormat_Snorm8",
        "WGPUVertexFormat_Unorm16",
        "WGPUVertexFormat_Unorm10",
    ] {
        assert!(!browser.contains(format), "browser.c has an attribute {format}");
    }
}
