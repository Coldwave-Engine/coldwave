//! The simulation: one Box2D world kept equal to the world's physics components.
//!
//! Each step: bodies are made, changed and removed to match the components
//! ([`Sim::sync`]); movers are moved; Box2D steps; where bodies ended up is written back
//! into `Transform`, `Rotation` and `Body`; and what began and stopped touching becomes
//! events. Entities are always visited in the order of their slots, so the same world
//! makes the same bodies in the same order on every machine.
//!
//! # Layers as bits
//!
//! A game has sixteen layers. Box2D's filter has sixty-four bits, and this crate uses
//! them as four groups of sixteen, one for each thing a shape can be:
//!
//! | Shape | Is (category) | Meets (mask) |
//! | --- | --- | --- |
//! | solid | `layer` | `mask`, `mask << 16`, `mask << 32` |
//! | one-way platform | `layer << 16` | `mask` |
//! | sensor | `layer << 32` | `mask`, `mask << 48` |
//! | a mover's marker | `layer << 48` | `mask << 32` |
//!
//! Two shapes meet when each is in the other's mask. So solids meet solids, platforms and
//! sensors by the game's own layers; a mover's marker meets sensors only (the mover
//! itself is moved by `mover.rs`, and nothing must push against its marker); and a query
//! picks the groups it wants by where it puts its mask.

use std::collections::BTreeMap;
use std::f32::consts::PI;

use frost_core::{Entity, EventId, Value, World, Writer};

use crate::error::{PhysicsError, Problem};
use crate::ffi::{self, Body, Filter, Form, Happened, Motion, Space, Surface};
use crate::joints::Joints;
use crate::mover::{self, Mover, ONE_WAY};
use crate::read::{self, about, flag, num, number, text, whole, Ids, Made, Role};
use crate::tiles;
use crate::Settings;

mod asked;
mod keep;
mod movers;
mod nav;

pub(crate) use keep::Kept;

const SOLID: u32 = 0;
const PLATFORM: u32 = 16;
const SENSOR: u32 = 32;
const MARKER: u32 = 48;

/// The speed under which Box2D lets a body sleep, in metres a second.
const RESTING: f32 = 0.05;

/// Degrees in a radian.
const DEGREES: f32 = 180.0 / PI;

/// What a shape is and what it meets, as Box2D's two sets of bits.
fn filter(layer: u16, mask: u16, group: u32) -> (u64, u64) {
    let (layer, mask) = (u64::from(layer), u64::from(mask));
    match group {
        SOLID => (layer, mask | mask << PLATFORM | mask << SENSOR),
        PLATFORM => (layer << PLATFORM, mask),
        SENSOR => (layer << SENSOR, mask | mask << MARKER),
        _ => (layer << MARKER, mask << SENSOR),
    }
}

/// Where the world's components say an entity is and how it moves: world units, degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pose {
    x: f32,
    y: f32,
    angle: f32,
    vx: f32,
    vy: f32,
    spin: f32,
}

impl Pose {
    /// Compared by bits, so that a value that did not change is never seen as changed.
    fn same_place(&self, other: &Pose) -> bool {
        [self.x, self.y, self.angle].map(f32::to_bits) == [other.x, other.y, other.angle].map(f32::to_bits)
    }

    fn same_speed(&self, other: &Pose) -> bool {
        [self.vx, self.vy, self.spin].map(f32::to_bits) == [other.vx, other.vy, other.spin].map(f32::to_bits)
    }
}

/// A tilemap's collision as it was built: what it was built from, to see a change.
#[derive(Clone, Debug, PartialEq)]
struct Tiles {
    rows: String,
    solid: String,
    one_way: String,
    tile: (i32, i32),
    at: (f32, f32),
    /// How the map is scaled in the world, about its corner: its tiles are that much
    /// wider and taller.
    scale: (f32, f32),
    layer: u16,
    mask: u16,
    friction: f32,
    bounce: f32,
}

