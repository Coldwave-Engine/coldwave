//! Whether a game is 2D or 3D, the one `Transform` each has, and the quaternions a 3D one
//! is turned by.
//!
//! A project file says `space = "3d"` for a 3D game; left out, a game is 2D, as every
//! game was before. The space decides one thing here: the fields of `Transform`. In 2D it
//! is `{ x, y }`, the same schema, columns, checksum and files as always. In 3D it is
//! where (`x` right, `y` up, `z` towards the viewer, in metres), how turned (a unit
//! quaternion `qx`, `qy`, `qz`, `qw`) and how scaled (`sx`, `sy`, `sz`): right-handed and
//! y up, glTF's convention, so a glTF model faces +z as it is. The renderer and the
//! physics, which may not depend on each other, both declare it from here.
//!
//! # The same bits everywhere
//!
//! A turn written in degrees (`turn = { x, y, z }` in a scene, `quat.turn` in a script)
//! becomes a quaternion here. Sines, cosines and the rest come from the `libm` crate, plain
//! Rust that rounds the same on every machine and in a browser, where the machine's own C
//! library would not; the arithmetic is in 64 bits and the result is rounded to the 32 bits
//! the fields hold once, at the end.

use crate::{Schema, Value};

/// Whether a game is 2D or 3D: the project file's `space`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Space {
    /// `space = "2d"`, or no `space`: every game before 3D.
    #[default]
    Two,
    /// `space = "3d"`.
    Three,
}

/// The fields of `Transform` in a 3D game, in the order the checksum hashes them, with
/// their defaults: where, how turned (no turn) and how scaled (not).
pub const TRANSFORM_3D: [(&str, f32); 10] = [
    ("x", 0.0),
    ("y", 0.0),
    ("z", 0.0),
    ("qx", 0.0),
    ("qy", 0.0),
    ("qz", 0.0),
    ("qw", 1.0),
    ("sx", 1.0),
    ("sy", 1.0),
    ("sz", 1.0),
];

impl Space {
    /// The space a project file's `space` names: `"2d"` or `"3d"`.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "2d" => Some(Space::Two),
            "3d" => Some(Space::Three),
            _ => None,
        }
    }

    /// The `Transform` component of a game in this space. Whoever declares it first (the
    /// renderer, the physics) declares this one; the others find it.
    pub fn transform(self) -> Schema {
        match self {
            Space::Two => Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0)),
            Space::Three => TRANSFORM_3D.iter().fold(Schema::new("Transform"), |schema, (name, value)| {
                schema.field(*name, Value::F32(*value))
            }),
        }
    }
}

/// A quaternion, x, y, z, w, in 64 bits while it is worked on.
pub type Quat = [f64; 4];

/// Degrees in a radian.
const DEGREES: f64 = 180.0 / std::f64::consts::PI;

/// A turn about one axis (0 x, 1 y, 2 z) by `degrees`.
fn about(axis: usize, degrees: f64) -> Quat {
    let half = degrees / DEGREES / 2.0;
    let mut turn = [0.0, 0.0, 0.0, libm::cos(half)];
    turn[axis] = libm::sin(half);
    turn
}

/// The turn of `yaw` degrees about y, then `pitch` about x, then `roll` about z, each
/// about the thing's own axes as the turns before left them: how a camera, a car and a
/// person think of a turn, and what a scene's `turn = { x, y, z }` means (x is pitch,
/// y yaw, z roll).
pub fn turn(yaw: f64, pitch: f64, roll: f64) -> Quat {
    mul(mul(about(1, yaw), about(0, pitch)), about(2, roll))
}

/// The turn that points a thing's front (+z) along `x, y, z`, keeping its up as near +y as
/// it can: a yaw and then a pitch, never a roll. A camera or a light looks along its own
/// -z, so turns to look along `x, y, z` with `look(-x, -y, -z)`. No turn for no direction.
pub fn look(x: f64, y: f64, z: f64) -> Quat {
    if x == 0.0 && y == 0.0 && z == 0.0 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let yaw = libm::atan2(x, z) * DEGREES;
    let pitch = -libm::atan2(y, f64::sqrt(x * x + z * z)) * DEGREES;
    turn(yaw, pitch, 0.0)
}

