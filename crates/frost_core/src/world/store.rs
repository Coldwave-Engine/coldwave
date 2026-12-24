//! The storage of one component: a column a field, and which entity is at which row.
//! Its columns of numbers are one block of the world's arena (`arena.rs`), with room for
//! `capacity` rows each.

use std::sync::Arc;

use super::{next_version, writes, NO_ROW};
use crate::arena::{Arena, ALIGN};
use crate::column::{self, width, Column};
use crate::schema::{FieldType, Schema, Value};

/// Storage for one component: a column per field, plus the entity of each row.
#[derive(Clone, Debug)]
pub(super) struct Store {
    /// One memory with every copy of the world, as text columns are.
    pub(super) schema: Arc<Schema>,
    pub(super) columns: Vec<Column>,
    /// Where in the arena the block of the columns of numbers starts, and how many rows
    /// each has room for.
    block: usize,
    capacity: usize,
    /// Entity slot of each row, in row order.
    pub(super) rows: Vec<u32>,
    /// Row of each entity slot, or `NO_ROW`.
    pub(super) row_of: Vec<u32>,
    /// Change tick of the last write to each row.
    pub(super) changed: Vec<u32>,
    /// The version of each column: see [`super::World::version`].
    pub(super) versions: Vec<u64>,
    /// The version of the last write to each row, any field of it: see
    /// [`super::World::written_since`].
    pub(super) stamps: Vec<u64>,
    pub(super) writes: writes::Writes,
    /// The version of the set of rows: which entities have the component.
    pub(super) shape: u64,
    /// The version of the last time a row was removed.
    pub(super) lost: u64,
}

impl Store {
    pub(super) fn new(schema: Schema) -> Self {
        let columns: Vec<Column> =
            schema.fields().iter().map(|f| Column::new(f.default.field_type())).collect();
        Self {
            versions: vec![0; columns.len()],
            schema: Arc::new(schema),
            columns,
            block: 0,
            capacity: 0,
            rows: Vec::new(),
            row_of: Vec::new(),
            changed: Vec::new(),
            stamps: Vec::new(),
            writes: writes::Writes::default(),
            shape: 0,
            lost: 0,
        }
    }

    #[inline]
    pub(super) fn row(&self, index: u32) -> Option<usize> {
        match self.row_of.get(index as usize) {
            Some(&row) if row != NO_ROW => Some(row as usize),
            _ => None,
        }
    }

    /// How many bytes a block with room for `capacity` rows is: each column of numbers
    /// starts on a boundary.
    fn block_bytes(&self, capacity: usize) -> usize {
        let kinds = self.columns.iter().map(Column::field_type);
        kinds.map(|kind| (capacity * width(kind)).next_multiple_of(ALIGN)).sum()
    }

    /// Room for `rows` rows in every column of numbers, `live` of which are kept now: a
    /// block of twice the rows at the arena's end when this one is full, the columns
    /// copied over and the old block left behind. True when the block moved.
    pub(super) fn room(&mut self, arena: &mut Arena, rows: usize, live: usize) -> bool {
        if rows <= self.capacity {
            return false;
        }
        let capacity = rows.max(self.capacity * 2).max(8);
        let (old, old_bytes) = (self.block, self.block_bytes(self.capacity));
        self.block = arena.take(self.block_bytes(capacity));
        let mut next = 0;
        for column in &mut self.columns {
            let Column::Numbers { kind, at } = column else { continue };
            arena.copy(old + *at, self.block + next, live * width(*kind));
            *at = next;
            next += (capacity * width(*kind)).next_multiple_of(ALIGN);
        }
        self.capacity = capacity;
        if old_bytes > 0 {
            arena.leave(old, old_bytes);
        }
        true
    }

    /// Moves the block to `packed`, a new arena, for the world that packs its own.
    pub(super) fn pack(&mut self, arena: &Arena, packed: &mut Arena) {
        let bytes = self.block_bytes(self.capacity);
        let block = packed.take(bytes);
        packed.bytes_mut(block, bytes).copy_from_slice(arena.bytes(self.block, bytes));
        self.block = block;
    }

