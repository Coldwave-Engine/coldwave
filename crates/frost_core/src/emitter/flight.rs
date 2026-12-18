//! How a speck flies and how its look changes over its life, in closed form: where it is
//! at an age is worked out from where it set off, its launch and that age alone, never by
//! stepping, so a moment seeked to, put back or played on another machine is the same.
//!
//! Along each axis a speck launched at `u` from `o`, slowed by `drag` k (its speed falls by
//! k of itself a second) and pushed by a steady `a` (gravity, a radial push), is at
//! `o + u I(t) + a J(t)`, where `I(t)` is the integral of `e^(-kτ)` (times the `speeds`
//! curve, when one is given) and `J(t) = (t - I₀(t)) / k`, `t² / 2` with no drag. Worked
//! in 64 bits with `libm`.

/// The most keys a curve has.
pub(crate) const MOST_KEYS: usize = 32;

/// A curve's keys, evenly spread over a speck's life from its start to its end: none
/// when its text is empty. Colours are read as hexadecimal (`0xffd080`, `#ffd080` or
/// `ffd080`), the rest as numbers. A text that is not such keys is refused with what
/// is wrong.
pub(crate) fn keys(text: &str, colour: bool) -> Result<Vec<f64>, String> {
    let mut keys = Vec::new();
    keys_into(text, colour, &mut keys).map(|()| keys)
}

/// [`keys`] into `keys`, which it empties first: a frame reads every burst's curves into
/// the same room. Left empty when the text is not such keys.
pub(crate) fn keys_into(text: &str, colour: bool, keys: &mut Vec<f64>) -> Result<(), String> {
    keys.clear();
    let words = text.split(|c: char| c.is_whitespace() || c == ',').filter(|word| !word.is_empty());
    for word in words {
        let value = if colour {
            let hex = word.trim_start_matches("0x").trim_start_matches('#');
            u32::from_str_radix(hex, 16).ok().filter(|n| *n <= 0xff_ffff).map(f64::from)
        } else {
            word.parse::<f64>().ok().filter(|n| n.is_finite())
        };
        let Some(value) = value else {
            keys.clear();
            let what = if colour { "a colour such as 0xffd080" } else { "a number" };
            return Err(format!("`{word}` is not {what}"));
        };
        keys.push(value);
    }
    if keys.len() > MOST_KEYS {
        let count = keys.len();
        keys.clear();
        return Err(format!("it has {count} keys, and a curve has at most {MOST_KEYS}"));
    }
    Ok(())
}

/// Where `share` (0 to 1) of the way along evenly spread `keys` falls, and how far past
/// that key: the key's place and the share of the way to the next. One key is held.
fn between(count: usize, share: f64) -> (usize, f64) {
    if count < 2 {
        return (0, 0.0);
    }
    let at = share.clamp(0.0, 1.0) * (count - 1) as f64;
    let key = (libm::floor(at) as usize).min(count - 2);
    (key, at - key as f64)
}

/// A number curve's value `share` of the way through a life, straight between its keys.
pub(crate) fn along(keys: &[f64], share: f64) -> f64 {
    let (key, past) = between(keys.len(), share);
    match keys.get(key + 1) {
        Some(next) => keys[key] + (next - keys[key]) * past,
        None => keys.first().copied().unwrap_or(0.0),
    }
}

/// A colour curve's red, green and blue (0 to 255) `share` of the way through a life.
pub(crate) fn colour_along(keys: &[f64], share: f64) -> [f64; 3] {
    let rgb = |key: f64| {
        let hex = key as u32;
        [16, 8, 0].map(|shift| f64::from((hex >> shift) & 0xff))
    };
    let (key, past) = between(keys.len(), share);
    let from = rgb(keys.get(key).copied().unwrap_or(0.0));
    match keys.get(key + 1) {
        Some(next) => {
            let to = rgb(*next);
            [0, 1, 2].map(|c| from[c] + (to[c] - from[c]) * past)
        }
        None => from,
    }
}

/// Below this a drag is none: its closed forms would lose their digits.
const NO_DRAG: f64 = 1e-9;

/// `1 - e^(-x)`, to the last digit for a small `x`.
fn spent(x: f64) -> f64 {
    -libm::expm1(-x)
}

/// How far a speck launched at 1 unit a second has gone after `t` seconds: the integral
/// over its first `t` seconds of its `speeds` curve (over a `life`; none is 1 throughout)
/// times `e^(-drag τ)`. `t` with neither.
pub(crate) fn launched(speeds: &[f64], life: f64, drag: f64, t: f64) -> f64 {
    let dragged = drag > NO_DRAG;
    if speeds.len() < 2 {
        let scale = speeds.first().copied().unwrap_or(1.0);
        let gone = if dragged { spent(drag * t) / drag } else { t };
        return if speeds.is_empty() { gone } else { scale * gone };
    }
    // Straight between keys a `step` apart: each piece `α + β (τ - t0)` integrated exactly.
    let step = life.max(1e-9) / (speeds.len() - 1) as f64;
    let t = t.clamp(0.0, life.max(0.0));
    let mut gone = 0.0;
    for (key, pair) in speeds.windows(2).enumerate() {
        let t0 = key as f64 * step;
        if t0 >= t {
            break;
        }
        let d = (t - t0).min(step);
        let (alpha, beta) = (pair[0], (pair[1] - pair[0]) / step);
        gone += if dragged {
            let (e0, e1) = (libm::exp(-drag * t0), libm::exp(-drag * (t0 + d)));
            let flat = e0 * spent(drag * d) / drag;
            alpha * flat + beta * (flat / drag - d * e1 / drag)
        } else {
            alpha * d + beta * d * d / 2.0
        };
    }
    gone
}

