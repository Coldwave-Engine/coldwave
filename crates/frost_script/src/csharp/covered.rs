//! The accesses a module marks as covered, and the C that believes the marks
//! (docs/fusion-native.md, "Checks proved away, never dropped").
//!
//! Fusion's emitter marks a load or a store with an alignment of one byte where it has
//! proved that a checked access of the same function has already ended at or beyond where
//! this one ends (`fusion/emit/sure.rs`, `fusion/emit/wide/`). The memory is one stretch of
//! bytes from address 0 that does not get shorter while a call runs, so such an access is
//! inside it. A page's engine ignores the alignment and checks every access as before.
//! Here the marks are read from the module and wasm2c's C is given its own unchecked
//! access for each ([`c`]); or, for the oracle, every check is kept and each mark is held
//! to the fact it stands on ([`c`] with `held`): one that ends beyond what was reached ends
//! the process there (`__builtin_trap`), which no oracle passes.
//!
//! wasm2c writes a function's accesses in the module's order, one a line, so the k-th
//! access of the k-th function in the C is the k-th of the module's. A function is touched
//! only when the two lists agree in every instruction and every offset; any other is left
//! exactly as wasm2c wrote it, every check in place.

use super::machine::BEGUN;

/// One load or store: its instruction (a vector's above 0xFD00), how far on from its
/// address, and whether the module marks it as covered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Access {
    op: u32,
    offset: u64,
    marked: bool,
}

/// What wasm2c calls an instruction's access, and how many bytes it reads or writes.
fn named(op: u32) -> Option<(&'static str, u64)> {
    Some(match op {
        0x28 => ("i32_load", 4),
        0x29 => ("i64_load", 8),
        0x2A => ("f32_load", 4),
        0x2B => ("f64_load", 8),
        0x2C => ("i32_load8_s", 1),
        0x2D => ("i32_load8_u", 1),
        0x2E => ("i32_load16_s", 2),
        0x2F => ("i32_load16_u", 2),
        0x30 => ("i64_load8_s", 1),
        0x31 => ("i64_load8_u", 1),
        0x32 => ("i64_load16_s", 2),
        0x33 => ("i64_load16_u", 2),
        0x34 => ("i64_load32_s", 4),
        0x35 => ("i64_load32_u", 4),
        0x36 => ("i32_store", 4),
        0x37 => ("i64_store", 8),
        0x38 => ("f32_store", 4),
        0x39 => ("f64_store", 8),
        0x3A => ("i32_store8", 1),
        0x3B => ("i32_store16", 2),
        0x3C => ("i64_store8", 1),
        0x3D => ("i64_store16", 2),
        0x3E => ("i64_store32", 4),
        0xFD00 => ("v128_load", 16),
        0xFD0B => ("v128_store", 16),
        _ => return None,
    })
}

fn uleb(bytes: &[u8], at: &mut usize) -> Option<u64> {
    let (mut value, mut shift) = (0u64, 0u32);
    loop {
        let byte = *bytes.get(*at)?;
        *at += 1;
        if shift < 64 {
            value |= u64::from(byte & 0x7F) << shift;
        }
        if byte & 0x80 == 0 {
            return Some(value);
        }
        shift += 7;
        if shift > 70 {
            return None;
        }
    }
}

