//! One packed column of values: the storage for a single field of a component. A column
//! of numbers is rows of bytes in the world's arena (`arena.rs`), least byte first, a
//! true-or-false one byte (0 or 1); a column of text is a list of its own.

use std::sync::Arc;

use crate::arena::Arena;
use crate::data::{bits, bits32};
use crate::rows::Rows;
use crate::schema::{FieldType, Value};

#[derive(Clone, Debug)]
pub(crate) enum Column {
    /// Numbers of one kind: where the first row is in the component's block.
    Numbers { kind: FieldType, at: usize },
    /// Text, one memory with every copy of the world until one of them writes it.
    Str(Arc<Vec<String>>),
}

/// How many bytes a row of a kind of number is; none for text, which is not in the arena.
pub(crate) fn width(kind: FieldType) -> usize {
    match kind {
        FieldType::F32 | FieldType::I32 | FieldType::U32 => 4,
        FieldType::F64 => 8,
        FieldType::Bool => 1,
        FieldType::Str => 0,
    }
}

impl Column {
    pub(crate) fn new(kind: FieldType) -> Self {
        match kind {
            FieldType::Str => Column::Str(Arc::default()),
            kind => Column::Numbers { kind, at: 0 },
        }
    }

    #[inline]
    pub(crate) fn field_type(&self) -> FieldType {
        match self {
            Column::Numbers { kind, .. } => *kind,
            Column::Str(_) => FieldType::Str,
        }
    }
}

/// Feeds every row of a column of numbers into a running FNV-1a hash, in row order.
pub(crate) fn hash_into(kind: FieldType, rows: &[u8], hash: &mut u64) {
    match kind {
        // Every not-a-number as one value: see `data::bits`.
        FieldType::F32 => rows_into(hash, rows, |row| bits32(f32::from_le_bytes(row)).to_le_bytes()),
        FieldType::F64 => rows_into(hash, rows, |row| bits(f64::from_le_bytes(row)).to_le_bytes()),
        // A whole number's bytes are fed as they are kept, and a true-or-false is 0 or 1.
        FieldType::Bool => rows_into(hash, rows, |row: [u8; 1]| row),
        _ => rows_into(hash, rows, |row: [u8; 4]| row),
    }
}

/// [`fnv`] over rows of `N` bytes, each as `fed` gives it: the hash kept at hand from the
/// first row to the last.
#[inline]
fn rows_into<const N: usize>(hash: &mut u64, rows: &[u8], fed: impl Fn([u8; N]) -> [u8; N]) {
    let mut folded = *hash;
    for row in rows.as_chunks::<N>().0 {
        for byte in fed(*row) {
            folded = (folded ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
    *hash = folded;
}

/// Whether every row of a column of numbers is `value` (of the column's kind): true for
/// no rows.
pub(crate) fn all(kind: FieldType, rows: &[u8], value: &Value) -> bool {
    match (kind, value) {
        (FieldType::F32, Value::F32(x)) => Rows::<f32>::new(rows).iter().all(|y| bits32(y) == bits32(*x)),
        (FieldType::F64, Value::F64(x)) => Rows::<f64>::new(rows).iter().all(|y| bits(y) == bits(*x)),
        (FieldType::I32, Value::I32(x)) => Rows::<i32>::new(rows).iter().all(|y| y == *x),
        (FieldType::U32, Value::U32(x)) => Rows::<u32>::new(rows).iter().all(|y| y == *x),
        (FieldType::Bool, Value::Bool(x)) => Rows::<bool>::new(rows).iter().all(|y| y == *x),
        _ => false,
    }
}

/// Overwrites row `row` of the column of numbers that starts at `at` of the arena. The
/// caller has already checked the kind.
#[inline]
pub(crate) fn set(arena: &mut Arena, at: usize, row: usize, value: &Value) {
    match value {
        Value::F32(x) => *arena.row_mut(at + row * 4) = x.to_le_bytes(),
        Value::F64(x) => *arena.row_mut(at + row * 8) = x.to_le_bytes(),
        Value::I32(x) => *arena.row_mut(at + row * 4) = x.to_le_bytes(),
        Value::U32(x) => *arena.row_mut(at + row * 4) = x.to_le_bytes(),
        Value::Bool(x) => *arena.row_mut(at + row) = [u8::from(*x)],
        Value::Str(_) => unreachable!("value type is checked by World::set"),
    }
}

/// Whether row `row` of the column of `kind` that starts at `at` of the arena holds
/// `value`, as two [`Value`]s are equal: a number by its bits.
#[inline]
pub(crate) fn holds(kind: FieldType, arena: &Arena, at: usize, row: usize, value: &Value) -> bool {
    match (kind, value) {
        (FieldType::F32, Value::F32(x)) => bits32(f32::from_le_bytes(arena.row(at + row * 4))) == bits32(*x),
        (FieldType::F64, Value::F64(x)) => bits(f64::from_le_bytes(arena.row(at + row * 8))) == bits(*x),
        (FieldType::I32, Value::I32(x)) => i32::from_le_bytes(arena.row(at + row * 4)) == *x,
        (FieldType::U32, Value::U32(x)) => u32::from_le_bytes(arena.row(at + row * 4)) == *x,
        (FieldType::Bool, Value::Bool(x)) => (arena.row::<1>(at + row)[0] != 0) == *x,
        _ => false,
    }
}

/// What row `row` of the column of `kind` that starts at `at` of the arena holds.
#[inline]
pub(crate) fn get(kind: FieldType, arena: &Arena, at: usize, row: usize) -> Value {
    match kind {
        FieldType::F32 => Value::F32(f32::from_le_bytes(arena.row(at + row * 4))),
        FieldType::F64 => Value::F64(f64::from_le_bytes(arena.row(at + row * 8))),
        FieldType::I32 => Value::I32(i32::from_le_bytes(arena.row(at + row * 4))),
        FieldType::U32 => Value::U32(u32::from_le_bytes(arena.row(at + row * 4))),
        FieldType::Bool => Value::Bool(arena.row::<1>(at + row)[0] != 0),
        FieldType::Str => unreachable!("text is not kept as rows of numbers"),
    }
}

/// What row `row` of the column of `kind` that starts at `at` of the arena holds, as a
/// script reads a number: a true-or-false is 0 or 1. `None` for text.
#[inline]
pub(crate) fn number(kind: FieldType, arena: &Arena, at: usize, row: usize) -> Option<f64> {
    match kind {
        FieldType::F32 => Some(f64::from(f32::from_le_bytes(arena.row(at + row * 4)))),
        FieldType::I32 => Some(f64::from(i32::from_le_bytes(arena.row(at + row * 4)))),
        FieldType::F64 => Some(f64::from_le_bytes(arena.row(at + row * 8))),
        FieldType::U32 => Some(f64::from(u32::from_le_bytes(arena.row(at + row * 4)))),
        FieldType::Bool => Some(f64::from(u8::from(arena.row::<1>(at + row)[0] != 0))),
        FieldType::Str => None,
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
