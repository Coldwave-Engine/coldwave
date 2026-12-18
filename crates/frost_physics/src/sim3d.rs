//! The 3D simulation: one Jolt space kept equal to the world's 3D physics components.
//!
//! Each step: bodies are made, changed and removed to match the components
//! ([`Sim::sync`]); Jolt steps; and where bodies ended up is written back into
//! `Transform` and `Body`; and what began and stopped touching
//! becomes events (`touch.rs`). Entities are always visited in the order of their slots,
//! so the same world makes the same bodies, with the same numbers, in the same order on
//! every machine.

use std::f32::consts::PI;

use frost_core::{Entity, Value, World};

use crate::error::PhysicsError;
use crate::jolt::{Form, Motion, Space};
use crate::read::{about, number};
use crate::sim::Events;
use crate::Settings3d;

mod asked;
mod joints;
mod keep;
mod models;
mod movers;
#[cfg(feature = "nav3d")]
mod nav;
pub(crate) mod read;
mod touch;
pub(crate) mod vehicles;
mod wires;

pub(crate) use joints::{Link, KINDS as JOINTS};
pub(crate) use keep::Kept;
pub(crate) use read::SHAPES;

use read::{Ids, Made, Role};

/// Degrees in a radian.
const DEGREES: f32 = 180.0 / PI;

/// Where the world's components say an entity is and how it moves, in world units and
/// degrees: the thirteen fields of [`read::Pose`], in its order.
type Pose = [f32; 13];

/// Compared by bits, so that a value that did not change is never seen as changed.
fn same(a: &[f32], b: &[f32]) -> bool {
    a.iter().map(|value| value.to_bits()).eq(b.iter().map(|value| value.to_bits()))
}

/// One entity's body.
#[derive(Clone, Debug)]
struct Record {
    entity: Entity,
    /// Its number in Jolt's table of bodies.
    number: u32,
    made: Made,
    /// What the components held when this crate last read or wrote them.
    wrote: Pose,
    /// What Jolt held when it was last read.
    seen: Motion,
    /// For a mover: the number of the body it stood on after its last walk, and how fast
    /// that went down in it (kept by a snapshot, as the next walk depends on it).
    ground: Option<u32>,
    fell: f32,
}

pub(crate) struct Sim {
    space: Space,
    settings: Settings3d,
    ids: Ids,
    /// Bodies by their entity's slot.
    slots: Vec<Option<Record>>,
    /// Body numbers given back, to be used again before a new one: the last first.
    free: Vec<u32>,
    /// The next body number never used.
    next: u32,
    /// Kept between steps so a step does not allocate it.
    visit: Vec<Entity>,
    /// The colliders that were under a parent at the last sync.
    under: Vec<Entity>,
    /// Which world the bodies were last made equal to, and when ([`World::lineage`],
    /// [`World::mark`]), as in the 2D simulation.
    synced: Option<(u64, u64)>,
    /// The entities the last sync found a mistake in.
    wrong: Vec<Entity>,
    /// [`World::meshes_written`] at the last sync, and whether a body was removed since the
    /// models of scripts' meshes were last let go of (`models.rs`).
    meshes_seen: u64,
    removed: bool,
    events: Events,
    /// The slot of the entity each body number belongs to, by number; `u32::MAX` for a
    /// number with no body.
    owners: Vec<u32>,
    /// The pairs of bodies touching after the last step, by number, the lower first, in
    /// order.
    touching: Vec<(u32, u32)>,
    /// Events waiting for the end of the step: which of the four, then the two entities.
    waiting: Vec<(u8, Entity, Entity)>,
    /// Kept between steps so a step does not allocate it.
    pairs: Vec<(u32, u32)>,
    joints: joints::Joints,
    vehicles: vehicles::Vehicles,
    /// The length of the last step, which a joint's impulses are read over (`joints.rs`).
    dt: f32,
    /// What the simulation did on its own that a game's author should know of, the
    /// latest sixteen: a joint removed with an end (`W1112`), one between two things that
    /// never move (`W1114`), a light body held between two heavy ones (`W1118`) and limits
    /// that do not hold how a joint was made (`W1119`).
    pub(crate) warnings: Vec<String>,
    /// Whether the world was given navigation ([`crate::Physics3d::set_navigation`]).
    #[cfg(feature = "nav3d")]
    pub(crate) paths: bool,
}

