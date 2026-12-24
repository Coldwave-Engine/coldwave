//! Where two worlds differ: the checksum of each part of a world as `world.checksum`
//! names them, and the values of one field by thing, so two peers whose checksums
//! differ can say which value first did.

use frost_core::{Data, DataKey, Part, Value, World};

/// Each part of the world and its checksum, in the order the world's checksum covers
/// them: `entities`, each `Component.field`, each `state:SCRIPT:KEY`, `names`, `random`.
pub(crate) fn parts(world: &World) -> Vec<(String, u64)> {
    let mut parts = vec![("entities".to_owned(), world.checksum_of(|part| part == Part::Entities))];
    for component in world.components() {
        let schema = world.schema(component);
        let name = schema.name();
        for field in schema.fields() {
            let sum = world.checksum_of(|part| part == Part::Field { component: name, field: &field.name });
            parts.push((format!("{name}.{}", field.name), sum));
        }
    }
    for (script, state) in world.states() {
        let keys: Vec<String> = match state {
            Data::Table(entries) => entries
                .iter()
                .map(|(key, _)| match key {
                    DataKey::Text(key) => key.to_string(),
                    DataKey::Number(key) => key.to_string(),
                })
                .collect(),
            _ => vec![String::new()],
        };
        for key in keys {
            let sum = world.checksum_of(|part| part == Part::State { script, key: &key });
            parts.push((format!("state:{script}:{key}"), sum));
        }
    }
    parts.push(("names".to_owned(), world.checksum_of(|part| part == Part::Names)));
    parts.push(("random".to_owned(), world.checksum_of(|part| part == Part::Random)));
    parts.push(("captures".to_owned(), world.checksum_of(|part| part == Part::Captures)));
    parts.push(("meshes".to_owned(), world.checksum_of(|part| part == Part::Meshes)));
    parts
}

/// The first part whose checksum differs between `here` and `there`, or that one side
/// has and the other not.
pub(crate) fn first_differing(here: &[(String, u64)], there: &[(String, u64)]) -> Option<String> {
    for (name, sum) in here {
        match there.iter().find(|(other, _)| other == name) {
            Some((_, other)) if other == sum => {}
            _ => return Some(name.clone()),
        }
    }
    there.iter().find(|(name, _)| !here.iter().any(|(other, _)| other == name)).map(|(name, _)| name.clone())
}

/// The values of a `Component.field` part, by thing (its name, or `e3.0`), in slot
/// order; none for another part.
pub(crate) fn values(world: &World, part: &str) -> Vec<(String, String)> {
    let Some((component, field)) = part.split_once('.') else { return Vec::new() };
    let Some(id) = world.component(component) else { return Vec::new() };
    world
        .entities(id)
        .filter_map(|entity| {
            let value = world.get(entity, id, field).ok()?;
            let thing = world
                .name_of(entity)
                .map_or_else(|| format!("e{}.{}", entity.index(), entity.generation()), str::to_owned);
            let value = match value {
                Value::F32(number) => number.to_string(),
                Value::I32(number) => number.to_string(),
                Value::U32(number) => number.to_string(),
                Value::F64(number) => number.to_string(),
                Value::Bool(truth) => truth.to_string(),
                Value::Str(text) => format!("{text:?}"),
            };
            Some((thing, value))
        })
        .collect()
}