/// `a` after `b`: turning by the result is turning by `b`, then by `a`.
pub fn mul(a: Quat, b: Quat) -> Quat {
    let ([ax, ay, az, aw], [bx, by, bz, bw]) = (a, b);
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// `q` made one long. All zeros (a turn nobody wrote) is no turn.
pub fn unit(q: Quat) -> Quat {
    let length = f64::sqrt(q.iter().map(|n| n * n).sum());
    match length > 0.0 && length.is_finite() {
        true => q.map(|n| n / length),
        false => [0.0, 0.0, 0.0, 1.0],
    }
}

/// The turn `t` of the way from `a` to `b` (0 is `a`, 1 is `b`), the short way round, at an
/// even speed.
pub fn slerp(a: Quat, b: Quat, t: f64) -> Quat {
    let (a, mut b) = (unit(a), unit(b));
    let mut cos = a.iter().zip(&b).map(|(a, b)| a * b).sum::<f64>();
    // The other way round is shorter: turn towards -b, the same turn.
    if cos < 0.0 {
        (b, cos) = (b.map(|n| -n), -cos);
    }
    let (from, to) = if cos > 0.9995 {
        // Nearly the same turn: a straight line between them, made one long.
        (1.0 - t, t)
    } else {
        let angle = libm::acos(cos);
        let sin = libm::sin(angle);
        (libm::sin((1.0 - t) * angle) / sin, libm::sin(t * angle) / sin)
    };
    unit([0, 1, 2, 3].map(|at| a[at] * from + b[at] * to))
}

/// `v` turned by `q`.
pub fn rotate(q: Quat, v: [f64; 3]) -> [f64; 3] {
    let q = unit(q);
    let [x, y, z, _] = mul(mul(q, [v[0], v[1], v[2], 0.0]), [-q[0], -q[1], -q[2], q[3]]);
    [x, y, z]
}

/// The angle of the point `x, y` from the x axis, in radians: `atan2`, the same bits
/// everywhere.
pub fn angle(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}

/// A 64-bit quaternion as the four 32-bit fields of a `Transform`.
pub fn fields(q: Quat) -> [f32; 4] {
    q.map(|n| n as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Quat, b: Quat) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-12)
    }

    #[test]
    fn a_turn_by_degrees_is_the_turn_about_each_axis_in_order() {
        let half = std::f64::consts::FRAC_1_SQRT_2;
        assert!(near(turn(90.0, 0.0, 0.0), [0.0, half, 0.0, half]));
        assert!(near(turn(0.0, 90.0, 0.0), [half, 0.0, 0.0, half]));
        assert!(near(turn(0.0, 0.0, 90.0), [0.0, 0.0, half, half]));
        // A yaw of 90 then a pitch of 90 (about the turned x, which is now -z).
        let [x, y, z] = rotate(turn(90.0, 90.0, 0.0), [0.0, 0.0, 1.0]);
        assert!((x).abs() < 1e-12 && (y + 1.0).abs() < 1e-12 && z.abs() < 1e-12, "{x} {y} {z}");
    }

    #[test]
    fn rotate_turns_a_vector_as_the_right_hand_says() {
        // A quarter turn about y takes +z to +x, and about z takes +x to +y.
        let [x, y, z] = rotate(turn(90.0, 0.0, 0.0), [0.0, 0.0, 1.0]);
        assert!((x - 1.0).abs() < 1e-12 && y.abs() < 1e-12 && z.abs() < 1e-12);
        let [x, y, _] = rotate(turn(0.0, 0.0, 90.0), [1.0, 0.0, 0.0]);
        assert!(x.abs() < 1e-12 && (y - 1.0).abs() < 1e-12);
    }

    #[test]
    fn look_points_the_front_along_a_direction_with_up_kept() {
        for direction in [[1.0, 0.0, 0.0], [0.0, 0.0, -2.0], [1.0, 1.0, 1.0], [0.0, -1.0, 0.5]] {
            let [x, y, z] = rotate(look(direction[0], direction[1], direction[2]), [0.0, 0.0, 1.0]);
            let length = direction.iter().map(|n: &f64| n * n).sum::<f64>().sqrt();
            let want = direction.map(|n| n / length);
            assert!([x, y, z].iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-12), "{direction:?}");
            // Its right stays level: no roll.
            let right = rotate(look(direction[0], direction[1], direction[2]), [1.0, 0.0, 0.0]);
            assert!(right[1].abs() < 1e-12, "{direction:?}: {right:?}");
        }
        assert_eq!(look(0.0, 0.0, 0.0), [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn slerp_goes_the_short_way_at_an_even_speed() {
        let (a, b) = (turn(0.0, 0.0, 0.0), turn(90.0, 0.0, 0.0));
        assert!(near(slerp(a, b, 0.0), a) && near(slerp(a, b, 1.0), b));
        assert!(near(slerp(a, b, 0.5), turn(45.0, 0.0, 0.0)));
        // -b is the same turn as b: still halfway is 45 degrees, not the long way round.
        assert!(near(slerp(a, b.map(|n| -n), 0.5), turn(45.0, 0.0, 0.0)));
        assert!(near(mul(b, turn(-90.0, 0.0, 0.0)), a));
    }

    #[test]
    fn all_zeros_is_no_turn() {
        assert_eq!(unit([0.0; 4]), [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn a_2d_transform_is_what_it_always_was_and_a_3d_one_has_ten_fields() {
        let flat = Space::Two.transform();
        let names: Vec<_> = flat.fields().iter().map(|field| field.name.as_str()).collect();
        assert_eq!(names, ["x", "y"]);
        let deep = Space::Three.transform();
        let names: Vec<_> = deep.fields().iter().map(|field| field.name.as_str()).collect();
        assert_eq!(names, ["x", "y", "z", "qx", "qy", "qz", "qw", "sx", "sy", "sz"]);
        assert_eq!(Space::named("3d"), Some(Space::Three));
        assert_eq!(Space::named("3D"), None);
    }
}
