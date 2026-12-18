//! Compact schema keys for a foreign caller. These contain no address and survive a
//! scene change with the same schema. Malformed keys are refused before indexing.
use super::{Column, ComponentId, Entity, World};

impl World {
    /// A compact component key, valid while this world's schema is unchanged.
    pub fn component_key(&self, component: ComponentId) -> Option<u32> {
        (component.0 < (1 << 16)).then_some(component.0)
    }

    /// A component, field index and kind packed into 32 bits for the script ABI.
    /// None for a missing field or a schema too large for this representation.
    pub fn field_key(&self, component: ComponentId, field: &str) -> Option<u32> {
        let component = self.component_key(component)?;
        let store = self.stores.get(component as usize)?;
        let index = store.schema.field_index(field)?;
        if index >= 1 << 13 {
            return None;
        }
        let kind = match store.columns.get(index)? {
            Column::F32(_) => 0,
            Column::I32(_) => 1,
            Column::F64(_) => 2,
            Column::U32(_) => 3,
            Column::Bool(_) => 4,
            Column::Str(_) => 5,
        };
        Some(component | ((index as u32) << 16) | (kind << 29))
    }

    /// The schema field named by a compact key, checked against its encoded kind.
    pub fn field_at_key(&self, key: u32) -> Option<(ComponentId, &crate::Field)> {
        let component = ComponentId(key & 0xffff);
        let store = self.stores.get(component.0 as usize)?;
        let index = ((key >> 16) & 0x1fff) as usize;
        let field = store.schema.fields().get(index)?;
        let kind = match field.default.field_type() {
            crate::FieldType::F32 => 0,
            crate::FieldType::I32 => 1,
            crate::FieldType::F64 => 2,
            crate::FieldType::U32 => 3,
            crate::FieldType::Bool => 4,
            crate::FieldType::Str => 5,
        };
        (key >> 29 == kind).then_some((component, field))
    }

    /// Writes by a resolved field key, with the same tracking and change detection as
    /// `set`. False for a stale entity, malformed key, absent component or wrong type.
    pub fn set_at_key(&mut self, entity: Entity, key: u32, value: crate::Value) -> bool {
        let Some((component, _)) = self.field_at_key(key) else {
            return false;
        };
        let field = super::Handle { component, column: (key >> 16) & 0x1fff };
        self.put(entity, field, &value)
    }

    /// Reads a numeric or boolean field directly, without a name lookup or `Value`.
    /// Booleans are 0 or 1, just as a script's numeric read sees them.
    pub fn number_at_key(&self, entity: Entity, key: u32) -> Option<f64> {
        if !self.is_alive(entity) {
            return None;
        }
        let store = self.stores.get((key & 0xffff) as usize)?;
        let row = store.row(entity.index)?;
        let column = store.columns.get(((key >> 16) & 0x1fff) as usize)?;
        match (key >> 29, column) {
            (0, Column::F32(values)) => values.get(row).map(|&v| f64::from(v)),
            (1, Column::I32(values)) => values.get(row).map(|&v| f64::from(v)),
            (2, Column::F64(values)) => values.get(row).copied(),
            (3, Column::U32(values)) => values.get(row).map(|&v| f64::from(v)),
            (4, Column::Bool(values)) => values.get(row).map(|&v| f64::from(u8::from(v))),
            _ => None,
        }
    }

    /// Whether a live entity has the component named by a compact schema key.
    pub fn has_key(&self, entity: Entity, key: u32) -> bool {
        self.is_alive(entity) && self.stores.get(key as usize).is_some_and(|s| s.row(entity.index).is_some())
    }
}