/// The accesses of one function's instructions, those wasm2c writes: it leaves out what
/// follows a jump that is always taken, up to the end of the block it is in. `None` for an
/// instruction this does not know, which leaves the whole module as wasm2c wrote it.
fn body(code: &[u8]) -> Option<Vec<Access>> {
    let mut at = 0;
    for _ in 0..uleb(code, &mut at)? {
        uleb(code, &mut at)?;
        at += 1;
    }
    let mut found = Vec::new();
    let (mut depth, mut dead) = (0u32, None::<u32>);
    let mut access = |op: u32, at: &mut usize, dead: bool| -> Option<()> {
        let (align, offset) = (uleb(code, at)?, uleb(code, at)?);
        if !dead {
            let marked = align == 0 && named(op).is_some_and(|(_, bytes)| bytes > 1);
            found.push(Access { op, offset, marked });
        }
        Some(())
    };
    while at < code.len() {
        let op = code[at];
        at += 1;
        match op {
            0x02..=0x04 => {
                // What the block gives: nothing, one type, or a type by its number.
                if matches!(code.get(at)?, 0x40 | 0x6F..=0x7F) {
                    at += 1;
                } else {
                    uleb(code, &mut at)?;
                }
                depth += 1;
            }
            0x05 => {
                if dead == Some(depth) {
                    dead = None;
                }
            }
            0x0B => {
                if dead == Some(depth) {
                    dead = None;
                }
                depth = depth.saturating_sub(1);
            }
            0x00 | 0x0F => dead = dead.or(Some(depth)),
            0x0C => {
                uleb(code, &mut at)?;
                dead = dead.or(Some(depth));
            }
            0x0E => {
                for _ in 0..=uleb(code, &mut at)? {
                    uleb(code, &mut at)?;
                }
                dead = dead.or(Some(depth));
            }
            0x01 | 0x1A | 0x1B | 0x45..=0xC4 => {}
            0x0D | 0x10 | 0x20..=0x24 | 0x41 | 0x42 => {
                uleb(code, &mut at)?;
            }
            0x11 => {
                uleb(code, &mut at)?;
                uleb(code, &mut at)?;
            }
            0x28..=0x3E => access(u32::from(op), &mut at, dead.is_some())?,
            0x3F | 0x40 => at += 1,
            0x43 => at += 4,
            0x44 => at += 8,
            0xFC => match uleb(code, &mut at)? {
                0..=7 => {}
                8 => {
                    uleb(code, &mut at)?;
                    at += 1;
                }
                10 => at += 2,
                11 => at += 1,
                _ => return None,
            },
            0xFD => match uleb(code, &mut at)? {
                sub @ (0..=11 | 92 | 93) => access(0xFD00 + sub as u32, &mut at, dead.is_some())?,
                12 | 13 => at += 16,
                21..=34 => at += 1,
                sub @ 84..=91 => {
                    access(0xFD00 + sub as u32, &mut at, dead.is_some())?;
                    at += 1;
                }
                14..=20 | 35..=83 | 94..=255 => {}
                _ => return None,
            },
            _ => return None,
        }
    }
    (at == code.len()).then_some(found)
}

/// Every function's accesses, in the module's order; `None` for a module this cannot read.
pub(super) fn accesses(module: &[u8]) -> Option<Vec<Vec<Access>>> {
    if module.get(..8)? != b"\0asm\x01\0\0\0" {
        return None;
    }
    let mut at = 8;
    while at < module.len() {
        let id = module[at];
        at += 1;
        let size = usize::try_from(uleb(module, &mut at)?).ok()?;
        let end = at.checked_add(size).filter(|end| *end <= module.len())?;
        if id == 10 {
            let mut all = Vec::new();
            for _ in 0..uleb(module, &mut at)? {
                let size = usize::try_from(uleb(module, &mut at)?).ok()?;
                let end = at.checked_add(size).filter(|end| *end <= module.len())?;
                all.push(body(&module[at..end])?);
                at = end;
            }
            return Some(all);
        }
        at = end;
    }
    Some(Vec::new())
}

/// How wasm2c writes a checked access, from the end of its name on.
const CHECKED: &str =
    "_default32(wasm_rt_local_memory_base, wasm_rt_local_memory_size, instance->w2c_env_memory, ";
/// And its own access with no check, as it is written here for a covered one.
const UNCHECKED: &str = "_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, ";

