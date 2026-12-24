//! Where a see-through thing is drawn beside fur, the picture's order alone.
//!
//! See-through things are drawn the farthest first by their things' places, which is enough
//! while each only tests depth. Fur writes it: a hair covers part of a pixel and hides there
//! whatever is drawn later and lies behind it. So what lies behind a coat is drawn before it
//! and what lies before it after it, and a thing round it or through it (a cap of clear
//! plastic, a pool it stands in) in two pieces, cut at one distance ahead of the eye
//! ([`MeshDraw::outline`]): its far piece, the fur, its near piece.
//!
//! Which it is comes from the boxes of the two models: where a side of the thing's own box has
//! the coat beyond it, the thing is before the coat when the eye is on the thing's side of it
//! and behind it when the eye is on the coat's. With no such side they are in each other. A
//! thing is cut once, for the coat that is the largest in the picture of those it is in; a
//! coat it is not in front of on the screen has no say.

use crate::lods::Model;
use frost_gfx::{MeshDraw, View3};

type V3 = [f32; 3];

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// A model's box as its thing stands in the world and in the picture.
#[derive(Clone, Copy, Debug)]
struct Stood {
    middle: V3,
    /// From the middle to each side.
    half: [V3; 3],
    /// How far ahead of the eye it begins and ends.
    ahead: [f32; 2],
    /// The least and most of it across the picture and up it, -1 to 1.
    low: [f32; 2],
    high: [f32; 2],
}

impl Stood {
    /// The box from `low` to `high`, `more` larger each way.
    fn of((low, high): (V3, V3), more: f32, rows: &[[f32; 4]; 3], view: &View3) -> Self {
        let half: V3 = std::array::from_fn(|a| (high[a] - low[a]) / 2.0 + more);
        let at: V3 = std::array::from_fn(|a| (high[a] + low[a]) / 2.0);
        let middle = std::array::from_fn(|r| dot([rows[r][0], rows[r][1], rows[r][2]], at) + rows[r][3]);
        let half = std::array::from_fn(|a| std::array::from_fn(|r| rows[r][a] * half[a]));
        let clip = |r: usize| [view.clip[r], view.clip[4 + r], view.clip[8 + r]];
        let row = ahead(view);
        let (far, reach) =
            (dot(row.0, middle) + row.1, half.iter().map(|h| dot(row.0, *h).abs()).sum::<f32>());
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for corner in 0..8u32 {
            let side = |a: usize| if corner >> a & 1 == 1 { 1.0 } else { -1.0 };
            let at: V3 =
                std::array::from_fn(|r| middle[r] + (0..3).map(|a| half[a][r] * side(a)).sum::<f32>());
            let w = dot(clip(3), at) + view.clip[15];
            for a in 0..2 {
                // A corner beside the eye or behind it is anywhere in the picture.
                let on = if w > 1e-3 { (dot(clip(a), at) + view.clip[12 + a]) / w } else { f32::NAN };
                low[a] = if on.is_nan() { f32::MIN } else { low[a].min(on) };
                high[a] = if on.is_nan() { f32::MAX } else { high[a].max(on) };
            }
        }
        Self { middle, half, ahead: [far - reach, far + reach], low, high }
    }

    /// Whether it is over any of `other` in the picture.
    fn over(&self, other: &Self) -> bool {
        (0..2).all(|a| self.low[a] < other.high[a] && other.low[a] < self.high[a])
    }

