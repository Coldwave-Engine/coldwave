//! A frame in a target of another shape: the frame keeps its own shape, as large as fits,
//! in the middle, with bars of the background colour beside it or above and below it.

use frost_gfx::{Camera, Color, Quad};

/// The camera that puts `frame` in the middle of a target `width` by `height` pixels at
/// the frame's own shape, and the bars that cover what that camera sees beside the
/// frame, added to `quads` last so they are over everything. A target of the frame's
/// shape, to within a pixel, gets the frame's camera and no bars. `whole`: a pixel-perfect
/// frame ([`whole`]).
pub(crate) fn fit(
    frame: Camera,
    (width, height): (u32, u32),
    clear: Color,
    quads: &mut Vec<Quad>,
    whole: bool,
) -> Camera {
    let (wide, tall) = ((frame.right - frame.left).abs(), (frame.top - frame.bottom).abs());
    if wide <= 0.0 || tall <= 0.0 || width == 0 || height == 0 {
        return frame;
    }
    if let Some(camera) = (cfg!(feature = "pixel") && whole)
        .then(|| self::whole(frame, (width, height), clear, quads))
        .flatten()
    {
        return camera;
    }
    let (width, height) = (width as f32, height as f32);
    // How many times too wide, or too tall, the target is for the frame.
    let (across, up) = ((width / height) / (wide / tall), (height / width) / (tall / wide));
    let middle = ((frame.left + frame.right) / 2.0, (frame.bottom + frame.top) / 2.0);
    let (half_x, half_y) = ((frame.right - frame.left) / 2.0, (frame.top - frame.bottom) / 2.0);
    // A bar thinner than a pixel is the rounding of a window's size, not a shape.
    if (across - 1.0) * width / across >= 1.0 {
        let bar = wide * (across - 1.0) / 2.0;
        for side in [-1.0, 1.0] {
            quads.push(Quad::flat(middle.0 + side * (wide + bar) / 2.0, middle.1, bar, tall, clear));
        }
        let (left, right) = (middle.0 - half_x * across, middle.0 + half_x * across);
        Camera { left, right, ..frame }
    } else if (up - 1.0) * height / up >= 1.0 {
        let bar = tall * (up - 1.0) / 2.0;
        for side in [-1.0, 1.0] {
            quads.push(Quad::flat(middle.0, middle.1 + side * (tall + bar) / 2.0, wide, bar, clear));
        }
        let (bottom, top) = (middle.1 - half_y * up, middle.1 + half_y * up);
        Camera { bottom, top, ..frame }
    } else {
        frame
    }
}

/// How many pixels of a target `width` by `height` a unit of `frame` covers once [`fit`]
/// puts the frame in it as large as fits (`whole`: as [`whole`] does): 0 for a frame or a
/// target of no size.
pub(crate) fn pixels(frame: Camera, (width, height): (u32, u32), whole: bool) -> f32 {
    let (wide, tall) = ((frame.right - frame.left).abs(), (frame.top - frame.bottom).abs());
    if wide <= 0.0 || tall <= 0.0 {
        return 0.0;
    }
    let fits = (width as f32 / wide).min(height as f32 / tall);
    if cfg!(feature = "pixel") && whole && fits >= 1.0 {
        fits.floor()
    } else {
        fits
    }
}

/// [`fit`] for a pixel-perfect frame (`[window] pixel`): as large as fits by a whole number
/// of target pixels to one of its own, from a whole pixel, in the middle (the odd pixel
/// left over below and on the left), with bars of `clear` all round. None for a target
/// smaller than the frame, which is fitted as any other.
fn whole(frame: Camera, (width, height): (u32, u32), clear: Color, quads: &mut Vec<Quad>) -> Option<Camera> {
    let (wide, tall) = ((frame.right - frame.left).abs(), (frame.top - frame.bottom).abs());
    let (width, height) = (width as f32, height as f32);
    let by = (width / wide).min(height / tall).floor();
    if by < 1.0 {
        return None;
    }
    let (bar_x, bar_y) = (((width - by * wide) / 2.0).floor(), ((height - by * tall) / 2.0).floor());
    // The camera's units in a target pixel, signed as the camera runs.
    let (per_x, per_y) = ((frame.right - frame.left) / wide / by, (frame.top - frame.bottom) / tall / by);
    let seen = Camera {
        left: frame.left - bar_x * per_x,
        right: frame.left + (width - bar_x) * per_x,
        bottom: frame.bottom - bar_y * per_y,
        top: frame.bottom + (height - bar_y) * per_y,
    };
    let middle = |a: f32, b: f32| (a + b) / 2.0;
    let (all_y, all_h) = (middle(seen.bottom, seen.top), (seen.top - seen.bottom).abs());
    for (from, to) in [(seen.left, frame.left), (frame.right, seen.right)] {
        if from != to {
            quads.push(Quad::flat(middle(from, to), all_y, (to - from).abs(), all_h, clear));
        }
    }
    let (in_x, in_w) = (middle(frame.left, frame.right), wide);
    for (from, to) in [(seen.bottom, frame.bottom), (frame.top, seen.top)] {
        if from != to {
            quads.push(Quad::flat(in_x, middle(from, to), in_w, (to - from).abs(), clear));
        }
    }
    Some(seen)
}

