//! Spatial reads see queued writes, without moving columns lent to C#.
//!
//! A read answers as the world would once the step's queued changes were done. Doing them
//! on a copy of the world costs a copy of the whole world (about 350 µs in a large 3D game), so the
//! read first asks whether any queued change could alter what it reads, or fail when done.
//! Only then is the copy made; a queued write of a place or a `Pose` it reads is read over
//! its column ([`frost_core::Written`]).
//!
//! What a read reads, of the thing asked about and each thing it is under
//! ([`World::parents`]): `Transform`, `Rotation` and `Scale` (its place) and `Parent` (what
//! it is under). A screen read reads the `Camera` of the thing it is about. When a joint is
//! read or a thing hangs on one: `Mesh`, `Pose` and every `Bone`, of any thing (what
//! `frost_core::Skeleton` reads). And names.
use super::calls::{apply, writable, Answer, Calls, Change, Target};
use frost_core::{quat, ComponentId, Entity, Value, World, Written};

/// What a read reads of the thing it is about and of each thing that thing is under. A
/// screen read reads the `Camera` of the thing it is about besides.
const PLACED: [&str; 4] = ["Transform", "Rotation", "Scale", "Parent"];

/// Of those, what holds a place: a queued write of one is read over its column.
const PLACE: [&str; 3] = ["Transform", "Rotation", "Scale"];

/// What a joint reads besides, of any thing: its model, its clip and the overrides. A
/// queued write of a `Pose` is read over its column; of the others, it is done on a copy.
const JOINTED: [&str; 3] = ["Mesh", "Pose", "Bone"];

impl Calls {
    pub(super) fn spatial(
        &self,
        world: &World,
        op: i32,
        numbers: &mut [f64],
        texts: &[String],
    ) -> Result<Answer, String> {
        self.spatial_read(world, op, numbers, texts, false)
    }

    /// [`Calls::spatial`]; `copy` does the queued changes on a copy of the world whatever
    /// they are, as every read did before, which a test holds the quick answer to.
    pub(super) fn spatial_read(
        &self,
        world: &World,
        op: i32,
        numbers: &mut [f64],
        texts: &[String],
        copy: bool,
    ) -> Result<Answer, String> {
        let target = writable(world, numbers, "spatial read")?;
        let pending;
        let seen = match target {
            Target::Real(entity) if !copy => self.seen(world, entity, op),
            _ => None,
        };
        let (world, entity, written) = match (target, seen) {
            (Target::Real(entity), Some(written)) => (world, entity, written),
            _ => {
                let mut copied = world.clone();
                let made = apply(&mut copied, &mut self.changes.clone(), |_| None).map_err(|(_, s)| s)?;
                let entity = match target {
                    Target::Real(e) => e,
                    Target::Coming(n) => *made.get(n as usize).ok_or("spatial read names no queued thing")?,
                };
                pending = copied;
                (&pending, entity, Vec::new())
            }
        };
        match op {
            26 | 58 => {
                let place = if op == 58 {
                    world.joint_with(entity, texts.first().map_or("", String::as_str), &written)?
                } else {
                    world.place_with(entity, &written).ok_or("World.Placed needs a Transform; give it one")?
                };
                for (at, n) in place.at.into_iter().chain(place.turn).enumerate() {
                    numbers[at] = f64::from(n as f32);
                }
                numbers[7] = f64::from((2.0 * quat::angle(place.turn[2], place.turn[3]).to_degrees()) as f32);
            }
            59 => {
                let point = frost_core::screen_project(
                    world,
                    entity,
                    self.size,
                    [numbers[2], numbers[3], numbers[4]],
                    &written,
                )?;
                numbers[..3].copy_from_slice(&point);
            }
            60 => {
                let (at, dir) =
                    frost_core::screen_ray(world, entity, self.size, [numbers[2], numbers[3]], &written)?;
                numbers[..3].copy_from_slice(&at);
                numbers[3..6].copy_from_slice(&dir);
            }
            _ => unreachable!("spatial operation"),
        }
        Ok(Answer::Numbers)
    }

