//! The solids: how far any place is from one, below nought inside, in the solid's own frame
//! (its middle, or the origin of its points, at nought; its length along y). Each is the
//! true distance, or no more than it where the links of a tube overlap, so none changes by
//! more than a metre over a metre: what `field.rs` passes space over by.

use super::{dot, hypot, sub, unit, Solid, V3};

/// A box along the axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Bounds {
    pub low: V3,
    pub high: V3,
}

impl Bounds {
    /// The box round nothing.
    pub(super) const NONE: Bounds = Bounds { low: [f64::MAX; 3], high: [f64::MIN; 3] };

    pub(super) fn of(places: impl IntoIterator<Item = V3>) -> Self {
        places.into_iter().fold(Self::NONE, |all, p| all.and(Bounds { low: p, high: p }))
    }

    /// The box round both.
    pub(super) fn and(self, other: Self) -> Self {
        Self {
            low: std::array::from_fn(|axis| self.low[axis].min(other.low[axis])),
            high: std::array::from_fn(|axis| self.high[axis].max(other.high[axis])),
        }
    }

    pub(super) fn wider(self, by: f64) -> Self {
        Self { low: self.low.map(|x| x - by), high: self.high.map(|x| x + by) }
    }

    /// Its longest side.
    pub(super) fn longest(self) -> f64 {
        (0..3).map(|axis| self.high[axis] - self.low[axis]).fold(0.0, f64::max)
    }

    pub(super) fn corners(self) -> [V3; 8] {
        std::array::from_fn(|corner| {
            std::array::from_fn(|axis| if corner >> axis & 1 == 0 { self.low[axis] } else { self.high[axis] })
        })
    }

    /// How far `p` is from it, below nought within: never more than how far `p` is from
    /// anything in it.
    pub(super) fn distance(&self, p: V3) -> f64 {
        let out: V3 = std::array::from_fn(|axis| (self.low[axis] - p[axis]).max(p[axis] - self.high[axis]));
        let past = out.map(|x| x.max(0.0));
        dot(past, past).sqrt() + out[0].max(out[1]).max(out[2]).min(0.0)
    }
}

impl Solid {
    /// The box round it.
    pub(super) fn bounds(&self) -> Bounds {
        let both = |half: V3| Bounds { low: half.map(|h| -h), high: half };
        match self {
            Solid::Box { half } | Solid::Wedge { half } => both(*half),
            Solid::Sphere { radii } => both(*radii),
            Solid::Capsule { radius, half } => both([*radius, half + radius, *radius]),
            Solid::Cylinder { radius, half } => both([*radius, *half, *radius]),
            Solid::Cone { bottom, top, half } => both([bottom.max(*top), *half, bottom.max(*top)]),
            Solid::Torus { major, minor } => both([major + minor, *minor, major + minor]),
            Solid::Lathe { profile } => {
                Bounds::of(profile.iter().flat_map(|[r, y]| [[-r, *y, -r], [*r, *y, *r]]))
            }
            Solid::Extrude { outline, half } => {
                Bounds::of(outline.iter().flat_map(|[x, z]| [[*x, -half, *z], [*x, *half, *z]]))
            }
            Solid::Tube { points, .. } => points
                .iter()
                .map(|(p, radius)| Bounds { low: *p, high: *p }.wider(*radius))
                .fold(Bounds::NONE, Bounds::and),
        }
    }

