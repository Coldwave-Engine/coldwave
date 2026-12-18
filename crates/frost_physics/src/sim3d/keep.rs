//! The 3D simulation kept and put back: what a snapshot of a game holds of its physics.
//!
//! The world's components say where every body is and how it moves, and that is not all
//! of it: Jolt remembers which contacts it has warmed up, which bodies sleep and how long
//! each has lain still, and the next step depends on each. So a snapshot keeps Jolt's
//! own saved state beside this crate's bookkeeping. Jolt puts a state back only into a
//! space with the same bodies, so putting back first makes this space's bodies those of
//! the snapshot, by number and by what each is made of, whatever this space held: the
//! space it was taken from, a later moment of it, or another game loaded from the same
//! files. Then the game goes on with the very bits it went on with the first time.

use frost_core::Entity;

use super::joints::{Joints, Link};
use super::read::{Made, Role};
use super::vehicles::Vehicles;
use super::{Record, Sim};
use crate::jolt::CAR;
use crate::jolt::{Car, Form, Model, Motion, Stuff, MOST_BODIES};

/// One moment of a [`Sim`]: see the top of this file.
#[derive(Clone, Debug)]
pub(crate) struct Kept {
    image: Vec<u8>,
    slots: Vec<Option<Record>>,
    free: Vec<u32>,
    next: u32,
    owners: Vec<u32>,
    touching: Vec<(u32, u32)>,
    waiting: Vec<(u8, Entity, Entity)>,
    joints: Joints,
    vehicles: Vehicles,
    /// The length of the step before it, which a joint's impulses are read over.
    dt: f32,
    /// The joint numbers, and the vehicle numbers with `CAR` added, in the order Jolt
    /// kept its constraints, which its state follows.
    order: Vec<u32>,
    warnings: Vec<String>,
    /// The models of scripts' meshes its bodies are made of, which the space may have let
    /// go of by the time it is put back (`models.rs`).
    models: Vec<std::sync::Arc<crate::jolt::Model>>,
}

impl Kept {
    /// About how many bytes it takes to keep.
    pub(crate) fn bytes(&self) -> usize {
        self.image.len()
            + self.slots.len() * size_of::<Option<Record>>()
            + (self.free.len() + self.owners.len()) * 4
            + self.touching.len() * 8
    }
}

impl Sim {
    /// The simulation as it stands between two steps.
    pub(crate) fn keep(&self) -> Kept {
        Kept {
            image: self.space.image(),
            slots: self.slots.clone(),
            free: self.free.clone(),
            next: self.next,
            owners: self.owners.clone(),
            touching: self.touching.clone(),
            waiting: self.waiting.clone(),
            joints: self.joints.clone(),
            vehicles: self.vehicles.clone(),
            dt: self.dt,
            order: self.space.order().to_vec(),
            warnings: self.warnings.clone(),
            models: self.built_models(),
        }
    }

    /// Makes the simulation what it was when `kept` was taken: see the top of this file.
    /// The world's components must be put back to that moment too: this crate reads them
    /// again in the next step, and they are what it compares its bodies with.
    pub(crate) fn put_back(&mut self, kept: &Kept) {
        let put = self.try_put_back(kept);
        assert!(put.is_ok(), "E1115: {}", put.err().unwrap_or_default());
    }

    /// [`Sim::put_back`] of a moment that may not be one this program took (bytes from
    /// another machine): a body, joint or vehicle that cannot be made again, or a state
    /// Jolt refuses, is an error and not a panic. After an error the simulation is no
    /// longer whole: the caller drops it.
    pub(crate) fn try_put_back(&mut self, kept: &Kept) -> Result<(), String> {
        let numbered = kept.slots.iter().flatten().all(|record| record.number < MOST_BODIES);
        if !numbered {
            return Err(format!("a snapshot's body is numbered past the {MOST_BODIES} Jolt has room for"));
        }
        // Every joint and vehicle goes first: one holds its bodies, and Jolt's state wants
        // the snapshot's in the snapshot's order.
        for number in self.space.order().to_vec() {
            match number & CAR {
                0 => self.space.unjoin(number),
                _ => self.space.scrap(number & !CAR),
            }
        }
        self.take_models(&kept.models);
        // Bodies this space has that the snapshot has not, or has otherwise, go.
        let wanted = |record: &Record| {
            kept.slots
                .iter()
                .flatten()
                .any(|other| other.number == record.number && other.made == record.made)
        };
        for record in self.slots.iter().flatten() {
            if !wanted(record) {
                self.space.destroy(record.number);
            }
        }
        // Then those the snapshot has that this space has not are made, anywhere: Jolt's
        // state puts each where it was.
        for record in kept.slots.iter().flatten() {
            if !self.space.holds(record.number) {
                let tag = u64::from(record.entity.index());
                if !self.make(record.number, tag, &record.made, &record.seen) {
                    return Err(format!("a snapshot's body {} could not be made again", record.number));
                }
            }
        }
        for &number in &kept.order {
            if number & CAR != 0 {
                // A car is made of numbers in its body's own frame: the same car again.
                let car = number & !CAR;
                let made =
                    kept.vehicles.by_number(car).is_some_and(|(body, of)| self.space.build(car, body, of));
                if !made {
                    return Err(format!("a snapshot's vehicle {car} could not be made again"));
                }
                continue;
            }
            let held = kept.joints.by_number(number);
            let made = held.is_some_and(|held| {
                let (to, from) = held.bodies;
                let made = self.space.rejoin(number, to, from, &held.frames, held.link.collide);
                if made {
                    // Jolt's state, put back below, holds a motor's speed and target but
                    // not its strength or its spring, which a script may have set since
                    // (`power`, `spring`, `damping`): the snapshot's link has them.
                    self.space.drive(number, &super::joints::motor_of(&held.link));
                }
                made
            });
            if !made {
                return Err(format!("a snapshot's joint {number} could not be made again"));
            }
        }
        self.joints.clone_from(&kept.joints);
        self.vehicles.clone_from(&kept.vehicles);
        self.dt = kept.dt;
        self.warnings.clone_from(&kept.warnings);
        self.slots.clone_from(&kept.slots);
        self.free.clone_from(&kept.free);
        self.next = kept.next;
        self.owners.clone_from(&kept.owners);
        self.touching.clone_from(&kept.touching);
        self.waiting.clone_from(&kept.waiting);
        if !self.space.put_back(&kept.image) {
            return Err("a snapshot's bodies are not those of Jolt's state kept with them".to_owned());
        }
        self.vehicles.drive_again(&mut self.space);
        // What the world says was last agreed with the bodies is the snapshot's world.
        self.synced = None;
        Ok(())
    }
}

