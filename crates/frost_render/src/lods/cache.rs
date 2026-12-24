//! Dense, generation-checked LOD state, one item a thing in slot order. What is drawn is
//! kept as parts that name their source records, so a thing that only moved keeps its
//! parts: it is projected again, and its parts are made again only when its level, its
//! door or its surface changed. Items are worked on in ranges (`frost_gfx::split`), and
//! what the ranges draw is put together in their order.
use super::{through, Blended, Drawn, Model, Part, FADE, FAR};
use frost_core::{Entity, World};
use frost_gfx::{split, MeshDraw, View3};

type Draw = (u32, u32, MeshDraw);

/// Fewer things than this a part are not worth a thread.
const LEAST: usize = 8_192;

#[derive(Debug, Default)]
pub(crate) struct Cache {
    /// The things drawn, by slot: slots that ascend are what lets the order skip sorting
    /// by them.
    items: Vec<Item>,
    /// By slot: its item, plus one; 0 for none.
    places: Vec<u32>,
    /// The records no level is chosen for (tiles, specks, a scatter's places), drawn after
    /// as they came.
    others: Vec<u32>,
    models: Vec<usize>,
    previous: Vec<Part>,
    out: Vec<Part>,
    old: Vec<Item>,
    /// What each range of items draws.
    ranges: Vec<Range>,
    /// Each item's share left by its own far cut, in a frame where something fades.
    lefts: Vec<f32>,
    view: Option<([f32; 16], [f32; 3])>,
    frame: u64,
    counts: [u64; 4],
    culled: u64,
    /// Of each of the graph's materials, whether what is drawn with it is itself however far
    /// (`far.rs`): it reads what a far place has not, or moves its corners.
    pub(crate) near: Vec<bool>,
}

#[derive(Debug, Default)]
struct Range {
    parts: Vec<Part>,
    counts: [u64; 4],
    culled: u64,
    projected: u64,
    rebuilt: u64,
    fading: bool,
}

#[derive(Clone, Debug)]
struct Item {
    slot: u32,
    generation: u32,
    first: usize,
    end: usize,
    model: usize,
    rows: [[f32; 4]; 3],
    cut: f32,
    /// Whether its far pictures may stand for it: it is drawn all of one colour, whole, with
    /// no bones, no outline and no material among `near`.
    plain: bool,
    own: (f32, usize, f32),
    chosen: Option<Drawn>,
    output: std::ops::Range<usize>,
    dirty: bool,
    /// Whether `own` is yet to be worked out for it.
    fresh: bool,
}

impl Cache {
    /// Forgets what it kept of the frames before.
    pub(crate) fn forget(&mut self) {
        *self = Self { near: std::mem::take(&mut self.near), ..Self::default() };
    }

    fn item(&self, slot: u32) -> Option<&Item> {
        let at = self.places.get(slot as usize)?.checked_sub(1)?;
        self.items.get(at as usize)
    }

    pub(super) fn drawn(&self, entity: Entity) -> Option<[(usize, f32); 2]> {
        let item = self.item(entity.index()).filter(|item| item.generation == entity.generation())?;
        let chosen = item.chosen?;
        Some([chosen.first, chosen.second.unwrap_or((usize::MAX, 0.0))])
    }