/// How far a steady push of 1 unit a second squared has moved a speck after `t` seconds
/// against `drag`: `t² / 2` with none.
pub(crate) fn pushed(drag: f64, t: f64) -> f64 {
    if drag > NO_DRAG {
        (t - spent(drag * t) / drag) / drag
    } else {
        t * t / 2.0
    }
}

/// `v` turned by `angle` radians about the unit `axis` (Rodrigues).
pub(crate) fn turn_about(v: [f64; 3], axis: [f64; 3], angle: f64) -> [f64; 3] {
    let (sin, cos) = (libm::sin(angle), libm::cos(angle));
    let cross =
        [axis[1] * v[2] - axis[2] * v[1], axis[2] * v[0] - axis[0] * v[2], axis[0] * v[1] - axis[1] * v[0]];
    let dot = axis[0] * v[0] + axis[1] * v[1] + axis[2] * v[2];
    [0, 1, 2].map(|i| v[i] * cos + cross[i] * sin + axis[i] * dot * (1.0 - cos))
}

/// The shapes an emitter lets specks go from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    /// From its place.
    Point,
    /// From anywhere in a disc `w` across, out from its middle.
    Circle,
    /// From the rim of a circle `w` across, out from its middle.
    Ring,
    /// From anywhere in a box `w` wide and `h` high (deep, in 3D).
    Box,
    /// From anywhere along a line `w` long, across its up.
    Line,
}

/// The words `Emitter.shape` holds, in [`Shape`]'s order.
pub(crate) const SHAPES: [&str; 5] = ["point", "circle", "ring", "box", "line"];

impl Shape {
    /// The shape a word names; empty is a point.
    pub(crate) fn read(word: &str) -> Option<Self> {
        match word {
            "" | "point" => Some(Self::Point),
            "circle" => Some(Self::Circle),
            "ring" => Some(Self::Ring),
            "box" => Some(Self::Box),
            "line" => Some(Self::Line),
            _ => None,
        }
    }

    /// Where in the shape a speck sets off, before the emitter's turn, from two numbers
    /// from 0 to 1 (`u`, `v`): in 2D in x and y, in 3D flat in x and z about the up. With
    /// the angle out from the middle, for a circle or a ring.
    pub(crate) fn start(
        self,
        (w, h): (f64, f64),
        (u, v): (f64, f64),
        three: bool,
    ) -> ([f64; 3], Option<f64>) {
        let flat = |x: f64, y: f64| if three { [x, 0.0, y] } else { [x, y, 0.0] };
        match self {
            Self::Point => ([0.0; 3], None),
            Self::Box => (flat((u - 0.5) * w, (v - 0.5) * h), None),
            Self::Line => (flat((u - 0.5) * w, 0.0), None),
            Self::Circle | Self::Ring => {
                let angle = u * std::f64::consts::TAU;
                let r = w / 2.0 * if self == Self::Ring { 1.0 } else { libm::sqrt(v) };
                (flat(r * libm::cos(angle), r * libm::sin(angle)), Some(angle))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_read_their_keys_and_refuse_what_is_not_one() {
        assert_eq!(keys("0 4, 3 0", false).unwrap(), vec![0.0, 4.0, 3.0, 0.0]);
        assert_eq!(keys("0xffd080 #000000 ff0000", true).unwrap(), vec![16_765_056.0, 0.0, 16_711_680.0]);
        assert!(keys("", false).unwrap().is_empty());
        assert!(keys("1 big", false).unwrap_err().contains("`big`"));
        assert!(keys("1000000", true).is_err(), "past 0xffffff");
        assert!(keys(&"1 ".repeat(33), false).is_err());
        assert_eq!(along(&[0.0, 4.0, 2.0], 0.25), 2.0);
        assert_eq!(along(&[0.0, 4.0, 2.0], 1.0), 2.0);
        assert_eq!(along(&[7.0], 0.6), 7.0);
        assert_eq!(colour_along(&[0xff0000 as f64, 0x0000ff as f64], 0.5), [127.5, 0.0, 127.5]);
    }

    #[test]
    fn the_closed_forms_agree_with_small_steps() {
        // Stepped a millionth of a second at a time, as a check on the closed forms.
        let (drag, life, speeds) = (2.0, 1.5, [1.0, 3.0, 0.5, 0.0]);
        let (mut x, mut v_push, mut x_push, mut t) = (0.0, 0.0, 0.0, 0.0);
        let dt = 1e-6;
        while t < 1.2 {
            let mid = t + dt / 2.0;
            x += along(&speeds, mid / life) * libm::exp(-drag * mid) * dt;
            x_push += (v_push + (1.0 - drag * v_push) * dt / 2.0) * dt;
            v_push += (1.0 - drag * v_push) * dt;
            t += dt;
        }
        assert!(
            (launched(&speeds, life, drag, t) - x).abs() < 1e-6,
            "{} {x}",
            launched(&speeds, life, drag, t)
        );
        assert!((pushed(drag, t) - x_push).abs() < 1e-5, "{} {x_push}", pushed(drag, t));
        assert_eq!(launched(&[], 1.0, 0.0, 0.7), 0.7, "no curve and no drag: its age, exactly");
        assert_eq!(pushed(0.0, 0.5), 0.125);
        let turned = turn_about([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2);
        assert!((turned[0]).abs() < 1e-12 && (turned[1] - 1.0).abs() < 1e-12);
    }
}