    /// How far ahead of the eye it is cut for `coat`: what is farther is drawn before the
    /// coat, what is nearer after it.
    fn cut(&self, coat: &Self, eye: V3) -> f32 {
        let from = |at: V3| std::array::from_fn(|r| at[r] - self.middle[r]);
        for side in 0..3 {
            // Which way this side faces, which a pane's own thickness of nothing does not say.
            let out = cross(self.half[(side + 1) % 3], self.half[(side + 2) % 3]);
            let reach = |of: &Self| of.half.iter().map(|half| dot(out, *half).abs()).sum::<f32>();
            let away = dot(out, from(coat.middle));
            if dot(out, out) > 0.0 && away.abs() >= reach(self) + reach(coat) {
                let past = dot(out, from(eye)) * away.signum() > reach(self);
                return if past { 0.0 } else { f32::MAX };
            }
        }
        // A flat thing (a pane, the face of a pool) is cut where the coat's middle is; one
        // with an inside, in the middle of what the two share.
        let mut size = self.half.map(|half| dot(half, half));
        size.sort_by(f32::total_cmp);
        let [near, far] = if size[0] < 0.01 * size[2] {
            coat.ahead
        } else {
            [self.ahead[0].max(coat.ahead[0]), self.ahead[1].min(coat.ahead[1])]
        };
        (near + far) / 2.0
    }
}

/// What gives how far ahead of the eye a point is, as `ahead` in `occlusion.wgsl`.
fn ahead(view: &View3) -> (V3, f32) {
    let row = |r: usize| [view.clip[r], view.clip[4 + r], view.clip[8 + r]];
    if row(3) != [0.0; 3] {
        return (row(3), view.clip[15]);
    }
    let long = dot(row(2), row(2)).sqrt().max(f32::MIN_POSITIVE);
    // Reversed depth: a point farther off is less.
    let towards = row(2).map(|n| -n / long);
    (towards, -dot(towards, [view.eye[0], view.eye[1], view.eye[2]]))
}

/// The frame's models and its view.
pub(super) type Seen<'a> = (&'a [Model], &'a View3);

/// The coats a frame draws, each with the key it is ordered by.
#[derive(Debug, Default)]
pub(super) struct Coats {
    coats: Vec<(u64, Stood)>,
    /// Whose coat was noted last, and the model last looked up: a coat's draws come together,
    /// and a thing's parts.
    slot: Option<u32>,
    last: usize,
}

/// Where a see-through draw goes: its key, or the keys of its far piece and its near one and
/// how far ahead they part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Goes {
    Whole(u64),
    Cut(u64, u64, f32),
}

impl Coats {
    pub(super) fn clear(&mut self) {
        self.coats.clear();
        self.slot = None;
    }

    pub(super) fn is_empty(&self) -> bool {
        self.coats.is_empty()
    }

