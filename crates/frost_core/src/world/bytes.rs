//! A world as bytes, for a moment of a game sent to a player who joins late: every
//! store's schema (by name and field type), rows and columns, the entities' slots,
//! names, the events kept, every script's `state` and the random source. Versions are
//! the process's own and are not written: a world read back has new ones, as a clone
//! has. Who wrote what (`World::track`) is not written either.
//!
//! A world is read into the world its game's files make ([`World::read_from`]), whose
//! components must be the same by name and by each field's name and type. Every count
//! and index read is held to what the world has before it is used, so bytes from
//! another machine give a world whose lists all agree, or an error, never a panic.

use std::sync::Arc;

use super::{next_version, Column, World, NO_ROW};
use crate::bytes::{Bytes, BytesError, Reader, Writer};
use crate::rows::{Rows, RowsMut};
use crate::schema::FieldType;
use crate::{Data, Entity, Event};

fn kind(kind: FieldType) -> u8 {
    match kind {
        FieldType::F32 => 0,
        FieldType::I32 => 1,
        FieldType::Bool => 2,
        FieldType::Str => 3,
        FieldType::F64 => 4,
        FieldType::U32 => 5,
    }
}

fn wrong(problem: String) -> BytesError {
    BytesError(problem)
}

/// Writes a column as its count and its rows: what a list of its values writes.
fn put(w: &mut Writer, world: &World, store: &super::Store, at: usize) {
    let numbers = |kind| store.numbers(&world.arena, at, kind).unwrap_or_default();
    match &store.columns[at] {
        Column::Str(values) => values.put(w),
        Column::Numbers { kind: FieldType::F32, .. } => {
            Rows::<f32>::new(numbers(FieldType::F32)).to_vec().put(w)
        }
        Column::Numbers { kind: FieldType::F64, .. } => {
            Rows::<f64>::new(numbers(FieldType::F64)).to_vec().put(w)
        }
        Column::Numbers { kind: FieldType::I32, .. } => {
            Rows::<i32>::new(numbers(FieldType::I32)).to_vec().put(w)
        }
        Column::Numbers { kind: FieldType::U32, .. } => {
            Rows::<u32>::new(numbers(FieldType::U32)).to_vec().put(w)
        }
        Column::Numbers { .. } => Rows::<bool>::new(numbers(FieldType::Bool)).to_vec().put(w),
    }
}

/// A column as a moment's bytes have it, before it is the store's.
enum Read {
    F32(Vec<f32>),
    F64(Vec<f64>),
    I32(Vec<i32>),
    U32(Vec<u32>),
    Bool(Vec<bool>),
    Str(Vec<String>),
}

/// A column of the kind `like` has.
fn column(r: &mut Reader<'_>, like: FieldType) -> Result<Read, BytesError> {
    Ok(match like {
        FieldType::F32 => Read::F32(r.take()?),
        FieldType::F64 => Read::F64(r.take()?),
        FieldType::I32 => Read::I32(r.take()?),
        FieldType::U32 => Read::U32(r.take()?),
        FieldType::Bool => Read::Bool(r.take()?),
        FieldType::Str => Read::Str(r.take()?),
    })
}

fn len(column: &Read) -> usize {
    match column {
        Read::F32(values) => values.len(),
        Read::F64(values) => values.len(),
        Read::I32(values) => values.len(),
        Read::U32(values) => values.len(),
        Read::Bool(values) => values.len(),
        Read::Str(values) => values.len(),
    }
}

impl World {
    /// Writes the world: see the top of `world/bytes.rs`.
    pub fn write_into(&self, w: &mut Writer) {
        w.len_of(self.stores.len());
        for store in &self.stores {
            w.put(&store.schema.name().to_owned());
            w.len_of(store.schema.fields().len());
            for field in store.schema.fields() {
                w.put(&field.name);
                w.put(&kind(field.default.field_type()));
            }
            w.put(&store.rows);
            w.put(&store.row_of);
            w.put(&store.changed);
            for at in 0..store.columns.len() {
                put(w, self, store, at);
            }
        }
        w.put(&self.generations);
        w.put(&self.alive);
        w.put(&self.free);
        w.put(&self.change_tick);
        w.put(&self.events);
        w.put(&self.kept);
        w.put(&self.keep_from);
        w.put(&self.event_names);
        let states: std::collections::BTreeMap<String, Data> =
            self.states.iter().map(|(name, (state, _))| (name.clone(), state.clone())).collect();
        w.put(&states);
        w.put(&*self.names);
        w.put(&*self.name_of);
        w.put(&self.rng);
        let meshes: std::collections::BTreeMap<String, crate::Built> =
            self.meshes.iter().map(|(name, kept)| (name.clone(), (*kept.mesh).clone())).collect();
        w.put(&meshes);
    }

