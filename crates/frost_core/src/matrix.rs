//! 4 by 4 matrices for drawing a world in three dimensions: a thing's place as a matrix,
//! a camera's view, and a lens. Worked out in 64 bits with `libm` and rounded to the 32
//! bits a graphics device takes once, at the end, so a list of draws made from them is
//! the same bits on every machine and in a browser.

use crate::parent::Place;
use crate::quat;

/// A 4 by 4 matrix, its columns one after another (as WGSL lays a `mat4x4<f32>` out), so
/// `m.0[column * 4 + row]` is one number. A point is a column on its right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4(pub [f32; 16]);

/// The same in 64 bits, while it is worked on.
type Wide = [f64; 16];

fn mul(a: &Wide, b: &Wide) -> Wide {
    let mut out = [0.0; 16];
    for column in 0..4 {
        for row in 0..4 {
            out[column * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[column * 4 + k]).sum();
        }
    }
    out
}

/// Where a place's own points are in the frame it is in: scaled along its own axes, turned,
/// moved.
fn placed(place: &Place) -> Wide {
    let turn = quat::unit(place.turn);
    let axis = |v: [f64; 3], scale: f64| quat::rotate(turn, v).map(|n| n * scale);
    let [sx, sy, sz] = place.scale;
    let (x, y, z) = (axis([1.0, 0.0, 0.0], sx), axis([0.0, 1.0, 0.0], sy), axis([0.0, 0.0, 1.0], sz));
    let [ax, ay, az] = place.at;
    [x[0], x[1], x[2], 0.0, y[0], y[1], y[2], 0.0, z[0], z[1], z[2], 0.0, ax, ay, az, 1.0]
}

fn narrow(m: Wide) -> Mat4 {
    Mat4(m.map(|n| n as f32))
}

impl Mat4 {
    /// Where a thing at `place` has its own points, in the world: what a mesh is drawn
    /// with.
    pub fn of(place: &Place) -> Self {
        narrow(placed(place))
    }

    /// What a camera at `place` sees with `lens` (see [`Mat4::lens`]), as one matrix from
    /// the world to clip space. The camera's scale is not taken: it looks along its own
    /// -z, its up its own +y.
    pub fn seen(place: &Place, lens: [f64; 16]) -> Self {
        let rigid = Place { scale: [1.0; 3], ..*place };
        let m = placed(&rigid);
        // The inverse of a turn and a move: the turn's transpose, and the move undone.
        let mut view = [0.0; 16];
        for row in 0..3 {
            for column in 0..3 {
                view[column * 4 + row] = m[row * 4 + column];
            }
        }
        for row in 0..3 {
            view[12 + row] = -(0..3).map(|k| view[k * 4 + row] * m[12 + k]).sum::<f64>();
        }
        view[15] = 1.0;
        narrow(mul(&lens, &view))
    }

    /// A lens that sees `fov` degrees from the bottom of the picture to its top, at
    /// `aspect` (width over height), from `near` to `far`, with depth reversed: 1 at
    /// `near`, 0 at `far`. A `far` of 0 or below `near` is no far end: depth falls towards
    /// 0 for ever, which spends the depth's precision evenly.
    pub fn lens(fov: f64, aspect: f64, near: f64, far: f64) -> [f64; 16] {
        let half = fov.clamp(1.0, 179.0) * std::f64::consts::PI / 360.0;
        let focal = libm::cos(half) / libm::sin(half);
        let near = near.max(1e-6);
        let mut out = [0.0; 16];
        out[0] = focal / aspect.max(1e-6);
        out[5] = focal;
        out[11] = -1.0;
        if far > near {
            out[10] = near / (far - near);
            out[14] = near * far / (far - near);
        } else {
            out[14] = near;
        }
        out
    }

    /// A point moved by the matrix, divided by its `w`.
    pub fn project(&self, p: [f32; 3]) -> [f32; 3] {
        let row = |r: usize| (0..3).map(|k| self.0[k * 4 + r] * p[k]).sum::<f32>() + self.0[12 + r];
        let w = row(3);
        [row(0) / w, row(1) / w, row(2) / w]
    }
}

