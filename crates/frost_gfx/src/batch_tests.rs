use super::*;

fn floats(bytes: &[u8]) -> Vec<f32> {
    bytes.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect()
}

#[test]
fn a_hex_colour_splits_into_opaque_channels() {
    assert_eq!(Color::rgb(0xf2364b), Color { r: 0xf2, g: 0x36, b: 0x4b, a: 255 });
}

#[test]
fn a_pixel_camera_maps_the_corners_to_clip_space() {
    let [sx, sy, ox, oy] = floats(&Camera::pixels(960.0, 540.0).uniform())[..] else { unreachable!() };
    assert_eq!((0.0 * sx + ox, 0.0 * sy + oy), (-1.0, 1.0), "top-left");
    assert_eq!((960.0 * sx + ox, 540.0 * sy + oy), (1.0, -1.0), "bottom-right");
}

#[test]
fn a_world_camera_has_y_up_and_any_origin() {
    let camera = Camera { left: -8.0, right: 8.0, bottom: -4.5, top: 4.5 };
    let [sx, sy, ox, oy] = floats(&camera.uniform())[..] else { unreachable!() };
    assert_eq!((8.0 * sx + ox, 4.5 * sy + oy), (1.0, 1.0), "top-right");
    assert_eq!((0.0 * sx + ox, 0.0 * sy + oy), (0.0, 0.0), "centre");
}

#[test]
fn a_material_s_quads_are_a_run_of_their_own_with_their_numbers_and_the_clock_beside() {
    let plain = Quad { image: Some(0), ..Quad::flat(0.0, 0.0, 1.0, 1.0, Color::rgb(0xffffff)) };
    let flash = Quad { material: 1, numbers: 1, ..plain };
    let other = Quad { material: 2, numbers: 0, ..plain };
    let mut out = Vec::new();
    runs(&[plain, flash, flash, other, plain], &[0], (false, false, true), &mut out);
    let of = |material: u32| 1 | material << MATERIAL_SHIFT;
    assert_eq!(out, [[1, 1], [of(1), 2], [of(2), 1], [1, 1]], "a run breaks at each material");
    let numbers = [[0.0; 8], [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]];
    let mut bytes = Vec::new();
    assert!(pack_shapes(&[plain, flash], &[], (&[0], 1.0, 0..0), (&numbers, 0.5), &mut bytes));
    assert_eq!(bytes.len(), 2 * SHAPE_BYTES);
    assert_eq!(floats(&bytes[..SHAPE_BYTES]), [0.0; SHAPE_BYTES / 4], "a plain quad's is kind 0");
    let entry = floats(&bytes[SHAPE_BYTES..]);
    assert_eq!(entry[..9], [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 0.5], "its numbers, then the clock");
    assert!(!pack_shapes(&[plain], &[], (&[0], 1.0, 0..0), (&numbers, 0.5), &mut bytes), "none: none");
}

#[test]
fn quads_pack_to_48_bytes_each_in_order() {
    let quad = Quad {
        rotation: 0.5,
        uv: [0.25, 0.0, 0.75, 1.0],
        add: 0.5,
        ..Quad::flat(1.0, 2.0, 3.0, 4.0, Color::rgb(0x0a0b0c))
    };
    let mut bytes = vec![9; 5];
    pack(&[quad, Quad { x: -1.0, image: Some(0), ..quad }], 1.0, &[7], &mut bytes);
    assert_eq!(bytes.len(), 2 * INSTANCE_BYTES);
    assert_eq!(floats(&bytes[..20]), [1.0, 2.0, 3.0, 4.0, 0.5]);
    assert_eq!(bytes[20..24], [0x0a, 0x0b, 0x0c, 255]);
    assert_eq!(floats(&bytes[24..44]), [0.25, 0.0, 0.75, 1.0, 0.5]);
    assert_eq!(bytes[44..48], [0; 4], "a flat quad's place is 0");
    assert_eq!(floats(&bytes[48..52]), [-1.0]);
    assert_eq!(bytes[92..96], 7u32.to_le_bytes(), "a picture's place");
}

