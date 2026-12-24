//! The world: entities, and components stored in packed columns.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use crate::arena::Arena;
use crate::blame::{Change, Tracker, Writer};
use crate::column::Column;
use crate::data::{self, Data};
use crate::error::WorldError;
use crate::event::{Event, EventId};
use crate::rows::{Rows, RowsMut};
use crate::schema::{FieldType, Schema, Value};
use crate::time::Rng;

mod between;
mod bytes;
mod captures;
mod checksum;
mod elsewhere;
mod entities;
mod keys;
mod lent;
mod memory;
mod meshes;
mod parents;
mod places;
mod store;
mod writes;
pub use between::Moment;
pub use checksum::Part;
pub use elsewhere::Elsewhere;
pub use lent::Taken;
use store::Store;

const NO_ROW: u32 = u32::MAX;

/// A handle to an entity. A stale handle is detected by its generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Entity {
    index: u32,
    generation: u32,
}

impl Entity {
    /// The slot this entity occupies. Slots are reused after a despawn.
    pub fn index(self) -> u32 {
        self.index
    }

    /// How many times the slot had been reused when this handle was made.
    pub fn generation(self) -> u32 {
        self.generation
    }

    /// The handle of a slot and generation, as a moment read from bytes names one: whether
    /// it names a living entity is for the world it is used with to say.
    pub(crate) fn of(index: u32, generation: u32) -> Self {
        Self { index, generation }
    }
}

/// A handle to a declared component.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ComponentId(u32);

impl ComponentId {
    /// Its place among the world's components, in the order they were declared.
    pub(crate) fn place(self) -> usize {
        self.0 as usize
    }
}

/// A field resolved once: a component and the place of one of its columns. What a
/// system keeps instead of two names, so that a read or a write compares no text. It
/// holds for the world it was asked of and for every copy of that world.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Handle {
    component: ComponentId,
    column: u32,
}

impl Handle {
    /// The component the field is of.
    pub fn component(self) -> ComponentId {
        self.component
    }
}

/// Where versions come from: one count for the whole program, so that no two writes
/// anywhere share one. A world's own count would not do: a world put back from a copy
/// and then written to would reach a number its other future also reached.
///
/// Nothing that can be observed may depend on a version's value: it differs from run
/// to run and between threads' turns. A version is never written to a file, a snapshot
/// or an answer, never part of a checksum and never compared with one from another
/// process. It is only ever compared, in this process, with a version kept earlier, to
/// decide whether work whose result would be the same may be left out.
static VERSIONS: AtomicU64 = AtomicU64::new(1);

/// A test's switch: see [`distrust_versions`].
static DISTRUST: AtomicBool = AtomicBool::new(false);

fn next_version() -> u64 {
    VERSIONS.fetch_add(1, Ordering::Relaxed)
}

/// For tests, never for a program that ships: while on, every question a system asks
/// to learn whether it may leave work out is answered "everything changed", in every
/// world of the process, so every system does all its work in every step. A game must
/// play the same either way; a test plays it both ways and compares.
#[doc(hidden)]
pub fn distrust_versions(on: bool) {
    DISTRUST.store(on, Ordering::Relaxed);
}

fn distrusted() -> bool {
    DISTRUST.load(Ordering::Relaxed)
}

/// Which copy a world is. A copy of a world is another world from then on, with a
/// lineage of its own: so a system that kept something about a world can tell that the
/// world was replaced by a copy taken earlier, whatever the versions in it say.
#[derive(Debug)]
struct Lineage(u64);

impl Clone for Lineage {
    fn clone(&self) -> Self {
        Self(next_version())
    }
}