    pub(super) fn apply<'a>(
        &'a mut self,
        world: &World,
        (mesh, fars, (reusable, stable), [changes, surfaces]): super::Things<'_>,
        table: &[Model],
        (sizes, far, band): ([f32; 2], f32, f32),
        (view, blended): (&View3, Blended<'_>),
        (draws, many): (&[Draw], usize),
    ) -> (bool, &'a [Part]) {
        let _span = frost_profile::span("render.lods");
        let camera = (view.clip, view.eye);
        let moved = self.view != Some(camera);
        if reusable && !moved && self.frame != 0 {
            self.count(0, 0);
            return (false, &self.previous);
        }
        self.view = Some(camera);
        self.frame += 1;
        if self.models.is_empty() {
            for (at, model) in table.iter().enumerate() {
                let (first, count) = model.ranges[0];
                self.models.resize((first + count) as usize, usize::MAX);
                self.models[first as usize..(first + count) as usize].fill(at);
            }
        }
        let cut_of = |slot: u32| {
            let row = world.entity_at(slot).and_then(|entity| world.row(entity, mesh));
            let cut = row.and_then(|row| fars?.get(row));
            cut.filter(|cut| *cut > 0.0).unwrap_or(far)
        };
        let kept = (reusable || stable) && self.frame > 1;
        let mut membership = changes.all;
        if !kept {
            membership |= self.members(world, changes, &cut_of, blended, (draws, many));
        }
        let count = self.items.len();
        let size = split::size(count, split::parts(count, LEAST));
        self.ranges.resize_with(count.div_ceil(size).max(1), Range::default);
        for range in &mut self.ranges {
            range.parts.clear();
            (range.counts, range.culled, range.projected) = ([0; 4], 0, 0);
            (range.rebuilt, range.fading) = (0, false);
        }
        // Every thing's own level, share and cut. Fixed source ranges keep membership: only
        // a dirty thing reads its geometry again, and a camera that moved projects all.
        let (models, near) = (&self.models, &self.near);
        split::each(self.items.chunks_mut(size).zip(&mut self.ranges), |(items, range)| {
            for item in items {
                if kept {
                    item.dirty = !reusable && changes.has_slot(item.slot);
                    if item.dirty {
                        let draw = &draws[item.first].2;
                        let (model, cut) = (models[draw.mesh as usize], cut_of(item.slot));
                        let plain = plain(&draws[item.first..item.end], blended, near);
                        item.fresh |= item.model != model || item.rows != draw.rows || item.cut != cut;
                        item.fresh |= item.plain != plain;
                        (item.model, item.rows, item.cut, item.plain) = (model, draw.rows, cut, plain);
                    }
                }
                if moved || item.fresh {
                    item.fresh = false;
                    range.projected += 1;
                    let model = &table[item.model];
                    let size_far = model.far.filter(|_| item.plain).map_or(0.0, |(.., size)| size);
                    item.own = own(model, item.rows, (item.cut, size_far), (sizes, band), view);
                }
                range.fading |= item.own.0 < 1.0;
            }
        });
        // Only a thing cut or fading cuts what is under it: with none, no parent is asked.
        // Missing parents must stop contributing to a child's cut, even if they had
        // geometry in the previous picture. A Mesh row removal invalidates all below it.
        self.lefts.clear();
        if self.ranges.iter().any(|range| range.fading) {
            self.lefts.extend(self.items.iter().map(|item| item.own.0));
        }
        let surfaces_kept = reusable || (stable && !surfaces.all && !changes.all);
        let (lefts, places, previous) = (&self.lefts, &self.places, &self.previous);
        split::each(self.items.chunks_mut(size).zip(&mut self.ranges), |(items, range)| {
            for item in items {
                let model = &table[item.model];
                let chosen = if moved || membership || item.dirty {
                    let (left, level, band) = item.own;
                    choose(model, under(world, item.slot, left, (lefts, places)), level, band)
                } else {
                    item.chosen
                };
                let start = range.parts.len();
                if let Some(chosen) = chosen {
                    for (place, _) in std::iter::once(chosen.first).chain(chosen.second) {
                        range.counts[model.drawn(place).0] += 1;
                    }
                    // Parts hold no place and no skin: a thing that moved keeps them.
                    if surfaces_kept && item.chosen == Some(chosen) && !surfaces.has_slot(item.slot) {
                        range.parts.extend_from_slice(&previous[item.output.clone()]);
                    } else {
                        range.rebuilt += 1;
                        let records = &draws[item.first..item.end];
                        expand(model, table, records, (item.first as u32, chosen), blended, &mut range.parts);
                    }
                } else {
                    range.culled += 1;
                }
                item.chosen = chosen;
                item.output = start..range.parts.len();
            }
        });
        // Put together in the ranges' order, each item's output where it came to be.
        self.out.clear();
        let (mut counts, mut culled, mut projected, mut rebuilt) = ([0; 4], 0, 0, 0);
        for (at, range) in self.ranges.iter().enumerate() {
            let before = self.out.len();
            if before > 0 {
                for item in self.items.chunks_mut(size).nth(at).into_iter().flatten() {
                    item.output = item.output.start + before..item.output.end + before;
                }
            }
            self.out.extend_from_slice(&range.parts);
            (0..4).for_each(|level| counts[level] += range.counts[level]);
            culled += range.culled;
            projected += range.projected;
            rebuilt += range.rebuilt;
        }
        for &at in &self.others {
            self.out.push(Part::whole(at as usize, &draws[at as usize], blended));
        }
        let changed = rebuilt > 0 || !reusable || self.previous.len() != self.out.len();
        std::mem::swap(&mut self.previous, &mut self.out);
        (self.counts, self.culled) = (counts, culled);
        self.count(projected, rebuilt);
        (changed, &self.previous)
    }

