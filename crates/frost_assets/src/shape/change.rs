//! What `taper`, `twist` and `bend` do to a solid along its own y, in that order, and the
//! way back: where a place of the changed solid was before, and how far apart two places
//! may have been that are near now.

use super::solid::Bounds;
use super::{hypot, sin_cos, Part, V3};

/// The heights a changed solid's box is measured at.
const SLICES: u32 = 64;

/// A part's taper, twist and bend, any of them.
pub(super) struct Change {
    /// The box round the solid before.
    before: Bounds,
    /// And after, in the part's own frame.
    pub after: Bounds,
    taper: f64,
    /// Degrees a metre, as the text says them.
    twist: f64,
    bend: f64,
}

/// `degrees` in radians.
fn radians(degrees: f64) -> f64 {
    degrees * (std::f64::consts::PI / 180.0)
}

/// The turn from +x to `(x, y)`, in radians, from minus half a turn to half a turn: its
/// tangent halved five times, then a series, so the same bits everywhere.
fn angle(x: f64, y: f64) -> f64 {
    if y.abs() <= x * -1e-30 {
        return std::f64::consts::PI;
    }
    let long = hypot(x, y);
    // The tangent of half the turn, by whichever of its two forms loses no digits.
    let mut t = if x > 0.0 { y / (long + x) } else { (long - x) / y };
    for _ in 0..4 {
        t /= 1.0 + (1.0 + t * t).sqrt();
    }
    let series = (0..10).rev().fold(0.0, |sum, n| 1.0 / f64::from(2 * n + 1) - t * t * sum);
    32.0 * t * series
}

/// The most that a change of `aside` across and `lean` of its height sideways makes of a
/// metre: the larger stretch of the matrix `[[aside, lean], [0, 1]]`.
fn stretch(aside: f64, lean: f64) -> f64 {
    (hypot(aside + 1.0, lean) + hypot(aside - 1.0, lean)) / 2.0
}

impl Change {
    /// What `part` says of its solid, whose box is `before`; none when it says nothing.
    pub(super) fn of(part: &Part, before: Bounds) -> Option<Self> {
        if part.taper == 1.0 && part.twist == 0.0 && part.bend == 0.0 {
            return None;
        }
        let mut change =
            Change { before, after: before, taper: part.taper, twist: part.twist, bend: part.bend };
        // At one height each change moves the solid's cross-section as a whole, so its
        // corners there are the farthest. Between two heights a corner strays from the
        // straight way by an eighth of the square of the step times how fast its way turns.
        let step = change.tall() / f64::from(SLICES);
        let corners = (0..=SLICES).flat_map(|nth| {
            let y = before.low[1] + step * f64::from(nth);
            before.corners().map(|corner| change.done([corner[0], y, corner[2]]))
        });
        let far = before.corners().map(|corner| hypot(corner[0], corner[2])).into_iter().fold(0.0, f64::max);
        let (twist, bend) = (radians(part.twist).abs(), radians(part.bend).abs());
        // Of a corner tapered and twisted: how far out it is, how fast it goes, how fast
        // that turns. Then what the bend adds to it.
        let (wide, widens) = (far * part.taper.max(1.0), far * change.widens().abs());
        let goes = twist * wide + widens;
        let turns = twist * (goes + widens);
        let bent = turns + bend * (1.0 + 2.0 * goes + bend * wide);
        change.after = Bounds::of(corners).wider(bent * step * step / 8.0);
        Some(change)
    }

    fn tall(&self) -> f64 {
        (self.before.high[1] - self.before.low[1]).max(1e-9)
    }

    /// How much wider a metre up makes it, as a share of its bottom.
    fn widens(&self) -> f64 {
        (self.taper - 1.0) / self.tall()
    }

    /// How wide it is at the height `y` beside its bottom.
    fn wide(&self, y: f64) -> f64 {
        1.0 + self.widens() * (y - self.before.low[1]).clamp(0.0, self.tall())
    }

    /// Where the place `q` of the solid goes.
    pub(super) fn done(&self, [x, y, z]: V3) -> V3 {
        let wide = self.wide(y);
        let (x, z) = (x * wide, z * wide);
        let (s, c) = sin_cos(self.twist * y);
        let (x, z) = (c * x + s * z, c * z - s * x);
        if self.bend == 0.0 {
            return [x, y, z];
        }
        // Along a circle through its own middle whose middle is on its own x, `1 / rate` away.
        let (rate, (s, c)) = (radians(self.bend), sin_cos(self.bend * y));
        let half = sin_cos(self.bend * y / 2.0).0;
        [x * c + 2.0 * half * half / rate, s / rate - x * s, z]
    }

    /// The places of the solid that go to `q`, each with how far from it any place is that
    /// goes within `reach` of `q`. A bend closes a circle, so two places may go to one.
    pub(super) fn undone(&self, q: V3, reach: f64) -> impl Iterator<Item = (V3, f64)> + '_ {
        let (once, again) = self.unbent(q, reach);
        std::iter::once(once).chain(again).map(|(q, reach)| self.unwound(q, reach))
    }

    fn unbent(&self, [x, y, z]: V3, reach: f64) -> ((V3, f64), Option<(V3, f64)>) {
        if self.bend == 0.0 {
            return (([x, y, z], reach), None);
        }
        // The circle's middle at one radius from the part's own, whatever the radius is.
        let rate = radians(self.bend);
        let (along, up) = (1.0 - rate * x, rate * y);
        let from_middle = hypot(along, up);
        let aside = (2.0 * x - rate * (x * x + y * y)) / (1.0 + from_middle);
        // A place `n` times nearer to the circle's middle than the part's own moves `n`
        // times as far along the part, and at that middle it may be anywhere along it.
        let reach = reach / (from_middle - (rate * reach).abs()).clamp(1e-9, 1.0);
        // The two turns round the circle that are nearest to the solid's middle height, one
        // on each side of it: with no more than a full circle, no other is as near.
        let round = std::f64::consts::TAU / rate.abs();
        let middle = (self.before.low[1] + self.before.high[1]) / 2.0;
        let height = angle(along, up) / rate;
        let turns = ((height - middle) / round).ceil();
        let at = |turns: f64| ([aside, height - turns * round, z], reach);
        (at(turns), Some(at(turns - 1.0)))
    }

    /// The twist, then the taper, undone.
    fn unwound(&self, [x, y, z]: V3, reach: f64) -> (V3, f64) {
        let (s, c) = sin_cos(self.twist * y);
        let (x, z) = (c * x - s * z, s * x + c * z);
        let far = hypot(x, z);
        let reach = reach * stretch(1.0, radians(self.twist).abs() * (far + reach.abs()));
        let wide = self.wide(y);
        let least = self.wide(y - reach).min(self.wide(y + reach));
        let lean = (far + reach.abs()) * self.widens().abs() / (least * least);
        ([x / wide, y, z / wide], reach * stretch(1.0 / least, lean))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_angle_is_the_arctangent() {
        for nth in -1000..=1000 {
            let turn = f64::from(nth) * std::f64::consts::PI / 1000.0;
            for long in [1e-6, 1.0, 1e6] {
                let got = angle(turn.cos() * long, turn.sin() * long);
                let off = (got - turn).abs();
                assert!(off < 1e-14 || (off - std::f64::consts::TAU).abs() < 1e-14, "{turn}: {got}");
            }
        }
    }
}