// The byte form of a moment of the simulation, for a moment sent to a player who joins
// late: Jolt's state as it is, and this crate's records beside it.

frost_core::bytes_struct!(Motion { at, turn, speed, spin });
frost_core::bytes_struct!(Stuff {
    friction,
    bounce,
    density,
    gravity,
    damping,
    fixed,
    bullet,
    sensor,
    senses_all,
    layer,
    mask
});
frost_core::bytes_struct!(Link { kind, numbers, limit, collide });
frost_core::bytes_struct!(Car { numbers, drive });
frost_core::bytes_struct!(Made { role, form, stuff, walker });
frost_core::bytes_struct!(Record { entity, number, made, wrote, seen, ground, fell });
frost_core::bytes_struct!(Kept {
    image,
    slots,
    free,
    next,
    owners,
    touching,
    waiting,
    joints,
    vehicles,
    dt,
    order,
    warnings,
    models
});
frost_core::bytes_struct!(Model { name, key, built, points, triangles });

impl frost_core::bytes::Bytes for Role {
    fn put(&self, w: &mut frost_core::bytes::Writer) {
        w.put(&(*self as u8));
    }
    fn take(r: &mut frost_core::bytes::Reader<'_>) -> Result<Self, frost_core::bytes::BytesError> {
        Ok(match r.take::<u8>()? {
            0 => Role::Static,
            1 => Role::Kinematic,
            2 => Role::Dynamic,
            3 => Role::Mover,
            n => return Err(frost_core::bytes::BytesError(format!("{n} is no kind of body"))),
        })
    }
}

impl frost_core::bytes::Bytes for Form {
    fn put(&self, w: &mut frost_core::bytes::Writer) {
        match *self {
            Form::Box(half) => {
                w.put(&0_u8);
                w.put(&half);
            }
            Form::Sphere(radius) => {
                w.put(&1_u8);
                w.put(&radius);
            }
            Form::Capsule(radius, half) => {
                w.put(&2_u8);
                w.put(&(radius, half));
            }
            Form::Cylinder(radius, half) => {
                w.put(&3_u8);
                w.put(&(radius, half));
            }
            Form::Ground(at) => {
                w.put(&4_u8);
                w.put(&at);
            }
            Form::Mesh(key, scale) => {
                w.put(&5_u8);
                w.put(&(key, scale));
            }
            Form::Hull(key, scale) => {
                w.put(&6_u8);
                w.put(&(key, scale));
            }
        }
    }
    fn take(r: &mut frost_core::bytes::Reader<'_>) -> Result<Self, frost_core::bytes::BytesError> {
        Ok(match r.take::<u8>()? {
            0 => Form::Box(r.take()?),
            1 => Form::Sphere(r.take()?),
            2 => {
                let (radius, half) = r.take()?;
                Form::Capsule(radius, half)
            }
            3 => {
                let (radius, half) = r.take()?;
                Form::Cylinder(radius, half)
            }
            4 => Form::Ground(r.take()?),
            5 => {
                let (key, scale) = r.take()?;
                Form::Mesh(key, scale)
            }
            6 => {
                let (key, scale) = r.take()?;
                Form::Hull(key, scale)
            }
            n => return Err(frost_core::bytes::BytesError(format!("{n} is no shape"))),
        })
    }
}
