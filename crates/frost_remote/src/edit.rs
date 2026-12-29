//! `world.spawn`, `world.move`, `world.despawn`, `world.insert` and `world.remove`: what an editor does to
//! the running game so that a change to a scene shows at once. None writes a file: the
//! scene file stays the truth, and a reset or a restart puts the game back to it.

use frost_core::{ComponentId, Entity, Value as FieldValue, World};
use serde_json::{json, Map, Value};

use crate::catalogue::Args;
use crate::commands::{component, entity, field_from, field_value, id};
use crate::error::RemoteError;
use crate::session::Session;

/// The fields a client gave a component, as values of their types: what the
/// `components` of `world.spawn` give each one, and the `fields` of `world.insert`. A
/// preset comes first, so what is given beside it changes it, as in a scene.
fn values<'a>(
    world: &World,
    name: &str,
    component: ComponentId,
    fields: &'a Map<String, Value>,
) -> Result<Vec<(&'a str, FieldValue)>, RemoteError> {
    let schema = world.schema(component);
    let mut values = Vec::new();
    for (field, given) in fields {
        let Some(known) = schema.fields().iter().find(|known| known.name == *field) else {
            let unknown = frost_core::WorldError::unknown_field(schema, field);
            return Err(RemoteError::World(unknown));
        };
        values.push((field.as_str(), field_from(&known.default, given, &format!("{name}.{field}"))?));
    }
    let preset = schema.preset_field().map(|at| schema.fields()[at].name.as_str());
    values.sort_by_key(|(field, _)| Some(*field) != preset);
    Ok(values)
}

/// Makes a change to the world and holds it to what a scene is held to (a picture, a
/// clip, a text style, a shape the physics can make, a layout); a change that is refused
/// leaves the world as it was to the bit, a slot it would have used too. A refusal says
/// too whether the world was refused without the change: then the change is not why. A joint or
/// a thing of a model that is missing already is no reason to refuse it.
fn settled<T>(
    session: &mut Session,
    change: impl FnOnce(&mut World) -> Result<T, RemoteError>,
) -> Result<T, (RemoteError, bool)> {
    session.game.bones.look(&session.game.world);
    let before = session.world().clone();
    let done = change(session.world_mut()).and_then(|done| {
        session.game.bones.changed(&session.game.world, std::path::Path::new("the running game"))?;
        session.game.settle().map(|()| done)
    });
    done.map_err(|error| {
        *session.world_mut() = before;
        // The subsystems forget the change.
        (error, session.game.settle().is_err())
    })
}

/// An entity as a sentence names it.
fn called(world: &World, entity: Entity) -> String {
    match world.name_of(entity) {
        Some(name) => format!("`{name}`"),
        None => format!("the entity {}", id(entity)),
    }
}

pub(crate) fn world_spawn(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let bad = |problem: String| RemoteError::BadParams { command: "world.spawn".into(), problem };
    // Everything is read first, so a mistake spawns nothing.
    let world = session.world();
    let mut made: Vec<(ComponentId, Vec<(&str, FieldValue)>)> = Vec::new();
    for (name, fields) in args.get("components").and_then(Value::as_object).into_iter().flatten() {
        let component = component(world, name)?;
        let fields = fields.as_object().ok_or_else(|| {
            bad(format!(
                "\"components\".\"{name}\" must be an object of the component's fields, like {{\"x\": 10}}, or {{}} for its defaults."
            ))
        })?;
        made.push((component, values(world, name, component, fields)?));
    }
    let name = args.get("name").and_then(Value::as_str);
    let under = args.get("under").and_then(Value::as_str).filter(|under| !under.is_empty());
    if let Some(under) = under.filter(|under| world.named(under).is_none()) {
        return Err(bad(format!(
            "\"under\" is \"{under}\", and no entity has that name: name the entity to put it under."
        )));
    }
    let entity = settled(session, |world| {
        let entity = world.spawn();
        let named = name.map_or(Ok(()), |name| world.name(entity, name));
        let named = named.and_then(|()| match under {
            Some(under) => {
                let parent = world.component(frost_core::PARENT).expect("every game declares Parent");
                world
                    .insert(entity, parent)
                    .and_then(|()| world.set(entity, parent, "of", FieldValue::Str(under.to_owned())))
            }
            None => Ok(()),
        });
        named
            .and_then(|()| {
                made.into_iter().try_for_each(|(component, values)| {
                    world.insert(entity, component)?;
                    values
                        .into_iter()
                        .try_for_each(|(field, value)| world.set(entity, component, field, value))
                })
            })
            .map_err(RemoteError::World)
            .and_then(|()| match crate::parents::wrong(world, entity) {
                Some(problem) => Err(RemoteError::Parent { path: "world.spawn".into(), problem }),
                None => Ok(entity),
            })
    })
    .map_err(|(error, _)| error)?;
    Ok(json!({"entity": id(entity), "name": name}))
}