    /// The queued writes of a place or a pose that the read `op` of `entity` reads, when the world
    /// as it is with those written over it reads as the queued changes would leave it, and
    /// none of them would fail; `None` when the changes are to be done on a copy. A change
    /// that makes or ends a thing other than by `Spawn`, or whose effect is not plain, is
    /// never passed over.
    pub(super) fn seen(&self, world: &World, entity: Entity, op: i32) -> Option<Vec<Written>> {
        let mut written = Vec::new();
        if self.changes.is_empty() {
            return Some(written);
        }
        let (mut read, _) = world.parents(entity);
        read.push(entity);
        let jointed = op == 58 || read.iter().any(|&e| !world.parent_joint(e).is_empty());
        // The components of each thing a `Spawn` queued so far makes: the things to come.
        let mut made: Vec<&[ComponentId]> = Vec::new();
        let mut names: Vec<&str> = Vec::new();
        // Whether a write of `component` to `thing` would be done, and changes nothing read
        // but what is read over its column (`Some` of the thing it writes).
        let write = |made: &[&[ComponentId]], thing: Target, component: ComponentId, has: bool| {
            let name = world.schema(component).name();
            let had = match thing {
                Target::Real(e) => !has || !world.is_alive(e) || world.has(e, component),
                Target::Coming(n) => {
                    made.get(n as usize).is_some_and(|parts| !has || parts.contains(&component))
                }
            };
            match thing {
                _ if !had => None,
                Target::Real(e) if jointed && name == "Pose" => Some(Some(e)),
                _ if jointed && JOINTED.contains(&name) => None,
                Target::Real(e) if name == "Camera" && matches!(op, 59 | 60) && e == entity => None,
                Target::Real(e) if PLACED.contains(&name) && read.contains(&e) => {
                    PLACE.contains(&name).then_some(Some(e))
                }
                _ => Some(None),
            }
        };
        let known = |made: &[&[ComponentId]], thing: Target| match thing {
            Target::Real(_) => true,
            Target::Coming(n) => (n as usize) < made.len(),
        };
        // The write over the column, when it writes what is read here; true when it is done.
        let mut over =
            |placed: Option<Entity>, component: ComponentId, field: &frost_core::Field, value: &Value| {
                if field.default.field_type() != value.field_type() {
                    return false;
                }
                if let Some(e) = placed {
                    written
                        .extend(world.field(component, &field.name).map(|handle| (e, handle, value.clone())));
                }
                true
            };
        for (change, _, _) in &self.changes {
            let passed = match change {
                Change::Spawn { components, name } => {
                    let fresh = name.as_deref().is_none_or(|name| {
                        world.named(name).is_none()
                            && !names.contains(&name)
                            && read.iter().all(|&e| world.parent_name(e) != name)
                    });
                    made.push(components);
                    names.extend(name.as_deref());
                    fresh
                }
                Change::Set { thing, component, field, value } => {
                    let field = world.schema(*component).fields().iter().find(|f| f.name == *field);
                    match (write(&made, *thing, *component, true), field) {
                        (Some(placed), Some(field)) => over(placed, *component, field, value),
                        _ => false,
                    }
                }
                Change::SetKey { thing, key, value } => match world.field_at_key(*key) {
                    Some((component, field)) => match write(&made, *thing, component, true) {
                        Some(placed) => over(placed, component, field, value),
                        None => false,
                    },
                    None => false,
                },
                Change::Add { thing, component, .. } => write(&made, *thing, *component, false) == Some(None),
                Change::Send { thing, .. } => thing.is_none_or(|thing| known(&made, thing)),
                Change::Focus(thing) => known(&made, *thing),
                Change::Capture(..) | Change::Background(_) | Change::Pause(_) => true,
                // A mesh changes no place, and one that cannot be made fails the step anyway.
                Change::NavAsk(..) | Change::NavForget(_) | Change::Mesh(_) => true,
                Change::Despawn(_)
                | Change::Tween { .. }
                | Change::Timer { .. }
                | Change::Emit { .. }
                | Change::StreamHold(..) => false,
            };
            if !passed {
                return None;
            }
        }
        Some(written)
    }
}

#[cfg(test)]
#[path = "spatial_tests.rs"]
mod tests;
