//! How a 3D speck's square is placed for the way it faces (`frost_core::Face`): turned to
//! the eye, stretched along the way it flies, or lying on the ground. Worked in 64 bits and
//! handed to the device as a draw's rows; nothing of the world is written.

use frost_core::{math, quat, Face, Mat4, Place, Speck};

/// How near the eye, as a share of the way, a lying speck's square is drawn: the same
/// pixels as where it lies (a square moved toward the eye along the rays through it covers
/// the same ones), but before every surface it may lie on, so none hides a part of it.
/// `speck_fragment` finds the surface behind each pixel and reads the square there.
///
/// A quarter, and more for one so near that a quarter of its way would be before the lens's
/// near plane (`near`), which cuts what is. `corners` are how far ahead its own are, `above`
/// how far the eye is off its plane: what a lens sees of a plane is hardly nearer than half that.
fn share(corners: impl Iterator<Item = f64>, above: f64, near: f64) -> f64 {
    let first = corners.fold(f64::MAX, f64::min).max(above.abs() / 2.0);
    (1.05 * near / first.max(1e-9)).clamp(0.25, 0.95)
}

/// What a speck's square is drawn with: the rows of its placement, and for a lying square
/// how its picture is laid on the ground (`lying`'s two numbers) and its [`share`] of the way.
pub(crate) struct Placed {
    pub(crate) rows: [[f32; 4]; 3],
    pub(crate) lying: Option<[f32; 3]>,
}

/// The rows of a placement.
fn rows_of(m: &Mat4) -> [[f32; 4]; 3] {
    [0, 1, 2].map(|r| [m.0[r], m.0[4 + r], m.0[8 + r], m.0[12 + r]])
}

/// The rows whose columns are `x`, `y` and `z` and whose place is `at`.
fn columns(x: [f64; 3], y: [f64; 3], z: [f64; 3], at: [f64; 3]) -> [[f32; 4]; 3] {
    [0, 1, 2].map(|r| [x[r], y[r], z[r], at[r]].map(|n| n as f32))
}