/// One world of entities and components.
#[derive(Clone, Debug)]
pub struct World {
    pub(crate) skeletons: crate::bones::Skeletons,
    generations: Vec<u32>,
    alive: Vec<bool>,
    free: Vec<u32>,
    stores: Vec<Store>,
    /// Where every column of numbers is kept: see `arena.rs`.
    arena: Arena,
    /// Shared, as names are, by copies of the world until one of them writes it.
    by_name: Arc<BTreeMap<String, ComponentId>>,
    change_tick: u32,
    events: Vec<Event>,
    /// How many of `events`, at the front, the last clear kept from the step before.
    kept: usize,
    /// Where in `events` those that outlive the next clear start, once something said so.
    keep_from: Option<usize>,
    event_names: Vec<String>,
    /// What each script keeps between steps, by the script's name, with the version of
    /// its last write: [`World::state_version`].
    states: BTreeMap<String, (Data, u64)>,
    /// The meshes scripts built, by name (`built.rs`), and the version of the last write
    /// of any: [`World::meshes_written`].
    meshes: BTreeMap<String, crate::built::Kept>,
    meshes_written: u64,
    /// The entities that have a name, by it.
    names: Arc<BTreeMap<String, Entity>>,
    /// Each slot's name, when its entity has one: so a despawn knows without looking.
    name_of: Arc<Vec<Option<String>>>,
    /// The random source of the simulation.
    rng: Rng,
    /// Who wrote what, while somebody asks: see [`World::track`]. Boxed, so a world
    /// that is only played carries one pointer.
    tracker: Option<Box<Tracker>>,
    lineage: Lineage,
    /// The version of the last time a name was given or went: [`World::names_version`].
    renamed: u64,
    /// The version of the last time a thing was made or let go, gained or lost a part,
    /// or was named: [`World::shape_version`].
    reshaped: u64,
    /// Which players' pointers the game asked to capture, one bit a player
    /// ([`World::capture`]): what the game said, not what the device granted.
    captures: u16,
    /// Derived parent handles; never serialized or checksummed.
    pub(crate) parents: parents::Parents,
    places: places::Fields,
}

impl World {
    /// An empty world. The change tick starts at 1, so `changed_since(c, 0)` returns
    /// every row.
    pub fn new() -> Self {
        Self {
            skeletons: Default::default(),
            generations: Vec::new(),
            alive: Vec::new(),
            free: Vec::new(),
            stores: Vec::new(),
            arena: Arena::default(),
            by_name: Arc::default(),
            change_tick: 1,
            events: Vec::new(),
            kept: 0,
            keep_from: None,
            event_names: Vec::new(),
            states: BTreeMap::new(),
            meshes: BTreeMap::new(),
            meshes_written: 0,
            names: Arc::default(),
            name_of: Arc::default(),
            rng: Rng::new(0),
            tracker: None,
            lineage: Lineage(next_version()),
            renamed: 0,
            reshaped: next_version(),
            captures: 0,
            parents: parents::Parents::default(),
            places: places::Fields::default(),
        }
    }

    /// Declares a component from its schema.
    pub fn declare(&mut self, schema: Schema) -> Result<ComponentId, WorldError> {
        if self.by_name.contains_key(schema.name()) {
            return Err(WorldError::DuplicateComponent(schema.name().to_owned()));
        }
        let id = ComponentId(self.stores.len() as u32);
        Arc::make_mut(&mut self.by_name).insert(schema.name().to_owned(), id);
        self.stores.push(Store::new(schema));
        if self.schema(id).name() == crate::PARENT {
            self.parents.component = Some(id);
        }
        self.resolve_place_fields(id);
        Ok(id)
    }

    /// Looks a component up by name.
    pub fn component(&self, name: &str) -> Option<ComponentId> {
        self.by_name.get(name).copied()
    }

    /// Every declared component, in the order they were declared.
    pub fn components(&self) -> impl Iterator<Item = ComponentId> {
        (0..self.stores.len() as u32).map(ComponentId)
    }

    /// The schema a component was declared with.
    pub fn schema(&self, component: ComponentId) -> &Schema {
        &self.stores[component.0 as usize].schema
    }

    /// Gives values of a component's whole-number field the names the game calls them
    /// by ([`Schema::name_values`]). It changes no value, no checksum and no snapshot.
    pub fn name_values(&mut self, component: ComponentId, field: &str, names: &[(String, i32)]) {
        Arc::make_mut(&mut self.stores[component.0 as usize].schema).name_values(field, names);
    }

    /// Adds a component with its default values. Does nothing if it is already there.
    pub fn insert(&mut self, entity: Entity, component: ComponentId) -> Result<(), WorldError> {
        if !self.is_alive(entity) {
            return Err(WorldError::DeadEntity);
        }
        let store = &mut self.stores[component.0 as usize];
        if store.row(entity.index).is_some() {
            return Ok(());
        }
        let slot = entity.index as usize;
        if store.row_of.len() <= slot {
            store.row_of.resize(slot + 1, NO_ROW);
        }
        store.row_of[slot] = store.rows.len() as u32;
        store.rows.push(entity.index);
        store.changed.push(self.change_tick);
        store.shape = next_version();
        self.reshaped = store.shape;
        store.stamps.push(store.shape);
        store.writes.push(store.shape, entity.index);
        let rows = store.rows.len();
        if store.room(&mut self.arena, rows, rows - 1) && self.arena.sparse() {
            self.pack();
        }
        let store = &mut self.stores[component.0 as usize];
        for column in 0..store.columns.len() {
            let default = store.schema.fields()[column].default.clone();
            store.push(&mut self.arena, column, default);
        }
        self.resolve_parent(entity, component);
        Ok(())
    }

