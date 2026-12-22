//! `Order` and groups: where a thing is drawn within its layer when slot order is not
//! what a game wants. Each thing drawn has a path, from the outermost group it is in down
//! to itself, each step its `Order.at`, its `YSort` depth and its slot; the things are
//! ranked by their paths, and the batch is then ordered by layer and rank. A group's
//! parts so follow one another within each layer, sorted among the world's other things
//! by the group's own step, and among themselves by theirs. A group root's own quads are
//! one of its parts. Layers stay first: the frame graph's passes draw ranges of them.

use frost_core::{ComponentId, Entity, World};

use crate::Quad;

/// One step of a path: `Order.at`, the depth `YSort` gives (the least for none), the slot.
type Step = (i32, f32, u32);

/// The ranks of the things a batch draws, worked out again each frame that has an
/// `Order` (or a `Mask`), in lists kept between frames.
#[derive(Debug, Default)]
pub(crate) struct Ranks {
    /// The slots drawn, each once, in the order they are ranked.
    slots: Vec<u32>,
    /// Every slot's path, one after another, and where each begins and ends.
    steps: Vec<Step>,
    spans: Vec<(u32, u32)>,
    /// The places of `slots` in rank order.
    by: Vec<u32>,
    /// By slot: its rank.
    rank: Vec<u32>,
    /// The groups above one thing, nearest first.
    above: Vec<Entity>,
}

impl Ranks {
    /// Ranks the things in `slots` (each as often as it drew): `step` gives a thing's
    /// own `Order.at` and depth, `group` whether a thing gathers what is under it.
    fn work(
        &mut self,
        world: &World,
        slots: impl Iterator<Item = u32>,
        step: impl Fn(Entity) -> (i32, f32),
        group: impl Fn(Entity) -> bool,
    ) {
        self.slots.clear();
        self.slots.extend(slots);
        self.slots.sort_unstable();
        self.slots.dedup();
        self.steps.clear();
        self.spans.clear();
        for &slot in &self.slots {
            let start = self.steps.len() as u32;
            if let Some(entity) = world.entity_at(slot) {
                self.above.clear();
                let mut at = entity;
                while let Some(up) = world.parent(at) {
                    if up == entity || self.above.contains(&up) || self.above.len() == frost_core::DEEPEST {
                        break;
                    }
                    if group(up) {
                        self.above.push(up);
                    }
                    at = up;
                }
                let of = |thing: Entity| {
                    let (order, depth) = step(thing);
                    (order, depth, thing.index())
                };
                self.steps.extend(self.above.iter().rev().map(|up| of(*up)));
                // A group's own quads are one of its parts.
                if group(entity) {
                    self.steps.push(of(entity));
                }
                self.steps.push(of(entity));
            } else {
                self.steps.push((0, f32::NEG_INFINITY, slot));
            }
            self.spans.push((start, self.steps.len() as u32));
        }
        self.by.clear();
        self.by.extend(0..self.slots.len() as u32);
        let (steps, spans) = (&self.steps, &self.spans);
        let path = |at: u32| {
            let (start, end) = spans[at as usize];
            &steps[start as usize..end as usize]
        };
        self.by.sort_unstable_by(|a, b| {
            let (a, b) = (path(*a), path(*b));
            let steps =
                a.iter().zip(b).map(|(a, b)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
            steps.fold(std::cmp::Ordering::Equal, std::cmp::Ordering::then).then(a.len().cmp(&b.len()))
        });
        let most = self.slots.last().map_or(0, |slot| *slot as usize + 1);
        self.rank.clear();
        self.rank.resize(most, 0);
        for (rank, at) in self.by.iter().enumerate() {
            self.rank[self.slots[*at as usize] as usize] = rank as u32;
        }
    }

    /// Puts each thing's rank in place of its depth and slot in `sorted` (layer, depth,
    /// slot, the order made, the quad, its clip): `ordered` is `Order`, `mask` is `Mask`,
    /// `depth` the depth `YSort` gives a thing.
    pub(crate) fn rank(
        &mut self,
        world: &World,
        (ordered, mask): (ComponentId, ComponentId),
        sorted: &mut [(i32, f32, u32, u32, Quad, u32)],
        depth: impl Fn(Entity) -> f32,
    ) {
        const DECLARED: &str = "Renderer::new declared this field with this type";
        let ats = world.column_i32(ordered, "at").expect(DECLARED);
        let groups = world.column_bool(ordered, "group").expect(DECLARED);
        let step = |entity: Entity| (world.row(entity, ordered).map_or(0, |row| ats.at(row)), depth(entity));
        // A mask gathers what is under it, as a group (`masked.rs`).
        let group = |entity: Entity| {
            world.row(entity, ordered).is_some_and(|row| groups.at(row)) || world.row(entity, mask).is_some()
        };
        self.work(world, sorted.iter().map(|entry| entry.2), step, group);
        for entry in sorted.iter_mut() {
            (entry.1, entry.2) = (f32::NEG_INFINITY, self.of(entry.2));
        }
    }

    /// Puts each thing's slot back in place of its rank in `sorted`, as [`Ranks::rank`]
    /// left it, once it is in drawing order.
    pub(crate) fn unrank(&self, sorted: &mut [(i32, f32, u32, u32, Quad, u32)]) {
        for entry in sorted.iter_mut() {
            entry.2 = self.slots[self.by[entry.2 as usize] as usize];
        }
    }

    /// The rank of the thing in `slot`, one of those ranked.
    fn of(&self, slot: u32) -> u32 {
        self.rank[slot as usize]
    }
}