/// A pixel-perfect game's camera (`[window] pixel`): the world point at the frame's
/// `middle`, moved so that a whole unit of the world, seen at `zoom`, is on a whole unit of
/// the frame.
#[cfg(feature = "pixel")]
pub(crate) fn eye(eye: (f32, f32), middle: (f32, f32), zoom: f32) -> (f32, f32) {
    let snap = |at: f32, mid: f32| ((at * zoom - mid).round() + mid) / zoom;
    (snap(eye.0, middle.0), snap(eye.1, middle.1))
}

/// What is never pixel-perfect in a program without the `pixel` feature: the camera and the
/// quad as they are.
#[cfg(not(feature = "pixel"))]
pub(crate) fn eye(eye: (f32, f32), _: (f32, f32), _: f32) -> (f32, f32) {
    eye
}
#[cfg(not(feature = "pixel"))]
pub(crate) fn snapped(quad: Quad) -> Quad {
    quad
}

/// A quad of a pixel-perfect game's world (`[window] pixel`), in the frame's units: its
/// left and bottom edges on whole units, and drawn as at the frame's pixels.
#[cfg(feature = "pixel")]
pub(crate) fn snapped(quad: Quad) -> Quad {
    let on = |at: f32, side: f32| (at - side.abs() / 2.0).round() + side.abs() / 2.0;
    Quad { x: on(quad.x, quad.w), y: on(quad.y, quad.h), pixel: true, ..quad }
}

