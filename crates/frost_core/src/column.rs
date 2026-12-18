//! One packed column of values: the storage for a single field of a component.

use crate::data::{bits, bits32};
use crate::schema::{FieldType, Value};

#[derive(Clone, Debug)]
pub(crate) enum Column {
    F32(Vec<f32>),
    I32(Vec<i32>),
    F64(Vec<f64>),
    U32(Vec<u32>),
    Bool(Vec<bool>),
    Str(Vec<String>),
}

impl Column {
    /// Feeds every value into a running FNV-1a hash, in row order.
    pub(crate) fn hash_into(&self, hash: &mut u64) {
        match self {
            // Every not-a-number as one value: see `data::bits`.
            Column::F32(v) => v.iter().for_each(|x| fnv(hash, &bits32(*x).to_le_bytes())),
            Column::F64(v) => v.iter().for_each(|x| fnv(hash, &bits(*x).to_le_bytes())),
            Column::I32(v) => v.iter().for_each(|x| fnv(hash, &x.to_le_bytes())),
            Column::U32(v) => v.iter().for_each(|x| fnv(hash, &x.to_le_bytes())),
            Column::Bool(v) => v.iter().for_each(|x| fnv(hash, &[u8::from(*x)])),
            Column::Str(v) => v.iter().for_each(|x| {
                fnv(hash, &(x.len() as u64).to_le_bytes());
                fnv(hash, x.as_bytes());
            }),
        }
    }

    /// Whether every value is `value` (of the column's type): true for no rows.
    pub(crate) fn all(&self, value: &Value) -> bool {
        match (self, value) {
            (Column::F32(v), Value::F32(x)) => v.iter().all(|y| bits32(*y) == bits32(*x)),
            (Column::F64(v), Value::F64(x)) => v.iter().all(|y| bits(*y) == bits(*x)),
            (Column::I32(v), Value::I32(x)) => v.iter().all(|y| y == x),
            (Column::U32(v), Value::U32(x)) => v.iter().all(|y| y == x),
            (Column::Bool(v), Value::Bool(x)) => v.iter().all(|y| y == x),
            (Column::Str(v), Value::Str(x)) => v.iter().all(|y| y == x),
            _ => false,
        }
    }

    /// About how many bytes the column's values take.
    pub(crate) fn bytes(&self) -> usize {
        match self {
            Column::F32(v) => v.len() * 4,
            Column::F64(v) => v.len() * 8,
            Column::I32(v) => v.len() * 4,
            Column::U32(v) => v.len() * 4,
            Column::Bool(v) => v.len(),
            Column::Str(v) => v.iter().map(|x| size_of::<String>() + x.len()).sum(),
        }
    }

    pub(crate) fn new(ty: FieldType) -> Self {
        match ty {
            FieldType::F32 => Column::F32(Vec::new()),
            FieldType::F64 => Column::F64(Vec::new()),
            FieldType::I32 => Column::I32(Vec::new()),
            FieldType::U32 => Column::U32(Vec::new()),
            FieldType::Bool => Column::Bool(Vec::new()),
            FieldType::Str => Column::Str(Vec::new()),
        }
    }

    #[inline]
    pub(crate) fn field_type(&self) -> FieldType {
        match self {
            Column::F32(_) => FieldType::F32,
            Column::F64(_) => FieldType::F64,
            Column::I32(_) => FieldType::I32,
            Column::U32(_) => FieldType::U32,
            Column::Bool(_) => FieldType::Bool,
            Column::Str(_) => FieldType::Str,
        }
    }

    /// Appends a value. The caller has already checked the type.
    pub(crate) fn push(&mut self, value: &Value) {
        match (self, value) {
            (Column::F32(v), Value::F32(x)) => v.push(*x),
            (Column::F64(v), Value::F64(x)) => v.push(*x),
            (Column::I32(v), Value::I32(x)) => v.push(*x),
            (Column::U32(v), Value::U32(x)) => v.push(*x),
            (Column::Bool(v), Value::Bool(x)) => v.push(*x),
            (Column::Str(v), Value::Str(x)) => v.push(x.clone()),
            _ => unreachable!("column type is checked when the schema is declared"),
        }
    }

    /// Appends a value without copying its text. The caller has already checked the type.
    pub(crate) fn push_owned(&mut self, value: Value) {
        match (self, value) {
            (Column::Str(v), Value::Str(x)) => v.push(x),
            (column, value) => column.push(&value),
        }
    }

    /// Overwrites a row. The caller has already checked the type.
    #[inline]
    pub(crate) fn set(&mut self, row: usize, value: &Value) {
        match (self, value) {
            (Column::F32(v), Value::F32(x)) => v[row] = *x,
            (Column::F64(v), Value::F64(x)) => v[row] = *x,
            (Column::I32(v), Value::I32(x)) => v[row] = *x,
            (Column::U32(v), Value::U32(x)) => v[row] = *x,
            (Column::Bool(v), Value::Bool(x)) => v[row] = *x,
            (Column::Str(v), Value::Str(x)) => v[row].clone_from(x),
            _ => unreachable!("value type is checked by World::set"),
        }
    }

    /// Whether a row holds `value`, as two [`Value`]s are equal: a number by its bits.
    #[inline]
    pub(crate) fn holds(&self, row: usize, value: &Value) -> bool {
        match (self, value) {
            (Column::F32(v), Value::F32(x)) => bits32(v[row]) == bits32(*x),
            (Column::F64(v), Value::F64(x)) => bits(v[row]) == bits(*x),
            (Column::I32(v), Value::I32(x)) => v[row] == *x,
            (Column::U32(v), Value::U32(x)) => v[row] == *x,
            (Column::Bool(v), Value::Bool(x)) => v[row] == *x,
            (Column::Str(v), Value::Str(x)) => v[row] == *x,
            _ => false,
        }
    }

    #[inline]
    pub(crate) fn get(&self, row: usize) -> Value {
        match self {
            Column::F32(v) => Value::F32(v[row]),
            Column::F64(v) => Value::F64(v[row]),
            Column::I32(v) => Value::I32(v[row]),
            Column::U32(v) => Value::U32(v[row]),
            Column::Bool(v) => Value::Bool(v[row]),
            Column::Str(v) => Value::Str(v[row].clone()),
        }
    }

    /// Removes a row by moving the last row into its place, so the column stays packed.
    pub(crate) fn swap_remove(&mut self, row: usize) {
        match self {
            Column::F32(v) => {
                v.swap_remove(row);
            }
            Column::I32(v) => {
                v.swap_remove(row);
            }
            Column::F64(v) => {
                v.swap_remove(row);
            }
            Column::U32(v) => {
                v.swap_remove(row);
            }
            Column::Bool(v) => {
                v.swap_remove(row);
            }
            Column::Str(v) => {
                v.swap_remove(row);
            }
        }
    }
}

/// One FNV-1a step over some bytes. Plain integer maths, so it gives the same answer on
/// every platform.
pub(crate) fn fnv(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
}