/// What a record's body was made from.
#[derive(Clone, Debug, PartialEq)]
enum From {
    Collider(Made, Form),
    /// A tilemap, with its outlines in metres: closed ones, then the platforms' lines.
    Tiles(Box<Tiles>, Vec<Vec<f32>>, Vec<[f32; 4]>),
}

/// One entity's body.
#[derive(Clone, Debug)]
struct Record {
    entity: Entity,
    body: Body,
    from: From,
    /// What the components held when this crate last read or wrote them.
    wrote: Pose,
    /// What Box2D held when it was last read.
    seen: Motion,
}

impl Record {
    fn role(&self) -> Role {
        match &self.from {
            From::Collider(made, _) => made.role,
            From::Tiles(..) => Role::Static,
        }
    }
}

/// A shape for an editor to draw: see [`crate::Shape`].
pub(crate) type Drawn = crate::Shape;

/// The four events, in the order they are sent within a step.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Events {
    pub(crate) contact: EventId,
    pub(crate) contact_end: EventId,
    pub(crate) sensor_enter: EventId,
    pub(crate) sensor_exit: EventId,
}

pub(crate) struct Sim {
    space: Space,
    settings: Settings,
    ids: Ids,
    events: Events,
    /// Bodies by their entity's slot.
    slots: Vec<Option<Record>>,
    joints: Joints,
    /// See [`crate::Physics::warnings`].
    pub(crate) warnings: Vec<String>,
    /// How many pairs of shapes touch, for each pair of slots that do: the lower slot
    /// first. A tilemap is many shapes and one entity.
    touching: BTreeMap<(u32, u32), u32>,
    /// The same for a sensor's slot and a visitor's.
    inside: BTreeMap<(u32, u32), u32>,
    /// Events waiting for the end of the step: which of the four, then the two entities.
    waiting: Vec<(u8, Entity, Entity)>,
    /// What each standing mover stands on: the mover, then its ground.
    grounds: Vec<(Entity, Entity)>,
    /// Kept between steps so a step does not allocate them.
    visit: Vec<Entity>,
    /// The colliders that were under a parent at the last sync.
    under: Vec<Entity>,
    pairs: Vec<(u32, u32)>,
    /// Which world the bodies were last made equal to, and when ([`World::lineage`],
    /// [`World::mark`]): taken after this crate's own writes of a step, so what was
    /// written since is what somebody else wrote. None before the first time.
    synced: Option<(u64, u64)>,
    /// The entities the last sync found a mistake in: looked at again every time,
    /// since their mistake is this step's too.
    wrong: Vec<Entity>,
    /// One more each time a body was made, moved by its components, removed or put
    /// back: while it stands, what stands still is where the navigation last saw it.
    pub(crate) stood: u64,
}

impl Sim {
    pub(crate) fn new(settings: Settings, ids: Ids, events: Events) -> Self {
        let gravity = (settings.gravity.0 / settings.unit, settings.gravity.1 / settings.unit);
        Self {
            space: Space::new(gravity),
            settings,
            ids,
            events,
            slots: Vec::new(),
            joints: Joints::default(),
            warnings: Vec::new(),
            touching: BTreeMap::new(),
            inside: BTreeMap::new(),
            waiting: Vec::new(),
            grounds: Vec::new(),
            visit: Vec::new(),
            under: Vec::new(),
            pairs: Vec::new(),
            synced: None,
            wrong: Vec::new(),
            stood: 0,
        }
    }

    /// Whether any entity has a body.
    /// How many bodies and how many joints the simulation holds now.
    pub(crate) fn sizes(&self) -> (usize, usize) {
        (self.slots.iter().flatten().count(), self.joints.len())
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.slots.iter().all(Option::is_none)
    }

