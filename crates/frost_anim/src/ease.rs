//! Easings: how far along a change is, for how far along its time is. Each takes and
//! returns 0 to 1 (`out_back` passes 1 on its way). Only `+ - * /` decide them, never a
//! sine or a power, so a tween gives the same bits on every machine and in a browser.

/// Every easing's name, in the order the reference lists them.
pub const EASES: [&str; 9] = [
    "linear",
    "in_quad",
    "out_quad",
    "in_out_quad",
    "in_cubic",
    "out_cubic",
    "in_out_cubic",
    "out_back",
    "out_bounce",
];

/// The easing called `name` at `t`, which is 0 to 1. `None` when no easing has that name.
pub(crate) fn ease(name: &str, t: f32) -> Option<f32> {
    find(name).map(|which| at(which, t))
}

/// Which easing `name` is, by its place in [`EASES`]: found once, then [`at`] each step.
pub(crate) fn find(name: &str) -> Option<u8> {
    EASES.iter().position(|ease| *ease == name).map(|at| at as u8)
}

/// The easing at place `which` of [`EASES`], at `t`. A place past the end is linear.
pub(crate) fn at(which: u8, t: f32) -> f32 {
    let back = 1.0 - t;
    match which {
        1 => t * t,
        2 => 1.0 - back * back,
        3 if t < 0.5 => 2.0 * t * t,
        3 => 1.0 - 2.0 * back * back,
        4 => t * t * t,
        5 => 1.0 - back * back * back,
        6 if t < 0.5 => 4.0 * t * t * t,
        6 => 1.0 - 4.0 * back * back * back,
        // Past the end by a tenth, then back.
        7 => 1.0 + 2.70158 * (t - 1.0) * (t - 1.0) * (t - 1.0) + 1.70158 * (t - 1.0) * (t - 1.0),
        8 => bounce(t),
        _ => t,
    }
}

/// A ball dropped on the end: four arcs, each lower than the last.
fn bounce(t: f32) -> f32 {
    const N: f32 = 7.5625;
    const D: f32 = 2.75;
    if t < 1.0 / D {
        N * t * t
    } else if t < 2.0 / D {
        let t = t - 1.5 / D;
        N * t * t + 0.75
    } else if t < 2.5 / D {
        let t = t - 2.25 / D;
        N * t * t + 0.9375
    } else {
        let t = t - 2.625 / D;
        N * t * t + 0.984375
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_easing_starts_at_0_and_ends_at_1_and_is_listed() {
        for name in EASES {
            let (start, end) = (ease(name, 0.0).unwrap(), ease(name, 1.0).unwrap());
            assert!(start.abs() < 1e-6 && (end - 1.0).abs() < 1e-6, "{name}: {start} to {end}");
            // The two halves of an in-out meet in the middle.
            let middle = (ease(name, 0.499_999).unwrap(), ease(name, 0.5).unwrap());
            assert!((middle.0 - middle.1).abs() < 1e-4, "{name} jumps at the middle: {middle:?}");
        }
        assert_eq!(ease("out_quad", 0.5), Some(0.75));
        assert_eq!(ease("in_cubic", 0.5), Some(0.125));
        assert!(ease("out_back", 0.6).unwrap() > 1.0, "it passes the end before it settles");
        assert_eq!(ease("sine", 0.5), None);
    }
}
