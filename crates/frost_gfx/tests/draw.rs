//! Tests that draw on a real graphics adapter and read the pixels back. On a machine with
//! no adapter (a build server, usually) each test says so and passes without drawing.

use frost_gfx::{Batch, Camera, Color, Filter, Gfx, GfxError, Quad, Shape, ShapeKind};

const BACKGROUND: Color = Color::rgb(0x15171c);
const RED: Color = Color::rgb(0xf2364b);
const SAND: Color = Color::rgb(0xd9b98a);

/// The device, or `None` after saying why the test is skipped.
fn gfx(test: &str) -> Option<Gfx> {
    match Gfx::headless() {
        Ok(gfx) => Some(gfx),
        Err(error @ GfxError::NoAdapter { .. }) => {
            eprintln!("SKIPPED {test}: {error}");
            None
        }
        Err(error) => panic!("{error}"),
    }
}

fn quad(x: f32, y: f32, w: f32, h: f32, color: Color) -> Quad {
    Quad::flat(x, y, w, h, color)
}

fn pixel(rgba: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * width + x) * 4) as usize;
    [rgba[at], rgba[at + 1], rgba[at + 2], rgba[at + 3]]
}

fn pixels(rgba: &[u8]) -> &[[u8; 4]] {
    rgba.as_chunks().0
}

fn bytes(color: Color) -> [u8; 4] {
    [color.r, color.g, color.b, color.a]
}

#[test]
fn a_clear_fills_every_pixel_and_rows_come_back_unpadded() {
    let Some(mut gfx) = gfx("a_clear_fills_every_pixel_and_rows_come_back_unpadded") else {
        return;
    };
    // 100 pixels is 400 bytes a row, which the device pads to 512.
    let target = gfx.target(100, 7).unwrap();
    gfx.render(&target, &Batch::new(BACKGROUND, Camera::pixels(100.0, 7.0), &[]), &[], &[]);
    let rgba = gfx.read(&target).unwrap();
    assert_eq!(rgba.len(), 100 * 7 * 4);
    assert!(pixels(&rgba).iter().all(|p| *p == bytes(BACKGROUND)), "every pixel is the clear colour");
    assert_eq!((target.width(), target.height()), (100, 7));
}

/// A reading begun and finished later holds the frame drawn before it began, whatever is
/// drawn after; and the buffers finished readings hand back are used again (the third
/// and fourth reading take them) without the pixels of the frame they held before.
#[test]
fn a_reading_finished_later_holds_its_own_frame_and_its_buffer_is_used_again() {
    let Some(mut gfx) = gfx("a_reading_finished_later_holds_its_own_frame_and_its_buffer_is_used_again")
    else {
        return;
    };
    let target = gfx.target(100, 7).unwrap();
    let fill = |gfx: &mut Gfx, color: Color| {
        gfx.render(&target, &Batch::new(color, Camera::pixels(100.0, 7.0), &[]), &[], &[]);
        gfx.read_begin(&target)
    };
    for _ in 0..2 {
        let first = fill(&mut gfx, RED);
        let second = fill(&mut gfx, SAND);
        let third = fill(&mut gfx, BACKGROUND);
        // Finished out of order.
        for (reading, color) in [(second, SAND), (first, RED), (third, BACKGROUND)] {
            let rgba = reading.finish().unwrap();
            assert_eq!(rgba.len(), 100 * 7 * 4);
            assert!(pixels(&rgba).iter().all(|p| *p == bytes(color)), "every pixel is {color:?}");
        }
    }
}