    /// What the components say of an entity. A collider with no `Body` and no `Mover`
    /// under a thing with a `Transform` stands where its parents put it, turned as they
    /// turn it ([`World::place`]), where it is drawn: its own `Transform` is its place
    /// under them. Its scale is read with its shape ([`read::scale`]).
    fn pose(&self, world: &World, entity: Entity) -> Pose {
        let field = &self.ids.pose;
        let mut pose = Pose {
            x: number(world, entity, field.x),
            y: number(world, entity, field.y),
            angle: number(world, entity, field.angle),
            vx: number(world, entity, field.vx),
            vy: number(world, entity, field.vy),
            spin: number(world, entity, field.spin),
        };
        if let Some(place) = self.led(world, entity).then(|| world.place(entity)).flatten() {
            let angle = 2.0 * frost_core::quat::angle(place.turn[2], place.turn[3]).to_degrees();
            (pose.x, pose.y, pose.angle) = (place.at[0] as f32, place.at[1] as f32, angle as f32);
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

    fn motion(&self, pose: &Pose) -> Motion {
        let unit = self.settings.unit;
        Motion {
            x: pose.x / unit,
            y: pose.y / unit,
            angle: pose.angle / DEGREES,
            vx: pose.vx / unit,
            vy: pose.vy / unit,
            spin: pose.spin / DEGREES,
        }
    }

    /// Removes a slot's body, and ends what it was touching.
    fn remove(&mut self, slot: usize) {
        let Some(record) = self.slots.get_mut(slot).and_then(Option::take) else { return };
        self.stood += 1;
        self.space.destroy(record.body);
        let gone = slot as u32;
        let entity_of = |slots: &[Option<Record>], other: u32| match other == gone {
            true => Some(record.entity),
            false => slots.get(other as usize).and_then(Option::as_ref).map(|record| record.entity),
        };
        for (which, held) in [(1, &mut self.touching), (3, &mut self.inside)] {
            let ended: Vec<_> = held.keys().copied().filter(|&(a, b)| a == gone || b == gone).collect();
            for (a, b) in ended {
                held.remove(&(a, b));
                if let (Some(a), Some(b)) = (entity_of(&self.slots, a), entity_of(&self.slots, b)) {
                    self.waiting.push((which, a, b));
                }
            }
        }
    }

    /// Makes the bodies equal to the components: new ones made, changed ones made again
    /// or moved, and those whose entity or collider is gone removed. Every entity that
    /// can be given a body is; the first mistake found is returned.
    ///
    /// An entity none of whose components was written since the last time, by anything
    /// but this crate, is as it was and is not looked at: see [`Sim::written`].
    pub(crate) fn sync(&mut self, world: &World) -> Result<(), PhysicsError> {
        let ids = self.ids;
        self.joints.forget(world, &ids, &mut self.space);
        let mut visit = std::mem::take(&mut self.visit);
        visit.clear();
        if self.written(world, &mut visit) {
            for slot in 0..self.slots.len() {
                let gone = self.slots[slot].as_ref().is_some_and(|record| {
                    let entity = record.entity;
                    !world.is_alive(entity)
                        || !(world.has(entity, ids.collider) || world.has(entity, ids.tiles))
                });
                if gone {
                    self.remove(slot);
                }
            }
            visit.clear();
            visit.extend(world.entities(ids.collider));
            visit.extend(world.entities(ids.tiles).filter(|&entity| !world.has(entity, ids.collider)));
        }
        // What is under a parent is looked at every time: the parent may have moved it. And
        // what was under one last time: it may have been taken from under it.
        let fits = |entity: &Entity| {
            world.is_alive(*entity) && (world.has(*entity, ids.collider) || world.has(*entity, ids.tiles))
        };
        visit.extend(self.under.drain(..).filter(fits));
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
            let synced = match world.has(entity, ids.tiles) {
                true => self.sync_tiles(world, entity),
                false => self.sync_collider(world, entity),
            };
            if let Err(problem) = synced {
                self.remove(entity.index() as usize);
                self.wrong.push(entity);
                first.get_or_insert_with(|| about(world, entity, problem));
            }
        }
        self.visit = visit;
        let slots = &self.slots;
        let body_of = |entity: Entity| {
            let record = slots.get(entity.index() as usize)?.as_ref()?;
            (record.entity == entity).then(|| (record.body, record.role()))
        };
        let unit = self.settings.unit;
        if let Some((entity, problem)) = self.joints.sync(world, &ids, unit, &mut self.space, &body_of) {
            first.get_or_insert_with(|| about(world, entity, problem));
        }
        for entity in std::mem::take(&mut self.joints.idle) {
            self.warn(format!(
                "W1114 {}: its `Joint` joins two things that never move, so it holds nothing. Give one of them a `Body`.",
                read::called(world, entity)
            ));
        }
        first.map_or(Ok(()), Err)
    }

    /// Finds what a sync has to look at. True when that is everything: the first time,
    /// when the world is another than last time (one put back, or loaded again), and
    /// when an entity lost one of the components a body is made from, which leaves no
    /// trace on the entity. Otherwise false, with the entities to look at in `visit`:
    /// those one of whose components was written or gained since this crate last
    /// wrote (by a script, a tween, a client), and those that had a mistake.
    fn written(&self, world: &World, visit: &mut Vec<Entity>) -> bool {
        let ids = &self.ids;
        let from = [ids.collider, ids.tiles, ids.transform, ids.rotation, ids.body, ids.mover];
        // `Scale` too: a collider's shape follows its thing's scale.
        let from = from.into_iter().chain(world.component("Tilemap")).chain(world.component("Scale"));
        let Some((_, mark)) = self.synced.filter(|&(lineage, _)| lineage == world.lineage()) else {
            return true;
        };
        if from.clone().any(|component| world.lost_since(component, mark)) {
            return true;
        }
        let bodied = |entity: &Entity| world.has(*entity, ids.collider) || world.has(*entity, ids.tiles);
        for component in from {
            if world.component_version(component) > mark {
                visit.extend(world.written_since(component, mark).filter(bodied));
            }
        }
        visit.extend(self.wrong.iter().copied().filter(|entity| world.is_alive(*entity)).filter(bodied));
        false
    }

    /// Notes that the bodies and the components agree now: call it after the last write
    /// of this crate to the world in a step.
    pub(crate) fn agreed(&mut self, world: &World) {
        self.synced = Some((world.lineage(), world.mark()));
    }

    /// Takes the `Joint` off every entity whose joint lost an end to a despawn, and says
    /// so once for each.
    fn orphans(&mut self, world: &mut World) {
        for entity in self.joints.orphaned(world, &mut self.space) {
            world.remove(entity, self.ids.joint);
            self.warn(format!(
                "W1112 {}: what its `Joint` joined was despawned, so the joint was removed with it. Remove the `Joint` yourself first to say that this is meant.",
                read::called(world, entity)
            ));
        }
    }

    /// Keeps a warning for the game's author: the latest sixteen are kept.
    fn warn(&mut self, warning: String) {
        if self.warnings.len() == 16 {
            self.warnings.remove(0);
        }
        self.warnings.push(warning);
    }

    /// Every joint as it is now.
    pub(crate) fn joints(&self) -> Vec<crate::Joint> {
        self.joints.drawn(&self.space, self.settings.unit)
    }

    fn sync_collider(&mut self, world: &World, entity: Entity) -> Result<(), Problem> {
        let slot = entity.index() as usize;
        let made = read::made(world, &self.ids, entity)?;
        let pose = self.pose(world, entity);
        for (what, values) in
            [("place", [pose.x, pose.y, pose.angle]), ("speed", [pose.vx, pose.vy, pose.spin])]
        {
            if values.iter().any(|value| !value.is_finite()) {
                return Err(Problem::NotANumber(what));
            }
        }
        let unit = self.settings.unit;
        if made.role == Role::Mover && made.w / unit / 2.0 <= 0.02 {
            // Box2D's mover needs a radius well above its contact margin.
            return Err(Problem::Size { field: "Collider.w", found: made.w });
        }
        if self.slots.len() <= slot {
            self.slots.resize_with(slot + 1, || None);
        }
        let known = self.slots[slot].as_ref().is_some_and(|record| {
            record.entity == entity && matches!(&record.from, From::Collider(was, _) if *was == made)
        });
        if !known {
            self.remove(slot);
            let form = read::form(&made, text(world, entity, self.ids.collider, "points"), unit)?;
            let at = self.motion(&pose);
            let body =
                self.space.body(made.role.kind(), at, made.gravity, made.damping, made.fixed, made.bullet);
            let group = match (made.role, made.sensor, made.one_way) {
                (Role::Mover, ..) => MARKER,
                (_, true, _) => SENSOR,
                (_, false, true) => PLATFORM,
                _ => SOLID,
            };
            let (category, mask) = filter(made.layer, made.mask, group);
            let tag = entity.index() | if group == PLATFORM { ONE_WAY } else { 0 };
            let surface = Surface {
                tag,
                sensor: made.sensor && made.role != Role::Mover,
                category,
                mask,
                friction: made.friction,
                bounce: made.bounce,
                density: made.density,
                tangent: made.surface / unit,
            };
            if !self.space.shape(body, &form, surface) {
                self.space.destroy(body);
                return Err(Problem::Polygon(
                    "its corners are all in one line, or all in one place".to_owned(),
                ));
            }
            let seen = self.space.motion(body);
            self.stood += 1;
            self.slots[slot] =
                Some(Record { entity, body, from: From::Collider(made, form), wrote: pose, seen });
            return Ok(());
        }
        // The same body as before: has anything but this crate moved it?
        let at = self.motion(&pose);
        let record = self.slots[slot].as_mut().expect("known above");
        let (moved, pushed) = (!record.wrote.same_place(&pose), !record.wrote.same_speed(&pose));
        if moved && made.role != Role::Mover {
            self.space.set_pose(record.body, at.x, at.y, at.angle);
        }
        if pushed && matches!(made.role, Role::Dynamic | Role::Kinematic) {
            self.space.set_velocity(record.body, at.vx, at.vy, at.spin);
        }
        if moved || pushed {
            self.stood += 1;
            record.wrote = pose;
            record.seen = self.space.motion(record.body);
        }
        Ok(())
    }

    fn sync_tiles(&mut self, world: &World, entity: Entity) -> Result<(), Problem> {
        let (ids, slot) = (self.ids, entity.index() as usize);
        if world.has(entity, ids.collider) {
            return Err(Problem::Tiles("and a `Collider`"));
        }
        let Some(tilemap) = world.component("Tilemap").filter(|&tilemap| world.has(entity, tilemap)) else {
            return Err(Problem::Tiles("and no `Tilemap`"));
        };
        let wide = whole(world, entity, tilemap, "tile");
        let tall = match whole(world, entity, tilemap, "tile_h") {
            0 => wide,
            tall => tall,
        };
        let (rows, solid, one_way) = (
            text(world, entity, tilemap, "rows"),
            text(world, entity, ids.tiles, "solid"),
            text(world, entity, ids.tiles, "one_way"),
        );
        let now = (
            (wide, tall),
            (num(world, entity, ids.transform, "x"), num(world, entity, ids.transform, "y")),
            read::layers("TileCollider.layer", whole(world, entity, ids.tiles, "layer"), 1)?,
            read::layers("TileCollider.mask", whole(world, entity, ids.tiles, "mask"), 0)?,
            num(world, entity, ids.tiles, "friction"),
            num(world, entity, ids.tiles, "bounce"),
        );
        if !(now.1 .0.is_finite() && now.1 .1.is_finite()) {
            return Err(Problem::NotANumber("place"));
        }
        // Drawn scaled about its corner, and so made: not mirrored, since a tile's
        // outline has an inside and a platform a top.
        let scale = read::scale(world, entity, ids.transform);
        read::fits("tilemap", true, scale)?;
        let scale = (scale[0], scale[1]);
        if self.slots.len() <= slot {
            self.slots.resize_with(slot + 1, || None);
        }
        // Compared field by field, so a map that did not change costs no copy of its text.
        let known = self.slots[slot].as_ref().is_some_and(|record| {
            record.entity == entity
                && matches!(&record.from, From::Tiles(was, ..) if was.rows == rows
                    && was.solid == solid
                    && was.one_way == one_way
                    && was.scale == scale
                    && (was.tile, was.at, was.layer, was.mask, was.friction, was.bounce) == now)
        });
        if known {
            return Ok(());
        }
        self.remove(slot);
        let (tile, at, layer, mask, friction, bounce) = now;
        let unit = self.settings.unit;
        let place = |corner: tiles::Corner| {
            let (x, y) = ((corner.0 * tile.0) as f32 * scale.0, (corner.1 * tile.1) as f32 * scale.1);
            [(at.0 + x) / unit, (at.1 + y) / unit]
        };
        let body = self.space.body(ffi::Kind::Static, Motion::default(), 1.0, 0.0, true, false);
        let surface = |group: u32| {
            let (category, mask) = filter(layer, mask, group);
            let tag = entity.index() | if group == PLATFORM { ONE_WAY } else { 0 };
            Surface { tag, sensor: false, category, mask, friction, bounce, density: 1.0, tangent: 0.0 }
        };
        let mut loops = Vec::new();
        if tile.0 > 0 && tile.1 > 0 {
            for outline in tiles::outlines(rows, solid) {
                let points: Vec<f32> = outline.into_iter().flat_map(place).collect();
                self.space.outline(body, &points, surface(SOLID));
                loops.push(points);
            }
        }
        let mut lines = Vec::new();
        if tile.0 > 0 && tile.1 > 0 {
            for (left, right) in tiles::tops(rows, one_way) {
                let ([x1, y1], [x2, y2]) = (place(left), place(right));
                self.space.shape(body, &Form::Segment([x1, y1, x2, y2]), surface(PLATFORM));
                lines.push([x1, y1, x2, y2]);
            }
        }
        let built = Tiles {
            rows: rows.to_owned(),
            solid: solid.to_owned(),
            one_way: one_way.to_owned(),
            tile,
            at,
            scale,
            layer,
            mask,
            friction,
            bounce,
        };
        let from = From::Tiles(Box::new(built), loops, lines);
        self.stood += 1;
        self.slots[slot] =
            Some(Record { entity, body, from, wrote: Pose::default(), seen: Motion::default() });
        Ok(())
    }

    /// One fixed step of `dt` seconds.
    pub(crate) fn step(&mut self, world: &mut World, dt: f32) -> Result<(), PhysicsError> {
        // A game with no collider pays for two lookups a step and nothing else.
        let ids = &self.ids;
        let none = world.len(ids.collider) + world.len(ids.tiles) + world.len(ids.joint) == 0;
        if self.is_empty() && none {
            return Ok(());
        }
        let synced = {
            let _span = frost_profile::span("physics.sync");
            self.orphans(world);
            let synced = self.sync(world);
            self.agreed(world);
            synced
        };
        // Paused: what scripts made, moved or removed is taken in, so that questions
        // are answered of the world as it is, and nothing moves.
        if world.state(frost_core::PHYSICS_PAUSED) == Some(&frost_core::Data::Bool(true)) {
            return synced;
        }
        {
            let _span = frost_profile::span("physics.movers");
            self.move_movers(world, dt);
        }
        {
            let _span = frost_profile::span("physics.solve");
            self.space.step(dt, self.settings.substeps);
        }
        let _span = frost_profile::span("physics.write");
        self.write_back(world);
        self.send_events(world);
        self.agreed(world);
        synced
    }

    /// Writes where Box2D left the moving bodies into their components.
    fn write_back(&mut self, world: &mut World) {
        let (ids, unit) = (self.ids, self.settings.unit);
        for slot in 0..self.slots.len() {
            let Some(record) = self.slots[slot].as_mut() else { continue };
            let From::Collider(made, _) = &record.from else { continue };
            if !matches!(made.role, Role::Dynamic | Role::Kinematic) {
                continue;
            }
            let now = self.space.motion(record.body);
            if now == record.seen {
                continue;
            }
            record.seen = now;
            let entity = record.entity;
            let mut pose = Pose {
                x: now.x * unit,
                y: now.y * unit,
                angle: now.angle * DEGREES,
                vx: now.vx * unit,
                vy: now.vy * unit,
                spin: now.spin * DEGREES,
            };
            // A body that cannot turn keeps the angle it has, and needs no `Rotation`.
            if made.fixed {
                pose.angle = record.wrote.angle;
            } else if pose.angle != 0.0 && !world.has(entity, ids.rotation) {
                let _ = world.insert(entity, ids.rotation);
            }
            let field = &ids.pose;
            let fields = [
                (field.x, pose.x),
                (field.y, pose.y),
                (field.angle, pose.angle),
                (field.vx, pose.vx),
                (field.vy, pose.vy),
                (field.spin, pose.spin),
            ];
            // Each written only where the entity has the component and the value moved.
            for (field, value) in fields {
                if !value.is_nan() {
                    world.put_changed(entity, field, &Value::F32(value));
                } else if let Some(Value::F32(was)) = world.value(entity, field) {
                    // `put_changed` reads every not-a-number as one; this tells them apart.
                    if was.to_bits() != value.to_bits() {
                        world.put(entity, field, &Value::F32(value));
                    }
                }
            }
            record.wrote = pose;
        }
    }

    /// Turns what Box2D saw begin and end in the step into events, each pair of
    /// entities once, in a fixed order: by kind, then by the two entities' slots.
    fn send_events(&mut self, world: &mut World) {
        let mut pairs = std::mem::take(&mut self.pairs);
        for (which, happened) in
            [(0_u8, Happened::Touched), (1, Happened::Parted), (2, Happened::Entered), (3, Happened::Left)]
        {
            pairs.clear();
            self.space.events(happened, &mut pairs);
            let held = if which < 2 { &mut self.touching } else { &mut self.inside };
            for &(a, b) in &pairs {
                let (a, b) = (a & !ONE_WAY, b & !ONE_WAY);
                // A contact has no first and second; a sensor comes before its visitor.
                let key = if which < 2 { (a.min(b), a.max(b)) } else { (a, b) };
                let entity =
                    |slot: u32| self.slots.get(slot as usize).and_then(Option::as_ref).map(|r| r.entity);
                let (Some(first), Some(second)) = (entity(key.0), entity(key.1)) else { continue };
                // A sensor reports what can come and go. What is static was there
                // before it and will be after, and is told only to one that asks.
                let record = |slot: u32| self.slots.get(slot as usize).and_then(Option::as_ref);
                let fixed = record(key.1).is_some_and(|visitor| visitor.role() == Role::Static);
                let asks = record(key.0)
                    .is_some_and(|sensor| matches!(&sensor.from, From::Collider(made, _) if made.senses_all));
                if which >= 2 && fixed && !asks {
                    continue;
                }
                if which % 2 == 0 {
                    let count = held.entry(key).or_insert(0);
                    *count += 1;
                    if *count == 1 {
                        self.waiting.push((which, first, second));
                    }
                } else if let Some(count) = held.get_mut(&key) {
                    *count -= 1;
                    if *count == 0 {
                        held.remove(&key);
                        self.waiting.push((which, first, second));
                    }
                }
            }
        }
        self.pairs = pairs;
        self.waiting.sort_unstable_by_key(|&(which, a, b)| (which, a.index(), b.index()));
        let ids =
            [self.events.contact, self.events.contact_end, self.events.sensor_enter, self.events.sensor_exit];
        for (which, a, b) in self.waiting.drain(..) {
            world.send_between(ids[usize::from(which)], a, b);
        }
    }

    fn entity(&self, tag: u32) -> Option<Entity> {
        self.slots.get((tag & !ONE_WAY) as usize)?.as_ref().map(|record| record.entity)
    }

    /// What a mover stood on at the end of the last step.
    pub(crate) fn ground(&self, mover: Entity) -> Option<Entity> {
        self.grounds.iter().find(|(stands, _)| *stands == mover).map(|(_, ground)| *ground)
    }

    /// How heavy an entity's dynamic body is, and where its weight is.
    pub(crate) fn mass(&self, entity: Entity) -> Option<frost_core::Mass> {
        let record = self.slots.get(entity.index() as usize)?.as_ref()?;
        if record.entity != entity || record.role() != Role::Dynamic {
            return None;
        }
        let unit = self.settings.unit;
        let [mass, turning, x, y] = self.space.weight(record.body);
        (mass > 0.0).then_some(frost_core::Mass {
            mass,
            turning: turning * unit * unit,
            x: x * unit,
            y: y * unit,
        })
    }

    /// Every shape, where it is now, in world units.
    pub(crate) fn shapes(&self) -> Vec<Drawn> {
        let unit = self.settings.unit;
        let mut shapes = Vec::new();
        for record in self.slots.iter().flatten() {
            let shape =
                |points: Vec<(f32, f32)>, radius: f32, closed: bool, made: Option<&Made>, one_way: bool| {
                    Drawn {
                        entity: record.entity,
                        body: record.role().name(),
                        points,
                        radius: radius * unit,
                        closed,
                        sensor: made.is_some_and(|made| made.sensor),
                        one_way,
                    }
                };
            match &record.from {
                From::Collider(made, form) => {
                    let at = self.space.motion(record.body);
                    let (cos, sin) = ffi::cos_sin(at.angle);
                    let place = |x: f32, y: f32| {
                        ((at.x + x * cos - y * sin) * unit, (at.y + x * sin + y * cos) * unit)
                    };
                    let (points, radius) = match form {
                        Form::Box(w, h) => {
                            (vec![place(-w, -h), place(*w, -h), place(*w, *h), place(-w, *h)], 0.0)
                        }
                        Form::Circle(radius) => (vec![place(0.0, 0.0)], *radius),
                        Form::Capsule([x1, y1, x2, y2, radius]) => {
                            (vec![place(*x1, *y1), place(*x2, *y2)], *radius)
                        }
                        Form::Polygon(numbers) => {
                            (numbers.as_chunks::<2>().0.iter().map(|p| place(p[0], p[1])).collect(), 0.0)
                        }
                        Form::Segment([x1, y1, x2, y2]) => (vec![place(*x1, *y1), place(*x2, *y2)], 0.0),
                    };
                    let closed = points.len() > 2;
                    shapes.push(shape(points, radius, closed, Some(made), made.one_way));
                }
                From::Tiles(_, loops, lines) => {
                    for outline in loops {
                        let points =
                            outline.as_chunks::<2>().0.iter().map(|p| (p[0] * unit, p[1] * unit)).collect();
                        shapes.push(shape(points, 0.0, true, None, false));
                    }
                    for [x1, y1, x2, y2] in lines {
                        let points = vec![(x1 * unit, y1 * unit), (x2 * unit, y2 * unit)];
                        shapes.push(shape(points, 0.0, false, None, true));
                    }
                }
            }
        }
        shapes
    }

    /// Every point where a dynamic body touches something now, each once.
    pub(crate) fn contacts(&self) -> Vec<crate::Contact> {
        let unit = self.settings.unit;
        let (mut contacts, mut points) = (Vec::new(), Vec::new());
        for (slot, record) in self.slots.iter().enumerate() {
            let Some(record) = record.as_ref().filter(|record| record.role() == Role::Dynamic) else {
                continue;
            };
            points.clear();
            self.space.contacts(record.body, &mut points);
            for point in &points {
                let (a, b) = (point.tags.0 & !ONE_WAY, point.tags.1 & !ONE_WAY);
                let other = if a as usize == slot { b } else { a };
                // Between two dynamic bodies the point is on both: the lower slot reports it.
                let both = self
                    .slots
                    .get(other as usize)
                    .and_then(Option::as_ref)
                    .is_some_and(|other| other.role() == Role::Dynamic);
                if both && other as usize <= slot {
                    continue;
                }
                let (Some(a), Some(b)) = (self.entity(a), self.entity(b)) else { continue };
                contacts.push(crate::Contact {
                    a,
                    b,
                    x: point.x * unit,
                    y: point.y * unit,
                    nx: point.nx,
                    ny: point.ny,
                });
            }
        }
        contacts
    }
}