impl Sim {
    pub(crate) fn new(settings: Settings3d, ids: Ids, events: Events) -> Self {
        let gravity = settings.gravity.map(|pull| pull / settings.unit);
        Self {
            space: Space::new(gravity, settings.threads),
            settings,
            ids,
            slots: Vec::new(),
            free: Vec::new(),
            next: 0,
            visit: Vec::new(),
            under: Vec::new(),
            synced: None,
            wrong: Vec::new(),
            meshes_seen: 0,
            removed: false,
            events,
            owners: Vec::new(),
            touching: Vec::new(),
            waiting: Vec::new(),
            pairs: Vec::new(),
            joints: joints::Joints::default(),
            vehicles: vehicles::Vehicles::default(),
            dt: 0.0,
            warnings: Vec::new(),
            #[cfg(feature = "nav3d")]
            paths: false,
        }
    }

    /// How many joints the simulation holds now.
    pub(crate) fn joint_count(&self) -> usize {
        self.joints.len()
    }

    /// Every joint where it is now, in world units.
    pub(crate) fn joints(&self) -> Vec<crate::Joint3d> {
        self.joints.drawn(&self.space, self.settings.unit)
    }

    /// An entity's joint as the last step left it: see [`frost_core::JointState3d`].
    pub(crate) fn joint_state(&self, entity: Entity) -> Option<frost_core::JointState3d> {
        let (unit, steps) = (self.settings.unit, self.settings.substeps);
        self.joints.state(&self.space, entity, unit, (self.dt, steps))
    }

    fn warn(&mut self, line: String) {
        if self.warnings.len() == 16 {
            self.warnings.remove(0);
        }
        self.warnings.push(line);
    }

    /// Takes the `Joint` off every entity whose joint lost an end to a despawn, and says
    /// so once, as the 2D simulation does.
    fn orphans(&mut self, world: &mut World) {
        for entity in self.joints.orphaned(world, &mut self.space) {
            let _ = world.remove(entity, self.ids.joint);
            self.warn(format!(
                "W1112 {}: what its `Joint` joined was despawned, so the joint was removed with it. Remove the `Joint` yourself first to say that this is meant.",
                crate::read::called(world, entity)
            ));
        }
    }