#[test]
fn quads_land_on_exact_pixels_with_exact_colours() {
    let Some(mut gfx) = gfx("quads_land_on_exact_pixels_with_exact_colours") else {
        return;
    };
    let target = gfx.target(64, 32).unwrap();
    // Covers x 10..30 and y 4..12 in pixel units.
    gfx.render(
        &target,
        &Batch::new(BACKGROUND, Camera::pixels(64.0, 32.0), &[quad(20.0, 8.0, 20.0, 8.0, RED)]),
        &[],
        &[],
    );
    let rgba = gfx.read(&target).unwrap();
    for (x, y, expected) in [
        (10, 4, RED),
        (29, 11, RED),
        (20, 8, RED),
        (9, 4, BACKGROUND),
        (30, 11, BACKGROUND),
        (10, 3, BACKGROUND),
        (29, 12, BACKGROUND),
    ] {
        assert_eq!(pixel(&rgba, 64, x, y), bytes(expected), "pixel {x},{y}");
    }
    let red = pixels(&rgba).iter().filter(|p| **p == bytes(RED)).count();
    assert_eq!(red, 20 * 8, "the quad covers exactly its own area");
}

#[test]
fn a_world_camera_puts_y_up() {
    let Some(mut gfx) = gfx("a_world_camera_puts_y_up") else {
        return;
    };
    let target = gfx.target(40, 20).unwrap();
    let camera = Camera { left: 0.0, right: 40.0, bottom: 0.0, top: 20.0 };
    // One unit above the bottom edge in the world is one row above the last row.
    gfx.render(&target, &Batch::new(BACKGROUND, camera, &[quad(5.0, 1.0, 2.0, 2.0, RED)]), &[], &[]);
    let rgba = gfx.read(&target).unwrap();
    assert_eq!(pixel(&rgba, 40, 4, 19), bytes(RED));
    assert_eq!(pixel(&rgba, 40, 5, 18), bytes(RED));
    assert_eq!(pixel(&rgba, 40, 4, 17), bytes(BACKGROUND));
    assert_eq!(pixel(&rgba, 40, 4, 0), bytes(BACKGROUND));
}

#[test]
fn later_quads_cover_earlier_ones_and_alpha_blends() {
    let Some(mut gfx) = gfx("later_quads_cover_earlier_ones_and_alpha_blends") else {
        return;
    };
    let target = gfx.target(30, 10).unwrap();
    let half_white = Color { r: 255, g: 255, b: 255, a: 128 };
    let quads = [
        quad(10.0, 5.0, 20.0, 10.0, RED),
        quad(10.0, 5.0, 10.0, 10.0, SAND),
        quad(25.0, 5.0, 10.0, 10.0, half_white),
    ];
    gfx.render(&target, &Batch::new(Color::rgb(0x000000), Camera::pixels(30.0, 10.0), &quads), &[], &[]);
    let rgba = gfx.read(&target).unwrap();
    assert_eq!(pixel(&rgba, 30, 2, 5), bytes(RED), "only the first quad is here");
    assert_eq!(pixel(&rgba, 30, 10, 5), bytes(SAND), "the second quad was drawn over the first");
    let [r, g, b, _] = pixel(&rgba, 30, 25, 5);
    assert!((127..=129).contains(&r) && r == g && g == b, "half white over black is mid grey, got {r}");
}

#[test]
fn an_added_quad_lightens_what_is_behind_it_and_hides_nothing() {
    let Some(mut gfx) = gfx("an_added_quad_lightens_what_is_behind_it_and_hides_nothing") else {
        return;
    };
    let target = gfx.target(30, 10).unwrap();
    let base = Color { r: 100, g: 40, b: 0, a: 255 };
    let light = Color { r: 50, g: 60, b: 70, a: 255 };
    let half = Color { a: 128, ..light };
    let quads = [
        quad(15.0, 5.0, 30.0, 10.0, base),
        // Added whole, added at half its alpha, half added and half covering, and black.
        Quad { add: 1.0, ..quad(2.5, 5.0, 5.0, 10.0, light) },
        Quad { add: 1.0, ..quad(7.5, 5.0, 5.0, 10.0, half) },
        Quad { add: 0.5, ..quad(12.5, 5.0, 5.0, 10.0, light) },
        Quad { add: 1.0, ..quad(17.5, 5.0, 5.0, 10.0, Color::rgb(0x000000)) },
        // Past white stays white.
        Quad { add: 1.0, ..quad(22.5, 5.0, 5.0, 10.0, Color::rgb(0xf0f0f0)) },
    ];
    gfx.render(&target, &Batch::new(BACKGROUND, Camera::pixels(30.0, 10.0), &quads), &[], &[]);
    let rgba = gfx.read(&target).unwrap();
    let near = |x: u32, want: [u8; 3]| {
        let got = pixel(&rgba, 30, x, 5);
        assert!(
            (0..3).all(|c| got[c].abs_diff(want[c]) <= 1) && got[3] == 255,
            "x {x}: {got:?}, not {want:?}"
        );
    };
    near(2, [150, 100, 70]);
    near(7, [125, 70, 35]);
    near(12, [100, 80, 70]);
    near(17, [100, 40, 0]);
    near(22, [255, 255, 240]);
    near(27, [100, 40, 0]);
}