    /// Removes a component. Returns false if the entity did not have it.
    pub fn remove(&mut self, entity: Entity, component: ComponentId) -> bool {
        let removed =
            self.is_alive(entity) && self.stores[component.0 as usize].remove(&mut self.arena, entity.index);
        if let Some(tracker) = self.tracker.as_mut().filter(|_| removed) {
            tracker.removed(entity, component);
        }
        if removed {
            self.reshaped = next_version();
            self.resolve_parent(entity, component);
        }
        removed
    }

    /// Whether the entity has the component.
    #[inline]
    pub fn has(&self, entity: Entity, component: ComponentId) -> bool {
        self.is_alive(entity) && self.stores[component.0 as usize].row(entity.index).is_some()
    }

    /// Writes one field.
    pub fn set(
        &mut self,
        entity: Entity,
        component: ComponentId,
        field: &str,
        value: Value,
    ) -> Result<(), WorldError> {
        let (row, column) = self.locate(entity, component, field)?;
        if self.stores[component.0 as usize].schema.preset_field() == Some(column) {
            self.preset(entity, component, &value)?;
        }
        let store = &mut self.stores[component.0 as usize];
        let expected = store.columns[column].field_type();
        if expected != value.field_type() {
            return Err(WorldError::TypeMismatch {
                component: store.schema.name().to_owned(),
                field: field.to_owned(),
                expected,
                found: value.field_type(),
            });
        }
        if let Some(tracker) = &mut self.tracker {
            tracker.wrote(entity, component, column, || store.get(&self.arena, column, row), &value);
        }
        store.set(&mut self.arena, column, row, &value);
        store.changed[row] = self.change_tick;
        store.versions[column] = next_version();
        store.stamps[row] = store.versions[column];
        store.writes.push(store.versions[column], entity.index);
        self.resolve_parent(entity, component);
        Ok(())
    }

    /// Writes each field the preset `value` names gives, before the field that names it is
    /// written ([`Schema::presets`]), every field any preset gives put back to its default
    /// first, so a preset written after another is that preset alone; nothing for an empty
    /// name or another type.
    fn preset(&mut self, entity: Entity, component: ComponentId, value: &Value) -> Result<(), WorldError> {
        let Value::Str(name) = value else { return Ok(()) };
        if name.is_empty() {
            return Ok(());
        }
        let schema = &self.stores[component.0 as usize].schema;
        let Some(given) = schema.preset(name) else {
            let names = schema.fields()[schema.preset_field().unwrap_or_default()].words.unwrap_or_default();
            return Err(WorldError::UnknownPreset {
                component: schema.name().to_owned(),
                name: name.clone(),
                names: Box::new(names.iter().map(|name| (*name).to_owned()).collect()),
            });
        };
        for (field, value) in schema.preset_defaults() {
            self.set(entity, component, field, value)?;
        }
        for (field, value) in given {
            self.set(entity, component, field, value.value())?;
        }
        Ok(())
    }

    /// Keeps, while the world is tracking, that the writer of now wrote a field from `old`
    /// to the value it holds: for a system that wrote a column through its memory, which
    /// [`World::set`] did not see. Nothing is written. Does nothing when the world is not
    /// tracking, the entity is gone or has not the field.
    pub fn wrote_through(&mut self, entity: Entity, component: ComponentId, field: &str, old: Value) {
        if self.tracker.is_none() {
            return;
        }
        let Ok((row, column)) = self.locate(entity, component, field) else { return };
        let now = self.stores[component.0 as usize].get(&self.arena, column, row);
        if let Some(tracker) = &mut self.tracker {
            tracker.wrote(entity, component, column, || old, &now);
        }
    }

    /// Starts or stops keeping who writes each field and who makes each entity. Stopping
    /// forgets what was kept. Tracking is no part of the simulation: the checksum is the
    /// same with it and without, and a clone carries it.
    pub fn track(&mut self, on: bool) {
        match on {
            true if self.tracker.is_none() => self.tracker = Some(Box::default()),
            true => {}
            false => self.tracker = None,
        }
    }

    /// Whether writes are being kept.
    pub fn tracking(&self) -> bool {
        self.tracker.is_some()
    }