pub(crate) fn world_move(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let bad = |problem: String| RemoteError::BadParams { command: "world.move".into(), problem };
    let entity = entity(session, args.text("entity"))?;
    if args.get("before").is_some() {
        return Err(bad(
            "\"before\" is not built yet: a thing's place among its siblings is the order of its scene's text, and moving its table there is the scene door's edit, which cannot move a table yet. Move it without \"before\"; it is shown after its siblings until the scene is written so."
                .to_owned(),
        ));
    }
    let under = args.text("under");
    let keep_world = match args.get("keep").and_then(Value::as_str).unwrap_or("local") {
        "world" => true,
        "local" => false,
        other => return Err(bad(format!("\"keep\" is \"{other}\": it is \"world\" (stay where it is) or \"local\" (move with the new parent)."))),
    };
    let world = session.world();
    if !under.is_empty() && world.named(under).is_none() {
        return Err(bad(format!("\"under\" is \"{under}\", and no entity has that name: name the entity to put it under, or \"\" for nothing.")));
    }
    let was = world.place(entity);
    settled(session, |world| {
        let parent = world.component(frost_core::PARENT).expect("every game declares Parent");
        match under {
            "" => {
                world.remove(entity, parent);
            }
            under => {
                if !world.has(entity, parent) {
                    world.insert(entity, parent).map_err(RemoteError::World)?;
                }
                // Moving to an entity leaves a former joint attachment.
                world
                    .set(entity, parent, "joint", FieldValue::Str(String::new()))
                    .map_err(RemoteError::World)?;
                world
                    .set(entity, parent, "of", FieldValue::Str(under.to_owned()))
                    .map_err(RemoteError::World)?;
            }
        }
        if let Some(problem) = crate::parents::wrong(world, entity) {
            return Err(RemoteError::Parent { path: "world.move".into(), problem });
        }
        // Where it was in the world, worked out as its own place under the new parent.
        if let (true, Some(was)) = (keep_world, was) {
            let mut above = frost_core::Place::ORIGIN;
            let mut child = entity;
            for up in world.parents(entity).0 {
                let joint = world.parent_joint(child);
                // One that is not there is not in the way (`World::place_under`).
                if let Some(Ok(socket)) = (!joint.is_empty()).then(|| world.joint_local(up, joint)) {
                    above = socket.compose(&above);
                }
                if let Some(own) = world.own_place(up) {
                    above = own.compose(&above);
                }
                child = up;
            }
            crate::parents::put_place(world, entity, &above.local(&was)).map_err(RemoteError::World)?;
        }
        Ok(())
    })
    .map_err(|(error, _)| error)?;
    let under = Some(under).filter(|under| !under.is_empty());
    Ok(json!({"entity": id(entity), "under": under}))
}

pub(crate) fn world_despawn(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let entity = entity(session, args.text("entity"))?;
    session.world_mut().despawn_with_nodes(entity);
    // The physics and the interface let go of it now, and of what went with it: what was
    // under it and, for a node, the nodes in it.
    let _ = session.game.settle();
    Ok(json!({"entity": id(entity)}))
}

pub(crate) fn world_insert(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let entity = entity(session, args.text("entity"))?;
    let name = args.text("component");
    let world = session.world();
    let component = component(world, name)?;
    if world.has(entity, component) {
        let problem = format!(
            "{} has a `{name}` already. world.set changes its fields; world.remove and then world.insert puts it on afresh.",
            called(world, entity)
        );
        return Err(RemoteError::BadParams { command: "world.insert".into(), problem });
    }
    let empty = Map::new();
    let given =
        values(world, name, component, args.get("fields").and_then(Value::as_object).unwrap_or(&empty))?;
    // Every field is written, the defaults too, so that blame names the client as the
    // writer of the whole part, as it names it the maker of an entity it spawned: the
    // defaults of those not given first, then those given, a preset first among them.
    let defaults = world
        .schema(component)
        .fields()
        .iter()
        .filter(|field| !given.iter().any(|(named, _)| *named == field.name));
    let fields: Vec<(String, FieldValue)> = defaults
        .map(|field| (field.name.clone(), field.default.clone()))
        .chain(given.iter().map(|(field, value)| ((*field).to_owned(), value.clone())))
        .collect();
    settled(session, |world| {
        world.insert(entity, component).map_err(RemoteError::World)?;
        fields.into_iter().try_for_each(|(field, value)| {
            world.set(entity, component, &field, value).map_err(RemoteError::World)
        })
    })
    .map_err(|(error, _)| error)?;
    let world = session.world();
    let now: Map<String, Value> = world
        .schema(component)
        .fields()
        .iter()
        .filter_map(|field| {
            let value = world.get(entity, component, &field.name).ok()?;
            Some((field.name.clone(), field_value(&value)))
        })
        .collect();
    Ok(json!({"entity": id(entity), "component": name, "fields": now}))
}