#[test]
fn a_quad_of_negative_width_is_drawn_mirrored() {
    let Some(mut gfx) = gfx("a_quad_of_negative_width_is_drawn_mirrored") else {
        return;
    };
    let target = gfx.target(4, 2).unwrap();
    // Red on the left, sand on the right.
    let image = gfx.image(2, 1, &[0xf2, 0x36, 0x4b, 255, 0xd9, 0xb9, 0x8a, 255], Filter::Nearest).unwrap();
    let white = Color::rgb(0xffffff);
    let plain = Quad { image: Some(0), ..quad(1.0, 1.0, 2.0, 2.0, white) };
    let mirrored = Quad { image: Some(0), ..quad(3.0, 1.0, -2.0, 2.0, white) };
    gfx.render(&target, &Batch::new(BACKGROUND, Camera::pixels(4.0, 2.0), &[plain, mirrored]), &[image], &[]);
    let rgba = gfx.read(&target).unwrap();
    let row: Vec<[u8; 4]> = (0..4).map(|x| pixel(&rgba, 4, x, 0)).collect();
    assert_eq!(
        row,
        [bytes(RED), bytes(SAND), bytes(SAND), bytes(RED)],
        "it is drawn, and the other way round"
    );
}

#[test]
fn a_quarter_turn_swaps_width_and_height() {
    let Some(mut gfx) = gfx("a_quarter_turn_swaps_width_and_height") else {
        return;
    };
    let target = gfx.target(40, 40).unwrap();
    let turned = Quad { rotation: std::f32::consts::FRAC_PI_2, ..quad(20.0, 20.0, 30.0, 4.0, RED) };
    gfx.render(&target, &Batch::new(BACKGROUND, Camera::pixels(40.0, 40.0), &[turned]), &[], &[]);
    let rgba = gfx.read(&target).unwrap();
    assert_eq!(pixel(&rgba, 40, 20, 8), bytes(RED), "now tall");
    assert_eq!(pixel(&rgba, 40, 20, 32), bytes(RED));
    assert_eq!(pixel(&rgba, 40, 8, 20), bytes(BACKGROUND), "no longer wide");
}

#[test]
fn a_batch_larger_than_the_first_buffer_draws_in_one_call() {
    let Some(mut gfx) = gfx("a_batch_larger_than_the_first_buffer_draws_in_one_call") else {
        return;
    };
    let target = gfx.target(100, 10).unwrap();
    // A thousand one-pixel quads, one per pixel of the target.
    let quads: Vec<Quad> =
        (0..1000).map(|i| quad((i % 100) as f32 + 0.5, (i / 100) as f32 + 0.5, 1.0, 1.0, RED)).collect();
    gfx.render(&target, &Batch::new(BACKGROUND, Camera::pixels(100.0, 10.0), &quads), &[], &[]);
    let rgba = gfx.read(&target).unwrap();
    assert!(pixels(&rgba).iter().all(|p| *p == bytes(RED)), "every pixel was covered by its own quad");

    // A smaller batch afterwards draws only its own quads.
    gfx.render(&target, &Batch::new(BACKGROUND, Camera::pixels(100.0, 10.0), &quads[..3]), &[], &[]);
    let rgba = gfx.read(&target).unwrap();
    assert_eq!(pixels(&rgba).iter().filter(|p| **p == bytes(RED)).count(), 3);
}