    /// Says who writes from now on, and gives back who wrote until now, for a caller
    /// that hands the world back. Costs nothing to call on a world that is not tracking.
    pub fn writing(&mut self, writer: Writer) -> Writer {
        match &mut self.tracker {
            Some(tracker) => std::mem::replace(&mut tracker.writer, writer),
            None => Writer::default(),
        }
    }

    /// Who writes now.
    pub fn writer(&self) -> Writer {
        self.tracker.as_ref().map_or_else(Writer::default, |tracker| tracker.writer)
    }

    /// Says which step the writes from now on belong to.
    pub fn writing_step(&mut self, step: u32) {
        if let Some(tracker) = &mut self.tracker {
            tracker.step = step;
        }
    }

    /// The writes that made a field the value it is: runs of writes by one writer,
    /// oldest first, at most [`crate::HISTORY`] of them. Empty for a field nobody wrote
    /// while the world was tracking: it has its default.
    pub fn blame(
        &self,
        entity: Entity,
        component: ComponentId,
        field: &str,
    ) -> Result<Vec<Change>, WorldError> {
        let (_, column) = self.locate(entity, component, field)?;
        Ok(self.tracker.as_ref().map_or_else(Vec::new, |tracker| tracker.runs(entity, component, column)))
    }

    /// The step an entity was made in and who made it, when the world was tracking then.
    pub fn maker(&self, entity: Entity) -> Option<(u32, Writer)> {
        self.tracker.as_ref().filter(|_| self.is_alive(entity))?.maker(entity)
    }

    /// The last entity named `name` that was despawned while writers were kept: it, the
    /// step it went in, and who despawned it. `None` when none of that name went since.
    pub fn last_gone(&self, name: &str) -> Option<&crate::blame::Gone> {
        self.tracker.as_ref()?.last_gone(name)
    }

    /// While a scene changes: what is despawned until `None` leaves with scene `from` as
    /// `to` starts, for [`World::last_gone`]. Nothing when writers are not kept.
    pub fn leaving(&mut self, scenes: Option<(&str, &str)>) {
        if let Some(tracker) = &mut self.tracker {
            tracker.leaving(scenes);
        }
    }

    /// How much is kept: the fields that have a history, and the runs of writes they
    /// hold between them.
    pub fn tracked(&self) -> (usize, usize) {
        self.tracker.as_ref().map_or((0, 0), |tracker| tracker.size())
    }

    /// Reads one field.
    pub fn get(&self, entity: Entity, component: ComponentId, field: &str) -> Result<Value, WorldError> {
        let (row, column) = self.locate(entity, component, field)?;
        Ok(self.stores[component.0 as usize].get(&self.arena, column, row))
    }

    /// How many entities have the component.
    pub fn len(&self, component: ComponentId) -> usize {
        self.stores[component.0 as usize].rows.len()
    }

    /// Whether no entity has the component.
    pub fn is_empty(&self, component: ComponentId) -> bool {
        self.len(component) == 0
    }

