//! What scripts ask of the simulation: what a ray meets, what a box meets on its way,
//! and what touches a box.

use super::*;

impl Sim {
    /// The bits a question about solid things looks at: solids, platforms and movers.
    fn asked(mask: u32) -> Filter {
        let mask = u64::from(mask & 0xffff);
        Filter { category: u64::MAX, mask: mask | mask << PLATFORM | mask << MARKER }
    }

    /// The slot whose shapes a question passes over: the entity's, when it has a body.
    fn passed(&self, ignore: Option<Entity>) -> Option<u32> {
        let ignore = ignore?;
        let record = self.slots.get(ignore.index() as usize)?.as_ref()?;
        (record.entity == ignore).then_some(ignore.index())
    }

    pub(crate) fn ray(
        &self,
        from: (f32, f32),
        to: (f32, f32),
        mask: u32,
        ignore: Option<Entity>,
    ) -> Option<frost_core::RayHit> {
        let unit = self.settings.unit;
        let (from, to) = ((from.0 / unit, from.1 / unit), (to.0 / unit, to.1 / unit));
        let along = (to.0 - from.0, to.1 - from.1);
        if ![from.0, from.1, along.0, along.1].iter().all(|value| value.is_finite()) || along == (0.0, 0.0) {
            return None;
        }
        let met = self.space.ray(from, along, Self::asked(mask), self.passed(ignore))?;
        Some(frost_core::RayHit {
            entity: self.entity(met.tag)?,
            x: met.x * unit,
            y: met.y * unit,
            nx: met.nx,
            ny: met.ny,
            fraction: met.fraction,
        })
    }

    pub(crate) fn cast(
        &self,
        centre: (f32, f32),
        size: (f32, f32),
        along: (f32, f32),
        mask: u32,
        ignore: Option<Entity>,
    ) -> Option<frost_core::RayHit> {
        let unit = self.settings.unit;
        let numbers = [centre.0, centre.1, size.0 / 2.0, size.1 / 2.0, along.0, along.1].map(|n| n / unit);
        let [x, y, hw, hh, dx, dy] = numbers;
        if !numbers.iter().all(|value| value.is_finite()) || hw <= 0.0 || hh <= 0.0 || (dx, dy) == (0.0, 0.0)
        {
            return None;
        }
        let met = self.space.cast((x, y), (hw, hh), (dx, dy), Self::asked(mask), self.passed(ignore))?;
        Some(frost_core::RayHit {
            entity: self.entity(met.tag)?,
            x: met.x * unit,
            y: met.y * unit,
            nx: met.nx,
            ny: met.ny,
            fraction: met.fraction,
        })
    }

    pub(crate) fn overlap(
        &self,
        centre: (f32, f32),
        size: (f32, f32),
        mask: u32,
        ignore: Option<Entity>,
    ) -> Vec<Entity> {
        let unit = self.settings.unit;
        let half = (size.0 / unit / 2.0, size.1 / unit / 2.0);
        let centre = (centre.0 / unit, centre.1 / unit);
        if ![centre.0, centre.1, half.0, half.1].iter().all(|value| value.is_finite())
            || half.0 <= 0.0
            || half.1 <= 0.0
        {
            return Vec::new();
        }
        let mut slots: Vec<u32> = self
            .space
            .overlap(centre, half, Self::asked(mask))
            .into_iter()
            .map(|tag| tag & !ONE_WAY)
            .collect();
        slots.sort_unstable();
        slots.dedup();
        slots
            .into_iter()
            .filter_map(|slot| self.entity(slot))
            .filter(|found| Some(*found) != ignore)
            .collect()
    }
}