/// A 2 by 2 picture: red and sand on top, half-clear white and clear black below.
const CHECKS: [u8; 16] = [0xf2, 0x36, 0x4b, 255, 0xd9, 0xb9, 0x8a, 255, 255, 255, 255, 128, 0, 0, 0, 0];

#[test]
fn an_image_fills_a_quad_pixel_for_pixel_with_its_top_at_plus_y() {
    let Some(mut gfx) = gfx("an_image_fills_a_quad_pixel_for_pixel_with_its_top_at_plus_y") else {
        return;
    };
    let target = gfx.target(8, 8).unwrap();
    let image = gfx.image(2, 2, &CHECKS, Filter::Nearest).unwrap();
    assert_eq!((image.width(), image.height()), (2, 2));
    let camera = Camera { left: 0.0, right: 8.0, bottom: 0.0, top: 8.0 };
    let white = Color::rgb(0xffffff);
    // Twice its size, in the lower left; and its right half alone, mirrored, upper right.
    let whole = Quad { image: Some(0), ..quad(2.0, 2.0, 4.0, 4.0, white) };
    let half = Quad { image: Some(0), uv: [1.0, 0.0, 0.5, 0.5], ..quad(6.0, 6.0, 2.0, 2.0, white) };
    gfx.render(&target, &Batch::new(Color::rgb(0x000000), camera, &[whole, half]), &[image], &[]);
    let rgba = gfx.read(&target).unwrap();
    let at = |x, y| pixel(&rgba, 8, x, y);
    // Rows come back top first: the image's top row is the upper half of the quad.
    assert_eq!((at(0, 4), at(1, 5)), (bytes(RED), bytes(RED)));
    assert_eq!((at(2, 4), at(3, 5)), (bytes(SAND), bytes(SAND)));
    assert_eq!(at(0, 6), [128, 128, 128, 255], "half-clear white over black");
    assert_eq!(at(3, 7), [0, 0, 0, 255], "a clear pixel leaves what was there");
    assert_eq!((at(5, 1), at(6, 2)), (bytes(SAND), bytes(SAND)), "the top right pixel alone");
    assert_eq!(at(4, 0), [0, 0, 0, 255], "nothing outside the quads");
}

#[test]
fn an_image_is_multiplied_by_the_quad_s_colour_and_runs_keep_the_order() {
    let Some(mut gfx) = gfx("an_image_is_multiplied_by_the_quad_s_colour_and_runs_keep_the_order") else {
        return;
    };
    let target = gfx.target(6, 2).unwrap();
    let images = [
        gfx.image(1, 1, &[255, 255, 255, 255], Filter::Nearest).unwrap(),
        gfx.image(1, 1, &[0, 255, 0, 255], Filter::Linear).unwrap(),
    ];
    let tinted = |image, x: f32, color| Quad { image: Some(image), ..quad(x, 1.0, 2.0, 2.0, color) };
    // Flat, image, flat, image: four runs, and each later quad covers the one before.
    let quads = [
        quad(3.0, 1.0, 6.0, 2.0, SAND),
        tinted(0, 1.0, RED),
        quad(2.0, 1.0, 2.0, 2.0, RED),
        tinted(1, 3.0, Color::rgb(0x808080)),
    ];
    gfx.render(&target, &Batch::new(BACKGROUND, Camera::pixels(6.0, 2.0), &quads), &images, &[]);
    let rgba = gfx.read(&target).unwrap();
    let row: Vec<[u8; 4]> = (0..6).map(|x| pixel(&rgba, 6, x, 0)).collect();
    assert_eq!(row[0], bytes(RED), "white times red is red, to the byte");
    assert_eq!(row[1], bytes(RED));
    assert_eq!(row[2], [0, 128, 0, 255], "green times half grey");
    assert_eq!(row[4], bytes(SAND));
}

#[test]
fn an_image_needs_four_bytes_a_pixel_and_a_size_the_device_allows() {
    let Some(gfx) = gfx("an_image_needs_four_bytes_a_pixel_and_a_size_the_device_allows") else {
        return;
    };
    assert_eq!(
        gfx.image(2, 2, &[0; 15], Filter::Nearest).unwrap_err(),
        GfxError::PixelCount { width: 2, height: 2, bytes: 15 }
    );
    assert_eq!(gfx.image(0, 2, &[], Filter::Nearest).unwrap_err().code(), "E0203");
}

