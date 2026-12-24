//! Two-bone reach (inverse kinematics): the turns of a chain of two bones that put its end on
//! a point. Worked in the chain's plane, so a 2D skeleton uses it as it is (`frost_anim`'s
//! `Reach`) and a 3D limb can, once its pole has chosen the plane. Only `+ - * /`, a square
//! root and `libm`'s `atan2` and `acos`: the same bits on every machine and in a browser.

/// The turns that put the end of a chain of two bones, `upper` and `lower` long, on `to` (from
/// the chain's root, in the frame its angles are counted in), in radians: the upper bone's
/// angle, and the lower bone's from the upper's line. `bend` 0 or more bends the middle
/// joint anticlockwise, less than 0 clockwise. A point out of reach gets the chain straight
/// toward it; one nearer than the chain can fold, the chain folded toward it.
pub fn two_bone(upper: f64, lower: f64, to: [f64; 2], bend: f64) -> [f64; 2] {
    let toward = libm::atan2(to[1], to[0]);
    if upper <= 0.0 || lower <= 0.0 {
        return [toward, 0.0];
    }
    let reach = (to[0] * to[0] + to[1] * to[1]).sqrt().clamp((upper - lower).abs(), upper + lower);
    let side = if bend < 0.0 { -1.0 } else { 1.0 };
    // The law of cosines: the elbow's own angle, and the shoulder's from the line to `to`.
    let cosine = |a: f64, b: f64, c: f64| ((a * a + b * b - c * c) / (2.0 * a * b)).clamp(-1.0, 1.0);
    let elbow = std::f64::consts::PI - libm::acos(cosine(upper, lower, reach));
    let shoulder = if reach > 0.0 { libm::acos(cosine(upper, reach, lower)) } else { 0.0 };
    [toward - side * shoulder, side * elbow]
}

/// The way an angle in radians points, a unit long: the same bits everywhere, as its sums are.
pub fn way(angle: f64) -> [f64; 2] {
    [libm::cos(angle), libm::sin(angle)]
}

#[cfg(test)]
mod tests {
    use super::two_bone;

    /// Where the chain's end is, at those turns.
    fn end(upper: f64, lower: f64, [a, b]: [f64; 2]) -> [f64; 2] {
        [upper * a.cos() + lower * (a + b).cos(), upper * a.sin() + lower * (a + b).sin()]
    }

    #[test]
    fn the_end_lands_on_a_point_in_reach_bent_the_way_asked() {
        for to in [[1.2, 0.5], [-0.3, 1.1], [0.4, -0.9]] {
            for bend in [1.0, -1.0] {
                let turns = two_bone(1.0, 0.8, to, bend);
                let at = end(1.0, 0.8, turns);
                assert!(
                    (at[0] - to[0]).abs() < 1e-9 && (at[1] - to[1]).abs() < 1e-9,
                    "{to:?} {bend}: {at:?}"
                );
                assert_eq!(turns[1] > 0.0, bend > 0.0, "the elbow bends the way asked");
            }
        }
    }

    #[test]
    fn a_point_out_of_reach_gets_the_chain_straight_toward_it() {
        let [a, b] = two_bone(1.0, 1.0, [0.0, 5.0], 1.0);
        assert!((a - std::f64::consts::FRAC_PI_2).abs() < 1e-9 && b.abs() < 1e-6, "{a} {b}");
    }
}