/// The access a line of C makes, if it makes one: where its name starts, the name, the
/// address as written, and how far on from the address's local it is.
fn written(line: &str) -> Option<(usize, &str, &str, u64)> {
    // A line with room for one: most have none, and to look for it is what this costs.
    if line.len() <= CHECKED.len() {
        return None;
    }
    let at = line.find(CHECKED)?;
    let start = line[..at].rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).map_or(0, |c| c + 1);
    let rest = &line[at + CHECKED.len()..];
    let mut depth = 0;
    let end = rest.find(|c: char| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        depth < 0 || depth == 0 && c == ','
    })?;
    let address = &rest[..end];
    let offset = match address.rsplit_once(" + ") {
        Some((_, more)) => more.strip_suffix('u')?.parse().ok()?,
        None => 0,
    };
    Some((start, &line[start..at], address, offset))
}

/// One function of wasm2c's C with the module's marks believed (`ours`, its [`accesses`]):
/// a covered access is wasm2c's own unchecked one. With `held`, the oracle's C instead:
/// every check stays, the function keeps how far a checked access of its own has reached,
/// and a covered access that ends beyond that ends the process.
pub(super) fn function(c: &str, ours: &[Access], held: bool) -> String {
    if !ours.iter().any(|access| access.marked) {
        return c.to_owned();
    }
    let lines: Vec<&str> = c.split_inclusive('\n').collect();
    let theirs: Vec<_> =
        lines.iter().enumerate().filter_map(|(at, line)| written(line).map(|found| (at, found))).collect();
    let agree = theirs.len() == ours.len()
        && theirs.iter().zip(ours).all(|((at, (_, name, _, offset)), access)| {
            named(access.op).is_some_and(|(theirs, _)| theirs == *name)
                && *offset == access.offset
                && lines[*at].matches(CHECKED).count() == 1
        });
    let begun = lines.iter().position(|line| line.trim() == BEGUN.trim());
    let Some(start) = begun.filter(|_| agree) else { return c.to_owned() };
    let mut out = String::with_capacity(c.len());
    out.extend(lines[..=start].iter().copied());
    if held {
        out += "  u64 frost_high = 0, frost_end = 0;\n";
    }
    let mut from = start + 1;
    for ((at, (name_at, name, address, _)), access) in theirs.iter().zip(ours) {
        out.extend(lines[from..*at].iter().copied());
        from = at + 1;
        let line = lines[*at];
        let bytes = named(access.op).map_or(0, |(_, bytes)| bytes);
        match (held, access.marked) {
            (false, false) => out += line,
            (false, true) => {
                out += &line[..name_at + name.len()];
                out += UNCHECKED;
                out += &line[name_at + name.len() + CHECKED.len()..];
            }
            (true, false) => {
                out += &format!("  frost_end = {address} + {bytes}u;\n{line}");
                out += "  if (frost_end > frost_high) frost_high = frost_end;\n";
            }
            (true, true) => {
                out += &format!("  if ({address} + {bytes}u > frost_high) __builtin_trap();\n{line}");
            }
        }
    }
    out.extend(lines[from..].iter().copied());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The one function of `module` in `c`, with its marks believed.
    fn c(c: &str, module: &[u8], held: bool) -> String {
        function(c, &accesses(module).unwrap()[0], held)
    }

    /// A module of one function with these instructions.
    fn module(code: &[u8]) -> Vec<u8> {
        let mut body = vec![0x00];
        body.extend_from_slice(code);
        body.push(0x0B);
        let mut section = vec![0x01, body.len() as u8];
        section.extend(body);
        let mut module = b"\0asm\x01\0\0\0".to_vec();
        module.extend([0x0A, section.len() as u8]);
        module.extend(section);
        module
    }

    const C: &str = "u32 w2c_game_f0(w2c_game* instance, u32 var_p0) {\n  FUNC_PROLOGUE;\n  var_i0 = i32_load_default32(wasm_rt_local_memory_base, wasm_rt_local_memory_size, instance->w2c_env_memory, (u64)(var_i0) + 8u);\n  var_i1 = i32_load_default32(wasm_rt_local_memory_base, wasm_rt_local_memory_size, instance->w2c_env_memory, (u64)(var_i0) + 4u);\n  i32_store16_default32(wasm_rt_local_memory_base, wasm_rt_local_memory_size, instance->w2c_env_memory, (u64)(var_i0), var_i1);\n  FUNC_EPILOGUE;\n}\n";
    /// A load at 8, a covered one at 4, a store of two bytes at 0 that is covered too.
    const CODE: [u8; 9] = [0x28, 0x02, 0x08, 0x28, 0x00, 0x04, 0x3B, 0x00, 0x00];

    #[test]
    fn a_marked_access_is_read_from_the_module_and_what_follows_a_jump_is_not() {
        let mut code = CODE.to_vec();
        // `br 0`, then a load wasm2c never writes; a byte's load is never marked.
        code.extend([0x2D, 0x00, 0x01, 0x0C, 0x00, 0x28, 0x02, 0x00]);
        let all = accesses(&module(&code)).unwrap();
        let marks: Vec<(u32, u64, bool)> = all[0].iter().map(|a| (a.op, a.offset, a.marked)).collect();
        assert_eq!(marks, [(0x28, 8, false), (0x28, 4, true), (0x3B, 0, true), (0x2D, 1, false)]);
        // An instruction this does not know leaves the module unread.
        assert_eq!(accesses(&module(&[0xFE, 0x00])), None);
    }

    #[test]
    fn the_c_drops_the_check_of_a_marked_access_alone_and_only_where_the_lists_agree() {
        let made = c(C, &module(&CODE), false);
        assert_eq!(made.matches(CHECKED).count(), 1, "{made}");
        assert!(made.contains("var_i1 = i32_load_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, (u64)(var_i0) + 4u);"));
        assert!(made.contains("i32_store16_unchecked(wasm_rt_local_memory_base, instance->w2c_env_memory, (u64)(var_i0), var_i1);"));
        // Another offset in the module than in the C: nothing is believed.
        let mut other = CODE;
        other[5] = 0x02;
        assert_eq!(c(C, &module(&other), false), C);
        // No mark: the C is wasm2c's.
        assert_eq!(c(C, &module(&[0x28, 0x02, 0x08, 0x28, 0x02, 0x04, 0x3B, 0x01, 0x00]), false), C);
    }

    /// The accesses of the first function of a module of these trees as Fusion writes it:
    /// machine code's with every pass (`all`), or a page's.
    fn written(source: &str, all: bool) -> Vec<(u32, u64, bool)> {
        use crate::fusion::{emit, passes::Passes, read, text};
        let module = read::read(&text::parse(source).unwrap()).unwrap();
        let passes = Passes { machine: all, ..Passes::ALL };
        let options = emit::Options { vectors: true, exports: Default::default(), door: None, passes };
        let bytes = emit::emit(&module, &options).unwrap().bytes;
        accesses(&bytes).unwrap()[0].iter().map(|a| (a.op, a.offset, a.marked)).collect()
    }

    #[test]
    fn one_read_of_the_last_byte_covers_an_object_s_fields_and_an_element_s_until_a_local_is_written() {
        // A field written, then two read: one read of the object's last byte (P is 16
        // bytes), and the three are covered. A page's module has neither: its engine
        // checks every access whatever the module says.
        let object = "(class P (a i32) (b i32) (c f64))
(fn f entry (params (value n i32)) (returns i32)
  (let 1 p P (newobject P))
  (set 2 (field (local p) a) (local n))
  (return 3 (bin add i32 (field (local p) a) (field (local p) b))))";
        assert_eq!(
            written(object, true),
            [(0x2D, 15, false), (0x36, 0, true), (0x28, 0, true), (0x28, 4, true)]
        );
        assert_eq!(written(object, false), [(0x36, 0, false), (0x28, 0, false), (0x28, 4, false)]);
        // The local written in between: what follows is a first access again, and one
        // that nothing after wants further reaches only itself.
        let again = "(class P (a i32) (b i32) (c f64))
(fn f entry (params (value n i32)) (returns i32)
  (let 1 p P (newobject P))
  (set 2 (field (local p) b) (local n))
  (set 3 (local p) (newobject P))
  (return 4 (field (local p) a)))";
        assert_eq!(written(again, true), [(0x36, 4, false), (0x28, 0, false)]);
        // Two fields of one element (V is 8 bytes, its elements from 8 on) of an array made
        // `new V[n]`: the index is compared with `n` itself once (no length read), and the
        // one read of the array's last byte, right after it is made, covers both
        // (`emit/sure.rs`, "an array's whole"). A page's module compares once too, and
        // checks both.
        let element = "(struct V (x f32) (y f32))
(fn f entry (params (value n i32) (value i i32)) (returns f32)
  (let 1 a V[] (newarray V (local n)))
  (return 2 (bin add f32 (field (index (local a) (local i)) x) (field (index (local a) (local i)) y))))";
        let all = written(element, true);
        assert!(
            all.ends_with(&[(0x36, 0, false), (0x2D, 1, false), (0x2A, 8, true), (0x2A, 12, true)]),
            "{all:?}"
        );
        let page = written(element, false);
        assert!(page.ends_with(&[(0x36, 0, false), (0x2A, 8, false), (0x2A, 12, false)]), "{page:?}");
        // An array whose length is no local or number: compared with its length read from
        // memory at each access, and its element reached by a read of the element's end.
        let read = element.replace("(newarray V (local n))", "(newarray V (bin add i32 (local n) (i32 1)))");
        let all = written(&read, true);
        assert!(
            all.ends_with(&[(0x28, 0, false), (0x2D, 15, false), (0x2A, 8, true), (0x2A, 12, true)]),
            "{all:?}"
        );
    }

    #[test]
    fn a_loop_written_by_hand_four_rows_a_turn_reads_each_column_s_end_once_in_machine_code() {
        // `for (int i = 0; i + 4 <= Rows; i += 4)`, a vector loaded from one column and
        // stored to another at the counter.
        let source = "(fn f entry (params (value dt f32) (columns b (X f32 mut) (Vx f32 mut))) (returns)
  (loop 2 ((let 2 i i32 (i32 0))) ((bin le i32 (bin add i32 (local i) (i32 4)) (rows b)))
    ((set 2 (local i) (bin add i32 (local i) (i32 4))))
    (do 3 (vec store f32x4 (vec load f32x4 (at b X (local i))) (at b Vx (local i))))))";
        // Machine code's: one read of each column's last byte before the loop, and the
        // vector's load and store marked; the rows are not compared with the counter. The
        // turn stands five times: for the turns left over, and four in the loop's body.
        let machine = written(source, true);
        let (ends, turns) = machine.split_at(2);
        assert_eq!(ends, [(0x2D, 1, false), (0x2D, 1, false)]);
        assert_eq!(turns, [(0xFD00, 0, true), (0xFD0B, 0, true)].repeat(5));
        // A page's: the loop as before, each access checked.
        let page = written(source, false);
        assert_eq!(page, [(0xFD00, 0, false), (0xFD0B, 0, false)]);
    }

    #[test]
    fn the_oracle_s_c_keeps_every_check_and_holds_each_mark_to_what_was_reached() {
        let made = c(C, &module(&CODE), true);
        assert_eq!(made.matches(CHECKED).count(), 3, "{made}");
        assert!(made.contains("  FUNC_PROLOGUE;\n  u64 frost_high = 0, frost_end = 0;\n  frost_end = (u64)(var_i0) + 8u + 4u;\n"));
        assert!(made.contains("  if ((u64)(var_i0) + 4u + 4u > frost_high) __builtin_trap();\n  var_i1 ="));
        assert!(made.contains("  if ((u64)(var_i0) + 2u > frost_high) __builtin_trap();\n  i32_store16"));
    }
}