    /// Where a column of numbers is in the arena and how many bytes its rows are; `None`
    /// for text.
    #[inline]
    pub(super) fn place(&self, column: usize) -> Option<(FieldType, usize, usize)> {
        match self.columns.get(column)? {
            Column::Numbers { kind, at } => Some((*kind, self.block + at, self.rows.len() * width(*kind))),
            Column::Str(_) => None,
        }
    }

    /// The rows of a column of numbers of `kind`, as bytes: `None` for another kind.
    #[inline]
    pub(super) fn numbers<'a>(&self, arena: &'a Arena, column: usize, kind: FieldType) -> Option<&'a [u8]> {
        let (is, at, bytes) = self.place(column)?;
        (is == kind).then(|| arena.bytes(at, bytes))
    }

    /// The same, to write.
    #[inline]
    pub(super) fn numbers_mut<'a>(
        &self,
        arena: &'a mut Arena,
        column: usize,
        kind: FieldType,
    ) -> Option<&'a mut [u8]> {
        let (is, at, bytes) = self.place(column)?;
        (is == kind).then(|| arena.bytes_mut(at, bytes))
    }

    /// Where a column of numbers starts in the arena, and its kind: `None` for text.
    #[inline]
    pub(super) fn start(&self, column: usize) -> Option<(FieldType, usize)> {
        match self.columns.get(column)? {
            Column::Numbers { kind, at } => Some((*kind, self.block + at)),
            Column::Str(_) => None,
        }
    }

    /// What a row of a column holds.
    #[inline]
    pub(super) fn get(&self, arena: &Arena, column: usize, row: usize) -> Value {
        debug_assert!(row < self.rows.len(), "a row past the last");
        match &self.columns[column] {
            Column::Numbers { kind, at } => column::get(*kind, arena, self.block + at, row),
            Column::Str(values) => Value::Str(values[row].clone()),
        }
    }

    /// Overwrites a row of a column. The caller has already checked the type.
    #[inline]
    pub(super) fn set(&mut self, arena: &mut Arena, column: usize, row: usize, value: &Value) {
        debug_assert!(row < self.rows.len(), "a row past the last");
        match (&mut self.columns[column], value) {
            (Column::Numbers { at, .. }, value) => column::set(arena, self.block + *at, row, value),
            (Column::Str(values), Value::Str(x)) => {
                if values[row] != *x {
                    Arc::make_mut(values)[row].clone_from(x);
                }
            }
            _ => unreachable!("value type is checked by World::set"),
        }
    }

    /// Whether a row of a column holds `value`, as two [`Value`]s are equal.
    #[inline]
    pub(super) fn holds(&self, arena: &Arena, column: usize, row: usize, value: &Value) -> bool {
        match (&self.columns[column], value) {
            (Column::Numbers { kind, at }, value) => column::holds(*kind, arena, self.block + at, row, value),
            (Column::Str(values), Value::Str(x)) => values[row] == *x,
            _ => false,
        }
    }

    /// Whether every row of a column holds `value`: true for no rows.
    pub(super) fn all(&self, arena: &Arena, column: usize, value: &Value) -> bool {
        match (&self.columns[column], value) {
            (Column::Str(values), Value::Str(x)) => values.iter().all(|y| y == x),
            (Column::Str(_), _) => false,
            (Column::Numbers { kind, at }, value) => {
                column::all(*kind, arena.bytes(self.block + at, self.rows.len() * width(*kind)), value)
            }
        }
    }

    /// Feeds every value of a column into a running FNV-1a hash, in row order.
    pub(super) fn hash_into(&self, arena: &Arena, column: usize, hash: &mut u64) {
        match &self.columns[column] {
            Column::Str(values) => values.iter().for_each(|x| {
                column::fnv(hash, &(x.len() as u64).to_le_bytes());
                column::fnv(hash, x.as_bytes());
            }),
            Column::Numbers { kind, at } => {
                let rows = arena.bytes(self.block + at, self.rows.len() * width(*kind));
                column::hash_into(*kind, rows, hash);
            }
        }
    }

    /// About how many bytes the columns' values take.
    pub(super) fn bytes(&self) -> usize {
        let of = |column: &Column| match column {
            Column::Str(values) => values.iter().map(|x| size_of::<String>() + x.len()).sum(),
            Column::Numbers { kind, .. } => self.rows.len() * width(*kind),
        };
        self.columns.iter().map(of).sum()
    }

    /// Writes the row that was just added to `rows` (the last) in a column, which has
    /// room for it. The caller has already checked the type.
    pub(super) fn push(&mut self, arena: &mut Arena, column: usize, value: Value) {
        match (&mut self.columns[column], value) {
            (Column::Str(values), Value::Str(x)) => Arc::make_mut(values).push(x),
            (Column::Numbers { .. }, value) => self.set(arena, column, self.rows.len() - 1, &value),
            _ => unreachable!("column type is checked when the schema is declared"),
        }
    }

    /// Removes the row of the entity at slot `index` by moving the last row into its
    /// place, so the columns stay packed; the room the last row leaves is zeroed.
    pub(super) fn remove(&mut self, arena: &mut Arena, index: u32) -> bool {
        let Some(row) = self.row(index) else { return false };
        let last = self.rows.len() - 1;
        for column in &mut self.columns {
            match column {
                Column::Str(values) => {
                    Arc::make_mut(values).swap_remove(row);
                }
                Column::Numbers { kind, at } => {
                    let at = self.block + *at;
                    match width(*kind) {
                        4 => arena.move_row::<4>(at + last * 4, at + row * 4),
                        8 => arena.move_row::<8>(at + last * 8, at + row * 8),
                        _ => arena.move_row::<1>(at + last, at + row),
                    }
                }
            }
        }
        self.rows.swap_remove(row);
        self.changed.swap_remove(row);
        self.stamps.swap_remove(row);
        self.shape = next_version();
        self.lost = self.shape;
        self.row_of[index as usize] = NO_ROW;
        if let Some(&moved) = self.rows.get(row) {
            self.row_of[moved as usize] = row as u32;
        }
        true
    }
}