/// The tweens that change a field of one component of an entity.
fn tweens_of(world: &World, entity: Entity, name: &str) -> Vec<Entity> {
    let Some(tween) = world.component("Tween") else { return Vec::new() };
    let whole = |of: Entity, field| match world.get(of, tween, field) {
        Ok(FieldValue::I32(number)) => Some(number),
        _ => None,
    };
    let aimed = |of: Entity| {
        whole(of, "slot") == Some(entity.index() as i32)
            && whole(of, "generation") == Some(entity.generation() as i32)
            && world.get(of, tween, "component") == Ok(FieldValue::Str(name.to_owned()))
    };
    world.entities(tween).filter(|of| aimed(*of)).collect()
}

pub(crate) fn world_remove(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let entity = entity(session, args.text("entity"))?;
    let name = args.text("component");
    let world = session.world();
    let component = component(world, name)?;
    if !world.has(entity, component) {
        return Err(RemoteError::World(frost_core::WorldError::MissingComponent(name.to_owned())));
    }
    // A tween of a field that is not there has nothing to do: it goes with the part.
    let gone = tweens_of(world, entity, name);
    let who = called(world, entity);
    let removed = settled(session, |world| {
        world.remove(entity, component);
        gone.iter().for_each(|tween| {
            world.despawn(*tween);
        });
        Ok(())
    });
    removed.map_err(|(because, already)| match already {
        // What was wrong before is said as it is.
        true => because,
        false => RemoteError::Needed { entity: who, component: name.to_owned(), because: Box::new(because) },
    })?;
    let gone: Vec<String> = gone.into_iter().map(id).collect();
    Ok(json!({"entity": id(entity), "component": name, "gone": gone}))
}

/// What `world.apply` does with each write: the command that makes it.
const APPLIED: [(&str, &str); 5] = [
    ("spawn", "world.spawn"),
    ("insert", "world.insert"),
    ("set", "world.set"),
    ("remove", "world.remove"),
    ("despawn", "world.despawn"),
];

/// Several writes to the running game as one: each is made in order as its own command
/// makes it, and when one is refused the world goes back to what it was before the first,
/// to the bit. A write names the entity of an earlier one (the one it spawned, or wrote
/// to) as `"$N"`, N its place in the list from 0.
pub(crate) fn world_apply(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let bad = |problem: String| RemoteError::BadParams { command: "world.apply".into(), problem };
    let writes = args.get("writes").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    if writes.is_empty() {
        return Err(bad("\"writes\" is empty: give at least one write, like {\"op\": \"set\", \"entity\": \"player\", \"component\": \"Transform\", \"field\": \"x\", \"value\": 10}.".into()));
    }
    let before = session.world().clone();
    let mut done: Vec<Value> = Vec::with_capacity(writes.len());
    // The writes of a scale are held to what a collider can take together, after the
    // last: one alone may leave a ball scaled along one axis.
    session.game.physics.batch = true;
    let last = writes.len() - 1;
    for (at, write) in writes.iter().enumerate() {
        let mut applied = apply_one(session, at, write, &done);
        if at == last && applied.is_ok() {
            if let Err(refused) = session.game.physics.scaled(&session.game.world) {
                applied = Err(refused);
            }
        }
        if at == last || applied.is_err() {
            session.game.physics.batch = false;
        }
        match applied {
            Ok(said) => done.push(said),
            Err(because) => {
                *session.world_mut() = before;
                // The subsystems forget what the writes made.
                let _ = session.game.settle();
                return Err(RemoteError::Applied { at, because: Box::new(because) });
            }
        }
    }
    Ok(json!({ "writes": done }))
}

/// One write of a `world.apply`, `done` the answers of those before it.
fn apply_one(session: &mut Session, at: usize, write: &Value, done: &[Value]) -> Result<Value, RemoteError> {
    let bad = |problem: String| RemoteError::BadParams { command: "world.apply".into(), problem };
    let ops = APPLIED.iter().map(|(op, _)| format!("\"{op}\"")).collect::<Vec<_>>().join(", ");
    let Some(write) = write.as_object() else {
        return Err(bad(format!("writes[{at}] is not an object: each write is {{\"op\": ..., and the parameters of its command}}.")));
    };
    let op = write.get("op").and_then(Value::as_str).unwrap_or_default();
    let Some((_, name)) = APPLIED.iter().find(|(known, _)| *known == op) else {
        return Err(bad(format!(
            "writes[{at}].op is {}: it is one of {ops}.",
            write.get("op").map_or("missing".to_owned(), Value::to_string)
        )));
    };
    let mut params = write.clone();
    params.remove("op");
    // An entity an earlier write spawned, by its place in the list.
    if let Some(Value::String(named)) = params.get("entity") {
        if let Some(earlier) = named.strip_prefix('$') {
            // Every write before this one answered with the entity it wrote to.
            let spawned = earlier
                .parse::<usize>()
                .ok()
                .filter(|earlier| *earlier < at)
                .map(|earlier| done[earlier]["entity"].clone());
            let Some(spawned) = spawned else {
                return Err(bad(format!("writes[{at}].entity is \"{named}\": \"$N\" names the entity of an earlier write, N its place in the list from 0, and {at} is the first that could not be named so.")));
            };
            params.insert("entity".into(), spawned);
        }
    }
    let command = crate::catalogue::find(name).expect("every op names a command of the catalogue");
    command.within(session, &params)
}
