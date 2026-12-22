//! A shape as a field: for any place of the model, how far it is from the surface (below
//! nought inside), and whose surface is nearest there (which part's paint and bone, shared
//! across a smooth join).
//!
//! The field is asked of a ball as well as of a place (`over`): the least, or the most, it
//! is anywhere in the ball. Every solid's distance changes by no more than a metre over a
//! metre, a part that is tapered, twisted or bent makes the ball it is asked of as much
//! wider as the change draws space out there, and a join goes up and down with what it
//! joins, so the answer holds for every shape there is. A block of space is passed over by
//! that alone, and a part by its box alone, where the join would be the same without it.

use super::change::Change;
use super::solid::Bounds;
use super::{apply, dot, spun, sub, times, unit, Op, Part, Repeat, Shape, V3};

/// One copy of a part: a place of the model as the part's first copy sees it, and whether
/// it is the copy across x (bent by the other bone).
struct Copy {
    m: [V3; 3],
    t: V3,
    flipped: bool,
}

impl Copy {
    /// Where the first copy has what this one has at `p`.
    fn see(&self, p: V3) -> V3 {
        let q = apply(&self.m, p);
        std::array::from_fn(|axis| q[axis] + self.t[axis])
    }
}

/// What is worked out once for a part.
struct Frame {
    /// The model's axes in the part's own frame: its turn, undone.
    inverse: [V3; 3],
    change: Option<Change>,
    copies: Vec<Copy>,
    /// The box round one copy with its pieces, as that copy sees the model, and the box
    /// round them all: nothing answered for a place is less than how far the place is
    /// from them.
    one: Bounds,
    all: Bounds,
}

/// A share of the surface at a place: a paint and a bone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Own {
    pub paint: usize,
    pub bone: Option<usize>,
    pub weight: f64,
}

/// A shape, ready to be asked.
pub(super) struct Field<'a> {
    pub shape: &'a Shape,
    frames: Vec<Frame>,
    roots: Vec<usize>,
    /// The box the whole surface is within.
    pub bounds: Bounds,
}

/// Two distances joined, and the share of the first in whose surface it is. Where they are
/// `k` apart or more, the one, to the bit.
fn join(a: f64, b: f64, op: Op, k: f64) -> (f64, f64) {
    let mix = |from: f64, to: f64, h: f64| from * (1.0 - h) + to * h;
    match (op, k > 0.0) {
        (Op::Union, false) => (a.min(b), if a <= b { 1.0 } else { 0.0 }),
        (Op::Union, true) => {
            let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
            (mix(b, a, h) - k * h * (1.0 - h), h)
        }
        // A cut keeps what is outside the cutter.
        (Op::Cut, _) => join(a, -b, Op::Intersect, k),
        (Op::Intersect, false) => (a.max(b), if a >= b { 1.0 } else { 0.0 }),
        (Op::Intersect, true) => {
            let h = (0.5 - 0.5 * (b - a) / k).clamp(0.0, 1.0);
            (mix(b, a, h) + k * h * (1.0 - h), h)
        }
    }
}

/// The distance `d`, hollowed to a wall of `shell`: over a ball of `reach`, as `Field::over`.
fn hollow(d: f64, reach: f64, shell: f64) -> f64 {
    if shell == 0.0 {
        return d + reach;
    }
    let wall = |d: f64| d.max(-(d + shell));
    let (near, far) = (wall(d - reach), wall(d + reach));
    if reach > 0.0 {
        near.max(far)
    } else if (d + shell / 2.0).abs() <= -reach {
        // The ball holds a place in the middle of the wall.
        -shell / 2.0
    } else {
        near.min(far)
    }
}

