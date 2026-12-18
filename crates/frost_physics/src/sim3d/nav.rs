//! What stands still, as the navigation bakes its tiles from it: every solid collider of
//! a static body (or of no body at all), where Jolt holds it now. Sensors are in nobody's
//! way; what moves is not in the mesh.

use super::read::Role;
use super::Sim;
use crate::jolt::Form;
use crate::nav::deep::{Grounds, Solid};

impl Sim {
    /// Each thing that stands still with its entity's slot, in the order of the slots,
    /// in world units.
    pub(crate) fn standing(&self) -> Vec<(usize, Solid)> {
        let unit = self.settings.unit;
        let mut standing = Vec::new();
        for (slot, record) in self.slots.iter().enumerate() {
            let Some(record) = record else { continue };
            if record.made.role != Role::Static || record.made.stuff.sensor {
                continue;
            }
            let form = match record.made.form {
                Form::Box(half) => Form::Box(half.map(|metres| metres * unit)),
                Form::Sphere(radius) => Form::Sphere(radius * unit),
                Form::Capsule(radius, half) => Form::Capsule(radius * unit, half * unit),
                Form::Cylinder(radius, half) => Form::Cylinder(radius * unit, half * unit),
                Form::Ground(at) => Form::Ground(at),
                Form::Mesh(key, scale) => Form::Mesh(key, scale),
                Form::Hull(key, scale) => Form::Hull(key, scale),
            };
            let now = self.space.motion(record.number);
            standing.push((slot, Solid { form, at: now.at.map(|metres| metres * unit), turn: now.turn }));
        }
        standing
    }

    /// The grounds a standing [`Form::Ground`] names, and the models a [`Form::Mesh`] or
    /// a [`Form::Hull`] does.
    pub(crate) fn grounds(&self) -> Grounds<'_> {
        (&self.space.grounds, self.settings.unit, &self.space.models)
    }
}
