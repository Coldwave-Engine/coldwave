//! Dense, generation-checked LOD state, one item a thing in slot order. What is drawn is
//! kept as parts that name their source records, so a thing that only moved keeps its
//! parts: it is projected again, and its parts are made again only when its level, its
//! door or its surface changed. Items are worked on in ranges (`frost_gfx::split`), and
//! what the ranges draw is put together in their order.
use super::pace::{self, Shown};
use super::{asked, doors, through, Blended, Drawn, Model, Part, FAR};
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
    /// Each item's distance as a part of its own far cut, in a frame where one is about at it.
    aways: Vec<f32>,
    view: Option<([f32; 16], [f32; 3])>,
    /// Whether the last frame followed the one before it, and whether anything was on its way from one
    /// level to another in it.
    follows: bool,
    changes: bool,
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
    cuts: bool,
    changes: bool,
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
    /// Its size in the picture, and how far from the eye it is as a part of its far cut ([`own`]).
    own: (f32, f32),
    /// What it shows in the frames that follow one another, and its size in the last of them.
    shown: Shown,
    was: f32,
    chosen: Option<Drawn>,
    output: std::ops::Range<usize>,
    dirty: bool,
    /// Whether `own` is yet to be worked out for it.
    fresh: bool,
}

impl Cache {
    /// Works everything out again in the next frame, whose things go on from what they show.
    pub(crate) fn forget(&mut self) {
        let Self { near, items, places, .. } = std::mem::take(self);
        *self = Self { near, items, places, ..Self::default() };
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
        (view, turn, blended): super::Frame<'_>,
        (draws, many): (&[Draw], usize),
    ) -> (bool, &'a [Part]) {
        let _span = frost_profile::span("render.lods");
        let camera = (view.clip, view.eye);
        let moved = self.view != Some(camera);
        let follows = turn.ran.is_some();
        // What was on its way goes on, and a still is drawn by other levels than the frames round it.
        let again = moved || self.changes || self.follows != follows;
        if reusable && !again && self.frame != 0 {
            self.count(0, 0);
            return (false, &self.previous);
        }
        (self.view, self.follows) = (Some(camera), follows);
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
            (range.rebuilt, range.cuts, range.changes) = (0, false, false);
        }
        // Every thing's own size and distance. Fixed source ranges keep membership: only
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
                        // Another model is whole at once.
                        if item.model != model {
                            item.shown = Shown::NEW;
                        }
                        (item.model, item.rows, item.cut, item.plain) = (model, draw.rows, cut, plain);
                    }
                }
                if moved || item.fresh {
                    item.fresh = false;
                    range.projected += 1;
                    let model = &table[item.model];
                    item.own = own(model, &item.rows, (item.cut, item.far(model)), view);
                }
                range.cuts |= item.own.1 >= 1.0 - pace::NEARER;
            }
        });
        // Only a thing that is cut cuts what is under it: with none, no parent is asked.
        // Missing parents must stop contributing to a child's cut, even if they had
        // geometry in the previous picture. A Mesh row removal invalidates all below it.
        self.aways.clear();
        if self.ranges.iter().any(|range| range.cuts) {
            self.aways.extend(self.items.iter().map(|item| item.own.1));
        }
        let surfaces_kept = reusable || (stable && !surfaces.all && !changes.all);
        let (aways, places, previous) = (&self.aways, &self.places, &self.previous);
        split::each(self.items.chunks_mut(size).zip(&mut self.ranges), |(items, range)| {
            for item in items {
                let model = &table[item.model];
                let chosen = if again || membership || item.dirty {
                    let (size, away) = item.own;
                    let asked = asked(model, size, ((sizes, band), item.far(model)));
                    let asked = pace::cut(asked, under(world, item.slot, away, (aways, places)));
                    let was = if follows { std::mem::replace(&mut item.was, size) } else { size };
                    let cuts = || turn.cuts(model.round(&item.rows), [size, was], band);
                    let shown = turn.shown(&mut item.shown, asked, cuts);
                    range.changes |= shown.2 < 1.0;
                    choose(model, shown)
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
        self.changes = self.ranges.iter().any(|range| range.changes);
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
                own: (1.0, 0.0),
                shown: Shown::NEW,
                was: 0.0,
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
            // Another model is whole at once.
            if item.model == old.model {
                (item.shown, item.was) = (old.shown, old.was);
            }
            if self.frame <= 1 {
                continue;
            }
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

impl Item {
    /// Under what part of the picture's height its model's far pictures stand for it; 0: never.
    fn far(&self, model: &Model) -> f32 {
        model.far.filter(|_| self.plain).map_or(0.0, |(.., size)| size)
    }
}

/// How far the thing at `slot`, or the farthest drawn thing it is under, is from the eye as a part of
/// its far cut, `away` its own: so what is under a thing goes and comes with it. `aways` is
/// empty when none is about at its cut. Links are resolved by the world on writes; the walk is
/// bounded just like `World::parents`, for malformed cycles from raw writes.
fn under(world: &World, slot: u32, mut away: f32, (aways, places): (&[f32], &[u32])) -> f32 {
    let Some(entity) = world.entity_at(slot).filter(|_| !aways.is_empty()) else { return away };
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
        away = at.and_then(|at| aways.get(at as usize)).copied().unwrap_or(0.0).max(away);
        child = above;
    }
    away
}

/// Whether a thing drawn by `records` may be drawn from its model's far pictures: they are of
/// the model in one colour and one material, whole, as it stands at rest, and have no hull for an outline, nor
/// what the materials that are `near` read.
fn plain(records: &[Draw], blended: Blended<'_>, near: &[bool]) -> bool {
    let first = &records[0].2;
    records.iter().all(|(_, _, draw)| {
        let near = (draw.material as usize).checked_sub(1).and_then(|at| near.get(at)) == Some(&true);
        let own = !near && draw.skin == 0 && draw.outline[0] <= 0.0 && draw.uv == [0.0; 2];
        own && (draw.material, draw.color) == (first.material, first.color)
            && !through(draw, draw.mesh, blended)
    })
}

/// A thing's size in the picture, and how far from the eye its middle is as a part of its far `cut` (0
/// for one with none). A model with no other level and no far pictures (`far`: 0) is of no size asked
/// for: with no cut either it needs no camera calculation.
fn own(model: &Model, rows: &[[f32; 4]; 3], (cut, far): (f32, f32), view: &View3) -> (f32, f32) {
    if model.places.iter().all(|p| *p == model.places[0]) && cut <= 0.0 && far <= 0.0 {
        return (1.0, 0.0);
    }
    let (centre, _) = model.round(rows);
    let away = (0..3).map(|a| (centre[a] - view.eye[a]).powi(2)).sum::<f32>().sqrt();
    (model.share(rows, centre, &view.clip), if cut > 0.0 { away / cut } else { 0.0 })
}

/// The models a thing that shows `shown` is drawn from, each through its door; None past its cut.
fn choose(model: &Model, shown: (usize, usize, f32)) -> Option<Drawn> {
    let place = |(level, door): (usize, f32)| match model.far {
        Some((_, far, _)) if level == FAR => (far, door),
        _ => (model.places[level.min(2)], door),
    };
    let [first, second] = doors(shown, model.far.is_some());
    Some(Drawn { first: place(first?), second: second.map(place) })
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