const NO_TURN: [V3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

impl<'a> Field<'a> {
    pub(super) fn of(shape: &'a Shape) -> Self {
        let mut frames: Vec<Frame> = shape.parts.iter().map(frame).collect();
        // A piece is written after what it is a piece of, so from the last each part's
        // pieces have their boxes when it takes them in.
        for at in (0..shape.parts.len()).rev() {
            let pieces = shape.parts[at].children.iter().map(|piece| grown(shape, &frames, *piece));
            let one = pieces.fold(frames[at].one, Bounds::and);
            // A copy's own place is what it sees as the first copy's: the way back.
            let back =
                |copy: &Copy| one.corners().map(|seen| copy.m.map(|column| dot(column, sub(seen, copy.t))));
            let all = Bounds::of(frames[at].copies.iter().flat_map(back));
            (frames[at].one, frames[at].all) = (one, all);
        }
        let roots: Vec<usize> =
            (0..shape.parts.len()).filter(|at| shape.parts[*at].inside.is_none()).collect();
        let bounds = roots.iter().map(|root| grown(shape, &frames, *root)).fold(Bounds::NONE, Bounds::and);
        Field { shape, frames, roots, bounds }
    }

    /// The detail the shape is meshed at: as written, or a 64th of its longest side.
    pub(super) fn detail(&self) -> f64 {
        self.shape.detail.unwrap_or((self.bounds.longest() / 64.0).max(0.001))
    }

    /// How far `p` is from the surface: below nought inside.
    pub(super) fn distance(&self, p: V3) -> f64 {
        self.over(p, 0.0)
    }

    /// No more than the least the field is anywhere in the ball round `p` of `-reach`
    /// metres, for a `reach` below nought; no less than the most it is anywhere in the ball
    /// of `reach`, for one above; and the field at `p` for nought.
    pub(super) fn over(&self, p: V3, reach: f64) -> f64 {
        self.roots.iter().fold(f64::MAX, |d, root| self.with(d, *root, p, reach))
    }

    /// `d` with part `at` joined to it.
    fn with(&self, d: f64, at: usize, p: V3, reach: f64) -> f64 {
        let part = &self.shape.parts[at];
        // The most of what is cut is where the cutter has its least.
        let reach = if part.op == Op::Cut { -reach } else { reach };
        if self.passed(d, at, p, reach) {
            return d;
        }
        join(d, self.part(at, p, reach), part.op, part.blend).0
    }

    /// Whether joining part `at` to `d` leaves `d`: it is farther than its blend past it,
    /// even if it is no farther than its box.
    fn passed(&self, d: f64, at: usize, p: V3, reach: f64) -> bool {
        let part = &self.shape.parts[at];
        let there = match part.op {
            Op::Union => d,
            Op::Cut => -d,
            Op::Intersect => return false,
        };
        self.frames[at].all.distance(p) + reach - part.blend >= there
    }

    /// Part `at` with its pieces and copies.
    fn part(&self, at: usize, p: V3, reach: f64) -> f64 {
        let frame = &self.frames[at];
        let mut best = f64::MAX;
        for copy in &frame.copies {
            let q = copy.see(p);
            if frame.one.distance(q) + reach < best {
                best = best.min(self.one(at, q, reach));
            }
        }
        best
    }

    /// One copy of part `at` with its pieces.
    fn one(&self, at: usize, q: V3, reach: f64) -> f64 {
        let pieces = &self.shape.parts[at].children;
        pieces.iter().fold(self.own(at, q, reach), |d, piece| self.with(d, *piece, q, reach))
    }

    /// Part `at`'s own solid, changed and hollowed.
    fn own(&self, at: usize, p: V3, reach: f64) -> f64 {
        let (part, frame) = (&self.shape.parts[at], &self.frames[at]);
        let q = apply(&frame.inverse, sub(p, part.at));
        let solid = |q: V3, reach: f64| hollow(part.solid.distance(part.round, q), reach, part.shell);
        match &frame.change {
            None => solid(q, reach),
            // Measured before the change, so held to no nearer than the box after it.
            Some(change) => change
                .undone(q, reach)
                .map(|(q, reach)| solid(q, reach))
                .fold(f64::MAX, f64::min)
                .max(change.after.distance(q) + reach),
        }
    }

    /// The way out of the surface at `p`, one long: the field's slope, by differences
    /// `step` either way.
    pub(super) fn normal(&self, p: V3, step: f64) -> V3 {
        let slope: V3 = std::array::from_fn(|axis| {
            let (mut up, mut down) = (p, p);
            up[axis] += step;
            down[axis] -= step;
            self.distance(up) - self.distance(down)
        });
        unit(slope).unwrap_or([0.0, 1.0, 0.0])
    }

    /// Whose surface is at `p`: each paint and bone with its share, the shares adding to one.
    pub(super) fn owners(&self, p: V3) -> Vec<Own> {
        let mut roots = self.roots.iter();
        let first = self.part_owned(*roots.next().expect("a shape has a part"), p, false);
        let (_, mut owners) = roots.fold(first, |whole, root| self.with_owned(whole, *root, p, false));
        owners.retain(|own| own.weight > 1e-4);
        let sum: f64 = owners.iter().map(|own| own.weight).sum();
        for own in &mut owners {
            own.weight /= sum;
        }
        owners
    }

    /// The paint with the greatest share of the surface at `p`, and that share.
    pub(super) fn paint(&self, p: V3) -> (usize, f64) {
        let mut shares: Vec<(usize, f64)> = Vec::new();
        for own in self.owners(p) {
            match shares.iter_mut().find(|(paint, _)| *paint == own.paint) {
                Some((_, share)) => *share += own.weight,
                None => shares.push((own.paint, own.weight)),
            }
        }
        shares.into_iter().reduce(|most, next| if next.1 > most.1 { next } else { most }).unwrap_or((0, 1.0))
    }

    /// [`Field::with`], and whose surface it is.
    fn with_owned(&self, whole: (f64, Vec<Own>), at: usize, p: V3, flipped: bool) -> (f64, Vec<Own>) {
        if self.passed(whole.0, at, p, 0.0) {
            return whole;
        }
        joined(whole, self.part_owned(at, p, flipped), &self.shape.parts[at])
    }

    fn part_owned(&self, at: usize, p: V3, flipped: bool) -> (f64, Vec<Own>) {
        let frame = &self.frames[at];
        let mut best: Option<(f64, V3, bool)> = None;
        for copy in &frame.copies {
            let q = copy.see(p);
            let least = best.map_or(f64::MAX, |(least, ..)| least);
            if frame.one.distance(q) >= least {
                continue;
            }
            let d = self.one(at, q, 0.0);
            if d < least {
                best = Some((d, q, copy.flipped));
            }
        }
        let (_, q, copy_flipped) = best.expect("a part has a copy");
        self.one_owned(at, q, flipped != copy_flipped)
    }

    fn one_owned(&self, at: usize, q: V3, flipped: bool) -> (f64, Vec<Own>) {
        let part = &self.shape.parts[at];
        let bone = if flipped { part.other } else { part.bone };
        let own = (self.own(at, q, 0.0), vec![Own { paint: part.paint, bone, weight: 1.0 }]);
        part.children.iter().fold(own, |whole, piece| self.with_owned(whole, *piece, q, flipped))
    }
}

/// The box that part `at` adds to what it is joined to: its own, and what a smooth join
/// bulges by; none for one that only takes away.
fn grown(shape: &Shape, frames: &[Frame], at: usize) -> Bounds {
    match shape.parts[at].op {
        Op::Union => frames[at].all.wider(shape.parts[at].blend),
        Op::Cut | Op::Intersect => Bounds::NONE,
    }
}

/// [`join`], with whose surface the result is, each paint and bone once: `part` is the second's.
fn joined((a, ours): (f64, Vec<Own>), (b, theirs): (f64, Vec<Own>), part: &Part) -> (f64, Vec<Own>) {
    let (d, share) = join(a, b, part.op, part.blend);
    // What a cut bares is the cut part's own, painted as the cutter where it says a paint.
    let bared = match part.op {
        Op::Cut if !part.painted => return (d, ours),
        Op::Cut => ours.iter().map(|own| Own { paint: part.paint, ..*own }).collect(),
        _ => theirs,
    };
    let scaled = |owners: Vec<Own>, by: f64| {
        let shares = owners.into_iter().map(move |own| Own { weight: own.weight * by, ..own });
        shares.filter(|own| own.weight > 0.0)
    };
    let mut owners: Vec<Own> = scaled(ours, share).collect();
    for own in scaled(bared, 1.0 - share) {
        match owners.iter_mut().find(|known| known.paint == own.paint && known.bone == own.bone) {
            Some(known) => known.weight += own.weight,
            None => owners.push(own),
        }
    }
    (d, owners)
}

/// Part `part`'s frame, with the box round its own solid alone: `Field::of` adds its pieces'.
fn frame(part: &Part) -> Frame {
    let before = part.solid.bounds();
    let change = Change::of(part, before);
    let placed = change.as_ref().map_or(before, |change| change.after).corners().map(|corner| {
        let turned = apply(&part.turn, corner);
        std::array::from_fn(|axis| turned[axis] + part.at[axis])
    });
    // The turn's inverse is its transpose.
    let inverse: [V3; 3] = std::array::from_fn(|column| std::array::from_fn(|row| part.turn[row][column]));
    // Every mirror of every repeat.
    let mut repeats: Vec<([V3; 3], V3)> = Vec::new();
    match &part.repeat {
        None => repeats.push((NO_TURN, [0.0; 3])),
        Some(Repeat::Line { count, step }) => {
            for nth in 0..*count {
                repeats.push((NO_TURN, step.map(|x| -x * f64::from(nth))));
            }
        }
        Some(Repeat::Ring { count, axis, centre }) => {
            for nth in 0..*count {
                let back = spun(*axis, -360.0 * f64::from(nth) / f64::from(*count));
                let moved = apply(&back, *centre);
                repeats.push((back, sub(*centre, moved)));
            }
        }
    }
    let mut copies = Vec::new();
    for mirrors in 0..8u32 {
        if (0..3).any(|axis| mirrors >> axis & 1 == 1 && !part.mirror[axis]) {
            continue;
        }
        let mut flip = NO_TURN;
        for (axis, row) in flip.iter_mut().enumerate() {
            if mirrors >> axis & 1 == 1 {
                row[axis] = -1.0;
            }
        }
        for (m, t) in &repeats {
            copies.push(Copy { m: times(m, &flip), t: *t, flipped: mirrors & 1 == 1 });
        }
    }
    Frame { inverse, change, copies, one: Bounds::of(placed), all: Bounds::NONE }
}
