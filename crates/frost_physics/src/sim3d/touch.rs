//! What began and stopped touching in a step, as the four events the 2D simulation sends
//! (`contact`, `contact_end`, `sensor_enter`, `sensor_exit`), each pair once, in a fixed
//! order.
//!
//! Jolt tells of every pair of bodies it found touching in a step, new or still touching,
//! but only where one of the two moves: two bodies that both sleep are not looked at, and
//! Jolt lets their contact go. So the pairs touching after a step are those Jolt found in
//! it and those touching before whose two bodies both sleep now, which lie as they lay.
//! A pair touching now that was not is a beginning; one that was and is not, an end.

use frost_core::{Entity, World};

use super::read::Role;
use super::{Record, Sim};

impl Sim {
    /// The record of body `number`, if it has one.
    fn record(&self, number: u32) -> Option<&Record> {
        let slot = *self.owners.get(number as usize)?;
        self.slots.get(slot as usize)?.as_ref().filter(|record| record.number == number)
    }

    /// What the meeting of two bodies is told as: which of the four events it begins
    /// with (its end is the next), then its two entities. A contact names the two in the
    /// order of their slots, a sensor itself first. Nothing for two sensors, nothing for a
    /// sensor and something that never moves unless the sensor senses everything, and no
    /// contact for a mover, as in 2D (a sensor sees it).
    fn told(one: &Record, other: &Record) -> Option<(u8, Entity, Entity)> {
        let sensor = |record: &Record| record.made.stuff.sensor;
        let mover = |record: &Record| record.made.role == Role::Mover;
        match (sensor(one), sensor(other)) {
            (true, true) => None,
            (false, false) if mover(one) || mover(other) => None,
            (false, false) if one.entity.index() < other.entity.index() => {
                Some((0, one.entity, other.entity))
            }
            (false, false) => Some((0, other.entity, one.entity)),
            (true, false) | (false, true) => {
                let (sensor, visitor) = if sensor(one) { (one, other) } else { (other, one) };
                let told = visitor.made.role != Role::Static || sensor.made.stuff.senses_all;
                told.then_some((2, sensor.entity, visitor.entity))
            }
        }
    }

    /// Ends everything `record`'s body touches: it is being removed.
    pub(super) fn part(&mut self, record: &Record) {
        let number = record.number;
        let mut kept = Vec::with_capacity(self.touching.len());
        for &(a, b) in &self.touching {
            if a != number && b != number {
                kept.push((a, b));
                continue;
            }
            let other = if a == number { b } else { a };
            if let Some((which, first, second)) =
                self.record(other).and_then(|other| Self::told(record, other))
            {
                self.waiting.push((which + 1, first, second));
            }
        }
        self.touching = kept;
    }

    /// Finds what began and stopped touching in the step just run and sends it.
    pub(super) fn send_events(&mut self, world: &mut World) {
        let mut now = std::mem::take(&mut self.pairs);
        self.space.touched(&mut now);
        let asleep = |number: u32| self.space.holds(number) && !self.space.is_awake(number);
        now.extend(self.touching.iter().copied().filter(|&(a, b)| asleep(a) && asleep(b)));
        now.sort_unstable();
        now.dedup();
        // Both lists are sorted: walk them side by side.
        let (mut i, mut j) = (0, 0);
        while i < now.len() || j < self.touching.len() {
            let (pair, began) = match (now.get(i), self.touching.get(j)) {
                (Some(new), Some(old)) if new == old => {
                    (i, j) = (i + 1, j + 1);
                    continue;
                }
                (Some(new), Some(old)) if new < old => {
                    i += 1;
                    (*new, true)
                }
                (Some(new), None) => {
                    i += 1;
                    (*new, true)
                }
                (_, Some(old)) => {
                    j += 1;
                    (*old, false)
                }
                (None, None) => break,
            };
            let told = self.record(pair.0).zip(self.record(pair.1)).and_then(|(a, b)| Self::told(a, b));
            if let Some((which, first, second)) = told {
                self.waiting.push((if began { which } else { which + 1 }, first, second));
            }
        }
        self.pairs = std::mem::replace(&mut self.touching, now);
        self.waiting.sort_unstable_by_key(|&(which, a, b)| (which, a.index(), b.index()));
        let ids =
            [self.events.contact, self.events.contact_end, self.events.sensor_enter, self.events.sensor_exit];
        for (which, a, b) in self.waiting.drain(..) {
            world.send_between(ids[usize::from(which)], a, b);
        }
    }
}
