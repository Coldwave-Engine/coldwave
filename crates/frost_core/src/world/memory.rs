//! The world's columns as one buffer, for a host whose code takes addresses into one
//! memory: Fusion's machine code (`frost_script`'s `fusion_room.rs`;
//! docs/design/world-arena.md). The buffer is the arena, from its first aligned byte: a
//! head the host asks for, which is the host's own and no part of the world (a copy, a
//! moment and the checksum leave it out), then every column of numbers of every part.
//!
//! What such a host owes the world is what [`World::take_columns`] and
//! [`crate::RowsMut`] do for every other writer: bytes written into a column here are
//! marked nowhere, so the host takes the columns its code may have written once the code
//! has returned. Its code can write any byte of the buffer and no byte outside it; it is
//! trusted as far as a script is, to write the columns it was handed.
use super::{ComponentId, World};

impl World {
    /// Makes the head of [`World::memory`] at least `bytes` large. What it held is not
    /// kept, and every column's place may be another after it.
    pub fn head(&mut self, bytes: usize) {
        self.arena.head(bytes);
    }

    /// The head and every column of numbers, as one buffer that starts on a 16-byte
    /// boundary.
    pub fn memory(&self) -> &[u8] {
        self.arena.memory()
    }

    /// [`World::memory`], to write: see the top of this file for what the writer owes.
    pub fn memory_mut(&mut self) -> &mut [u8] {
        self.arena.memory_mut()
    }

    /// Where the rows of a column of numbers start in [`World::memory`], on a 16-byte
    /// boundary, until the next call that changes which things have a part or asks for
    /// a larger head: the column of the component's field `field`, by its place among the
    /// schema's fields. `None` for text and for a place past the last field.
    pub fn placed(&self, component: ComponentId, field: usize) -> Option<usize> {
        let (_, at, _) = self.stores[component.0 as usize].place(field)?;
        Some(self.arena.first() + at)
    }

    /// Writes a component's three lists into [`World::memory`], each a row of four bytes
    /// a number, least first, at the place given for it (none: not written):
    /// [`World::slots`], [`World::rows_by_slot`] and [`World::uses`]. Panics when one
    /// does not fit there.
    pub fn lists_into_memory(&mut self, component: ComponentId, places: [Option<usize>; 3]) {
        let store = &self.stores[component.0 as usize];
        let memory = self.arena.memory_mut();
        for (list, at) in [&store.rows, &store.row_of, &self.generations].into_iter().zip(places) {
            let Some(at) = at else { continue };
            for (to, from) in memory[at..at + list.len() * 4].as_chunks_mut::<4>().0.iter_mut().zip(list) {
                *to = from.to_le_bytes();
            }
        }
    }

    /// What the host that last wrote the head said of it with [`World::mark_head`], and 0
    /// for a head made since (a larger one, a copy's, a packed world's): how a host that
    /// left something in the head knows it is still there.
    pub fn head_mark(&self) -> u64 {
        self.arena.marked()
    }

    /// Marks the head: see [`World::head_mark`].
    pub fn mark_head(&mut self, mark: u64) {
        self.arena.mark(mark);
    }

    /// Says that a host's code is running over [`World::memory`], or no longer is. While
    /// it is, a call that would move a column (one that gives a part more rows than it
    /// has room for, or asks for a larger head) panics instead of moving it.
    pub fn hold_memory(&mut self, held: bool) {
        self.arena.hold(held);
    }
}

#[cfg(test)]
mod tests {
    use crate::{Schema, Value, World};

    #[test]
    fn a_column_is_where_placed_says_and_a_copy_or_a_checksum_knows_no_head() {
        let mut world = World::new();
        let part = world
            .declare(Schema::new("P").field("x", Value::F32(0.0)).field("n", Value::Str(String::new())))
            .unwrap();
        let things: Vec<_> = (0..5).map(|_| world.spawn()).collect();
        for (at, thing) in things.iter().enumerate() {
            world.insert(*thing, part).unwrap();
            world.set(*thing, part, "x", Value::F32(at as f32)).unwrap();
        }
        let (sum, plain) = (world.checksum(), world.clone());
        world.head(1000);
        let x = world.placed(part, 0).unwrap();
        assert!(
            x >= 1000
                && x.is_multiple_of(16)
                && world.placed(part, 1).is_none()
                && world.placed(part, 2).is_none()
        );
        assert_eq!(world.memory()[x + 8..x + 12], 2.0_f32.to_le_bytes());
        // The lists, where asked; a write into the buffer is the column's row.
        world.lists_into_memory(part, [Some(0), None, Some(64)]);
        assert_eq!(world.memory()[..4], world.slots(part)[0].to_le_bytes());
        assert_eq!(world.memory()[64..68], world.uses()[0].to_le_bytes());
        assert_eq!((world.checksum(), world.clone().memory().len()), (sum, plain.memory().len()));
        world.memory_mut()[x + 8..x + 12].copy_from_slice(&7.5_f32.to_le_bytes());
        assert_eq!(world.get(things[2], part, "x").unwrap(), Value::F32(7.5));
        // Held, a part cannot outgrow its room; let go, it can, and the rows are kept.
        world.hold_memory(true);
        let mut held = world.clone();
        held.hold_memory(true);
        let grew = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            for _ in 0..100 {
                let thing = held.spawn();
                held.insert(thing, part).unwrap();
            }
        }));
        assert!(grew.is_err());
        world.hold_memory(false);
        for _ in 0..100 {
            let thing = world.spawn();
            world.insert(thing, part).unwrap();
        }
        assert_eq!(world.get(things[2], part, "x").unwrap(), Value::F32(7.5));
    }
}