    /// The entities that have the component, in row order. Row `i` here matches
    /// index `i` of every column of the same component.
    pub fn entities(&self, component: ComponentId) -> impl Iterator<Item = Entity> + '_ {
        self.stores[component.0 as usize]
            .rows
            .iter()
            .map(|&index| Entity { index, generation: self.generations[index as usize] })
    }

    /// A packed `f32` column, for systems. `None` if the field is missing or not `f32`.
    pub fn column_f32(&self, component: ComponentId, field: &str) -> Option<Rows<'_, f32>> {
        let store = &self.stores[component.0 as usize];
        store.numbers(&self.arena, store.schema.field_index(field)?, FieldType::F32).map(Rows::new)
    }

    /// A packed text column, for systems. `None` if the field is missing or not text.
    pub fn column_str(&self, component: ComponentId, field: &str) -> Option<&[String]> {
        let store = &self.stores[component.0 as usize];
        match &store.columns[store.schema.field_index(field)?] {
            Column::Str(values) => Some(values),
            _ => None,
        }
    }

    /// A packed whole-number column, for systems. `None` if the field is missing or not
    /// a whole number.
    pub fn column_i32(&self, component: ComponentId, field: &str) -> Option<Rows<'_, i32>> {
        let store = &self.stores[component.0 as usize];
        store.numbers(&self.arena, store.schema.field_index(field)?, FieldType::I32).map(Rows::new)
    }

    /// A packed true-or-false column, for systems. `None` if the field is missing or not
    /// true or false.
    pub fn column_bool(&self, component: ComponentId, field: &str) -> Option<Rows<'_, bool>> {
        let store = &self.stores[component.0 as usize];
        store.numbers(&self.arena, store.schema.field_index(field)?, FieldType::Bool).map(Rows::new)
    }

    /// A packed, writable `f32` column, for systems.
    pub fn column_f32_mut(&mut self, component: ComponentId, field: &str) -> Option<RowsMut<'_, f32>> {
        let tick = self.change_tick;
        let store = &mut self.stores[component.0 as usize];
        let index = store.schema.field_index(field)?;
        store.place(index).filter(|(kind, ..)| *kind == FieldType::F32)?;
        store.changed.fill(tick);
        store.versions[index] = next_version();
        store.stamps.fill(store.versions[index]);
        store.writes.reset(store.versions[index]);
        store.numbers_mut(&mut self.arena, index, FieldType::F32).map(RowsMut::new)
    }

    /// The row an entity occupies in a component's columns, for systems that read
    /// several columns of one entity.
    pub fn row(&self, entity: Entity, component: ComponentId) -> Option<usize> {
        if !self.is_alive(entity) {
            return None;
        }
        self.stores[component.0 as usize].row(entity.index)
    }

    /// The entities that have every listed component. Walks the smallest store and
    /// checks the others, so the cost follows the rarest component.
    pub fn query<'a>(&'a self, components: &'a [ComponentId]) -> impl Iterator<Item = Entity> + 'a {
        let smallest = components.iter().min_by_key(|c| self.len(**c)).copied();
        let rows: &[u32] = match smallest {
            Some(c) => &self.stores[c.0 as usize].rows,
            None => &[],
        };
        rows.iter()
            .filter(move |&&index| components.iter().all(|c| self.stores[c.0 as usize].row(index).is_some()))
            .map(|&index| Entity { index, generation: self.generations[index as usize] })
    }

    /// A number that is different whenever what one field holds across all entities may
    /// be different: it moves when the field is written for any entity, and when an
    /// entity gains or loses the component. `None` for a field the component has not.
    ///
    /// For a system that keeps something worked out from a column: keep the version
    /// beside it, and work it out again only when the version is another. Equal versions
    /// mean equal contents, also across copies of a world: a world put back from a copy
    /// has the copy's versions, and no later write anywhere repeats one. A write of the
    /// value a field already had moves the version too. Versions are not part of the
    /// checksum, differ from run to run, and must never feed the simulation.
    pub fn version(&self, component: ComponentId, field: &str) -> Option<u64> {
        let store = &self.stores[component.0 as usize];
        let version = store.versions[store.schema.field_index(field)?].max(store.shape);
        Some(if distrusted() { next_version() } else { version })
    }

    /// The same for which entities have the component, whatever its fields hold. The
    /// order of the rows is part of what it stands for: equal versions mean the same
    /// entities at the same rows ([`World::slots`] equal), and nothing moves a row
    /// without moving this. So two components whose rows were once found to be the same
    /// entities in the same order still are while neither version is another.
    pub fn rows_version(&self, component: ComponentId) -> u64 {
        if distrusted() {
            return next_version();
        }
        self.stores[component.0 as usize].shape
    }

    /// The same for one entity's component: another whenever a field of it may be, and 0
    /// where the entity has it not.
    pub fn row_version(&self, entity: Entity, component: ComponentId) -> u64 {
        if distrusted() {
            return next_version();
        }
        self.row(entity, component).map_or(0, |row| self.stores[component.0 as usize].stamps[row])
    }

    /// The same for the whole component: any field of it, or which entities have it.
    pub fn component_version(&self, component: ComponentId) -> u64 {
        if distrusted() {
            return next_version();
        }
        let store = &self.stores[component.0 as usize];
        store.versions.iter().copied().fold(store.shape, u64::max)
    }

    /// A field of a component, resolved: see [`Handle`].
    pub fn field(&self, component: ComponentId, name: &str) -> Option<Handle> {
        let column = self.stores[component.0 as usize].schema.field_index(name)?;
        Some(Handle { component, column: column as u32 })
    }

    /// What a field of an entity holds: [`World::get`] with no name compared. `None`
    /// when the entity is gone or has not the component.
    #[inline]
    pub fn value(&self, entity: Entity, field: Handle) -> Option<Value> {
        if !self.is_alive(entity) {
            return None;
        }
        let store = &self.stores[field.component.0 as usize];
        Some(store.get(&self.arena, field.column as usize, store.row(entity.index)?))
    }

    /// Writes a field of an entity, as [`World::set`] does. False, and nothing written,
    /// when the entity is gone, has not the component, or the value is of another type.
    pub fn put(&mut self, entity: Entity, field: Handle, value: &Value) -> bool {
        self.write(entity, field, value, false)
    }

    /// [`World::put`], but for a field that holds `value` already, which is left as it is
    /// and not marked as written: one lookup where reading, comparing and writing are
    /// three. False when nothing was written.
    pub fn put_changed(&mut self, entity: Entity, field: Handle, value: &Value) -> bool {
        self.write(entity, field, value, true)
    }

    #[inline]
    fn write(&mut self, entity: Entity, field: Handle, value: &Value, changed: bool) -> bool {
        if !self.is_alive(entity) {
            return false;
        }
        let store = &mut self.stores[field.component.0 as usize];
        let (Some(row), column) = (store.row(entity.index), field.column as usize) else { return false };
        // A number where nobody keeps who writes, which is nearly every write of a game:
        // one look at the column's type where the general way below takes three.
        if let (Some((FieldType::F32, at)), Value::F32(new), None) =
            (store.start(column), value, &self.tracker)
        {
            let kept = self.arena.row_mut(at + row * 4);
            if changed && data::bits32(f32::from_le_bytes(*kept)) == data::bits32(*new) {
                return false;
            }
            *kept = new.to_le_bytes();
        } else if !self.write_any(entity, field, row, value, changed) {
            return false;
        }
        let store = &mut self.stores[field.component.0 as usize];
        store.changed[row] = self.change_tick;
        store.versions[column] = next_version();
        store.stamps[row] = store.versions[column];
        store.writes.push(store.versions[column], entity.index);
        self.resolve_parent(entity, field.component);
        true
    }

    /// [`World::write`]'s write of a value that is not a plain number, or while who writes
    /// is kept: false when nothing is to be written.
    #[inline(never)]
    fn write_any(&mut self, entity: Entity, field: Handle, row: usize, value: &Value, changed: bool) -> bool {
        let (store, column) = (&mut self.stores[field.component.0 as usize], field.column as usize);
        if store.columns[column].field_type() != value.field_type() {
            return false;
        }
        if changed && store.holds(&self.arena, column, row, value) {
            return false;
        }
        if let Some(tracker) = &mut self.tracker {
            tracker.wrote(entity, field.component, column, || store.get(&self.arena, column, row), value);
        }
        store.set(&mut self.arena, column, row, value);
        true
    }

    /// The version of which entity has which name: another whenever a name was given
    /// or its entity despawned.
    pub fn names_version(&self) -> u64 {
        if distrusted() {
            return next_version();
        }
        self.renamed
    }

    /// The version of which things there are, which parts each has and what each is
    /// named: another whenever a thing is made or let go, gains or loses a part, or is
    /// named. Two moments of a world (or of its copies) with the same version have the
    /// same things, parts and names; a value written is no part of it. What a client
    /// that lists the things asks to learn whether its list still holds.
    pub fn shape_version(&self) -> u64 {
        if distrusted() {
            return next_version();
        }
        self.reshaped
    }

    /// Which copy this world is: a number no other world of the program has. A world
    /// that is moved keeps it; a copy (`clone`) has another. A system that keeps
    /// something worked out from a world keeps this beside it: when it is another, the
    /// world was replaced (a snapshot was put back, the game was loaded again) and
    /// nothing kept about single rows holds, whatever [`World::written_since`] says.
    pub fn lineage(&self) -> u64 {
        if distrusted() {
            return next_version();
        }
        self.lineage.0
    }

    /// A mark of now, to give [`World::written_since`] later: every write made before
    /// this call is at or before it, every write made after is after it.
    pub fn mark(&self) -> u64 {
        next_version()
    }

    /// Whether any entity lost the component after `mark` ([`World::mark`]), by a
    /// removal or a despawn.
    pub fn lost_since(&self, component: ComponentId, mark: u64) -> bool {
        distrusted() || self.stores[component.0 as usize].lost > mark
    }

    /// The entities whose component was written, in any field, or gained, after `mark`
    /// ([`World::mark`]), in row order. An entity that lost the component is not among
    /// them: [`World::lost_since`] says that some did. Only meaningful for the world
    /// the mark was taken of: check [`World::lineage`] first.
    ///
    /// It looks at every row of the component, a number each, so it costs far less
    /// than reading the rows and far more than comparing a [`World::version`].
    pub fn written_since(&self, component: ComponentId, mark: u64) -> impl Iterator<Item = Entity> + '_ {
        let store = &self.stores[component.0 as usize];
        let mark = if distrusted() { 0 } else { mark };
        store
            .rows
            .iter()
            .zip(&store.stamps)
            .filter(move |(_, &stamp)| stamp > mark)
            .map(|(&index, _)| Entity { index, generation: self.generations[index as usize] })
    }

    /// The current change tick. Every write is stamped with it.
    pub fn change_tick(&self) -> u32 {
        self.change_tick
    }

    /// Moves to the next change tick and returns it. Call once per simulation step.
    pub fn advance_change_tick(&mut self) -> u32 {
        self.change_tick = self.change_tick.wrapping_add(1);
        self.change_tick
    }

    /// The entities whose component was inserted or written after `tick`. Taking a
    /// writable column marks every row of that component as written.
    pub fn changed_since(&self, component: ComponentId, tick: u32) -> impl Iterator<Item = Entity> + '_ {
        let store = &self.stores[component.0 as usize];
        store
            .rows
            .iter()
            .zip(&store.changed)
            .filter(move |(_, &changed)| changed > tick)
            .map(|(&index, _)| Entity { index, generation: self.generations[index as usize] })
    }

    /// What is kept under `name` between steps: a script's `state`. `None` when nothing
    /// was ever kept under that name.
    pub fn state(&self, name: &str) -> Option<&Data> {
        self.states.get(name).map(|(data, _)| data)
    }

    /// Keeps `data` under `name`, replacing what was there. It is part of every snapshot
    /// and of the checksum from now on. Returns the write's version, which
    /// [`World::state_version`] answers until the next write under `name`.
    pub fn set_state(&mut self, name: &str, data: Data) -> u64 {
        let version = next_version();
        match self.states.get_mut(name) {
            Some(kept) => *kept = (data, version),
            None => {
                self.states.insert(name.to_owned(), (data, version));
            }
        }
        version
    }

    /// What is kept under `name`, to change in place: a write as [`World::set_state`] is,
    /// with a version of its own, for a keeper that changes one value of a large table
    /// (the screens' step clock) without making the table again.
    pub fn state_mut(&mut self, name: &str) -> Option<(&mut Data, u64)> {
        let version = next_version();
        self.states.get_mut(name).map(|kept| {
            kept.1 = version;
            (&mut kept.0, version)
        })
    }

    /// The version of the last write under `name` ([`World::set_state`]), 0 when nothing
    /// was kept under it. A copy of the world keeps the versions of its states, and every
    /// write anywhere has a version no other write has, so one equal to a version kept
    /// earlier means the same write, and so the same data. Nothing observable depends on
    /// it (see the versions at the top of this file).
    pub fn state_version(&self, name: &str) -> u64 {
        if distrusted() {
            return next_version();
        }
        self.states.get(name).map_or(0, |(_, version)| *version)
    }

    /// Every kept state with its name, in name order.
    pub fn states(&self) -> impl Iterator<Item = (&str, &Data)> {
        self.states.iter().map(|(name, (data, _))| (name.as_str(), data))
    }

    /// The simulation's random source. Gameplay draws every random number from here, so
    /// a snapshot restores the sequence along with everything else.
    pub fn rng(&mut self) -> &mut Rng {
        &mut self.rng
    }

    /// Where the random source stands ([`Rng::state`]), read without drawing.
    pub fn rng_state(&self) -> u64 {
        self.rng.state()
    }

    /// The random source, for one draw by the writer of now: while the world is tracking,
    /// it keeps who drew ([`World::draws`]). What a game's code draws with.
    pub fn drawing(&mut self) -> &mut Rng {
        if let Some(tracker) = &mut self.tracker {
            tracker.drew();
        }
        &mut self.rng
    }

    /// While the world is tracking: who drew from the random source with
    /// [`World::drawing`] in the last step anyone drew, in order, and that step.
    pub fn draws(&self) -> Option<(u32, &[Writer])> {
        self.tracker.as_ref().map(|tracker| tracker.draws())
    }

    /// Restarts the random source from `seed`. A new world starts from seed 0.
    pub fn seed(&mut self, seed: u64) {
        self.rng = Rng::new(seed);
    }

    /// A checksum of the simulation state: which entities are alive, their names, every
    /// component value, what the scripts keep between steps, and where the random source
    /// stands.
    /// Two worlds that ran the same steps from the same start give the same number on
    /// every platform. Change ticks and queued events are not part of it.
    ///
    /// A snapshot is a clone of the world; restoring is assigning the clone back.
    pub fn checksum(&self) -> u64 {
        self.summed(None)
    }

    /// About how many bytes the world's values take: what keeping a clone of it costs.
    /// The schemas and the names of things are counted too, and who wrote what while the
    /// world is tracking; spare room in the lists is not.
    pub fn bytes(&self) -> usize {
        let stores: usize = self
            .stores
            .iter()
            .map(|store| store.bytes() + (store.rows.len() + store.row_of.len() + store.changed.len()) * 4)
            .sum();
        let states: usize = self.states.iter().map(|(name, (state, _))| name.len() + state.bytes()).sum();
        let meshes: usize = self.meshes.iter().map(|(name, kept)| name.len() + kept.mesh.bytes()).sum();
        let names: usize = self.names.keys().map(|name| 2 * (name.len() + size_of::<String>())).sum();
        stores
            + states
            + meshes
            + names
            + self.generations.len() * 5
            + self.free.len() * 4
            + self.name_of.len() * size_of::<Option<String>>()
            + self.events.len() * size_of::<Event>()
            + self.tracker.as_ref().map_or(0, |tracker| tracker.bytes())
    }

    /// Declares an event by name. Declaring the same name again returns the same id.
    pub fn declare_event(&mut self, name: &str) -> EventId {
        if let Some(found) = self.event_names.iter().position(|n| n == name) {
            return EventId(found as u32);
        }
        self.event_names.push(name.to_owned());
        EventId(self.event_names.len() as u32 - 1)
    }

    /// The name an event was declared with.
    pub fn event_name(&self, id: EventId) -> &str {
        &self.event_names[id.0 as usize]
    }

    /// Queues an event. Subsystems meet through events instead of calling each other.
    pub fn send(&mut self, id: EventId, entity: Option<Entity>, value: Option<Value>) {
        self.events.push(Event { id, entity, value, other: None, page: None });
    }

    /// Queues `page`: what a player's page said.
    pub fn send_page(&mut self, word: crate::PageWord) {
        let id = self.declare_event("page");
        self.events.push(Event { id, entity: None, value: None, other: None, page: Some(Box::new(word)) });
    }

    /// Queues an event between two entities, such as a contact: `entity` and `other`.
    pub fn send_between(&mut self, id: EventId, entity: Entity, other: Entity) {
        self.events.push(Event { id, entity: Some(entity), value: None, other: Some(other), page: None });
    }

    /// The queued events, in the order they were sent: those kept from the step before
    /// (see [`World::keep_events`]), then this step's.
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// The events sent since the last clear, without those that clear kept: what one
    /// step sent, each event once, for whoever writes steps down.
    pub fn new_events(&self) -> &[Event] {
        &self.events[self.kept..]
    }

    /// Says that events sent from now on outlive the next clear, and go at the one after.
    /// What runs late in a step (animation) calls this first, so that what runs early in
    /// the next step (scripts) still reads what it sent.
    pub fn keep_events(&mut self) {
        self.keep_from.get_or_insert(self.events.len());
    }

    /// Drops the queued events, but for those sent after [`World::keep_events`]. Call at
    /// the start of a simulation step, so the events of one step stay readable by
    /// whatever runs after it, until the next step begins.
    pub fn clear_events(&mut self) {
        match self.keep_from.take() {
            Some(from) => drop(self.events.drain(..from)),
            None => self.events.clear(),
        }
        self.kept = self.events.len();
    }

    fn locate(
        &self,
        entity: Entity,
        component: ComponentId,
        field: &str,
    ) -> Result<(usize, usize), WorldError> {
        if !self.is_alive(entity) {
            return Err(WorldError::DeadEntity);
        }
        let store = &self.stores[component.0 as usize];
        let name = store.schema.name();
        let row = store.row(entity.index).ok_or_else(|| WorldError::MissingComponent(name.to_owned()))?;
        let column =
            store.schema.field_index(field).ok_or_else(|| WorldError::unknown_field(&store.schema, field))?;
        Ok((row, column))
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

/// Feeds one column into the checksum. A field [`Schema::added`] after games were recorded
/// is left out while every row holds its default, so those games keep their checksum;
/// once a row holds anything else it goes in after a tag of its own (its name), so two
/// worlds that differ in which such field is set never feed the same bytes.
fn hash_column(hash: &mut u64, world: &World, store: &Store, column: usize) {
    let field = &store.schema.fields()[column];
    if field.added {
        if store.all(&world.arena, column, &field.default) {
            return;
        }
        data::text(hash, "added");
        data::text(hash, &field.name);
    }
    store.hash_into(&world.arena, column, hash);
}