#[test]
fn a_target_with_no_area_is_refused_with_a_code() {
    let Some(gfx) = gfx("a_target_with_no_area_is_refused_with_a_code") else {
        return;
    };
    let error = gfx.target(0, 10).unwrap_err();
    assert_eq!(error.code(), "E0203");
    assert!(error.to_string().starts_with("E0203: a 0x10 target or image cannot be made."), "{error}");
    assert_eq!(gfx.target(1 << 30, 1).unwrap_err().code(), "E0203");
}

#[test]
fn every_error_has_a_code_and_a_suggestion() {
    let reason = String::from("why");
    let cases = [
        (GfxError::NoAdapter { reason: reason.clone() }, "E0201", "Run on a machine with"),
        (GfxError::NoDevice { reason: reason.clone() }, "E0202", "Update the graphics driver"),
        (GfxError::BadSize { width: 0, height: 1, max: 8192 }, "E0203", "from 1 to 8192 pixels"),
        (GfxError::Readback { reason }, "E0204", "Try again"),
        (GfxError::PixelCount { width: 2, height: 3, bytes: 7 }, "E0207", "was given 7 bytes, but needs 24"),
        (GfxError::Shared { reason: "why".into() }, "E0209", "ask for the picture with `frame.capture`"),
    ];
    for (error, code, says) in cases {
        assert_eq!(error.code(), code);
        let message = error.to_string();
        assert!(message.starts_with(&format!("{code}: ")) && message.contains(says), "{message}");
    }
}

#[test]
fn drawing_never_builds_a_pipeline() {
    let Some(mut gfx) = gfx("drawing_never_builds_a_pipeline") else {
        return;
    };
    let built = gfx.pipelines_built();
    assert!(built > 0, "the frame graph's pipelines are built when the device opens");
    // Frames of every kind the graph draws: empty, flat, a picture, and more quads than
    // the first instance buffer holds, into targets of two sizes.
    let images = [gfx.image(1, 1, &[255; 4], Filter::Linear).unwrap()];
    let many: Vec<Quad> = (0..1000).map(|i| quad(i as f32 % 50.0, 1.0, 1.0, 1.0, RED)).collect();
    for (width, height) in [(50, 2), (64, 64)] {
        let target = gfx.target(width, height).unwrap();
        let camera = Camera::pixels(width as f32, height as f32);
        gfx.render(&target, &Batch::new(BACKGROUND, camera, &[]), &[], &[]);
        gfx.render(
            &target,
            &Batch::new(BACKGROUND, camera, &[Quad { image: Some(0), ..quad(1.0, 1.0, 2.0, 2.0, SAND) }]),
            &images,
            &[],
        );
        gfx.render(&target, &Batch::new(BACKGROUND, camera, &many), &[], &[]);
        gfx.read(&target).unwrap();
    }
    assert_eq!(gfx.pipelines_built(), built, "no pipeline was built while drawing");
}

#[test]
fn a_wrapped_image_repeats_past_its_edge_and_an_unwrapped_one_stretches_it() {
    let Some(mut gfx) = gfx("a_wrapped_image_repeats_past_its_edge_and_an_unwrapped_one_stretches_it") else {
        return;
    };
    // Red then white, one pixel each.
    let images = [gfx.image(2, 1, &[0xf2, 0x36, 0x4b, 255, 255, 255, 255, 255], Filter::Nearest).unwrap()];
    let target = gfx.target(8, 2).unwrap();
    // Each quad is 8 wide and shows the picture twice across (u from 0 to 2).
    let strip = |y, wrap| Quad {
        image: Some(0),
        uv: [0.0, 0.0, 2.0, 1.0],
        wrap,
        ..quad(4.0, y, 8.0, 1.0, Color::rgb(0xffffff))
    };
    gfx.render(
        &target,
        &Batch::new(BACKGROUND, Camera::pixels(8.0, 2.0), &[strip(0.5, true), strip(1.5, false)]),
        &images,
        &[],
    );
    let rgba = gfx.read(&target).unwrap();
    let row = |y| (0..8).map(|x| pixel(&rgba, 8, x, y)[0]).collect::<Vec<_>>();
    assert_eq!(row(0), [0xf2, 0xf2, 255, 255, 0xf2, 0xf2, 255, 255], "repeated");
    assert_eq!(row(1), [0xf2, 0xf2, 255, 255, 255, 255, 255, 255], "its last column stretched");
}