    /// How many bodies the simulation holds now.
    pub(crate) fn bodies(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    /// How many bodies Jolt moves in its next step: those that do not sleep.
    pub(crate) fn awake(&self) -> usize {
        self.space.awake()
    }

    /// See [`crate::Physics3d::set_ground`]: kept in metres.
    pub(crate) fn set_ground(&mut self, name: &str, side: u32, size: [f32; 2], heights: &[f32]) {
        let unit = self.settings.unit;
        let cell = size.map(|across| across / unit / (side.max(2) - 1) as f32);
        let ground = (name.to_owned(), side, cell, heights.iter().map(|h| h / unit).collect());
        match self.space.grounds.iter_mut().find(|(known, ..)| known == name) {
            Some(kept) => *kept = ground,
            None => self.space.grounds.push(ground),
        }
    }

    /// Every collider where it is now, in world units.
    pub(crate) fn shapes(&self) -> Vec<crate::Shape3d> {
        let unit = self.settings.unit;
        let across = |metres: f32| 2.0 * metres * unit;
        let shape = |record: &Record| {
            let (shape, size) = match record.made.form {
                Form::Box([x, y, z]) => ("box", [across(x), across(y), across(z)]),
                Form::Sphere(radius) => ("sphere", [across(radius); 3]),
                Form::Capsule(radius, half) => {
                    ("capsule", [across(radius), across(half + radius), across(radius)])
                }
                Form::Cylinder(radius, half) => ("cylinder", [across(radius), across(half), across(radius)]),
                Form::Ground(at) => {
                    let (_, side, cell, _) = &self.space.grounds[at as usize];
                    let wide = |cell: f32| cell * (side - 1) as f32 * unit;
                    ("ground", [wide(cell[0]), 0.0, wide(cell[1])])
                }
                // A model's colliders are as large as the box round its corners.
                Form::Mesh(key, scale) | Form::Hull(key, scale) => {
                    let points = self.space.model(key).map_or(&[][..], |model| &model.points[..]);
                    let mut size = [0.0_f32; 3];
                    for side in 0..3 {
                        let along = points.iter().map(|corner| corner[side] * scale[side].abs() * unit);
                        let (low, high) =
                            along.fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), n| (l.min(n), h.max(n)));
                        size[side] = if high >= low { high - low } else { 0.0 };
                    }
                    (if matches!(record.made.form, Form::Mesh(..)) { "mesh" } else { "hull" }, size)
                }
            };
            let now = self.space.motion(record.number);
            crate::Shape3d {
                entity: record.entity,
                body: record.made.role.name(),
                shape,
                size,
                at: now.at.map(|metres| metres * unit),
                turn: now.turn,
                sensor: record.made.stuff.sensor,
            }
        };
        self.slots.iter().flatten().map(shape).collect()
    }

    /// What the components say of an entity. A collider with no `Body` and no `Mover`
    /// under a thing with a `Transform` stands where its parents put it and is turned as
    /// they turn it ([`World::place`]), where its mesh is drawn: its own `Transform` is
    /// its place under them. Its scale is read with its shape (`read::made`).
    fn pose(&self, world: &World, entity: Entity) -> Pose {
        let mut pose = self.ids.pose.0.map(|field| number(world, entity, field));
        if self.led(world, entity) {
            if let Some(place) = world.place(entity) {
                for (held, composed) in pose.iter_mut().zip(place.at.into_iter().chain(place.turn)) {
                    *held = composed as f32;
                }
            }
        }
        pose
    }

    /// Whether an entity is placed by what it is under, and not by the physics.
    fn led(&self, world: &World, entity: Entity) -> bool {
        let ids = &self.ids;
        let Some(parent) = world.component(frost_core::PARENT).filter(|parent| world.len(*parent) > 0) else {
            return false;
        };
        world.has(entity, parent)
            && !world.has(entity, ids.body)
            && !world.has(entity, ids.mover)
            && world.parents(entity).0.iter().any(|up| world.has(*up, ids.transform))
    }

    /// The pose in Jolt's terms: metres and radians.
    fn motion(&self, pose: &Pose) -> Motion {
        let unit = self.settings.unit;
        let [x, y, z, a, b, c, d, vx, vy, vz, sx, sy, sz] = *pose;
        Motion {
            at: [x / unit, y / unit, z / unit],
            turn: [a, b, c, d],
            speed: [vx / unit, vy / unit, vz / unit],
            spin: [sx / DEGREES, sy / DEGREES, sz / DEGREES],
        }
    }

    /// Removes a slot's body, gives its number back, and ends what it was touching.
    fn remove(&mut self, slot: usize) {
        let Some(record) = self.slots.get_mut(slot).and_then(Option::take) else { return };
        self.part(&record);
        let lost = self.space.destroy(record.number);
        self.joints.lost(&lost, &mut self.space);
        self.vehicles.lost(&lost, &mut self.space);
        self.owners[record.number as usize] = u32::MAX;
        self.free.push(record.number);
        self.removed = true;
    }

    /// Makes the bodies equal to the components: new ones made, changed ones made again
    /// or moved, and those whose entity or collider is gone removed. Every entity that
    /// can be given a body is; the first mistake found is returned.
    pub(crate) fn sync(&mut self, world: &World) -> Result<(), PhysicsError> {
        let ids = self.ids;
        let mut visit = std::mem::take(&mut self.visit);
        visit.clear();
        if self.written(world, &mut visit) {
            for slot in 0..self.slots.len() {
                let gone = self.slots[slot].as_ref().is_some_and(|record| {
                    !world.is_alive(record.entity) || !world.has(record.entity, ids.collider)
                });
                if gone {
                    self.remove(slot);
                }
            }
            visit.clear();
            visit.extend(world.entities(ids.collider));
        }
        // What is under a parent is looked at every time: the parent may have moved it. And
        // what was under one last time: it may have been taken from under it.
        let fits = |entity: &Entity| world.is_alive(*entity) && world.has(*entity, ids.collider);
        visit.extend(self.under.drain(..).filter(fits));
        // A collider made of a script's mesh is made again when the mesh is written.
        let meshes = world.meshes_written() != self.meshes_seen;
        if meshes {
            self.of_meshes(&mut visit);
            self.meshes_seen = world.meshes_written();
        }
        if let Some(parent) = world.component(frost_core::PARENT).filter(|parent| world.len(*parent) > 0) {
            self.under.extend(world.entities(parent).filter(fits));
            visit.extend(&self.under);
        }
        visit.sort_unstable_by_key(|entity| entity.index());
        visit.dedup();
        frost_profile::count("physics.synced", visit.len() as u64);
        self.wrong.clear();
        let mut first = None;
        for &entity in &visit {
            if let Err(problem) = self.sync_collider(world, entity) {
                self.remove(entity.index() as usize);
                self.wrong.push(entity);
                first.get_or_insert_with(|| about(world, entity, problem));
            }
        }
        self.visit = visit;
        if meshes || std::mem::take(&mut self.removed) {
            self.let_go_of_models();
        }
        // Then the joints, between the bodies as they are now.
        self.joints.forget(world, ids.joint, &mut self.space);
        let slots = &self.slots;
        let body_of = |entity: Entity| {
            let record = slots.get(entity.index() as usize)?.as_ref()?;
            (record.entity == entity).then_some((record.number, record.made.role))
        };
        let unit = self.settings.unit;
        if let Some((entity, problem)) = self.joints.sync(world, ids.joint, unit, &mut self.space, &body_of) {
            first.get_or_insert_with(|| about(world, entity, problem));
        }
        // Then the cars, on the bodies as they are now.
        self.vehicles.sync(world, ids.vehicle, unit, &mut self.space, &body_of);
        for entity in std::mem::take(&mut self.joints.idle) {
            self.warn(format!(
                "W1114 {}: its `Joint` joins two things that never move, so it holds nothing. Give one of them a `Body`.",
                crate::read::called(world, entity)
            ));
        }
        for (entity, code, said) in std::mem::take(&mut self.joints.noted) {
            self.warn(format!("{code} {}: {said}.", crate::read::called(world, entity)));
        }
        first.map_or(Ok(()), Err)
    }

    /// Finds what a sync has to look at, as the 2D simulation does: true when that is
    /// everything (the first time, another world, a component lost), otherwise false with
    /// the entities written since this crate last wrote, and those that had a mistake.
    fn written(&self, world: &World, visit: &mut Vec<Entity>) -> bool {
        let ids = &self.ids;
        let from = [ids.collider, ids.transform, ids.body, ids.mover, ids.joint];
        let Some((_, mark)) = self.synced.filter(|&(lineage, _)| lineage == world.lineage()) else {
            return true;
        };
        if from.iter().any(|&component| world.lost_since(component, mark)) {
            return true;
        }
        for component in from {
            if world.component_version(component) > mark {
                visit.extend(
                    world.written_since(component, mark).filter(|&entity| world.has(entity, ids.collider)),
                );
            }
        }
        visit.extend(self.wrong.iter().copied().filter(|&entity| world.is_alive(entity)));
        false
    }

    /// Notes that the bodies and the components agree now: call it after the last write
    /// of this crate to the world in a step.
    pub(crate) fn agreed(&mut self, world: &World) {
        self.synced = Some((world.lineage(), world.mark()));
    }

    fn sync_collider(&mut self, world: &World, entity: Entity) -> Result<(), crate::Problem> {
        let slot = entity.index() as usize;
        // A square root is the same bits on every machine (IEEE rounds it exactly).
        let pull = self
            .settings
            .gravity
            .iter()
            .map(|g| (g / self.settings.unit) * (g / self.settings.unit))
            .sum::<f32>()
            .sqrt();
        if let Some(file) = read::model_file(world, &self.ids, entity) {
            self.take_mesh(world, file);
        }
        let grounds: Vec<&str> = self.space.grounds.iter().map(|(name, ..)| name.as_str()).collect();
        let models = |file: &str| self.model_key(world, file);
        let made =
            read::made(world, &self.ids, entity, (self.settings.unit, pull), (grounds.as_slice(), &models))?;
        let pose = self.pose(world, entity);
        for (what, values) in [("place", &pose[0..3]), ("turn", &pose[3..7]), ("speed", &pose[7..13])] {
            if values.iter().any(|value| !value.is_finite()) {
                return Err(crate::Problem::NotANumber(what));
            }
        }
        if self.slots.len() <= slot {
            self.slots.resize_with(slot + 1, || None);
        }
        // A mover given another capsule (a crouch) keeps its body and takes the new shape
        // where it stands, or the step says that there is no room for it.
        let reshaped = self.slots[slot].as_ref().is_some_and(|record| {
            record.entity == entity
                && record.made.role == Role::Mover
                && made.role == Role::Mover
                && record.made != made
                && Made { form: made.form, walker: made.walker, ..record.made } == made
        });
        if reshaped {
            let at = self.motion(&pose);
            let record = self.slots[slot].as_mut().expect("reshaped above");
            // A place written in the same step is where the new capsule is tried: a script
            // that stands a crouched mover up raises its middle as it lengthens it.
            if !same(&record.wrote[..7], &pose[..7]) {
                self.space.place_mover(record.number, at.at);
                record.wrote = pose;
            }
            let Form::Capsule(radius, half) = made.form else { unreachable!("a mover is a capsule") };
            if !self.space.reshape(record.number, [radius, half], made.walker) {
                return Err(crate::Problem::Mover(
                    "whose new `Collider` does not fit where it stands: something is in the way",
                ));
            }
            record.made = made;
        }
        let known =
            self.slots[slot].as_ref().is_some_and(|record| record.entity == entity && record.made == made);
        if !known {
            self.remove(slot);
            let number = self.free.pop().unwrap_or_else(|| {
                self.next += 1;
                self.next - 1
            });
            let at = self.motion(&pose);
            if !self.make(number, u64::from(entity.index()), &made, &at) {
                self.free.push(number);
                return Err(match made.form {
                    Form::Mesh(..) => crate::Problem::Model("mesh", "whose model Jolt cannot make a mesh of"),
                    Form::Hull(..) => crate::Problem::Model("hull", "whose model Jolt cannot make a hull of"),
                    _ => crate::Problem::Room(crate::jolt::MOST_BODIES),
                });
            }
            if self.owners.len() <= number as usize {
                self.owners.resize(number as usize + 1, u32::MAX);
            }
            self.owners[number as usize] = slot as u32;
            let seen = self.space.motion(number);
            self.slots[slot] =
                Some(Record { entity, number, made, wrote: pose, seen, ground: None, fell: 0.0 });
            return Ok(());
        }
        // The same body as before: has anything but this crate moved it?
        let at = self.motion(&pose);
        let record = self.slots[slot].as_mut().expect("known above");
        let (moved, pushed) = (!same(&record.wrote[..7], &pose[..7]), !same(&record.wrote[7..], &pose[7..]));
        if moved && made.role == Role::Mover {
            // A mover put somewhere by a script (a teleport) is there at once.
            self.space.place_mover(record.number, at.at);
        } else if moved {
            self.space.set_pose(record.number, &at);
        }
        if pushed && !matches!(made.role, Role::Static | Role::Mover) {
            self.space.set_motion(record.number, &at);
        }
        if moved || pushed {
            record.wrote = pose;
            record.seen = self.space.motion(record.number);
        }
        Ok(())
    }

    /// Makes body `number` as `made` says, a mover's or another, where `at` says.
    pub(super) fn make(&mut self, number: u32, tag: u64, made: &Made, at: &Motion) -> bool {
        match (made.role, made.form) {
            (Role::Mover, Form::Capsule(radius, half)) => {
                let layers = (made.stuff.layer, made.stuff.mask);
                self.space.mover(number, tag, [radius, half], at.at, made.walker, layers)
            }
            _ => self.space.body(number, tag, made.role.kind(), made.form, at, &made.stuff),
        }
    }

    /// One fixed step of `dt` seconds.
    pub(crate) fn step(&mut self, world: &mut World, dt: f32) -> Result<(), PhysicsError> {
        // A game with no collider pays for a lookup a step and nothing else.
        let parts = world.len(self.ids.collider) + world.len(self.ids.vehicle);
        if self.slots.iter().all(Option::is_none) && parts == 0 {
            return Ok(());
        }
        let synced = {
            let _span = frost_profile::span("physics.sync");
            self.orphans(world);
            let synced = self.sync(world);
            self.agreed(world);
            synced
        };
        if world.state(frost_core::PHYSICS_PAUSED) == Some(&frost_core::Data::Bool(true)) {
            return synced;
        }
        {
            // Before the bodies, carried at its ground's speed: the ground then moves as far.
            let _span = frost_profile::span("physics.movers");
            self.move_movers(world, dt);
        }
        let errors = {
            let _span = frost_profile::span("physics.solve");
            let errors = self.space.step(dt, self.settings.substeps);
            self.joints.count_turns(&self.space);
            self.dt = dt;
            frost_profile::count("physics.capacity_errors", u64::from(errors));
            frost_profile::count("physics.workers", u64::from(self.settings.threads) + 1);
            errors
        };
        let _span = frost_profile::span("physics.write");
        self.write_back(world);
        self.vehicles.write_back(world, self.ids.driven, &self.space, self.settings.unit);
        self.send_events(world);
        self.agreed(world);
        if errors != 0 {
            return Err(PhysicsError {
                entity: "the 3D world".into(),
                problem: crate::Problem::Capacity(errors),
            });
        }
        synced
    }

    /// Writes where Jolt left the moving bodies into their components.
    fn write_back(&mut self, world: &mut World) {
        let (ids, unit) = (self.ids, self.settings.unit);
        for slot in 0..self.slots.len() {
            let Some(record) = self.slots[slot].as_mut() else { continue };
            if matches!(record.made.role, Role::Static | Role::Mover) {
                continue;
            }
            let now = self.space.motion(record.number);
            if now == record.seen {
                continue;
            }
            record.seen = now;
            let entity = record.entity;
            let ([x, y, z], [a, b, c, d], [vx, vy, vz], [sx, sy, sz]) =
                (now.at, now.turn, now.speed, now.spin);
            let pose = [
                x * unit,
                y * unit,
                z * unit,
                a,
                b,
                c,
                d,
                vx * unit,
                vy * unit,
                vz * unit,
                sx * DEGREES,
                sy * DEGREES,
                sz * DEGREES,
            ];
            // Sync made `wrote` equal to the components before solving. Compare with
            // that copy instead of reading all thirteen fields twice per body. `put`
            // still checks presence, records blame and marks exactly the changed rows.
            for ((field, value), wrote) in ids.pose.0.into_iter().zip(pose).zip(&mut record.wrote) {
                if wrote.to_bits() != value.to_bits() && world.put(entity, field, &Value::F32(value)) {
                    *wrote = value;
                }
            }
        }
    }
}
