//! A scatter's far places: a kind whose model has far pictures (`far.rs`) draws each place
//! that is smaller in the picture than its size not as its model but as a square with them,
//! and casts its shadow from a card.
//!
//! The places of a kind are kept as meshes of their own, one for the squares and one for
//! the cards of each block of [`BLOCK`] cells a side (more for a kind strewn thinly:
//! [`FEW`]), whose corners say where each place stands (`frost_gfx::impostor`). A block in
//! view is one draw however many places it has, and the device works out, corner by corner,
//! which of them are small enough to be drawn so: the others come to nothing there and are
//! drawn as their models by the cells (`scatter_draws`), which leave out, by the same rule,
//! every place the block draws. A cell whose every place is certainly far is not gone through.
//!
//! The device keeps nothing of a place, so one goes over by its size alone: while the eye moves
//! both are drawn within a band of that size, each through its part of the screen door, and the
//! band closes as soon as the eye rests (`Turn::open` in `lods/pace.rs`). So a picture that stands
//! still, and one read back, has each place whole.
//!
//! Toward its kind's `far` end a place shrinks into the ground, as its model does there: a
//! wood never thins out through a pattern of dots. A kind with no `far` goes on to the
//! horizon, which is what far pictures are for.
//!
//! The shadows follow the picture: a place drawn as a square casts from its card into the
//! sun's maps, one drawn as its model from its model, chosen on the device by the picture's
//! own eye, so a land's far shadows cost the processor a draw a block.

use frost_gfx::{impostor, MeshData, View3};

use crate::far::Shape;

/// How many cells a side a block is: the places one draw holds.
const BLOCK: f32 = 8.0;
/// A kind's blocks are twice as long a side, and again, while they hold fewer places than
/// this each on average: a draw is worth what it leaves out only when it holds enough,
/// and a kind with a few hundred places in a whole land is one draw.
const FEW: usize = 256;
/// The most places one draw holds: the cards of more would be a buffer larger than a device
/// has to take (a browser's is 256 MB, and a place's card is 600 bytes).
const MANY: usize = 1 << 16;

/// A kind's far places.
#[derive(Debug)]
pub(crate) struct Far {
    /// The part of the picture's height under which a place is drawn as a square.
    pub(super) size: f32,
    /// The meshes of its blocks, as a model among the renderer's.
    pub(super) model: String,
    /// Each block's middle and reach, as far as its places reach. Its squares are the
    /// model's part at twice its place here, its cards (of a kind that casts) the next.
    pub(super) blocks: Vec<([f32; 3], f32)>,
}

impl Far {
    /// The far places of the kind that stands at `rows`, drawn so under `size` of the
    /// picture's height, each in a block of cells of `side` metres and, where it `cast`s,
    /// with a card; and the model that draws them, to be kept as `model`.
    pub(super) fn of(
        (shape, size): (&Shape, f32),
        (rows, side, cast): (&[impostor::Place], f32, bool),
        model: String,
    ) -> (Self, crate::meshes::Parts) {
        let mut long = side * BLOCK;
        let blocks = loop {
            let mut blocks: std::collections::BTreeMap<[i64; 2], Vec<&impostor::Place>> =
                std::collections::BTreeMap::new();
            for place in rows {
                let block = [place[0][3], place[2][3]].map(|n| (n / long).floor() as i64);
                blocks.entry(block).or_default().push(place);
            }
            if blocks.len() <= 1 || rows.len() >= FEW * blocks.len() {
                break blocks;
            }
            long *= 2.0;
        };
        let (mut parts, mut kept) = (Vec::new(), Vec::new());
        for places in blocks.values().flat_map(|places| places.chunks(MANY)) {
            let (mut squares, mut cards) = (MeshData::default(), MeshData::default());
            let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
            for place in places {
                impostor::square(&shape.kind, place, &mut squares);
                if cast {
                    impostor::card(&shape.kind, &shape.card, place, &mut cards);
                }
                let held = crate::far::held(&shape.kind, place);
                for axis in 0..3 {
                    (low[axis], high[axis]) = (low[axis].min(held.0[axis]), high[axis].max(held.1[axis]));
                }
            }
            impostor::hold(low, high, &mut squares);
            parts.push((squares, shape.look.clone()));
            if cast {
                impostor::hold(low, high, &mut cards);
                parts.push((cards, crate::Look::default()));
            }
            let middle: [f32; 3] = std::array::from_fn(|axis| (low[axis] + high[axis]) / 2.0);
            kept.push((middle, super::distance(middle, high)));
        }
        (Self { size, model, blocks: kept }, parts)
    }
}

/// The rows of a place with `left` of it left: it shrinks to where it stands, which stays.
pub(super) fn shrunk(rows: impostor::Place, left: f32) -> impostor::Place {
    rows.map(|[x, y, z, at]| [x * left, y * left, z * left, at])
}

/// How far ahead of the eye one of a metre is `size` of the picture's height in `view`:
/// [`Model::share`](crate::lods::Model::share) the other way round, for the device.
pub(super) fn ahead(size: f32, view: &View3) -> f32 {
    let up = [view.clip[1], view.clip[5], view.clip[9]];
    up.iter().map(|n| n * n).sum::<f32>().sqrt() / (2.0 * size)
}

/// Whether every place within `reach` of `middle`, none longer as it stands than `long`, is
/// certainly nearer the horizon than `ahead` of it: a bound, never true for a ball that
/// holds a place that is not. Their boxes' middles are within that length of where they stand.
pub(super) fn all_past((middle, reach): ([f32; 3], f32), long: f32, ahead: f32, view: &View3) -> bool {
    let row = [view.clip[3], view.clip[7], view.clip[11]];
    let along = row.iter().map(|n| n * n).sum::<f32>().sqrt();
    let at = (0..3).map(|a| row[a] * middle[a]).sum::<f32>() + view.clip[15];
    (at - along * (reach + long)) * 0.999 > long * ahead
}

#[cfg(test)]
mod tests;
