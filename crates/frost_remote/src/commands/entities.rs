//! `world.entities`, the things of the world as an editor lists them, and
//! `world.revision`, which says whether such a list still holds.
//!
//! A city of 87,000 things is a list of 10 MB: a client may ask it a page at a time
//! (`after`, `limit`), or some things by id (`ids`, their names among the rest), with
//! each thing's parts (`parts`), and keep it until the world's revision moves.

use frost_core::{ComponentId, Entity, World};
use serde_json::{json, Value};

use super::{by_id, component, id};
use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

fn bad(problem: String) -> RemoteError {
    RemoteError::BadParams { command: "world.entities".into(), problem }
}

/// The place in the world of a thing under a parent with a `Transform`; None for any
/// other thing, whose own `Transform` is its place in the world.
fn placed(world: &World, entity: Entity) -> Option<frost_core::Place> {
    let transform = world.component("Transform")?;
    let (chain, _) = world.parents(entity);
    chain.iter().any(|up| world.has(*up, transform)).then(|| world.place(entity)).flatten()
}

/// The slot an id names, whether or not a thing lives there now: `after`'s.
fn slot_of(text: &str) -> Option<u32> {
    let (slot, generation) = text.strip_prefix('e')?.split_once('.')?;
    generation.parse::<u32>().ok()?;
    slot.parse().ok()
}

pub(crate) fn world_entities(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    // Where each is written, which orders the Things tree: what the scene writes, in the
    // order of its text, then what was made since. Read once for the scene's texts.
    let written = session.game.written();
    let world = session.world();
    let with = args.get("with").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let components: Vec<ComponentId> =
        with.iter().filter_map(Value::as_str).map(|name| component(world, name)).collect::<Result<_, _>>()?;
    let has = |entity: &Entity| components.iter().all(|component| world.has(*entity, *component));
    let after = match args.get("after") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => Some(slot_of(text).ok_or_else(|| {
            bad(format!("\"after\" is \"{text}\", and it is an id as world.entities gives one (e12.0)."))
        })?),
        Some(other) => return Err(bad(format!("\"after\" is {other}, and it is an id (e12.0)."))),
    };
    let limit = match args.get("limit") {
        None => None,
        Some(limit) => Some(limit.as_u64().filter(|limit| *limit >= 1).ok_or_else(|| {
            bad(format!("\"limit\" is {limit}, and it is how many things a page lists, 1 or more."))
        })? as usize),
    };
    let parts = match args.get("parts") {
        None | Some(Value::Bool(false)) => false,
        Some(Value::Bool(true)) => true,
        Some(other) => return Err(bad(format!("\"parts\" is {other}, and it is true or false."))),
    };
    // Some things by id, in the order asked; those not living are said apart.
    let (mut entities, mut gone): (Vec<Entity>, Vec<Value>) = (Vec::new(), Vec::new());
    match args.get("ids") {
        // As ever: every one, or those with the parts asked in the order the world finds them.
        None if after.is_none() && limit.is_none() => match components.is_empty() {
            true => entities.extend(world.living()),
            false => entities.extend(world.query(&components)),
        },
        // A page: in slot order, which no spawn or despawn elsewhere reorders.
        None => {
            let from = after.map_or(0, |slot| slot as usize + 1);
            let mut living = world.living().filter(|entity| entity.index() as usize >= from);
            match components.is_empty() {
                true => entities.extend(living.by_ref().take(limit.map_or(usize::MAX, |limit| limit + 1))),
                false => {
                    let mut kept = living.filter(has);
                    entities.extend(kept.by_ref().take(limit.map_or(usize::MAX, |limit| limit + 1)));
                }
            }
        }
        Some(Value::Array(ids)) if after.is_none() && limit.is_none() => {
            for asked in ids {
                let Some(text) = asked.as_str() else {
                    return Err(bad(format!("\"ids\" holds {asked}, and it holds ids as text (e12.0).")));
                };
                match by_id(world, text).filter(has) {
                    Some(entity) => entities.push(entity),
                    None => gone.push(asked.clone()),
                }
            }
        }
        Some(Value::Array(_)) => {
            return Err(bad("\"ids\" asks for those things, and \"after\" and \"limit\" for a page of all of them: give one or the other.".into()));
        }
        Some(other) => return Err(bad(format!("\"ids\" is {other}, and it is a list of ids (e12.0)."))),
    }
    // One more than a page was taken, to tell whether more come after it.
    let next = match limit.filter(|limit| entities.len() > *limit) {
        Some(limit) => {
            entities.truncate(limit);
            entities.last().map(|last| json!(id(*last)))
        }
        None => None,
    };
    let rows: Vec<Value> = entities
        .into_iter()
        .map(|entity| {
            let parent = Some(world.parent_name(entity)).filter(|name| !name.is_empty());
            let (file, line) = world.name_of(entity).and_then(|name| written.place(name)).unzip();
            // Where a thing under a placed parent is in the world, and is drawn: its own
            // Transform is local to the parent.
            let placed = parent.and_then(|_| placed(world, entity)).map(|place| {
                let short = |numbers: &[f64]| numbers.iter().map(|n| *n as f32).collect::<Vec<f32>>();
                json!({"at": short(&place.at), "turn": short(&place.turn), "scale": short(&place.scale)})
            });
            let mut row = json!({"id": id(entity), "name": session.name_of(entity), "parent": parent, "file": file, "line": line, "placed": placed});
            if parts {
                let names: Vec<&str> = world
                    .components()
                    .filter(|component| world.has(entity, *component))
                    .map(|component| world.schema(component).name())
                    .collect();
                row["parts"] = json!(names);
            }
            row
        })
        .collect();
    let mut answer = json!({"entities": rows});
    let paged = ["after", "limit", "ids", "parts"].iter().any(|name| args.get(name).is_some());
    if paged {
        answer["revision"] = revision(world);
    }
    if limit.is_some() {
        answer["next"] = next.unwrap_or(Value::Null);
    }
    if args.get("ids").is_some() {
        answer["gone"] = json!(gone);
    }
    Ok(answer)
}

/// The world's revision as text: a 64-bit number does not survive JSON's doubles.
fn revision(world: &World) -> Value {
    json!(format!("{:016x}", world.shape_version()))
}

pub(crate) fn world_revision(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    let world = session.world();
    Ok(json!({"step": session.steps(), "revision": revision(world), "count": world.entity_count()}))
}