/// A colour in linear light, 0 to 1, as the byte sRGB writes for it: the same bits on
/// every machine (`libm`).
pub fn srgb_byte(linear: f32) -> u8 {
    let linear = f64::from(linear.clamp(0.0, 1.0));
    let encoded =
        if linear <= 0.003_130_8 { linear * 12.92 } else { 1.055 * libm::pow(linear, 1.0 / 2.4) - 0.055 };
    (encoded * 255.0).round().clamp(0.0, 255.0) as u8
}

/// A byte of an sRGB colour as light, 0 to 1, in linear light: the same bits on every
/// machine (`libm`). [`srgb_byte`] goes back.
pub fn linear_of(byte: u8) -> f32 {
    static LINEAR: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    LINEAR.get_or_init(|| std::array::from_fn(|byte| linear_byte(byte as u8)))[byte as usize]
}

fn linear_byte(byte: u8) -> f32 {
    let encoded = f64::from(byte) / 255.0;
    let linear =
        if encoded <= 0.040_45 { encoded / 12.92 } else { libm::pow((encoded + 0.055) / 1.055, 2.4) };
    linear as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_srgb_is_the_original_formula_for_every_byte() {
        for byte in 0..=255 {
            assert_eq!(linear_of(byte).to_bits(), linear_byte(byte).to_bits());
        }
    }

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5)
    }

    #[test]
    fn an_srgb_byte_is_read_as_linear_light_and_written_back_as_itself() {
        assert_eq!([0, 10, 128, 188, 255].map(linear_of), [0.0, 0.003_035_27, 0.215_860_5, 0.502_886_5, 1.0]);
        assert!((0..=255u8).all(|byte| srgb_byte(linear_of(byte)) == byte));
    }

    #[test]
    fn linear_light_is_written_as_srgb_bytes() {
        assert_eq!([0.0, 0.002, 0.2, 0.5, 1.0, 1.25].map(srgb_byte), [0, 7, 124, 188, 255, 255]);
    }

    #[test]
    fn a_place_moves_turns_and_scales_a_point() {
        // A quarter turn about y takes +z to +x.
        let place = Place { at: [1.0, 2.0, 3.0], turn: quat::turn(90.0, 0.0, 0.0), scale: [2.0, 1.0, 1.0] };
        let m = Mat4::of(&place);
        let p =
            |v: [f32; 3]| [0, 1, 2].map(|r| (0..3).map(|k| m.0[k * 4 + r] * v[k]).sum::<f32>() + m.0[12 + r]);
        assert!(near(p([0.0, 0.0, 1.0]), [2.0, 2.0, 3.0]));
        assert!(near(p([1.0, 0.0, 0.0]), [1.0, 2.0, 1.0]), "scaled 2 along its own x, then turned");
    }

    #[test]
    fn a_camera_sees_what_is_ahead_of_it_at_reversed_depth() {
        let lens = Mat4::lens(90.0, 1.0, 0.5, 0.0);
        let camera = Place { at: [0.0, 0.0, 5.0], ..Place::ORIGIN };
        let seen = Mat4::seen(&camera, lens);
        assert!(near(seen.project([0.0, 0.0, 4.5]), [0.0, 0.0, 1.0]), "at near, depth 1");
        let far = seen.project([1.0, 0.0, -995.0]);
        assert!(far[2] > 0.0 && far[2] < 0.001, "far away towards 0: {far:?}");
        assert!(
            near(seen.project([1.0, 1.0, 4.0]), [1.0, 1.0, 0.5]),
            "90 degrees: one across at one away is the edge"
        );
        let ended = Mat4::seen(&camera, Mat4::lens(90.0, 1.0, 0.5, 10.0));
        assert!(ended.project([0.0, 0.0, -5.0])[2].abs() < 1e-5, "at far, depth 0");
        // Turned to look along -x: what is at -x is ahead.
        let turned = Place { turn: quat::turn(90.0, 0.0, 0.0), ..camera };
        assert!(near(Mat4::seen(&turned, lens).project([-1.0, 0.0, 5.0]), [0.0, 0.0, 0.5]));
    }
}
