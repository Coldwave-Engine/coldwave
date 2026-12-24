//! Cell contents use the world's existing plain data representation.
use crate::{Data, DataKey, Entity, Value, World};

pub(super) fn table(rows: impl IntoIterator<Item = (String, Data)>) -> Data {
    let mut rows: Vec<_> = rows.into_iter().map(|(k, v)| (DataKey::Text(k.into()), v)).collect();
    rows.sort_by(|a, b| a.0.order(&b.0));
    Data::Table(rows.into())
}

pub(super) fn entries(data: &Data) -> impl Iterator<Item = (&str, &Data)> {
    let rows = match data {
        Data::Table(rows) => rows.as_slice(),
        _ => &[],
    };
    rows.iter().filter_map(|(k, v)| match k {
        DataKey::Text(k) => Some((k.as_str(), v)),
        _ => None,
    })
}

pub(super) fn get<'a>(data: &'a Data, key: &str) -> Option<&'a Data> {
    entries(data).find(|(k, _)| *k == key).map(|(_, v)| v)
}

pub(super) fn number(data: Option<&Data>) -> f64 {
    match data {
        Some(Data::Number(n)) => *n,
        _ => 0.0,
    }
}

pub(super) fn handle(entity: Entity) -> Data {
    table([
        ("index".into(), Data::Number(entity.index().into())),
        ("generation".into(), Data::Number(entity.generation().into())),
    ])
}

pub(super) fn entity(data: &Data, world: &World) -> Option<Entity> {
    let e = world.entity_at(number(get(data, "index")) as u32)?;
    (e.generation() == number(get(data, "generation")) as u32).then_some(e)
}

/// All of a thing's components, in name order, with exact numeric field values. A field
/// the engine added later ([`crate::Schema::added`]) that holds its default is left out,
/// as the world's checksum leaves it out: a row saved with it is the row the engine before
/// it saved, so a new field moves no streamed game's run. Entered again, a field a row
/// leaves out holds its default, and a row that has it (saved by an older engine, which
/// wrote every field) enters the same thing.
pub fn stream_row(world: &World, entity: Entity) -> Data {
    table(world.components().filter(|c| world.has(entity, *c)).map(|c| {
        let held = |f: &&crate::Field| {
            !f.added || world.get(entity, c, &f.name).expect("existing field") != f.default
        };
        let fields = world.schema(c).fields().iter().filter(held).map(|f| {
            let value = match world.get(entity, c, &f.name).expect("existing field") {
                Value::F32(n) => Data::Number(n.into()),
                Value::F64(n) => Data::Number(n),
                Value::I32(n) => Data::Number(n.into()),
                Value::U32(n) => Data::Number(n.into()),
                Value::Bool(b) => Data::Bool(b),
                Value::Str(s) => Data::Text(s),
            };
            (f.name.clone(), value)
        });
        (world.schema(c).name().to_owned(), table(fields))
    }))
}

pub(super) fn enter(world: &mut World, name: &str, row: &Data) -> Result<Entity, String> {
    if world.named(name).is_some() {
        return Err(format!(
            "E0578 cell thing `{name}` already exists; use a unique name for world-spawned things"
        ));
    }
    let e = world.spawn();
    world.name(e, name).map_err(|e| e.to_string())?;
    for (part, fields) in entries(row) {
        let c = world.component(part).ok_or_else(|| format!("E0578 cell component `{part}` is missing"))?;
        world.insert(e, c).map_err(|e| e.to_string())?;
        for (field, data) in entries(fields) {
            let default = world.get(e, c, field).map_err(|e| e.to_string())?;
            let n = number(Some(data));
            let value = match default {
                Value::F32(_) => Value::F32(n as f32),
                Value::F64(_) => Value::F64(n),
                Value::I32(_) => Value::I32(n as i32),
                Value::U32(_) => Value::U32(n as u32),
                Value::Bool(_) => Value::Bool(matches!(data, Data::Bool(true))),
                Value::Str(_) => Value::Str(data.text().unwrap_or_default().into_owned()),
            };
            world.set(e, c, field, value).map_err(|e| e.to_string())?;
        }
    }
    Ok(e)
}