    /// Makes the list of items again from the records of `draws`, keeping what a thing that
    /// is still there had worked out: says whether one came that was not there.
    fn members(
        &mut self,
        world: &World,
        changes: &crate::changes::Changes,
        cut_of: &dyn Fn(u32) -> f32,
        blended: Blended<'_>,
        (draws, many): (&[Draw], usize),
    ) -> bool {
        std::mem::swap(&mut self.items, &mut self.old);
        self.items.clear();
        self.others.clear();
        // A thing's records stand together: each of its first makes an item.
        for (at, (key, slot, draw)) in draws.iter().enumerate() {
            let model = self.models.get(draw.mesh as usize).filter(|&&model| model != usize::MAX);
            let Some(&model) = model.filter(|_| *key != u32::MAX && draw.tile.is_none() && at < many) else {
                self.others.push(at as u32);
                continue;
            };
            if let Some(item) = self.items.last_mut().filter(|item| item.slot == *slot) {
                item.end = at + 1;
                continue;
            }
            self.items.push(Item {
                slot: *slot,
                generation: world.entity_at(*slot).map_or(0, Entity::generation),
                first: at,
                end: at + 1,
                model,
                rows: draw.rows,
                cut: cut_of(*slot),
                plain: false,
                own: (1.0, 0, -1.0),
                chosen: None,
                output: 0..0,
                dirty: true,
                fresh: true,
            });
        }
        self.items.sort_by_key(|item| item.slot);
        let mut came = false;
        for item in &mut self.items {
            item.plain = plain(&draws[item.first..item.end], blended, &self.near);
            let old = self.places.get(item.slot as usize).and_then(|at| at.checked_sub(1));
            let old = old.and_then(|at| self.old.get(at as usize));
            let Some(old) = old.filter(|old| old.generation == item.generation) else {
                came = true;
                continue;
            };
            (item.own, item.chosen) = (old.own, old.chosen);
            item.fresh = item.model != old.model || item.rows != old.rows || item.cut != old.cut;
            item.fresh |= item.plain != old.plain;
            item.dirty = item.fresh || changes.has_slot(item.slot);
        }
        self.places.fill(0);
        for (at, item) in self.items.iter().enumerate() {
            self.places.resize(self.places.len().max(item.slot as usize + 1), 0);
            self.places[item.slot as usize] = at as u32 + 1;
        }
        came || self.items.len() != self.old.len()
    }

    fn count(&self, projected: u64, rebuilt: u64) {
        for (at, count) in self.counts.iter().enumerate() {
            frost_profile::count(["lod0", "lod1", "lod2", "lod_far"][at], *count);
        }
        frost_profile::count("far_culled", self.culled);
        frost_profile::count("lod_projected", projected);
        frost_profile::count("lod_rebuilt", rebuilt);
    }
}

/// The least share left of the thing at `slot`, `left` its own, and of everything drawn that
/// it is under. `lefts` is empty when every share is whole. Links are resolved by the world
/// on writes; the walk is bounded just like `World::parents`, for malformed cycles from raw
/// writes.
fn under(world: &World, slot: u32, left: f32, (lefts, places): (&[f32], &[u32])) -> f32 {
    let Some(entity) = world.entity_at(slot).filter(|_| !lefts.is_empty()) else { return left };
    let mut left = left;
    let mut chain = [entity; frost_core::DEEPEST];
    let mut len = 0;
    let mut child = entity;
    while let Some(above) = world.parent(child) {
        if above == entity || chain[..len].contains(&above) || len == chain.len() {
            break;
        }
        chain[len] = above;
        len += 1;
        let at = places.get(above.index() as usize).and_then(|at| at.checked_sub(1));
        if let Some(up) = at.and_then(|at| lefts.get(at as usize)) {
            left = left.min(*up);
        }
        child = above;
    }
    left
}

/// Whether a thing drawn by `records` may be drawn from its model's far pictures: they are of
/// the model in one colour, whole, as it stands at rest, and have no hull for an outline, nor
/// what the materials that are `near` read.
fn plain(records: &[Draw], blended: Blended<'_>, near: &[bool]) -> bool {
    let first = &records[0].2;
    records.iter().all(|(_, _, draw)| {
        let near = (draw.material as usize).checked_sub(1).and_then(|at| near.get(at)) == Some(&true);
        let own = !near && draw.skin == 0 && draw.outline[0] <= 0.0 && draw.uv == [0.0; 2];
        own && draw.color == first.color && !through(draw, draw.mesh, blended)
    })
}

/// The two levels a thing is drawn at within a band of a size and the finer's share of it, as
/// [`own`] says them in one number: below 0 for one level, 0 and 1 the level and the next,
/// 4 to 6 the first of the three and [`FAR`].
pub(super) fn pair(band: f32) -> Option<(usize, usize, f32)> {
    let at = (band >= 0.0).then(|| band.floor() as usize)?;
    let (finer, coarser) = if at < 4 { (at, (at + 1).min(2)) } else { (at - 4, FAR) };
    Some((finer, coarser, band.fract().max(f32::MIN_POSITIVE)))
}