/// [`fit`], with the frame inside the part of the target `safe` pixels in from its left,
/// top, right and bottom (a phone's safe area): the camera sees the whole target, and bars
/// of `clear` cover what is not the frame, under the notch and the home bar too. With no
/// insets it is [`fit`].
pub(crate) fn fit_within(
    frame: Camera,
    (width, height): (u32, u32),
    [left, top, right, bottom]: [u32; 4],
    clear: Color,
    quads: &mut Vec<Quad>,
    whole: bool,
) -> Camera {
    let (inner_w, inner_h) = (width.saturating_sub(left + right), height.saturating_sub(top + bottom));
    if [left, top, right, bottom] == [0; 4] || inner_w == 0 || inner_h == 0 {
        return fit(frame, (width, height), clear, quads, whole);
    }
    let inner = fit(frame, (inner_w, inner_h), clear, quads, whole);
    // The world's units in a pixel, signed as the camera runs.
    let per_x = (inner.right - inner.left) / inner_w as f32;
    let per_y = (inner.top - inner.bottom) / inner_h as f32;
    let seen = Camera {
        left: inner.left - left as f32 * per_x,
        right: inner.right + right as f32 * per_x,
        bottom: inner.bottom - bottom as f32 * per_y,
        top: inner.top + top as f32 * per_y,
    };
    // Bars over the bands outside the safe part: the sides whole, then below and above.
    let middle = |a: f32, b: f32| (a + b) / 2.0;
    let (all_y, all_h) = (middle(seen.bottom, seen.top), (seen.top - seen.bottom).abs());
    let (in_x, in_w) = (middle(inner.left, inner.right), (inner.right - inner.left).abs());
    for (from, to) in [(seen.left, inner.left), (inner.right, seen.right)] {
        if from != to {
            quads.push(Quad::flat(middle(from, to), all_y, (to - from).abs(), all_h, clear));
        }
    }
    for (from, to) in [(seen.bottom, inner.bottom), (inner.top, seen.top)] {
        if from != to {
            quads.push(Quad::flat(in_x, middle(from, to), in_w, (to - from).abs(), clear));
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Camera = Camera { left: 0.0, right: 320.0, bottom: 0.0, top: 180.0 };
    const CLEAR: Color = Color::rgb(0x15171c);

    #[test]
    fn a_target_of_the_frame_s_shape_is_the_frame() {
        let mut quads = Vec::new();
        for size in [(320, 180), (960, 540), (1921, 1080), (16, 9)] {
            assert_eq!(fit(FRAME, size, CLEAR, &mut quads, false), FRAME, "{size:?}");
        }
        assert!(quads.is_empty());
        assert_eq!(fit(FRAME, (0, 540), CLEAR, &mut quads, false), FRAME, "a minimised window");
    }

    #[test]
    fn a_wider_target_gets_bars_at_the_sides_and_a_taller_one_above_and_below() {
        let mut quads = Vec::new();
        // Twice as wide as the frame's shape: the frame is the middle half.
        let camera = fit(FRAME, (640, 180), CLEAR, &mut quads, false);
        assert_eq!(camera, Camera { left: -160.0, right: 480.0, bottom: 0.0, top: 180.0 });
        assert_eq!(
            quads,
            [Quad::flat(-80.0, 90.0, 160.0, 180.0, CLEAR), Quad::flat(400.0, 90.0, 160.0, 180.0, CLEAR)]
        );

        quads.clear();
        let camera = fit(FRAME, (320, 360), CLEAR, &mut quads, false);
        assert_eq!(camera, Camera { left: 0.0, right: 320.0, bottom: -90.0, top: 270.0 });
        assert_eq!(
            quads,
            [Quad::flat(160.0, -45.0, 320.0, 90.0, CLEAR), Quad::flat(160.0, 225.0, 320.0, 90.0, CLEAR)]
        );
    }

    #[test]
    fn a_frame_in_a_safe_area_is_fitted_inside_it_and_the_bars_run_under_the_rest() {
        let mut quads = Vec::new();
        // No insets: the same as fit.
        assert_eq!(
            fit_within(FRAME, (640, 180), [0; 4], CLEAR, &mut quads, false),
            fit(FRAME, (640, 180), CLEAR, &mut Vec::new(), false)
        );
        quads.clear();
        // A target of the frame's shape with 10 pixels kept on the left and 20 at the
        // bottom: the frame is fitted to the 310 by 160 pixels left, which are wider than
        // the frame, and the camera reaches out over the kept pixels at the same scale.
        let camera = fit_within(FRAME, (320, 180), [10, 0, 0, 20], CLEAR, &mut quads, false);
        let inner = fit(FRAME, (310, 160), CLEAR, &mut Vec::new(), false);
        let (per_x, per_y) = ((inner.right - inner.left) / 310.0, (inner.top - inner.bottom) / 160.0);
        assert_eq!(camera.left, inner.left - 10.0 * per_x);
        assert_eq!(camera.bottom, inner.bottom - 20.0 * per_y);
        assert_eq!((camera.right, camera.top), (inner.right, inner.top));
        // The frame's own rectangle is uncovered: every bar lies outside 0..320 by 0..180.
        for quad in &quads {
            let (x0, x1) = (quad.x - quad.w / 2.0, quad.x + quad.w / 2.0);
            let (y0, y1) = (quad.y - quad.h / 2.0, quad.y + quad.h / 2.0);
            assert!(
                x1 <= 0.001 || x0 >= 319.999 || y1 <= 0.001 || y0 >= 179.999,
                "{quad:?} covers the frame"
            );
        }
        assert_eq!(quads.len(), 4, "two bars inside the safe part, one at the left, one below");
    }

    #[test]
    fn a_frame_counted_downwards_keeps_its_direction() {
        let mut quads = Vec::new();
        let camera = fit(Camera::pixels(100.0, 100.0), (100, 200), CLEAR, &mut quads, false);
        assert_eq!(camera, Camera { left: 0.0, right: 100.0, bottom: 150.0, top: -50.0 });
        assert_eq!(quads[0], Quad::flat(50.0, -25.0, 100.0, 50.0, CLEAR));
    }

    #[test]
    fn a_pixel_perfect_frame_is_a_whole_number_of_pixels_to_each_of_its_own_from_a_whole_pixel() {
        let mut quads = Vec::new();
        // 1000 by 700 holds 320 by 180 three times (960 by 540): 20 pixels each side, 80
        // below and above, a target pixel a third of a unit.
        let seen = whole(FRAME, (1000, 700), CLEAR, &mut quads).unwrap();
        let third = 1.0 / 3.0;
        assert_eq!(
            seen,
            Camera { left: -20.0 * third, right: 980.0 * third, bottom: -80.0 * third, top: 620.0 * third }
        );
        assert_eq!(quads.len(), 4, "bars all round");
        // The frame's shape exactly: no bars. Smaller than the frame: fitted as ever.
        quads.clear();
        assert_eq!(whole(FRAME, (640, 360), CLEAR, &mut quads), Some(FRAME));
        assert!(quads.is_empty());
        assert_eq!(whole(FRAME, (300, 170), CLEAR, &mut quads), None);
        // An odd pixel left over goes below and to the left.
        let seen = whole(FRAME, (321, 181), CLEAR, &mut Vec::new()).unwrap();
        assert_eq!((seen.left, seen.bottom), (0.0, 0.0));
        assert_eq!((seen.right, seen.top), (321.0, 181.0));
    }

    #[cfg(feature = "pixel")]
    #[test]
    fn a_pixel_perfect_quad_and_camera_stand_on_whole_units() {
        let quad = snapped(Quad::flat(10.3, 20.6, 16.0, 9.0, CLEAR));
        assert_eq!((quad.x, quad.y, quad.pixel), (10.0, 20.5, true), "left 2.0, bottom 16.0");
        let quad = snapped(Quad::flat(10.6, 20.0, 15.0, 8.0, CLEAR));
        assert_eq!((quad.x, quad.y), (10.5, 20.0), "an odd width's middle on a half");
        // A camera at 100.4 zoomed 2 about the middle 160: the world's 100 lands on 160.
        assert_eq!(eye((100.4, 50.0), (160.0, 90.0), 2.0), (100.5, 50.0));
        assert_eq!(eye((100.2, 50.0), (160.0, 90.0), 2.0), (100.0, 50.0));
    }
}
