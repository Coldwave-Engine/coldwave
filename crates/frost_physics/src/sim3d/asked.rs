//! What scripts ask of the 3D simulation between steps: what a ray and a box, a ball or
//! a capsule moved meet, and what touches one of those. Of two met at the same fraction, the body of the lower number:
//! Jolt's own order of finding them is not kept by a snapshot.

use frost_core::{Entity, Probe3d, RayHit3d};

use super::Sim;
use crate::jolt::Probe;

/// The shape a question asks about, in metres, from its world units as a `Collider` of that
/// shape reads them: None when a size is not a number above 0.
fn probe((shape, size): (Probe3d, [f32; 3]), unit: f32) -> Option<Probe> {
    let [w, h, d] = size.map(|n| n / unit);
    let fine = |n: f32| n.is_finite() && n > 0.0;
    match shape {
        Probe3d::Box => [w, h, d].into_iter().all(fine).then_some(Probe::Box([w / 2.0, h / 2.0, d / 2.0])),
        Probe3d::Sphere => fine(w).then_some(Probe::Sphere(w / 2.0)),
        // As a collider: as tall as it is wide or less, a capsule is a ball.
        Probe3d::Capsule if !(fine(w) && fine(h)) => None,
        Probe3d::Capsule if h <= w => Some(Probe::Sphere(w / 2.0)),
        Probe3d::Capsule => Some(Probe::Capsule(w / 2.0, (h - w) / 2.0)),
    }
}

impl Sim {
    /// The first solid collider on the line from `from` to `to` (world units) on a layer
    /// of `mask`, passing over `ignore`'s. Of two at the same fraction, the body of the
    /// lower number: Jolt's own order of finding them is not kept by a snapshot.
    pub(crate) fn ray(
        &self,
        from: [f32; 3],
        to: [f32; 3],
        mask: u32,
        ignore: Option<Entity>,
    ) -> Option<RayHit3d> {
        let unit = self.settings.unit;
        let (from, to) = (from.map(|side| side / unit), to.map(|side| side / unit));
        let along = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        if !from.iter().chain(&along).all(|side| side.is_finite()) || along == [0.0; 3] {
            return None;
        }
        let owner = |number: u32| self.owner(number, ignore);
        let hits = self.space.ray(from, along, (mask & 0xffff) as u16).into_iter();
        let met =
            hits.filter_map(|(number, fraction, normal)| Some((fraction, number, normal, owner(number)?)));
        let first = |a: &(f32, u32, _, _), b: &(f32, u32, _, _)| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
        let (fraction, _, normal, entity) = met.min_by(first)?;
        let at = [0, 1, 2].map(|side| (from[side] + along[side] * fraction) * unit);
        Some(RayHit3d { entity, at, normal, fraction })
    }

    /// The number of `ignore`'s body, which Jolt passes over itself in a shape's question: one
    /// asked from inside a thing (a walker's capsule where it stands) would otherwise have
    /// Jolt work out the deepest touch there is, with its own body, every time, for an answer
    /// that leaves it out. A ray meets it at once, for nothing. `u32::MAX` for no thing.
    fn skipped(&self, ignore: Option<Entity>) -> u32 {
        let record = ignore.and_then(|entity| {
            self.slots.get(entity.index() as usize)?.as_ref().filter(|record| record.entity == entity)
        });
        record.map_or(u32::MAX, |record| record.number)
    }

    /// The entity body `number` is, unless it is `ignore` (or has gone).
    fn owner(&self, number: u32, ignore: Option<Entity>) -> Option<Entity> {
        let slot = *self.owners.get(number as usize)?;
        let record = self.slots.get(slot as usize)?.as_ref()?;
        (Some(record.entity) != ignore).then_some(record.entity)
    }

    /// The first solid collider the unturned shape centred on `centre`, `size` across as a
    /// collider of that shape reads it, meets when moved by `along` (world units), on a layer
    /// of `mask`, passing over `ignore`'s.
    pub(crate) fn cast(
        &self,
        shape: (Probe3d, [f32; 3]),
        centre: [f32; 3],
        along: [f32; 3],
        mask: u32,
        ignore: Option<Entity>,
    ) -> Option<RayHit3d> {
        let unit = self.settings.unit;
        let (centre, along) = (centre.map(|n| n / unit), along.map(|n| n / unit));
        let probe = probe(shape, unit)?;
        if !centre.iter().chain(&along).all(|n| n.is_finite()) || along == [0.0; 3] {
            return None;
        }
        let hits =
            self.space.cast(probe, centre, along, (mask & 0xffff) as u16, self.skipped(ignore)).into_iter();
        let met = hits.filter_map(|(number, fraction, at, normal)| {
            Some((fraction, number, at, normal, self.owner(number, ignore)?))
        });
        let first =
            |a: &(f32, u32, _, _, _), b: &(f32, u32, _, _, _)| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
        let (fraction, _, at, normal, entity) = met.min_by(first)?;
        Some(RayHit3d { entity, at: at.map(|n| n * unit), normal, fraction })
    }

    /// The mass of `entity`'s dynamic body, in world units: its centre, and its inverse
    /// inertia for turning speeds in radians a second from pushes in world units.
    pub(crate) fn mass(&self, entity: Entity) -> Option<frost_core::Mass3d> {
        let record = self.slots.get(entity.index() as usize)?.as_ref()?;
        if record.entity != entity {
            return None;
        }
        let unit = self.settings.unit;
        let (mass, centre, turning) = self.space.mass(record.number)?;
        // A push of mass times world units is one of mass times metres times `unit`, and
        // its arm in world units is `unit` metres: both divided out.
        Some(frost_core::Mass3d {
            mass,
            at: centre.map(|n| n * unit),
            turning: turning.map(|n| n / (unit * unit)),
        })
    }

    /// The entities with a solid collider on a layer of `mask` touching the unturned shape
    /// centred on `centre`, `size` across as for [`Sim::cast`], but `ignore`, each once, in
    /// the order of their slots.
    pub(crate) fn overlap(
        &self,
        shape: (Probe3d, [f32; 3]),
        centre: [f32; 3],
        mask: u32,
        ignore: Option<Entity>,
    ) -> Vec<Entity> {
        let unit = self.settings.unit;
        let centre = centre.map(|n| n / unit);
        let Some(probe) = probe(shape, unit).filter(|_| centre.iter().all(|n| n.is_finite())) else {
            return Vec::new();
        };
        let hits = self.space.overlap(probe, centre, (mask & 0xffff) as u16, self.skipped(ignore));
        let mut found: Vec<Entity> =
            hits.into_iter().filter_map(|number| self.owner(number, ignore)).collect();
        found.sort_unstable_by_key(|entity| entity.index());
        found.dedup();
        found
    }
}