fn shape(kind: ShapeKind, width: f32, from: f32, to: f32, dash: f32) -> Option<Shape> {
    Some(Shape::plain(kind, width, from, to, dash))
}

#[test]
fn shapes_are_drawn_inside_their_rectangles_in_order_with_quads() {
    let Some(mut gfx) = gfx("shapes_are_drawn_inside_their_rectangles_in_order_with_quads") else { return };
    let target = gfx.target(100, 40).unwrap();
    let whole = std::f32::consts::TAU;
    let quads = [
        // A ring 30 across, 4 thick, at (20, 20).
        Quad { shape: shape(ShapeKind::Ring, 4.0, 0.0, whole, 0.0), ..quad(20.0, 20.0, 30.0, 30.0, RED) },
        // A disc cut to its right half (a quarter turn below the x axis to a quarter above).
        Quad {
            shape: shape(ShapeKind::Disc, 0.0, -whole / 4.0, whole / 4.0, 0.0),
            ..quad(55.0, 20.0, 30.0, 30.0, SAND)
        },
        // A flat square drawn after the disc, over its middle.
        quad(55.0, 20.0, 4.0, 4.0, RED),
        // A dashed line from x 72 to 98 along y 20: dashes of 4 with gaps of 4.
        Quad { shape: shape(ShapeKind::Line, 2.0, 0.0, 0.0, 4.0), ..quad(85.0, 20.0, 26.0, 6.0, SAND) },
    ];
    gfx.render(&target, &Batch::new(BACKGROUND, Camera::pixels(100.0, 40.0), &quads), &[], &[]);
    let rgba = gfx.read(&target).unwrap();
    let at = |x, y| pixel(&rgba, 100, x, y);
    assert_eq!(at(20, 20), bytes(BACKGROUND), "the ring's middle is empty");
    assert_eq!(at(7, 20), bytes(RED), "its band, 2 in from its edge");
    assert_eq!(at(2, 2), bytes(BACKGROUND), "outside the ellipse, inside the rectangle");
    assert_eq!(at(64, 20), bytes(SAND), "the right half of the disc");
    assert_eq!(at(46, 20), bytes(BACKGROUND), "its left half is cut away");
    assert_eq!(at(55, 20), bytes(RED), "the square drawn after it is over it");
    assert_eq!(at(74, 20), bytes(SAND), "a dash");
    assert_eq!(at(78, 20), bytes(BACKGROUND), "a gap");
    assert_eq!(at(74, 23), bytes(BACKGROUND), "beside the line");
}