    /// Reads a world written by [`World::write_into`] into a copy of `like`, the world
    /// the same game's files make: its components must be the moment's, in the same
    /// order, with the same fields of the same types. The error names the first that is
    /// not, or what in the bytes does not hold together.
    pub fn read_from(r: &mut Reader<'_>, like: &World) -> Result<World, BytesError> {
        let mut world = like.clone();
        let stores = r.count(1)?;
        if stores != world.stores.len() {
            return Err(wrong(format!(
                "the moment has {stores} components and this game {}",
                world.stores.len()
            )));
        }
        for store in &mut world.stores {
            let name: String = r.take()?;
            if name != store.schema.name() {
                return Err(wrong(format!(
                    "the moment has the component `{name}` where this game has `{}`",
                    store.schema.name()
                )));
            }
            let fields = r.count(1)?;
            if fields != store.schema.fields().len() {
                return Err(wrong(format!(
                    "`{name}` has {fields} fields in the moment and {} in this game",
                    store.schema.fields().len()
                )));
            }
            for field in store.schema.fields() {
                let (called, of): (String, u8) = (r.take()?, r.take()?);
                if called != field.name || of != kind(field.default.field_type()) {
                    return Err(wrong(format!(
                        "`{name}.{called}` in the moment is not `{name}.{}` of this game, or not of its type",
                        field.name
                    )));
                }
            }
            store.wipe(&mut world.arena);
            store.rows = r.take()?;
            store.row_of = r.take()?;
            store.changed = r.take()?;
            let kinds = store.columns.iter().map(Column::field_type);
            let read = kinds.map(|kind| column(r, kind)).collect::<Result<Vec<Read>, _>>()?;
            let rows = store.rows.len();
            if store.changed.len() != rows || read.iter().any(|column| len(column) != rows) {
                // No row of it is kept, so nothing is read of a store that failed.
                store.rows.clear();
                return Err(wrong(format!("`{name}`'s columns are not all {rows} rows long")));
            }
            store.room(&mut world.arena, rows, 0);
            for (at, read) in read.into_iter().enumerate() {
                let kind = store.columns[at].field_type();
                let numbers = store.numbers_mut(&mut world.arena, at, kind).unwrap_or_default();
                match read {
                    Read::Str(values) => store.columns[at] = Column::Str(Arc::new(values)),
                    Read::F32(values) => RowsMut::new(numbers).copy_from(values),
                    Read::F64(values) => RowsMut::new(numbers).copy_from(values),
                    Read::I32(values) => RowsMut::new(numbers).copy_from(values),
                    Read::U32(values) => RowsMut::new(numbers).copy_from(values),
                    Read::Bool(values) => RowsMut::new(numbers).copy_from(values),
                }
            }
            let stamp = next_version();
            store.stamps = vec![stamp; rows];
            store.writes.reset(stamp);
            store.versions = vec![next_version(); store.columns.len()];
            store.shape = next_version();
            store.lost = store.shape;
        }
        if world.arena.sparse() {
            world.pack();
        }
        world.generations = r.take()?;
        world.alive = r.take()?;
        world.free = r.take()?;
        world.change_tick = r.take()?;
        world.events = r.take()?;
        world.kept = r.take()?;
        world.keep_from = r.take()?;
        let named: Vec<String> = r.take()?;
        if !named.starts_with(&like.event_names) {
            return Err(wrong("the moment's events are not this game's".to_owned()));
        }
        world.event_names = named;
        let states: std::collections::BTreeMap<String, Data> = r.take()?;
        world.states = states
            .into_iter()
            .map(|(name, state)| (current_state_name(name), (state, next_version())))
            .collect();
        world.names = Arc::new(r.take()?);
        world.name_of = Arc::new(r.take()?);
        world.rng = r.take()?;
        let meshes: std::collections::BTreeMap<String, crate::Built> = r.take()?;
        if meshes.len() > crate::built::MESHES {
            return Err(wrong(format!("the moment has {} meshes, more than a world keeps", meshes.len())));
        }
        world.meshes.clear();
        for (name, mesh) in meshes {
            let refused = crate::built::mesh_name_refused(&name).map(|why| format!("a mesh {why}"));
            if let Some(why) =
                refused.or_else(|| mesh.check().err().map(|why| format!("the mesh \"{name}\" {why}")))
            {
                return Err(wrong(format!("the moment's {why}")));
            }
            if mesh.points.is_empty() {
                continue;
            }
            let hash = mesh.hash();
            let version = next_version();
            world.meshes.insert(name, crate::built::Kept { mesh: std::sync::Arc::new(mesh), hash, version });
        }
        world.meshes_written = next_version();
        world.tracker = None;
        world.renamed = next_version();
        world.reshaped = next_version();
        world.whole()?;
        world.resolve_parents();
        Ok(world)
    }