    fn model<'a>(&mut self, models: &'a [Model], mesh: u32) -> Option<&'a Model> {
        let has = |model: &Model| {
            (0..3).any(|level| {
                let (first, count) = model.range(level);
                (first..first + count).contains(&mesh)
            })
        };
        if !models.get(self.last).is_some_and(has) {
            self.last = models.iter().position(has)?;
        }
        models.get(self.last)
    }

    /// Notes the coat of the thing `slot` that `draw` is a piece of, once.
    pub(super) fn note(&mut self, draw: &MeshDraw, (key, slot): (u64, u32), (models, view): Seen<'_>) {
        if self.slot.replace(slot) == Some(slot) {
            return;
        }
        let Some(model) = self.model(models, draw.mesh) else { return };
        // Its roots' box and its hair's length round it.
        let stood = Stood::of(model.bounds(), draw.own[0], &draw.rows, view);
        self.coats.push((key, stood));
    }

    /// Where the see-through `draw`, whose key is `own`, goes among them.
    pub(super) fn place(&mut self, draw: &MeshDraw, own: u64, (models, view): Seen<'_>) -> Goes {
        let Some(model) = self.model(models, draw.mesh) else { return Goes::Whole(own) };
        let thing = Stood::of(model.bounds(), 0.0, &draw.rows, view);
        let eye = [view.eye[0], view.eye[1], view.eye[2]];
        // The farther first: a lesser key is drawn sooner.
        let (mut before, mut after) = (u64::MAX, 0);
        let mut within: Option<(f32, u64, f32)> = None;
        for (key, coat) in self.coats.iter().filter(|(_, coat)| thing.over(coat)) {
            let cut = thing.cut(coat, eye);
            if cut >= thing.ahead[1] {
                after = after.max(key + 1);
            } else if cut <= thing.ahead[0] {
                before = before.min(key - 1);
            } else {
                let size = (coat.high[0] - coat.low[0]) * (coat.high[1] - coat.low[1]);
                if within.is_none_or(|(most, ..)| size > most) {
                    within = Some((size, *key, cut));
                }
            }
        }
        match within {
            None => Goes::Whole(own.min(before).max(after)),
            Some((_, key, cut)) => Goes::Cut(own.min(before).min(key - 1), own.max(after).max(key + 1), cut),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lens of 50 degrees at the origin that looks toward -z.
    fn view() -> View3 {
        let lens = frost_core::Mat4::lens(50.0, 1.0, 0.1, 0.0);
        View3 { clip: frost_core::Mat4::seen(&frost_core::Place::ORIGIN, lens).0, ..View3::default() }
    }

    fn at(half: V3, place: V3) -> Stood {
        let rows = std::array::from_fn(|r| {
            let mut row = [0.0, 0.0, 0.0, place[r]];
            row[r] = 1.0;
            row
        });
        Stood::of((half.map(|n| -n), half), 0.0, &rows, &view())
    }

    /// A body a metre and a half long, five metres off.
    fn body() -> Stood {
        at([0.3, 0.5, 0.75], [0.0, 0.0, -5.0])
    }

    #[test]
    fn a_pane_is_wholly_on_the_side_of_the_coat_it_stands_on() {
        let eye = [0.0; 3];
        let pane = |z: f32| at([4.0, 4.0, 0.0], [3.0, 0.0, z]).cut(&body(), eye);
        assert_eq!(pane(-4.0), f32::MAX, "before it, wherever the pane's own middle is");
        assert_eq!(pane(-6.0), 0.0, "behind it");
        // Through the forelegs: all of it nearer than the body's middle.
        let near = at([4.0, 4.0, 0.0], [0.0, 0.0, -4.5]);
        assert!(near.cut(&body(), eye) >= near.ahead[1]);
    }

    #[test]
    fn what_is_round_a_coat_or_through_it_is_cut_within_both() {
        let eye = [0.0, 0.0, 0.0];
        // A pool it stands in reaches from before it to far behind it: cut at its middle.
        let pool = at([9.0, 0.0, 9.0], [0.0, -0.4, -12.0]);
        assert!((pool.cut(&body(), eye) - 5.0).abs() < 1e-5);
        // A cap on its end nearer the eye: in the middle of what of the cap is over it.
        let cap = at([0.35, 0.3, 0.3], [0.0, 0.5, -4.5]);
        assert!((cap.cut(&body(), eye) - 4.525).abs() < 1e-5);
        // A ball of glass all round it: at the body's.
        let ball = at([2.0; 3], [0.0, 0.0, -5.5]);
        assert!((ball.cut(&body(), eye) - 5.0).abs() < 1e-5);
    }

    #[test]
    fn a_piece_is_drawn_right_before_the_coat_or_after_it_and_the_rest_where_it_was() {
        let models = [Model::of([(0, 1); 3], [-0.35, -0.3, -0.3], [0.35, 0.3, 0.3])];
        let of = (&models[..], &view());
        let draw = |x: f32, z: f32| MeshDraw {
            rows: [[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, 0.5], [0.0, 0.0, 1.0, z]],
            ..super::super::tests::plain()
        };
        let mut coats = Coats { coats: vec![(100, body())], ..Coats::default() };
        // Its own key wherever that already is right, else moved past the coat.
        assert_eq!(coats.place(&draw(0.0, -8.0), 40, of), Goes::Whole(40), "behind");
        assert_eq!(coats.place(&draw(0.0, -8.0), 140, of), Goes::Whole(99), "behind, sorted after it");
        assert_eq!(coats.place(&draw(0.0, -2.0), 40, of), Goes::Whole(101), "before, sorted before it");
        assert_eq!(coats.place(&draw(2.0, -4.4), 140, of), Goes::Whole(140), "beside it in the picture");
        let Goes::Cut(far, near, cut) = coats.place(&draw(0.0, -4.5), 140, of) else { panic!("in it") };
        assert_eq!((far, near), (99, 140));
        assert!((cut - 4.525).abs() < 1e-5);
    }
}
