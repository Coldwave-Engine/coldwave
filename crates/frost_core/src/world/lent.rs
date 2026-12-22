//! What a script host is lent for one step, beyond a column of numbers: the world's own
//! lists of which entity is at which row, and whole-number and true-or-false columns to
//! write.
//!
//! The three lists are how the world itself answers "does this entity have this
//! component, and at which row". Lent as they stand, they let code that only reads
//! memory ask the same: nothing is made for it and nothing can be out of date. They
//! are borrowed from the world like any column, so nothing can be spawned, despawned,
//! inserted or removed while one is held, which is what keeps the rows they name true.
//! One despawn may free more than one slot (what is under an entity goes with it, in the
//! same call), so a list is good for exactly as long as it is borrowed and no longer:
//!
//! ```compile_fail
//! let mut world = frost_core::World::new();
//! let uses = world.uses();
//! world.spawn(); // the world cannot change while a list of it is lent
//! assert!(uses.is_empty());
//! ```

use super::{next_version, ComponentId, Store, World};
use crate::arena::Arena;
use crate::rows::{Rows, RowsMut};
use crate::schema::FieldType;

impl World {
    /// A packed, writable `u32` column, for systems. Every row counts as written.
    pub fn column_u32_mut(&mut self, component: ComponentId, field: &str) -> Option<RowsMut<'_, u32>> {
        let index = self.written(component, field)?;
        let store = &self.stores[component.0 as usize];
        store.numbers_mut(&mut self.arena, index, FieldType::U32).map(RowsMut::new)
    }

    /// A packed `u32` column, for systems. `None` if the field is missing or not `u32`.
    pub fn column_u32(&self, component: ComponentId, field: &str) -> Option<Rows<'_, u32>> {
        let store = &self.stores[component.0 as usize];
        store.numbers(&self.arena, store.schema.field_index(field)?, FieldType::U32).map(Rows::new)
    }

    /// A packed, writable `f64` column, for systems. Every row counts as written.
    pub fn column_f64_mut(&mut self, component: ComponentId, field: &str) -> Option<RowsMut<'_, f64>> {
        let index = self.written(component, field)?;
        let store = &self.stores[component.0 as usize];
        store.numbers_mut(&mut self.arena, index, FieldType::F64).map(RowsMut::new)
    }

    /// A packed `f64` column, for systems. `None` if the field is missing or not `f64`.
    pub fn column_f64(&self, component: ComponentId, field: &str) -> Option<Rows<'_, f64>> {
        let store = &self.stores[component.0 as usize];
        store.numbers(&self.arena, store.schema.field_index(field)?, FieldType::F64).map(Rows::new)
    }

    /// The slot of the entity at each row of a component, in row order: as long as the
    /// component has rows.
    pub fn slots(&self, component: ComponentId) -> &[u32] {
        &self.stores[component.0 as usize].rows
    }

    /// The row of each slot in a component's columns, or `u32::MAX` for a slot whose
    /// entity has not the component. It is as long as the highest slot that ever had the
    /// component needs, so a slot past its end has no row either.
    pub fn rows_by_slot(&self, component: ComponentId) -> &[u32] {
        &self.stores[component.0 as usize].row_of
    }

    /// How many times each slot has been used up: an entity's generation, by its slot.
    /// A handle kept from before its entity was despawned has another number than this
    /// has for its slot, for as long as the slot lives.
    pub fn uses(&self) -> &[u32] {
        &self.generations
    }

    /// A packed, writable whole-number column, for systems. Every row counts as written.
    pub fn column_i32_mut(&mut self, component: ComponentId, field: &str) -> Option<RowsMut<'_, i32>> {
        let index = self.written(component, field)?;
        let store = &self.stores[component.0 as usize];
        store.numbers_mut(&mut self.arena, index, FieldType::I32).map(RowsMut::new)
    }

    /// A packed, writable true-or-false column, for systems. Every row counts as written.
    pub fn column_bool_mut(&mut self, component: ComponentId, field: &str) -> Option<RowsMut<'_, bool>> {
        let index = self.written(component, field)?;
        let store = &self.stores[component.0 as usize];
        store.numbers_mut(&mut self.arena, index, FieldType::Bool).map(RowsMut::new)
    }

    /// A column about to be written through: marked as [`World::column_f32_mut`] marks
    /// its own. A column of another kind than was asked for is then marked for nothing,
    /// which costs later work and never correctness.
    fn written(&mut self, component: ComponentId, field: &str) -> Option<usize> {
        let Taken { store, .. } = self.take_columns(component, [field]);
        store.schema.field_index(field)
    }

    /// Several columns of a component about to be written through, by their fields' names:
    /// each is marked as taking it with [`World::column_f32_mut`] or its kin would mark it
    /// (a new version of its own, every row written at the newest), and the rows' marks
    /// are written once for them all rather than once a column. A name the component has
    /// no field of is passed over. What is handed back writes those columns and no others.
    pub fn take_columns<'n>(
        &mut self,
        component: ComponentId,
        fields: impl IntoIterator<Item = &'n str>,
    ) -> Taken<'_> {
        let tick = self.change_tick;
        let store = &mut self.stores[component.0 as usize];
        let mut taken = vec![false; store.columns.len()];
        let mut newest = None;
        for index in fields.into_iter().filter_map(|name| store.schema.field_index(name)) {
            taken[index] = true;
            store.versions[index] = next_version();
            newest = Some(store.versions[index]);
        }
        if let Some(version) = newest {
            store.changed.fill(tick);
            store.stamps.fill(version);
            store.writes.reset(version);
        }
        Taken { store, arena: &mut self.arena, taken }
    }
}

/// Columns of one component taken for writing together: see [`World::take_columns`].
pub struct Taken<'a> {
    store: &'a mut Store,
    arena: &'a mut Arena,
    taken: Vec<bool>,
}

macro_rules! taken {
    ($name:ident, $kind:ident, $number:ty) => {
        #[doc = concat!("A taken `", stringify!($number), "` column, by its field's name: `None` if it was not taken or is of another kind.")]
        pub fn $name(&mut self, field: &str) -> Option<RowsMut<'_, $number>> {
            let index = self.store.schema.field_index(field).filter(|index| self.taken[*index])?;
            self.store.numbers_mut(self.arena, index, FieldType::$kind).map(RowsMut::new)
        }
    };
}

impl Taken<'_> {
    taken!(f32, F32, f32);
    taken!(f64, F64, f64);
    taken!(i32, I32, i32);
    taken!(u32, U32, u32);
    taken!(bool, Bool, bool);
}
