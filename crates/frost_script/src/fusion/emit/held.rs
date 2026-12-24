//! Every instruction Fusion may write, as a list, and the check that holds each function
//! to it before a module is made.
//!
//! The list is what makes one of the world's rules true (docs/fusion-native.md, "One
//! not-a-number"): **inside a step, the sign and the payload of a not-a-number cannot
//! turn into anything else.** Which not-a-number an operation makes differs between
//! processors and compilers, so a step whose numbers or branches depended on it would not
//! be the same everywhere. No instruction here lets it:
//!
//! - arithmetic on floats, `abs`, `neg`, `sqrt`, rounding, `min`, `max`, and the two
//!   conversions between `float` and `double`, give a not-a-number for a not-a-number,
//!   whatever its bits;
//! - a compare with a not-a-number is false (`!=` true), whatever its bits;
//! - a float becomes a whole number only by the saturating instructions, which give 0
//!   for every not-a-number;
//! - loads, stores, locals and `select` move a number whole, and so do `memory.copy`,
//!   `memory.init` and `memory.fill` (bytes as they are; the step's arena zeroes what it hands out and copies
//!   a list's or an array's elements with them).
//!
//! What would let it is not in the list, and [`held`] refuses a function that has one:
//! `copysign` (0x98, 0xA6), a float to a whole number that traps (0xA8 to 0xB1), and every
//! four-row instruction that takes a lane apart (`bitmask`, a shuffle that does not move
//! whole lanes, `extract_lane` of lanes narrower than the number in them).
//!
//! Four things in the list need more than the list:
//!
//! - `i32.reinterpret_f32` and `f32.reinterpret_i32` (0xBC, 0xBE) are a cast of bits, and
//!   so are `i64.reinterpret_f64` and `f64.reinterpret_i64` (0xBD, 0xBF). Only the
//!   engine's own remainders write them (`prelude.ir`: of two floats and of two doubles,
//!   which may be folded into the function that asks), and each answers a not-a-number
//!   for any not-a-number, read only through a shift that drops the sign. A game's own
//!   trees may not have `bits` (`game.rs` refuses them), and the C# walk has no way to
//!   write it.
//! - `i64.reinterpret_f64` (0xBD) is also written by the engine's text
//!   (`fusion/text/Text.cs`, `BitConverter.DoubleToInt64Bits`), and only of a double it
//!   has already written as `NaN` when it is not a number: no not-a-number's bits are read.
//! - All four are written by the engine's casts of bits (`prelude.ir`, `frost.bits.*`),
//!   which only the engine's library calls (`lib/NumberBits.cs`, which the walk compiles in
//!   place of `BitConverter`'s), and only of a number it has found to be one: a
//!   not-a-number reads the one pattern, whatever bits it has.
//! - `v128.and`, `or`, `xor`, `not`, `andnot` and `bitselect` have no types. The four-row
//!   writer gives them only whole numbers and the masks of compares (`wide/shape.rs`'s
//!   `Lane`), and `bitselect` picks a lane whole by such a mask. Of vectors written by hand
//!   (`dotnet/Fusion.Lanes.cs`), the walk lets floats meet them only where each lane comes
//!   out whole or as a mask's: `&` and `|` with a mask on one side, `AndNot` by a mask,
//!   `^` and `~` of masks, and a pick by a mask; and `all_true` only of a compare's mask.
//!   A vector of floats is never seen as whole numbers (`As`, `AsInt32` are refused).
//! - The engine's sine and cosine two lanes at a time (`lanes.ir`) see doubles as longs,
//!   as musl's one-lane routine does (`High`). The straight way takes a pair only where
//!   compares of doubles hold in both lanes, which they do of no not-a-number, and turns a
//!   sine's sign by its bit. The other sees of the number asked only its high word
//!   without the sign, compared, which says "not a number" for every not-a-number; such a
//!   lane is made 0 before anything else is worked out, and its answer is `x - x`, as the
//!   one-lane routine's is. Of the numbers worked out from what is left, which are all
//!   finite, their exponents and the last bits of `x * 2/pi + ToInt`. A mask picks a double
//!   whole.