fn length(v: [f64; 3]) -> f64 {
    math::sqrt(v.iter().map(|n| n * n).sum())
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `one`'s square (one across, facing its +z, u along its x) placed for its face, seen from
/// an eye at `eye` turned `turn`, whose lens's near plane is `near` ahead. `square` is
/// whether it is a square the fragment may lay on the ground; a game's model lying is only
/// turned flat.
pub(crate) fn place(one: &Speck, (eye, turn, near): ([f64; 3], quat::Quat, f64), square: bool) -> Placed {
    let size = f64::from(one.size);
    let at = one.at.map(f64::from);
    let facing_eye = |spin: f64| {
        let half = spin / 2.0;
        let turned =
            if spin == 0.0 { turn } else { quat::mul(turn, [0.0, 0.0, math::sin(half), math::cos(half)]) };
        Placed { rows: rows_of(&Mat4::of(&Place { at, turn: turned, scale: [size; 3] })), lying: None }
    };
    match one.face {
        Face::Eye => facing_eye(f64::from(one.turn)),
        // From its tail to its head, its head at u 1, as wide as it is big, across the
        // eye's line; one that has not moved yet faces the eye.
        Face::Velocity => {
            let from = one.from.map(f64::from);
            let along = [0, 1, 2].map(|i| at[i] - from[i]);
            let ahead = quat::rotate(turn, [0.0, 0.0, -1.0]);
            let across = cross(along, ahead);
            let (long, wide) = (length(along), length(across));
            if long <= 1e-9 || wide <= 1e-9 {
                return facing_eye(0.0);
            }
            let x = along.map(|n| n / long * (long + size));
            let y = across.map(|n| n / wide * size);
            let middle = [0, 1, 2].map(|i| (at[i] + from[i]) / 2.0);
            Placed { rows: columns(x, y, ahead.map(|n| -n * size), middle), lying: None }
        }
        // Flat, its u along its turn about up from +x and its v down the picture along +z
        // turned so; a square is drawn nearer the eye by its `share` and laid on the surface
        // under each of its pixels by the fragment, which reads where it lies from `lying`.
        Face::Ground => {
            // A speck's turn is in radians already (`frost_core::Speck::turn`).
            let angle = f64::from(one.turn);
            let (c, s) = (math::cos(angle), math::sin(angle));
            let (x, y, z) = ([c * size, 0.0, -s * size], [-s * size, 0.0, -c * size], [0.0, size, 0.0]);
            if !square {
                return Placed { rows: columns(x, y, z, at), lying: None };
            }
            let ahead = quat::rotate(turn, [0.0, 0.0, -1.0]);
            let corners = [(-0.5, -0.5), (-0.5, 0.5), (0.5, -0.5), (0.5, 0.5)].map(|(u, v)| {
                [0, 1, 2].map(|i| (at[i] + x[i] * u + y[i] * v - eye[i]) * ahead[i]).iter().sum::<f64>()
            });
            let share = share(corners.into_iter(), eye[1] - at[1], near);
            let less = |v: [f64; 3]| v.map(|n| n * share);
            let nearer = [0, 1, 2].map(|i| eye[i] + (at[i] - eye[i]) * share);
            Placed {
                rows: columns(less(x), less(y), less(z), nearer),
                lying: Some([(c / size) as f32, (s / size) as f32, share as f32]),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speck(face: Face, at: [f32; 3], from: [f32; 3]) -> Speck {
        Speck {
            burst: frost_core::World::new().spawn(),
            at,
            size: 0.5,
            color: [255; 3],
            opacity: 1.0,
            add: 1.0,
            layer: 0,
            soft: 0.0,
            depth_fade: 0.0,
            turn: 0.0,
            lit: 0.0,
            glow: 1.0,
            core: 0.0,
            shade: 0.0,
            erode: None,
            face,
            from,
            age: 0.0,
            trail: None,
            sheet: [0.0, 0.0, 1.0, 1.0],
        }
    }

    const LOOKING: ([f64; 3], quat::Quat, f64) = ([0.0, 0.0, 10.0], [0.0, 0.0, 0.0, 1.0], 0.1);

    #[test]
    fn a_speck_facing_its_velocity_runs_from_its_tail_to_its_head_as_wide_as_it_is() {
        let placed = place(&speck(Face::Velocity, [2.0, 0.0, 0.0], [0.0, 0.0, 0.0]), LOOKING, true);
        let [x, y, z] = placed.rows;
        assert_eq!([x[0], y[0], z[0]], [2.5, 0.0, 0.0], "u along x, two long and half its size more");
        assert_eq!([x[1].abs(), y[1].abs(), z[1].abs()], [0.0, 0.5, 0.0], "as wide as its size");
        assert_eq!([x[3], y[3], z[3]], [1.0, 0.0, 0.0], "midway");
        assert!(placed.lying.is_none());
        let still = place(&speck(Face::Velocity, [2.0, 0.0, 0.0], [2.0, 0.0, 0.0]), LOOKING, true);
        let eye = place(&speck(Face::Eye, [2.0, 0.0, 0.0], [2.0, 0.0, 0.0]), LOOKING, true);
        assert_eq!(still.rows, eye.rows, "one that has not moved faces the eye");
    }

    #[test]
    fn a_lying_square_is_drawn_nearer_the_eye_over_the_same_pixels_and_a_model_lies_where_it_is() {
        let one = speck(Face::Ground, [0.0, -2.0, 0.0], [0.0; 3]);
        let placed = place(&one, LOOKING, true);
        let [x, y, z] = placed.rows;
        // A quarter of the way from the eye, a quarter the size: the same rays.
        assert_eq!([x[3], y[3], z[3]], [0.0, -0.5, 7.5]);
        assert_eq!([x[0], y[2], z[1]], [0.125, 0.125, -0.125], "flat, its normal up");
        assert_eq!(placed.lying, Some([2.0, 0.0, 0.25]), "not turned, a half across: u along x");
        let model = place(&one, LOOKING, false);
        assert_eq!(([model.rows[1][2], model.rows[1][3]], model.lying), ([0.5, -2.0], None));
        // Its turn is in radians: a quarter turn lays its u along -z.
        let turned = Speck { turn: std::f32::consts::FRAC_PI_2, ..one };
        let lying = place(&turned, LOOKING, true).lying.unwrap();
        assert!(lying[0].abs() < 1e-6 && (lying[1] - 2.0).abs() < 1e-6, "{lying:?}");
    }

    #[test]
    fn a_lying_square_near_the_eye_is_drawn_no_nearer_than_the_lens_sees() {
        let down = [-std::f64::consts::FRAC_1_SQRT_2, 0.0, 0.0, std::f64::consts::FRAC_1_SQRT_2];
        // How far ahead of an eye that looks straight down from `above` its middle is drawn.
        let drawn = |above: f64, near: f64| {
            let one = speck(Face::Ground, [0.0; 3], [0.0; 3]);
            let placed = place(&one, ([0.0, above, 0.0], down, near), true);
            let share = f64::from(placed.lying.unwrap()[2]);
            let ahead = above - f64::from(placed.rows[1][3]);
            assert!((ahead - above * share).abs() < 1e-6, "as near as it says: {ahead} {share}");
            ahead
        };
        for above in [0.12, 0.2, 0.4, 1.0, 5.0] {
            assert!((0.1..above).contains(&drawn(above, 0.1)), "seen, and before the ground: {above}");
        }
        assert!((drawn(5.0, 0.1) - 1.25).abs() < 1e-6, "a quarter of the way where that is seen");
        assert!(drawn(5.0, 2.0) > 2.0, "by its own lens");
        // One the eye stands on, looking level: what it sees of it is far enough off for a quarter.
        let wide = Speck { size: 8.0, ..speck(Face::Ground, [0.0; 3], [0.0; 3]) };
        let placed = place(&wide, ([0.0, 1.7, 0.0], [0.0, 0.0, 0.0, 1.0], 0.1), true);
        assert_eq!(placed.lying.unwrap()[2], 0.25);
    }
}
