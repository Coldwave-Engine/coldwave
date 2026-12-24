//! Numbers a program's own pictures are drawn with in place of the world's. Players whose
//! windows have other shapes play one world, whose interface stands in one frame; each
//! program draws its nodes at its own screen's edges ([`World::drawn_elsewhere`]) and the
//! world never hears of it.
//!
//! What is moved so stands still from picture to picture, and only a change of it is a write
//! as the renderer and the interface read writes ([`World::written_since`], the versions):
//! the same numbers again are put there and back in silence, and what was kept of their rows
//! holds.

use super::{next_version, Handle, RowsMut, World};
use crate::schema::FieldType;
use crate::Entity;

/// How far from what the world holds a program's pictures draw some of its numbers.
#[derive(Clone, Debug, Default)]
pub struct Elsewhere {
    moved: Vec<(Entity, Handle, f32)>,
    /// Those being gathered, till [`Elsewhere::done`].
    next: Vec<(Entity, Handle, f32)>,
    /// Those drawn before and no longer, whose rows the next picture reads again.
    stale: Vec<(Entity, Handle, f32)>,
    changed: bool,
    back: Vec<f32>,
}

impl Elsewhere {
    /// Draws a field of 32-bit numbers `by` further than it is, between two steps too.
    pub fn shift(&mut self, entity: Entity, field: Handle, by: f32) {
        self.next.push((entity, field, by));
    }

    /// What was shifted since the last call is what is drawn elsewhere from now on.
    pub fn done(&mut self) {
        if self.next != self.moved {
            self.stale.append(&mut self.moved);
            std::mem::swap(&mut self.moved, &mut self.next);
            self.changed = true;
        }
        self.next.clear();
    }
}

impl World {
    /// Lends the world to `draw` with the numbers of `elsewhere` in it, then puts each back
    /// as it was: nothing a step or a checksum sees.
    pub fn drawn_elsewhere<R>(&mut self, elsewhere: &mut Elsewhere, draw: impl FnOnce(&mut World) -> R) -> R {
        let Elsewhere { moved, stale, changed, back, .. } = elsewhere;
        if std::mem::take(changed) {
            for (entity, field, _) in moved.iter().chain(stale.iter()) {
                self.touched(*entity, *field);
            }
            stale.clear();
        }
        back.clear();
        for &(entity, field, by) in moved.iter() {
            back.push(self.swapped(entity, field, |held| held + by));
        }
        let drawn = draw(self);
        for (&(entity, field, _), &held) in moved.iter().zip(back.iter()) {
            self.swapped(entity, field, |_| held);
        }
        drawn
    }

    /// The next picture is of the world as it is, after one of what is `elsewhere`: its rows
    /// are read again then, and again when they are next drawn elsewhere.
    pub fn in_place(&mut self, elsewhere: &mut Elsewhere) {
        for (entity, field, _) in &elsewhere.moved {
            self.touched(*entity, *field);
        }
        elsewhere.changed |= !elsewhere.moved.is_empty();
    }

    /// Writes a number, not as a write is seen: what it held, 0 where there is none.
    fn swapped(&mut self, entity: Entity, field: Handle, to: impl FnOnce(f32) -> f32) -> f32 {
        let Some(row) = self.row(entity, field.component) else { return 0.0 };
        let store = &mut self.stores[field.component.0 as usize];
        let column = store.numbers_mut(&mut self.arena, field.column as usize, FieldType::F32);
        let Some(mut values) = column.map(RowsMut::<f32>::new) else { return 0.0 };
        let held = values.at(row);
        values.set(row, to(held));
        held
    }

    /// Marks a number as written, so that what draws reads it again.
    fn touched(&mut self, entity: Entity, field: Handle) {
        let Some(row) = self.row(entity, field.component) else { return };
        let version = next_version();
        let store = &mut self.stores[field.component.0 as usize];
        store.versions[field.column as usize] = version;
        store.stamps[row] = version;
        store.writes.push(version, store.rows[row]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Moment, Schema, Value};

    #[test]
    fn what_is_drawn_elsewhere_is_put_back_and_is_a_write_only_when_it_changes() {
        let mut world = World::new();
        let place = world.declare(Schema::new("Transform").field("x", Value::F32(0.0))).unwrap();
        let [one, other] = [(); 2].map(|()| {
            let thing = world.spawn();
            world.insert(thing, place).unwrap();
            thing
        });
        let x = world.field(place, "x").unwrap();
        let read = |world: &World| [one, other].map(|thing| world.value(thing, x));
        let numbers = |held: [f32; 2]| held.map(|n| Some(Value::F32(n)));
        let mut before = Moment::default();
        world.moment(&mut before);
        world.set(one, place, "x", Value::F32(10.0)).unwrap();
        let (sum, mut elsewhere) = (world.checksum(), Elsewhere::default());
        elsewhere.shift(one, x, 100.0);
        elsewhere.done();

        // Further than where it is between two steps, and every bit back.
        let mark = world.mark();
        let drawn = world.drawn_between(&mut before, 0.5, |world| {
            world.drawn_elsewhere(&mut elsewhere, |world| read(world))
        });
        assert_eq!(drawn, numbers([105.0, 0.0]));
        assert_eq!((world.checksum(), read(&world)), (sum, numbers([10.0, 0.0])));
        assert_eq!(world.written_since(place, mark).collect::<Vec<_>>(), [one]);

        // The same gathered again is no write.
        let mark = world.mark();
        elsewhere.shift(one, x, 100.0);
        elsewhere.done();
        let draw = |world: &mut World, elsewhere: &mut Elsewhere| {
            world.drawn_elsewhere(elsewhere, |world| read(world))
        };
        assert_eq!(draw(&mut world, &mut elsewhere), numbers([110.0, 0.0]));
        assert_eq!(world.written_since(place, mark).count(), 0);

        // A picture of the world as it is between two of them: each reads the row anew.
        for _ in 0..2 {
            let mark = world.mark();
            world.in_place(&mut elsewhere);
            assert_eq!(world.written_since(place, mark).collect::<Vec<_>>(), [one]);
            let mark = world.mark();
            assert_eq!(draw(&mut world, &mut elsewhere), numbers([110.0, 0.0]));
            assert_eq!(world.written_since(place, mark).collect::<Vec<_>>(), [one]);
        }

        // Another thing in place of it, then none: the rows of both are read again.
        elsewhere.shift(other, x, 3.0);
        elsewhere.done();
        for (drawn, rows) in [([10.0, 3.0], 2), ([10.0, 0.0], 1)] {
            let mark = world.mark();
            assert_eq!(draw(&mut world, &mut elsewhere), numbers(drawn));
            assert_eq!(world.written_since(place, mark).count(), rows);
            elsewhere.done();
        }
        assert_eq!(world.checksum(), sum);

        // A thing gone since is passed over.
        elsewhere.shift(one, x, 3.0);
        elsewhere.done();
        world.despawn(one);
        assert_eq!(draw(&mut world, &mut elsewhere), [None, Some(Value::F32(0.0))]);
    }
}