impl Store {
    /// Zeros the rows kept of every column of numbers and empties the text, for a store
    /// about to be filled from a moment's bytes.
    pub(super) fn wipe(&mut self, arena: &mut Arena) {
        for column in &mut self.columns {
            match column {
                Column::Str(values) => *values = Arc::default(),
                Column::Numbers { kind, at } => {
                    arena.bytes_mut(self.block + *at, self.rows.len() * width(*kind)).fill(0);
                }
            }
        }
    }
}

impl super::World {
    /// Packs the arena: every block in a new one, in the components' order, with none
    /// left behind.
    pub(super) fn pack(&mut self) {
        let mut packed = self.arena.emptied();
        for store in &mut self.stores {
            store.pack(&self.arena, &mut packed);
        }
        self.arena = packed;
    }
}

#[cfg(test)]
mod tests {
    use crate::bytes::{Reader, Writer};
    use crate::{Entity, FieldType, Schema, Value, World};
    use std::collections::BTreeMap;

    /// A world's arena against plain lists: after every one of thousands of spawns,
    /// despawns, inserts, removes and sets (seeded), each field reads what the lists say,
    /// no two columns share a byte, every byte no row is kept in is zero, every column
    /// starts on a boundary, and a copy and a moment read back are the same world.
    #[test]
    fn the_arena_holds_what_plain_lists_hold_and_zero_everywhere_else() {
        let defaults = [
            ("a", Value::F32(1.5)),
            ("b", Value::I32(-7)),
            ("c", Value::Bool(true)),
            ("d", Value::F64(2.25)),
            ("e", Value::U32(u32::MAX)),
            ("f", Value::Str("text".to_owned())),
        ];
        let mut world = World::new();
        let mut parts = Vec::new();
        for (at, fields) in
            [&defaults[..], &defaults[1..3], &defaults[..1], &defaults[2..]].iter().enumerate()
        {
            let schema =
                fields.iter().fold(Schema::new(format!("P{at}")), |s, (n, v)| s.field(*n, v.clone()));
            parts.push((world.declare(schema).unwrap(), fields.to_vec()));
        }
        let like = world.clone();
        let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
        let mut next = |below: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % below
        };
        let mut model: BTreeMap<(Entity, usize, usize), Value> = BTreeMap::new();
        let mut alive: Vec<Entity> = Vec::new();
        for turn in 0..6000 {
            match next(10) {
                0..=2 => alive.push(world.spawn()),
                3 if !alive.is_empty() => {
                    let entity = alive.swap_remove(next(alive.len()));
                    assert!(world.despawn(entity));
                    model.retain(|(e, ..), _| *e != entity);
                }
                4..=6 if !alive.is_empty() => {
                    let (entity, part) = (alive[next(alive.len())], next(parts.len()));
                    let had = world.has(entity, parts[part].0);
                    world.insert(entity, parts[part].0).unwrap();
                    for (field, (_, default)) in parts[part].1.iter().enumerate().filter(|_| !had) {
                        model.insert((entity, part, field), default.clone());
                    }
                }
                7 if !alive.is_empty() => {
                    let (entity, part) = (alive[next(alive.len())], next(parts.len()));
                    world.remove(entity, parts[part].0);
                    model.retain(|(e, p, _), _| (*e, *p) != (entity, part));
                }
                _ if !model.is_empty() => {
                    let (&(entity, part, field), _) = model.iter().nth(next(model.len())).unwrap();
                    let value = match parts[part].1[field].1.field_type() {
                        FieldType::F32 => Value::F32(next(1000) as f32 / 8.0),
                        FieldType::I32 => Value::I32(next(1000) as i32 - 500),
                        FieldType::Bool => Value::Bool(next(2) == 1),
                        FieldType::F64 => Value::F64(next(1000) as f64 / 16.0),
                        FieldType::U32 => Value::U32(next(1 << 30) as u32),
                        FieldType::Str => Value::Str(format!("t{}", next(50))),
                    };
                    world.set(entity, parts[part].0, parts[part].1[field].0, value.clone()).unwrap();
                    model.insert((entity, part, field), value);
                }
                _ => {}
            }
            if turn % 97 != 0 {
                continue;
            }
            for (&(entity, part, field), value) in &model {
                assert_eq!(world.get(entity, parts[part].0, parts[part].1[field].0).unwrap(), *value);
            }
            let rows: usize = parts.iter().map(|(part, fields)| world.len(*part) * fields.len()).sum();
            assert_eq!(rows, model.len());
            // Which bytes a row is kept in: none twice, and zero wherever none is.
            let mut kept = vec![false; world.arena.used()];
            for store in &world.stores {
                for column in 0..store.columns.len() {
                    let Some((_, at, bytes)) = store.place(column) else { continue };
                    assert_eq!(at % crate::arena::ALIGN, 0);
                    for byte in &mut kept[at..at + bytes] {
                        assert!(!std::mem::replace(byte, true), "two columns share a byte");
                    }
                }
            }
            let all = world.arena.bytes(0, kept.len());
            assert!(all.iter().zip(&kept).all(|(byte, kept)| *kept || *byte == 0), "spare room is not zero");
            assert!(all.is_empty() || all.as_ptr().align_offset(crate::arena::ALIGN) == 0);
            // A copy, and the world read back from its bytes: the same world.
            let mut w = Writer::new();
            world.write_into(&mut w);
            let bytes = w.into_bytes();
            let read = World::read_from(&mut Reader::new(&bytes), &like).unwrap();
            let mut again = Writer::new();
            read.write_into(&mut again);
            assert!(again.into_bytes() == bytes, "a moment read back writes other bytes");
            assert_eq!(read.checksum(), world.checksum());
            assert_eq!(world.clone().checksum(), world.checksum());
        }
        assert!(alive.len() > 100, "the run kept too few things to mean anything");
    }
}