    /// How far `q` is from it; `round` softens its edges inward.
    pub(super) fn distance(&self, round: f64, q: V3) -> f64 {
        match self {
            Solid::Box { half } => {
                let r = round.min(half[0]).min(half[1]).min(half[2]);
                Bounds { low: half.map(|h| r - h), high: half.map(|h| h - r) }.distance(q) - r
            }
            Solid::Sphere { radii } if radii[0] == radii[1] && radii[1] == radii[2] => {
                dot(q, q).sqrt() - radii[0]
            }
            Solid::Sphere { radii } => egg(*radii, q),
            Solid::Capsule { radius, half } => {
                let y = q[1] - q[1].clamp(-half, *half);
                dot([q[0], y, q[2]], [q[0], y, q[2]]).sqrt() - radius
            }
            Solid::Cylinder { radius, half } => {
                let r = round.min(*radius).min(*half);
                corner(hypot(q[0], q[2]) - radius + r, q[1].abs() - half + r) - r
            }
            Solid::Cone { bottom, top, half } => {
                let r = round.min(*half).min(bottom.max(*top));
                cone((bottom - r).max(0.0), (top - r).max(0.0), half - r, hypot(q[0], q[2]), q[1]) - r
            }
            Solid::Torus { major, minor } => hypot(hypot(q[0], q[2]) - major, q[1]) - minor,
            Solid::Wedge { half } => {
                let r = round.min(half[0]).min(half[1]).min(half[2]);
                let ramp = [[-half[2], -half[1]], [half[2], -half[1]], [-half[2], half[1]]];
                corner(outline(&ramp, [q[2], q[1]], false) + r, q[0].abs() - half[0] + r) - r
            }
            Solid::Lathe { profile } => outline(profile, [hypot(q[0], q[2]), q[1]], true),
            Solid::Extrude { outline: points, half } => {
                let r = round.min(*half);
                corner(outline(points, [q[0], q[2]], false) + r, q[1].abs() - half + r) - r
            }
            Solid::Tube { points, flat } => {
                let links = points.windows(2).map(|ab| link(ab[0], ab[1], q));
                let mut d = links.fold(f64::MAX, f64::min);
                if *flat {
                    // The round of each end is cut off at the end's own plane: what is past
                    // the plane and near the end, so a tube that curls back past its own
                    // end keeps the rest of itself.
                    let near = 2.0 * points.iter().map(|(_, radius)| *radius).fold(0.0, f64::max);
                    for (end, next) in [(0, 1), (points.len() - 1, points.len() - 2)] {
                        let to = sub(q, points[end].0);
                        if let Some(out) = unit(sub(points[end].0, points[next].0)) {
                            d = d.max(dot(to, out).min(near - dot(to, to).sqrt()));
                        }
                    }
                }
                d
            }
        }
    }
}

/// How far `(x, y)` is outside both of two limits it is under when both are below
/// nought: the corner of two walls.
fn corner(x: f64, y: f64) -> f64 {
    x.max(y).min(0.0) + hypot(x.max(0.0), y.max(0.0))
}

/// How far `q` is from an egg of these radii. The place of its surface nearest to `q` is
/// `radii² q / (radii² - least² + t)` on each axis, for the one `t` that puts it on the
/// surface. Found by Newton's steps from below: one over that place's length in radii is
/// nearly a straight line in `t` and never bends upward, so no step goes past the answer.
fn egg(radii: V3, q: V3) -> f64 {
    let least = radii[0].min(radii[1]).min(radii[2]);
    // In the least radius: each radius squared, and how many of its own radii out `q` is.
    let squares = radii.map(|radius| (radius / least) * (radius / least));
    let out: V3 = std::array::from_fn(|axis| q[axis].abs() / radii[axis]);
    let on = |axis: usize, t: f64| match out[axis] > 0.0 {
        true => squares[axis] * out[axis] / (squares[axis] - 1.0 + t),
        false => 0.0,
    };
    let mut t = (0..3).map(|axis| squares[axis] * out[axis] - (squares[axis] - 1.0)).fold(0.0, f64::max);
    for _ in 0..64 {
        let place: V3 = std::array::from_fn(|axis| on(axis, t));
        let long = dot(place, place);
        // Each step squares how far off it is, so one from here would change nothing.
        if long <= 1.0 + 1e-12 {
            break;
        }
        let falls: f64 = (0..3)
            .filter(|axis| place[*axis] > 0.0)
            .map(|axis| place[axis] * place[axis] / (squares[axis] - 1.0 + t))
            .sum();
        t += long * (long.sqrt() - 1.0) / falls;
    }
    let mut place: V3 = std::array::from_fn(|axis| on(axis, t));
    // Where `q` is on the egg's middle across its least radius, any `t` leaves it there: the
    // place is as far up that radius as the other two leave it.
    let thin = (0..3).find(|axis| radii[*axis] == least).unwrap_or(0);
    place[thin] = 0.0;
    place[thin] = (1.0 - dot(place, place)).max(0.0).sqrt();
    let way: V3 = std::array::from_fn(|axis| q[axis].abs() - place[axis] * radii[axis]);
    let far = dot(way, way).sqrt();
    if dot(out, out) < 1.0 {
        -far
    } else {
        far
    }
}