#[test]
fn a_range_of_layers_is_the_quads_from_its_lowest_mark_to_the_next_beyond_it() {
    let quads = [Quad::flat(0.0, 0.0, 1.0, 1.0, Color::rgb(0)); 7];
    let camera = Camera::pixels(1.0, 1.0);
    // Layers -5 (quads 0 and 1), 0 (2 to 4) and 100 (5); quad 6 is a bar.
    let marks = [(-5, 0), (0, 2), (100, 5)];
    let batch = Batch { layers: &marks, over: 6, ..Batch::new(Color::rgb(0), camera, &quads) };
    assert_eq!(batch.layers_of(i32::MIN, i32::MAX), (0, 6), "every layer, not the bar");
    assert_eq!(batch.layers_of(-1000, 99), (0, 5));
    assert_eq!(batch.layers_of(100, 1000), (5, 6));
    assert_eq!(batch.layers_of(1, 99), (5, 5), "no layer in between: nothing");
    assert_eq!(batch.layers_of(200, 300), (6, 6));
    let flat = Batch::new(Color::rgb(0), camera, &quads);
    assert_eq!((flat.layers_of(-1, 1), flat.layers_of(1, 2)), ((0, 7), (7, 7)), "one layer, 0");
}

#[test]
fn quads_that_follow_each_other_with_one_image_are_one_run() {
    let flat = Quad::flat(0.0, 0.0, 1.0, 1.0, Color::rgb(0));
    let of = |image| Quad { image: Some(image), ..flat };
    let mut found = vec![[9, 9]];
    runs(&[flat, flat, of(0), of(0), of(1), flat, of(7)], &[0, 1], (false, false, true), &mut found);
    // Image 7 was not given to the draw, so it is a flat colour like the quad before.
    assert_eq!(found, [[0, 2], [1, 2], [2, 1], [0, 2]]);
    runs(&[], &[0, 1], (false, false, true), &mut found);
    assert!(found.is_empty());
    // Two pictures on one shelf are one run, named by the first of them.
    runs(&[of(1), of(0), of(1)], &[0, 0], (false, false, true), &mut found);
    assert_eq!(found, [[1, 3]]);
    // A flat quad goes the way of the run before it: after a shape, by the shapes'
    // pipeline, joining that run whatever it reads; a picture is the quads' own.
    let field = Quad { shape: Some(Shape::plain(ShapeKind::Field, 0.0, 0.0, 4.0, 0.0)), ..of(1) };
    let shapes = [flat, field, flat, field, of(0), flat, field];
    runs(&shapes, &[0, 1], (false, false, true), &mut found);
    assert_eq!(found, [[0, 1], [2 | FIELD, 3], [1, 1], [0, 1], [2 | FIELD, 1]]);
    runs(&shapes[..3], &[0, 1], (false, true, true), &mut found);
    assert_eq!(found, [[2 | FIELD, 3]], "the shapes' pipeline bound before: the first joins");
    runs(&shapes, &[0, 1], (false, false, false), &mut found);
    assert_eq!(found.len(), 7, "with no shapes' pipeline every change of kind is a run");
}

#[cfg(feature = "wgpu")]
#[test]
fn row_padding_is_rounded_up_and_stripped() {
    assert_eq!(padded_row_bytes(12, 256), 256);
    assert_eq!(padded_row_bytes(256, 256), 256);
    assert_eq!(padded_row_bytes(960 * 4, 256), 3840);
    assert_eq!(padded_row_bytes(1000 * 4, 256), 4096);

    // Two rows of three bytes, each padded to five.
    let padded = [1, 2, 3, 0, 0, 4, 5, 6, 0, 0];
    assert_eq!(unpad_rows(&padded, 5, 3, 2), [1, 2, 3, 4, 5, 6]);
    // The last row may arrive without its padding.
    assert_eq!(unpad_rows(&padded[..8], 5, 3, 2), [1, 2, 3, 4, 5, 6]);
}