#[test]
fn a_field_is_sharp_at_any_size_and_its_edge_moves_out_and_softens() {
    let Some(mut gfx) = gfx("a_field_is_sharp_at_any_size_and_its_edge_moves_out_and_softens") else {
        return;
    };
    // A picture 8 wide whose alpha is the distance to an upright edge down its middle,
    // reaching 4 pixels: inside on the left.
    let alpha = |x: i32| (255.0 * (0.5 - (x as f32 + 0.5 - 4.0) / 8.0)).round() as u8;
    let row: Vec<u8> = (0..8).flat_map(|x| [255, 255, 255, alpha(x)]).collect();
    let image = gfx.image(8, 8, &row.repeat(8), Filter::Linear).unwrap();
    let target = gfx.target(80, 60).unwrap();
    let field = |width, soft, y| Quad {
        image: Some(0),
        shape: shape(ShapeKind::Field, width, soft, 4.0, 0.0),
        ..quad(40.0, y, 80.0, 20.0, SAND)
    };
    // Ten times its size: the edge itself, the edge 2 of its pixels out, and soft over 4.
    let quads = [field(0.0, 0.0, 10.0), field(2.0, 0.0, 30.0), field(0.0, 4.0, 50.0)];
    gfx.render(&target, &Batch::new(BACKGROUND, Camera::pixels(80.0, 60.0), &quads), &[image], &[]);
    let rgba = gfx.read(&target).unwrap();
    let at = |x, y| pixel(&rgba, 80, x, y);
    assert_eq!(
        (at(38, 10), at(41, 10)),
        (bytes(SAND), bytes(BACKGROUND)),
        "sharp, though ten times as large"
    );
    assert_eq!((at(58, 30), at(61, 30)), (bytes(SAND), bytes(BACKGROUND)), "the edge moved 2 pixels out");
    assert_eq!((at(18, 50), at(62, 50)), (bytes(SAND), bytes(BACKGROUND)), "soft from 2 inside to 2 outside");
    let (half, sand, back) = (at(40, 50)[0], bytes(SAND)[0], bytes(BACKGROUND)[0]);
    assert!(
        half.abs_diff(((sand as u16 + back as u16) / 2) as u8) < 12,
        "and half there on the edge: {half}"
    );
}

#[path = "draw/graphs.rs"]
mod graphs;

#[path = "draw/bloom.rs"]
mod bloom;

#[path = "draw/edges.rs"]
mod edges;

#[path = "draw/fades.rs"]
mod fades;

#[path = "draw/repeats.rs"]
mod repeats;

#[path = "draw/blending.rs"]
mod blending;

#[path = "draw/normals.rs"]
mod normals;

#[path = "draw/timing.rs"]
mod timing;

#[path = "draw/scaled.rs"]
mod scaled;

#[path = "draw/rewrite.rs"]
mod rewrite;

#[path = "draw/outlines.rs"]
mod outlines;

#[path = "draw/glass.rs"]
mod glass;

#[path = "draw/boxes.rs"]
mod boxes;

#[path = "draw/shelves.rs"]
mod shelves;

#[test]
fn a_clip_draws_its_quads_only_inside_its_rectangle_and_the_rest_whole() {
    let Some(mut gfx) = gfx("a_clip_draws_its_quads_only_inside_its_rectangle_and_the_rest_whole") else {
        return;
    };
    let target = gfx.target(40, 20).unwrap();
    let camera = Camera { left: 0.0, right: 40.0, bottom: 0.0, top: 20.0 };
    let quads = [
        quad(5.0, 10.0, 10.0, 20.0, SAND),
        // The whole target, kept to x 20..30 and y 5..15 (rows 5..15 from the top).
        quad(20.0, 10.0, 40.0, 20.0, RED),
        // A clip with no whole pixel: nothing.
        quad(20.0, 10.0, 40.0, 20.0, SAND),
        quad(35.0, 2.0, 2.0, 2.0, SAND),
    ];
    let clips = [(1, 2, [20.0, 5.0, 30.0, 15.0], 0.0), (2, 3, [10.0, 10.0, 10.2, 12.0], 0.0)];
    gfx.render(&target, &Batch { clips: &clips, ..Batch::new(BACKGROUND, camera, &quads) }, &[], &[]);
    let rgba = gfx.read(&target).unwrap();
    for (x, y, expected) in [
        (0, 0, SAND),
        (9, 19, SAND),
        (20, 5, RED),
        (29, 14, RED),
        (19, 10, BACKGROUND),
        (30, 10, BACKGROUND),
        (25, 4, BACKGROUND),
        (25, 15, BACKGROUND),
        (34, 18, SAND),
        (35, 17, SAND),
    ] {
        assert_eq!(pixel(&rgba, 40, x, y), bytes(expected), "pixel {x},{y}");
    }
    let red = pixels(&rgba).iter().filter(|p| **p == bytes(RED)).count();
    assert_eq!(red, 10 * 10, "the clipped quad covers exactly its clip");
}

#[cfg(feature = "lights2d")]
#[path = "draw/lit2d.rs"]
mod lit2d;
