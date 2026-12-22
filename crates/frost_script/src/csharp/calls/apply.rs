//! Applying deferred changes once the script has returned its borrowed columns.
use super::{more, Change, Target};
use frost_core::{Entity, Value, World};

/// Does what a step wrote down, in order, and returns what each thing to come became.
/// An error is the line that asked and what went wrong; what was done before it stays.
pub(crate) fn apply(
    world: &mut World,
    changes: &mut Vec<(Change, u32, u32)>,
    writer: impl Fn(u32) -> Option<frost_core::Writer>,
) -> Result<Vec<Entity>, (u32, String)> {
    let mut made: Vec<Entity> = Vec::new();
    for (change, line, _) in changes.drain(..) {
        if let Some(writer) = writer(line) {
            world.writing(writer);
        }
        let failed = |message: String| (line, message);
        let resolve = |target: Target, made: &[Entity]| {
            match target {
            Target::Real(entity) => Ok(entity),
            Target::Coming(n) => made.get(n as usize).copied().ok_or_else(|| {
                failed("a `Thing` with a `Place` below 0 is one a step made, and this step made no such thing: a `Thing` comes from the engine, not from numbers".to_owned())
            }),
        }
        };
        match change {
            Change::Spawn { components, name } => {
                let entity = world.spawn();
                made.push(entity);
                if let Some(name) = name {
                    world.name(entity, &name).map_err(|error| failed(error.to_string()))?;
                }
                for component in components {
                    world.insert(entity, component).map_err(|error| failed(error.to_string()))?;
                }
            }
            Change::Despawn(target) => {
                world.despawn_with_nodes(resolve(target, &made)?);
            }
            Change::Set { thing, component, field, value } => {
                let entity = resolve(thing, &made)?;
                if world.is_alive(entity) && !world.has(entity, component) {
                    let name = world.schema(component).name().to_owned();
                    return Err(failed(format!(
                        "the thing has no `{name}`: give it the component when it is made"
                    )));
                }
                // A thing despawned earlier in the same step is written to no more, as in Luau.
                if world.is_alive(entity) {
                    world.set(entity, component, &field, value).map_err(|error| failed(error.to_string()))?;
                }
            }
            Change::SetKey { thing, key, value } => {
                let entity = resolve(thing, &made)?;
                // A thing despawned earlier in the same step is written to no more.
                if !world.set_at_key(entity, key, value) && world.is_alive(entity) {
                    let name = world
                        .field_at_key(key)
                        .map(|(part, _)| world.schema(part).name())
                        .unwrap_or("unknown component");
                    return Err(failed(format!(
                        "the thing has no `{name}`: give it the component when it is made"
                    )));
                }
            }
            Change::Send { event, thing, value } => {
                let id = world.declare_event(&event);
                let entity = thing.map(|target| resolve(target, &made)).transpose()?;
                world.send(id, entity, value);
            }
            Change::Tween { mut values, target } => {
                let target = resolve(target, &made)?;
                if let (Value::F32(from), Value::Str(component), Value::Str(field)) =
                    (&values[4], &values[2], &values[3])
                {
                    if from.is_nan() {
                        let now =
                            world.component(component).and_then(|kind| world.get(target, kind, field).ok());
                        values[4] = Value::F32(match now {
                            Some(Value::F32(now)) => now,
                            Some(Value::I32(now)) => now as f32,
                            Some(Value::F64(now)) => now as f32,
                            Some(Value::U32(now)) => now as f32,
                            _ => {
                                return Err(failed(format!(
                                    "the thing has no `{component}.{field}` to tween"
                                )))
                            }
                        });
                    }
                }
                (values[0], values[1]) =
                    (Value::I32(target.index() as i32), Value::I32(target.generation() as i32));
                let kind = world
                    .component("Tween")
                    .ok_or_else(|| failed("this game has no animation".to_owned()))?;
                let entity = world.spawn();
                made.push(entity);
                let _ = world.insert(entity, kind);
                for (field, value) in crate::rules::TWEEN.iter().zip(values) {
                    let _ = world.set(entity, kind, field, value);
                }
            }
            Change::Focus(target) => frost_core::ask_focus(world, resolve(target, &made)?),
            Change::Timer { values, about } => {
                let about = about.map(|target| resolve(target, &made)).transpose()?;
                made.push(more::timer(world, *values, about).map_err(failed)?);
            }
            Change::Add { thing, component, field, by } => {
                let entity = resolve(thing, &made)?;
                if let Ok(Value::F32(now)) = world.get(entity, component, field) {
                    let _ = world.set(entity, component, field, Value::F32(now + by));
                }
            }
            Change::Emit { thing, count } => {
                let emitter = resolve(thing, &made)?;
                made.push(frost_core::emit(world, emitter, count).map_err(failed)?);
            }
            Change::StreamHold(x, z, on) => {
                frost_core::stream_hold(world, x, z, on).map_err(|s| (line, s))?
            }
            Change::Capture(player, on) => world.capture(player, on),
            Change::Mesh(meshed) => super::mesh::apply(world, *meshed).map_err(failed)?,
            Change::NavAsk(from, to) => {
                frost_core::nav_ask(world, from, to);
            }
            Change::NavForget(id) => {
                frost_core::nav_cancel(world, id);
            }
            Change::Background(colour) => {
                world.set_state(frost_core::FRAME_BACKGROUND, frost_core::Data::Number(colour));
            }
            Change::Pause(on) => {
                // Nothing is kept for a game that never paused: its checksum is as it was.
                if on || world.state(frost_core::PHYSICS_PAUSED).is_some() {
                    world.set_state(frost_core::PHYSICS_PAUSED, frost_core::Data::Bool(on));
                }
            }
        }
    }
    Ok(made)
}