/// What follows an instruction in the code.
#[derive(Clone, Copy)]
enum Then {
    Nothing,
    /// One byte: a block's type.
    Byte,
    /// One whole number: an index, a depth.
    Number,
    /// Two: a load's or a store's alignment and offset.
    Place,
    /// A `float`'s four bytes; a `double`'s eight.
    Bytes(usize),
    /// A four-row constant's sixteen bytes.
    Constant,
}

/// A one-byte instruction of the list, and what follows it.
fn plain(op: u8) -> Option<Then> {
    Some(match op {
        // unreachable; else, end, return; drop, select.
        0x00 | 0x05 | 0x0B | 0x0F | 0x1A | 0x1B => Then::Nothing,
        // block, loop, if.
        0x02..=0x04 => Then::Byte,
        // br, br_if, call; local.get, local.set, local.tee, global.get, global.set.
        0x0C | 0x0D | 0x10 | 0x20..=0x24 => Then::Number,
        // Loads of i32, i64, f32, f64, a byte and sixteen bits (a `char`); stores of the same.
        0x28..=0x2B | 0x2D | 0x2F | 0x36..=0x3B => Then::Place,
        // Constants.
        0x41 | 0x42 => Then::Number,
        0x43 => Then::Bytes(4),
        0x44 => Then::Bytes(8),
        // Compares of whole numbers (with `eqz`), of floats and of doubles.
        0x45..=0x66 => Then::Nothing,
        // Whole numbers: add, sub, mul, div, rem, and, or, xor, shifts (no clz, ctz,
        // popcnt, rotl or rotr: nothing asks for them).
        0x6A..=0x76 | 0x7C..=0x88 => Then::Nothing,
        // f32: abs, neg, ceil, floor, trunc, nearest, sqrt, add, sub, mul, div, min, max.
        // Not 0x98, copysign.
        0x8B..=0x97 => Then::Nothing,
        // f64: the same. Not 0xA6, copysign.
        0x99..=0xA5 => Then::Nothing,
        // i32.wrap_i64; i64.extend_i32 signed and not.
        0xA7 | 0xAC | 0xAD => Then::Nothing,
        // A whole number to a float or a double; demote; promote.
        0xB2..=0xBB => Then::Nothing,
        // The bits of a float or a double as a whole number and back: the remainders' only
        // (above); and of a double as a `long`, the engine's text's too (above).
        0xBC..=0xBF => Then::Nothing,
        _ => return None,
    })
}

/// What follows a four-row instruction (after 0xFD) of the list: nothing, a place, or
/// sixteen lanes.
fn wide(op: u64) -> Option<Then> {
    Some(match op {
        // v128.load, v128.store.
        0x00 | 0x0B => Then::Place,
        // v128.const: the four-row writer's 0, 1, 2, 3 beside a loop's counter, whole numbers;
        // the two-lane routines' constants (`lanes.ir`), each a number of its lanes' type.
        0x0C => Then::Constant,
        // i8x16.shuffle: held to whole 32-bit lanes below.
        0x0D => Then::Bytes(16),
        // A lane taken out whole, of i32, i64, f32 and f64: the lane's number follows. The
        // four-row writer takes a whole number's lane only out of whole numbers (a sum's),
        // and a float's as a float, which moves it as a load does; the sine two lanes at a
        // time a long's out of a mask.
        0x1B | 0x1D | 0x1F | 0x21 => Then::Bytes(1),
        // A lane put in whole, of i32, i64, f32 and f64 (vectors written by hand:
        // `WithElement`, and `Vector128.Create` of four numbers; the sine two lanes at a
        // time: a lane the one-lane routine answered).
        0x1C | 0x1E | 0x20 | 0x22 => Then::Bytes(1),
        // f32x4 and f64x2: ceil, floor, trunc, nearest.
        0x67..=0x6A | 0x74 | 0x75 | 0x7A | 0x94 => Then::Nothing,
        // i32x4: the lesser and the greater, signed and not. f32x4 and f64x2: min, max.
        0xB6..=0xB9 | 0xE8 | 0xE9 | 0xF4 | 0xF5 => Then::Nothing,
        // Splats of i32, i64, f32 and f64.
        0x11..=0x14 => Then::Nothing,
        // Compares of i32, f32 and f64 lanes: each gives a mask.
        0x37..=0x4C => Then::Nothing,
        // not, and, andnot, or, xor, bitselect: whole numbers and masks only (above).
        0x4D..=0x52 => Then::Nothing,
        // f32x4.demote_f64x2_zero, f64x2.promote_low_f32x4.
        0x5E | 0x5F => Then::Nothing,
        // i32x4: neg, shl, shr signed and not, add, sub, mul.
        0xA1 | 0xAB..=0xAE | 0xB1 | 0xB5 => Then::Nothing,
        // i32x4: abs, all_true (of whole numbers, or of a compare's mask: above).
        0xA0 | 0xA3 => Then::Nothing,
        // i64x2.extend_low and high of i32x4, signed: a mask of four made a mask of two.
        0xC7 | 0xC8 => Then::Nothing,
        // i64x2: shl, shr signed and not, add, sub, mul, and its compares, signed.
        0xCB..=0xCE | 0xD1 | 0xD5..=0xDB => Then::Nothing,
        // f32x4: abs, neg, sqrt, add, sub, mul, div. f64x2: the same.
        0xE0 | 0xE1 | 0xE3..=0xE7 | 0xEC | 0xED | 0xEF..=0xF3 => Then::Nothing,
        // Saturating float to whole number (0 for a not-a-number), whole number to float,
        // the same from and to f64x2.
        0xF8..=0xFF => Then::Nothing,
        _ => return None,
    })
}