/// How much of a thing its far `cut` leaves, the level its size asks for and, within `band`
/// of a size, the two it is drawn at ([`pair`]). Under `size_far` (0: none) it is
/// [`FAR`], whatever the project's `sizes`.
pub(super) fn own(
    model: &Model,
    rows: [[f32; 4]; 3],
    (cut, size_far): (f32, f32),
    (sizes, band): ([f32; 2], f32),
    view: &View3,
) -> (f32, usize, f32) {
    // Models with no alternate geometry or far cut need no camera calculation.
    if model.places.iter().all(|p| *p == model.places[0]) && cut <= 0.0 && size_far <= 0.0 {
        return (1.0, 0, -1.0);
    }
    let at = |p: [f32; 3]| rows.map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3]);
    let middle: [f32; 3] = std::array::from_fn(|a| (model.low[a] + model.high[a]) / 2.0);
    let centre = at(middle);
    let size = model.share(&rows, centre, view);
    let away = (0..3).map(|a| (centre[a] - view.eye[a]).powi(2)).sum::<f32>().sqrt();
    let left = if cut > 0.0 { ((cut - away) / (cut * FADE)).clamp(0.0, 1.0) } else { 1.0 };
    let level = sizes.iter().filter(|size_at| size < **size_at).count();
    let within = |size_at: f32, band: f32| {
        let (low, high) = (size_at * (1.0 - band), size_at * (1.0 + band));
        (band > 0.0 && (low..high).contains(&size)).then(|| (size - low) / (high - low))
    };
    if size_far > 0.0 {
        if let Some(share) = within(size_far, crate::far::band(band)) {
            return (left, level, (level + 4) as f32 + share);
        }
        if size < size_far {
            return (left, FAR, -1.0);
        }
    }
    let share = sizes.iter().enumerate().find_map(|(at, size_at)| Some((at, within(*size_at, band)?)));
    (left, level, share.map_or(-1.0, |(at, share)| at as f32 + share))
}

/// The screen door that lets `share` of a thing through: strewn (`impostor::GRAIN`) for a
/// model with `far` pictures.
pub(super) fn door(share: f32, far: bool) -> f32 {
    if far {
        frost_gfx::impostor::GRAIN + share
    } else {
        share
    }
}

pub(super) fn choose(model: &Model, left: f32, level: usize, band: f32) -> Option<Drawn> {
    let place = |level: usize| match model.far {
        Some((_, far, _)) if level == FAR => far,
        _ => model.places[level.min(2)],
    };
    let far = model.far.is_some();
    match (left, pair(band)) {
        (left, _) if left <= 0.0 => None,
        (left, _) if left < 1.0 => Some(Drawn { first: (place(level), door(left, far)), second: None }),
        (_, Some((finer, coarser, share))) => {
            let (a, b) = (place(finer), place(coarser));
            Some(if a == b {
                Drawn { first: (a, 0.0), second: None }
            } else {
                Drawn { first: (a, door(share, far)), second: Some((b, -door(share, far))) }
            })
        }
        _ => Some(Drawn { first: (place(level), 0.0), second: None }),
    }
}

fn expand(
    model: &Model,
    table: &[Model],
    source: &[Draw],
    (first, chosen): (u32, Drawn),
    blended: Blended<'_>,
    out: &mut Vec<Part>,
) {
    let record = first;
    for (place, door) in std::iter::once(chosen.first).chain(chosen.second) {
        let (level, (first, count)) = model.drawn(place);
        for mesh in first..first + count {
            let at = (mesh - first) as usize;
            let named = table.get(place).and_then(|m| m.materials.get(at)?.as_deref());
            let same = named.and_then(|name| {
                source.iter().rposition(|(_, _, d)| {
                    model.materials.get((d.mesh - model.ranges[0].0) as usize).and_then(Option::as_deref)
                        == Some(name)
                })
            });
            // The record of that part is what it is drawn from: its colour, and whether it is
            // see-through, are its own and not the first part's.
            let part = same.unwrap_or(if at < source.len() { at } else { 0 });
            let (_, slot, draw) = &source[part];
            out.push(Part {
                at: record + part as u32,
                mesh,
                color: draw.color,
                dither: door,
                far: level == FAR,
                key: draw.material << 24 | mesh,
                slot: *slot,
                through: through(draw, mesh, blended),
            });
        }
    }
}