    /// Whether the lists of a world read from bytes agree with each other: every slot and
    /// row named is there, each row's slot names that row, each name its entity.
    fn whole(&self) -> Result<(), BytesError> {
        let slots = self.generations.len();
        let living = |entity: &Entity| {
            (entity.index() as usize) < slots
                && self.generations[entity.index() as usize] == entity.generation()
        };
        if self.alive.len() != slots || self.name_of.len() > slots {
            return Err(wrong("the moment's entity lists differ in length".to_owned()));
        }
        if self.free.iter().any(|slot| (*slot as usize) >= slots || self.alive[*slot as usize]) {
            return Err(wrong("the moment frees a slot it does not have, or one in use".to_owned()));
        }
        for store in &self.stores {
            if store.row_of.len() > slots {
                return Err(wrong(format!("`{}` has rows for slots there are not", store.schema.name())));
            }
            for (row, slot) in store.rows.iter().enumerate() {
                let back = store.row_of.get(*slot as usize).copied();
                if (*slot as usize) >= slots || !self.alive[*slot as usize] || back != Some(row as u32) {
                    return Err(wrong(format!(
                        "`{}`'s row {row} names no thing it has",
                        store.schema.name()
                    )));
                }
            }
            let rows = store.row_of.iter().filter(|row| **row != NO_ROW).count();
            if rows != store.rows.len()
                || store.row_of.iter().any(|row| *row != NO_ROW && *row as usize >= rows)
            {
                return Err(wrong(format!("`{}`'s rows and slots do not agree", store.schema.name())));
            }
        }
        let event = |event: &Event| {
            (event.id.0 as usize) < self.event_names.len()
                && event.entity.iter().chain(&event.other).all(|entity| (entity.index() as usize) < slots)
        };
        if !self.events.iter().all(event)
            || self.kept > self.events.len()
            || self.keep_from.is_some_and(|from| from > self.events.len())
        {
            return Err(wrong("the moment's events name what it has not".to_owned()));
        }
        for (name, entity) in self.names.iter() {
            let own = self.name_of.get(entity.index() as usize).and_then(Option::as_deref);
            if !living(entity) || !self.alive[entity.index() as usize] || own != Some(name.as_str()) {
                return Err(wrong(format!("the name \"{name}\" names no thing of the moment's")));
            }
        }
        if self.name_of.iter().flatten().count() != self.names.len() {
            return Err(wrong("the moment's names and named things do not agree".to_owned()));
        }
        Ok(())
    }
}

/// The names the engine kept its own state under before the rename, as the prefix and the
/// name after it (`<prefix>_ui`, `<prefix>_stream`), with the names they have now. The old
/// prefix is put together when a moment is read, so the program carries no old name as text.
const OLD_STATE_NAMES: [(&str, &str); 2] = [("ui", "frost_ui"), ("stream", "frost_stream")];

/// The name a moment's state is read under: its own, or, for a state the engine kept under
/// its name from before the rename (a moment from a peer on an engine of then), today's.
pub(crate) fn current_state_name(name: String) -> String {
    let old = ["v", "en_"].concat();
    let found = name
        .strip_prefix(old.as_str())
        .and_then(|rest| OLD_STATE_NAMES.iter().find(|(part, _)| *part == rest));
    found.map_or(name, |(_, new)| (*new).to_owned())
}