/// How far a place `x` out from the axis at the height `y` is from a cone of the radii `low`
/// and `high` at `-half` and `half`.
fn cone(low: f64, high: f64, half: f64, x: f64, y: f64) -> f64 {
    let (top, side) = ([high, half], [high - low, 2.0 * half]);
    let lid = [x - x.min(if y < 0.0 { low } else { high }), y.abs() - half];
    let along = (((top[0] - x) * side[0] + (top[1] - y) * side[1]) / (side[0] * side[0] + side[1] * side[1]))
        .clamp(0.0, 1.0);
    let wall = [x - top[0] + side[0] * along, y - top[1] + side[1] * along];
    let far = (lid[0] * lid[0] + lid[1] * lid[1]).min(wall[0] * wall[0] + wall[1] * wall[1]).sqrt();
    if wall[0] < 0.0 && lid[1] < 0.0 {
        -far
    } else {
        far
    }
}

/// The distance to a closed outline in the plane, below nought inside. An edge along the
/// axis of a `turned` one is within the solid and no wall of it.
fn outline(points: &[[f64; 2]], p: [f64; 2], turned: bool) -> f64 {
    let (mut nearest, mut inside) = (f64::MAX, false);
    let mut j = points.len() - 1;
    for i in 0..points.len() {
        let e = [points[j][0] - points[i][0], points[j][1] - points[i][1]];
        let w = [p[0] - points[i][0], p[1] - points[i][1]];
        if !(turned && points[i][0] == 0.0 && points[j][0] == 0.0) {
            let long = e[0] * e[0] + e[1] * e[1];
            let along = if long > 0.0 { ((w[0] * e[0] + w[1] * e[1]) / long).clamp(0.0, 1.0) } else { 0.0 };
            let b = [w[0] - e[0] * along, w[1] - e[1] * along];
            nearest = nearest.min(b[0] * b[0] + b[1] * b[1]);
        }
        let c = [p[1] >= points[i][1], p[1] < points[j][1], e[0] * w[1] > e[1] * w[0]];
        if c == [true; 3] || c == [false; 3] {
            inside = !inside;
        }
        j = i;
    }
    if inside {
        -nearest.sqrt()
    } else {
        nearest.sqrt()
    }
}

/// How far `q` is from one link of a tube: every ball from the one at `a` to the one at `b`,
/// growing evenly.
fn link((a, start): (V3, f64), (b, end): (V3, f64), q: V3) -> f64 {
    let (way, to) = (sub(b, a), sub(q, a));
    let long = dot(way, way).sqrt();
    let up = if long > 0.0 { dot(to, way) / long } else { 0.0 };
    let (from_a, from_b) = (dot(to, to).sqrt() - start, dot(sub(q, b), sub(q, b)).sqrt() - end);
    // The wall leans by as much as the balls grow; where one ball holds the other, it alone.
    let lean = (start - end) / long;
    if long == 0.0 || lean.abs() >= 1.0 {
        return if start >= end { from_a } else { from_b };
    }
    let aside = sub(to, way.map(|x| x / long * up));
    let (out, upright) = (dot(aside, aside).sqrt(), (1.0 - lean * lean).sqrt());
    let along = up * upright - out * lean;
    if along <= 0.0 {
        from_a
    } else if along >= long * upright {
        from_b
    } else {
        out * upright + up * lean - start
    }
}
