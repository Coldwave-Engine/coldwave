//! Bounded write journals for sparse render invalidation. An old reader or a whole
//! column write falls back to row stamps; no reader can silently miss a write.
use super::{distrusted, ComponentId, Entity, World};

const KEPT: usize = 4096;

/// The last [`KEPT`] writes of a component, oldest first from `first` and round: a ring
/// in a plain list, so that keeping a write is a store and two counts.
#[derive(Clone, Debug, Default)]
pub(super) struct Writes {
    entries: Vec<(u64, u32)>,
    /// Where the oldest is, once the list is full.
    first: usize,
    lost: u64,
}

impl Writes {
    #[inline]
    pub(super) fn push(&mut self, version: u64, slot: u32) {
        if self.entries.len() < KEPT {
            self.entries.push((version, slot));
        } else {
            self.lost = std::mem::replace(&mut self.entries[self.first], (version, slot)).0;
            self.first = (self.first + 1) % KEPT;
        }
    }

    pub(super) fn reset(&mut self, version: u64) {
        self.entries.clear();
        self.first = 0;
        self.lost = version;
    }
}

impl World {
    /// Visits rows written since `mark`, without scanning unchanged rows when the
    /// writes still fit the bounded journal. Unlike [`Self::written_since`], order is
    /// unspecified and a row may appear more than once. Removed rows are omitted.
    /// Check [`Self::lineage`] and [`Self::lost_since`] as for `written_since`.
    pub fn visit_written_since(&self, component: ComponentId, mark: u64, mut visit: impl FnMut(Entity)) {
        let store = &self.stores[component.0 as usize];
        if distrusted() || mark < store.writes.lost {
            self.written_since(component, mark).for_each(visit);
            return;
        }
        // Versions rise from the oldest on, so in each half of the ring those after `mark`
        // are its end.
        let (new, old) = store.writes.entries.split_at(store.writes.first);
        for half in [old, new] {
            let first = half.partition_point(|(version, _)| *version <= mark);
            for &(_, slot) in &half[first..] {
                if store.row(slot).is_some() {
                    visit(Entity { index: slot, generation: self.generations[slot as usize] });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Schema, Value};

    #[test]
    fn sparse_bulk_removed_reused_and_overflowed_writes_match_row_stamps() {
        let mut world = World::new();
        let c = world.declare(Schema::new("Position").field("x", Value::F32(0.0))).unwrap();
        let entities: Vec<_> = (0..100)
            .map(|_| {
                let e = world.spawn();
                world.insert(e, c).unwrap();
                e
            })
            .collect();
        let mut mark = world.mark();
        for step in 0..6 {
            match step {
                0 => {
                    world.set(entities[50], c, "x", Value::F32(1.0)).unwrap();
                    world.set(entities[50], c, "x", Value::F32(2.0)).unwrap();
                }
                1 => {
                    world.column_f32_mut(c, "x").unwrap().set(9, 4.0);
                }
                2 => {
                    world.set(entities[50], c, "x", Value::F32(3.0)).unwrap();
                    world.despawn(entities[50]);
                    let e = world.spawn();
                    world.insert(e, c).unwrap();
                }
                3 => {
                    let field = world.field(c, "x").unwrap();
                    for i in 0..KEPT + 10 {
                        assert!(world.put(entities[i % 20], field, &Value::F32(i as f32)));
                    }
                }
                4 => {
                    world = world.clone();
                }
                _ => {}
            }
            let mut got = Vec::new();
            world.visit_written_since(c, mark, |e| got.push(e.index()));
            got.sort_unstable();
            got.dedup();
            let mut expected: Vec<_> = world.written_since(c, mark).map(Entity::index).collect();
            expected.sort_unstable();
            assert_eq!(got, expected, "step {step}");
            mark = world.mark();
        }
    }
}