/// A whole number as the code has it: how many bytes it takes.
fn number(code: &[u8]) -> Option<usize> {
    code.iter().position(|byte| byte & 0x80 == 0).map(|at| at + 1)
}

/// Whether every instruction of a function's code is in the list. An error names the
/// first that is not: it is a fault of the engine's, never of a game's.
pub(super) fn held(code: &[u8]) -> Result<(), String> {
    calls(code).map(|_| ())
}

/// [`held`] of every function `written` for `module`, each named by its method (those past
/// the module's own, by "the door") when one is refused.
pub(super) fn every(
    module: &crate::fusion::tree::Module,
    written: &[crate::fusion::wasm::Function],
) -> Result<(), String> {
    for (at, function) in written.iter().enumerate() {
        let name = module.functions.get(at).map_or("the door", |function| function.name.as_str());
        held(&function.code).map_err(|error| format!("{name}: {error}"))?;
    }
    Ok(())
}

/// The same walk as [`held`], giving each call in the code: where its callee's number
/// starts, how many bytes it takes, and the callee (`twins.rs` folds by them).
pub(super) fn calls(code: &[u8]) -> Result<Vec<(usize, usize, u32)>, String> {
    let cut = || "its code ends inside an instruction".to_owned();
    let mut calls = Vec::new();
    let mut at = 0;
    while at < code.len() {
        let op = code[at];
        at += 1;
        // Its number is written out only for one that is refused: a game has a million.
        let (after, then) = match op {
            // Saturating float to whole number: eight of them, 0 for a not-a-number. Then
            // memory.copy and memory.fill of the one memory: its index, or both; and
            // memory.init of a data segment into it: the segment's index, and the memory's.
            0xFC => {
                let sub = *code.get(at).ok_or_else(cut)?;
                at += 1;
                let then = match sub {
                    0..=7 => Some(Then::Nothing),
                    0x08 => Some(Then::Place),
                    0x0A => Some(Then::Bytes(2)),
                    0x0B => Some(Then::Byte),
                    _ => None,
                };
                (Some(u64::from(sub)), then)
            }
            0xFD => {
                let long = number(&code[at..]).ok_or_else(cut)?;
                let sub = code[at..at + long]
                    .iter()
                    .rev()
                    .fold(0_u64, |sub, byte| (sub << 7) | u64::from(byte & 0x7F));
                at += long;
                (Some(sub), wide(sub))
            }
            _ => (None, plain(op)),
        };
        let Some(then) = then else {
            let named = match after {
                Some(sub) => format!("{op:#04X} {sub:#04x}"),
                None => format!("{op:#04x}"),
            };
            return Err(format!(
                "the instruction {named} is not one Fusion writes (fusion/emit/held.rs says which, and why)"
            ));
        };
        at += match then {
            Then::Nothing => 0,
            Then::Byte => 1,
            Then::Number if op == 0x10 => {
                let long = number(code.get(at..).ok_or_else(cut)?).ok_or_else(cut)?;
                let callee =
                    code[at..at + long].iter().rev().fold(0_u32, |n, byte| (n << 7) | u32::from(byte & 0x7F));
                calls.push((at, long, callee));
                long
            }
            Then::Number => number(code.get(at..).ok_or_else(cut)?).ok_or_else(cut)?,
            Then::Place => {
                let first = number(code.get(at..).ok_or_else(cut)?).ok_or_else(cut)?;
                first + number(code.get(at + first..).ok_or_else(cut)?).ok_or_else(cut)?
            }
            Then::Bytes(16) => {
                let lanes = code.get(at..at + 16).ok_or_else(cut)?;
                let whole = lanes.as_chunks::<4>().0.iter().all(|lane| {
                    lane[0] % 4 == 0 && lane.iter().zip(lane[0]..).all(|(byte, want)| *byte == want)
                });
                if !whole {
                    return Err(format!("a shuffle takes a lane apart: {lanes:?}"));
                }
                16
            }
            Then::Bytes(count) => count,
            Then::Constant => 16,
        };
        if at > code.len() {
            return Err(cut());
        }
    }
    Ok(calls)
}

