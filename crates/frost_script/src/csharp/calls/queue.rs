//! ABI v2's managed arena decoded while its owner is pinned in `dotnet.rs`.
use super::{writable, Calls, Change, Target, ROOM};
use frost_core::{Value, World};

/// Blittable, 96 bytes, eight-byte aligned. See the layout at the top of `calls.rs`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Record {
    pub op: u16,
    pub kind: u16,
    pub handle: u32,
    pub place: f64,
    pub uses: f64,
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub text: u32,
    pub line: u32,
    pub order: u32,
    pub column: u32,
    pub d: f64,
    pub e: f64,
    pub f: f64,
    pub g: f64,
}

fn texts(arena: &[u16], at: u32) -> Result<Vec<String>, String> {
    if at == u32::MAX {
        return Ok(Vec::new());
    }
    let bad = || "the C# write buffer has an invalid text offset: rebuild the scripts".to_owned();
    let mut at = at as usize;
    fn word(arena: &[u16], at: &mut usize) -> Option<usize> {
        let pair = arena.get(*at..at.checked_add(2)?)?;
        *at += 2;
        Some((u32::from(pair[0]) | (u32::from(pair[1]) << 16)) as usize)
    }
    let count = word(arena, &mut at).ok_or_else(bad)?;
    if count > arena.len() / 2 {
        return Err(bad());
    }
    let mut texts = Vec::with_capacity(count);
    for _ in 0..count {
        let len = word(arena, &mut at).ok_or_else(bad)?;
        let end = at.checked_add(len).ok_or_else(bad)?;
        // As `String::from_utf16_lossy` reads it, into room for every unit at once: that
        // grew the string as it went, which was most of what a text's drain cost.
        let units = arena.get(at..end).ok_or_else(bad)?;
        let mut text = String::with_capacity(units.len());
        text.extend(
            char::decode_utf16(units.iter().copied()).map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER)),
        );
        texts.push(text);
        at = end;
    }
    Ok(texts)
}

impl Calls {
    pub(crate) fn ordered(&mut self) {
        if !self.changes.windows(2).all(|pair| pair[0].2 <= pair[1].2) {
            self.changes.sort_by_key(|change| change.2);
        }
    }

    /// Records changes, never writes the world while a script holds its columns.
    /// A failed record stops at its own sequence point; earlier writes still apply.
    pub(crate) fn drain(&mut self, world: &World, records: &[Record], arena: &[u16]) -> i32 {
        let coming = self.coming;
        self.work += records.len() as u64;
        for (index, record) in records.iter().enumerate() {
            self.order = record.order;
            if let Err(message) = self.record(world, record, arena) {
                self.failure = message;
                self.changes.retain(|change| change.2 < record.order);
                self.ordered();
                self.coming = coming;
                return index as i32 + 1;
            }
        }
        self.coming = self.coming.max(coming);
        self.ordered();
        0
    }

    fn record(&mut self, world: &World, record: &Record, arena: &[u16]) -> Result<(), String> {
        if record.op == 4 {
            return self.set_record(world, record, arena);
        }
        let mut numbers = [0.0; ROOM];
        numbers[..9].copy_from_slice(&[
            record.place,
            record.uses,
            record.a,
            record.b,
            record.c,
            record.d,
            record.e,
            record.f,
            record.g,
        ]);
        if record.op == 80 {
            return self.kept_written(record, arena);
        }
        if matches!(record.op, 88 | 89) {
            let name = texts(arena, record.text)?.into_iter().next().unwrap_or_default();
            return self.mesh_written(world, record, arena, name);
        }
        if matches!(record.op, 5 | 52 | 69) {
            self.coming = record.handle;
        }
        let given = texts(arena, record.text)?;
        self.run(world, i32::from(record.op), &mut numbers, &given, record.line)?;
        Ok(())
    }

    /// A `World.Set` written down by its field's key: checked against the world the step saw,
    /// as the call would be, and kept as the change by that key. Read straight from the
    /// record (no call's sixteen numbers made of it), its key checked against its column.
    fn set_record(&mut self, world: &World, record: &Record, arena: &[u16]) -> Result<(), String> {
        let thing = writable(world, &[record.place, record.uses], "World.Set")?;
        let component = world.key_component(record.handle).ok_or("invalid C# field handle")?;
        if let Target::Real(entity) = thing {
            if !world.has(entity, component) {
                return Err(format!(
                    "the thing has no `{}`: give it the component first",
                    world.schema(component).name()
                ));
            }
        }
        let value = match record.handle >> 29 {
            0 if record.kind == 0 => Value::F32(record.a as f32),
            1 if record.kind == 0 => Value::I32(record.a as i32),
            2 if record.kind == 0 => Value::F64(record.a),
            3 if record.kind == 0 => Value::U32(record.a as u32),
            4 if record.kind == 1 => Value::Bool(record.a != 0.0),
            5 if record.kind == 2 => {
                Value::Str(texts(arena, record.text)?.into_iter().next().unwrap_or_default())
            }
            _ => {
                let field = world.field_at_key(record.handle).map_or("", |(_, field)| field.name.as_str());
                return Err(format!("invalid C# value for field {field}"));
            }
        };
        self.changes.push((Change::SetKey { thing, key: record.handle, value }, record.line, record.order));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_record_layout_is_the_managed_layout_and_bad_text_is_refused() {
        assert_eq!(std::mem::size_of::<Record>(), 96);
        // A timer's payload once made every queued Set/Send reserve about 16.6 KB.
        assert!(std::mem::size_of::<Change>() <= 128);
        assert_eq!(std::mem::offset_of!(Record, text), 48);
        assert_eq!(std::mem::offset_of!(Record, order), 56);
        assert_eq!(std::mem::offset_of!(Record, d), 64);
        assert!(texts(&[], 0).is_err());
        assert!(texts(&[1, 0, 100, 0], 0).is_err());
        assert_eq!(texts(&[1, 0, 2, 0, 0xd83c, 0xdf0a], 0).unwrap(), ["🌊"]);
    }
}
