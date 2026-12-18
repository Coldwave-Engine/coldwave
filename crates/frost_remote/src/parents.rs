//! `Parent` in a running game: what the loader refuses, and what the protocol's
//! `world.spawn {under}`, `world.move` and the tree in `world.entities` do with it.
//! The part itself, places under a parent and despawning what is under one are
//! `frost_core`'s (`parent.rs`).

use std::path::Path;

use frost_core::{Entity, World, DEEPEST};
#[cfg(feature = "protocol")]
use frost_core::{Place, Value};

use crate::error::RemoteError;

/// An entity as a sentence names it.
fn called(world: &World, entity: Entity) -> String {
    world.name_of(entity).map_or_else(
        || format!("an entity (e{}.{})", entity.index(), entity.generation()),
        |name| format!("`{name}`"),
    )
}

/// What is wrong with where `entity` is put, if anything: under itself, in a loop, more
/// than [`DEEPEST`] deep, a `Body` or `Mover` under a parent that places it (physics
/// places bodies in the world), or a UI `Node` there (its layout places it).
pub(crate) fn wrong(world: &World, entity: Entity) -> Option<String> {
    let named = world.parent_name(entity);
    if named.is_empty() {
        return None;
    }
    let who = called(world, entity);
    if world.name_of(entity) == Some(named) {
        return Some(format!("{who} has `Parent = {{ of = \"{named}\" }}`, itself. A thing is under another, or under nothing (`of = \"\"`)."));
    }
    let (chain, ended) = world.parents(entity);
    if !ended {
        let names: Vec<String> = chain.iter().map(|&up| called(world, up)).collect();
        return Some(match chain.len() >= DEEPEST {
            true => format!("{who} is under more than {DEEPEST} parents, one under another. Put it under one nearer the top."),
            false => format!("{who} is under {}, which is under {who} again: a loop. Put one of them under something else, or under nothing.", names.join(", under ")),
        });
    }
    let moved = ["Body", "Mover", "Node"]
        .iter()
        .find(|name| world.component(name).is_some_and(|c| world.has(entity, c)));
    let placed = chain.iter().find(|&&up| world.component("Transform").is_some_and(|t| world.has(up, t)));
    if let (Some(&"Node"), Some(&up)) = (moved, placed) {
        return Some(format!(
            "{who} has a `Node` and is under {}, which has a `Transform` and so places it. A UI node is placed by its layout: put it in a panel with `Node.parent`, and under a group or nothing.",
            called(world, up)
        ));
    }
    if let (Some(part), Some(&up)) = (moved, placed) {
        return Some(format!(
            "{who} has a `{part}` and is under {}, which has a `Transform` and so places it. Physics places bodies in the world: put it under a group (an entity with no `Transform`) or under nothing, and join it to {} with a `Joint` if it should move with it.",
            called(world, up),
            called(world, up)
        ));
    }
    None
}

/// What is wrong with a `Spin` on `entity`: one on a thing with a `Body`, whose turn the
/// physics keeps.
fn spun(world: &World, entity: Entity) -> Option<String> {
    let [spin, body] = [frost_core::SPIN, "Body"].map(|name| world.component(name));
    let (Some(spin), Some(body)) = (spin, body) else { return None };
    (world.has(entity, spin) && world.has(entity, body)).then(|| format!(
        "{} has a `Spin` and a `Body`, and the physics turns a body. Give the body its turning speed instead (`Body.spin` in 2D; `spin_x`, `spin_y`, `spin_z` in 3D), or take the `Body` away.",
        called(world, entity)
    ))
}

/// What a running game's parents were last checked at: [`Watch::changed`] says when
/// something that [`wrong`] looks at may have changed since.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Watch([u64; 5]);

impl Watch {
    /// Before physics steps: [`check`] again when a `Parent` was given, taken or
    /// rewritten, or a `Body`, `Mover`, `Node` or `Spin` given or taken, since the last time (by a
    /// script, a spawn or an edit), so a body under a placed parent is refused in words.
    pub(crate) fn check(&mut self, world: &World) -> Result<(), RemoteError> {
        match self.changed(world) {
            true => check(world, Path::new("the running game")),
            false => Ok(()),
        }
    }

    fn changed(&mut self, world: &World) -> bool {
        let parent = world.component(frost_core::PARENT);
        let mut now = [parent.and_then(|parent| world.version(parent, "of")).unwrap_or(0), 0, 0, 0, 0];
        for (at, name) in ["Body", "Mover", "Node", frost_core::SPIN].iter().enumerate() {
            now[at + 1] = world.component(name).map_or(0, |part| world.len(part) as u64);
        }
        let changed = now != self.0;
        self.0 = now;
        changed && (parent.is_some_and(|parent| world.len(parent) > 0) || now[4] > 0)
    }
}

/// Refuses a scene in `file` that puts anything where [`wrong`] says no, or spins a body.
pub(crate) fn check(world: &World, file: &Path) -> Result<(), RemoteError> {
    let parts = [frost_core::PARENT, frost_core::SPIN].map(|name| world.component(name));
    let mut under: Vec<Entity> = parts.into_iter().flatten().flat_map(|part| world.entities(part)).collect();
    under.sort_unstable_by_key(|entity| entity.index());
    under.dedup();
    match under.into_iter().find_map(|entity| spun(world, entity).or_else(|| wrong(world, entity))) {
        Some(problem) => Err(RemoteError::Parent { path: file.to_owned(), problem }),
        None => Ok(()),
    }
}

/// Writes `place` as `entity`'s own place: its `Transform`'s fields, and in a 2D game the
/// turn about z as `Rotation.angle` and the scale as `Scale` (each given when it is not
/// the default). What `world.move` does to keep a thing where it is in the world.
#[cfg(feature = "protocol")]
pub(crate) fn put_place(
    world: &mut World,
    entity: Entity,
    place: &Place,
) -> Result<(), frost_core::WorldError> {
    let Some(transform) = world.component("Transform") else { return Ok(()) };
    let f = |n: f64| Value::F32(n as f32);
    if world.field(transform, "qw").is_some() {
        let [x, y, z] = place.at;
        let [qx, qy, qz, qw] = place.turn;
        let [sx, sy, sz] = place.scale;
        for (name, value) in [
            ("x", x),
            ("y", y),
            ("z", z),
            ("qx", qx),
            ("qy", qy),
            ("qz", qz),
            ("qw", qw),
            ("sx", sx),
            ("sy", sy),
            ("sz", sz),
        ] {
            world.set(entity, transform, name, f(value))?;
        }
        return Ok(());
    }
    world.set(entity, transform, "x", f(place.at[0]))?;
    world.set(entity, transform, "y", f(place.at[1]))?;
    // The turn about z, in degrees from 0 to 360, as `Rotation.angle` holds it.
    let [_, _, qz, qw] = place.turn;
    let degrees = (2.0 * frost_core::quat::angle(qz, qw)).to_degrees().rem_euclid(360.0);
    if let Some(rotation) = world.component("Rotation") {
        if degrees.abs() > 1e-9 || world.has(entity, rotation) {
            if !world.has(entity, rotation) {
                world.insert(entity, rotation)?;
            }
            world.set(entity, rotation, "angle", f(degrees))?;
        }
    }
    if let Some(scale) = world.component("Scale") {
        let [x, y, _] = place.scale;
        if (x, y) != (1.0, 1.0) || world.has(entity, scale) {
            if !world.has(entity, scale) {
                world.insert(entity, scale)?;
            }
            world.set(entity, scale, "x", f(x))?;
            world.set(entity, scale, "y", f(y))?;
        }
    }
    Ok(())
}