#[cfg(test)]
mod tests {
    use super::held;

    #[test]
    fn an_instruction_outside_the_list_is_refused_and_what_fusion_writes_is_not() {
        // local.get 0; f32.const whose bytes are copysign's own; f32.mul; a load; a
        // saturating conversion; a four-row load, add and store; a shuffle of whole lanes.
        let fine: &[u8] = &[
            0x20, 0x00, 0x43, 0x98, 0xA6, 0xA8, 0xBD, 0x94, 0x2A, 0x02, 0x80, 0x01, 0xFC, 0x00, 0x1A, 0xFD,
            0x00, 0x02, 0x00, 0xFD, 0xE4, 0x01, 0xFD, 0x0B, 0x02, 0x00, 0xFD, 0x0D, 8, 9, 10, 11, 12, 13, 14,
            15, 0, 1, 2, 3, 4, 5, 6, 7,
        ];
        held(fine).unwrap();
        // The arena's copy and fill, and the copy of a text from the data segment.
        held(&[0xFC, 0x0A, 0x00, 0x00, 0xFC, 0x0B, 0x00, 0xFC, 0x08, 0x00, 0x00]).unwrap();
        for (code, why) in [
            (&[0x98_u8][..], "f32.copysign"),
            (&[0xA6], "f64.copysign"),
            (&[0xA8], "i32.trunc_f32_s, which traps"),
            (&[0xB1], "i64.trunc_f64_u, which traps"),
            (&[0xFC, 0x0C, 0x00, 0x00], "data.drop"),
            (&[0xFD, 0x15, 0x00], "i8x16.extract_lane_s"),
            (&[0xFD, 0x18, 0x00], "i16x8.extract_lane_s"),
            (&[0xFD, 0xA4, 0x01], "i32x4.bitmask"),
            (&[0xFD, 0xEA, 0x01], "f32x4.pmin"),
        ] {
            let refused = held(code).expect_err(why);
            assert!(refused.contains("is not one Fusion writes"), "{why}: {refused}");
        }
        // A shuffle that would put half of one float beside half of another.
        let apart = [0xFD, 0x0D, 0, 1, 6, 7, 4, 5, 2, 3, 8, 9, 10, 11, 12, 13, 14, 15];
        assert!(held(&apart).unwrap_err().contains("takes a lane apart"));
        // Code that stops inside an instruction is refused, not read past.
        assert!(held(&[0x43, 0x00]).is_err());
        assert!(held(&[0xFD]).is_err());
    }
}
