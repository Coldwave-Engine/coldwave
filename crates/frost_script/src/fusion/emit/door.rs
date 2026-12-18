//! The door of a game's module: the three functions a player with no .NET in it calls,
//! whatever the game's scripts are. They have the shape of what the .NET host is asked,
//! so the world sees the same from both.
//!
//! ```text
//! frost_count() -> i32            how many scripts the module holds
//! frost_fresh(script, state) -> i32 a script's kept numbers as they are before any step
//! frost_step(loan) -> i32         one step of one script; 1 when there is no such script
//! ```
//!
//! A script's `OnScene` is a step of the script `3 * count + 2 + at` and its `OnRestore` of
//! `4 * count + 2 + at`, of no columns and no dt: what it keeps goes in and comes back as for
//! its step, and `OnScene` asks the engine for the scene's name (the walk writes it so).
//!
//! A loan is six words of the player's memory: which script; where the address of each
//! part's columns is (an address for each field, in the part's own order, and after them
//! three lists of the world's own: the slot of the thing at each row, the row of each
//! slot, and how many times each slot was used up); where each part's two counts are (its
//! rows, and how long its list by slot is); where the script's kept numbers are (a
//! `double` each); dt; and how many slots the world has. It is what the .NET host hands
//! `Coldwave.Entry`, number for number.
//!
//! A script's `Step` wants its kept struct as it lays it out itself, so the door writes
//! the numbers into one below the player's own memory, calls, and writes them back. A
//! `Thing` is kept as one number, the one a Luau script has for it (how many times its slot
//! was used, times 2 to the 32, and the slot; no thing is -1), and is two whole numbers in
//! the struct. A step that stops never gets to writing them back: what the world keeps is
//! from before it.

use std::collections::HashMap;

pub use super::keeps::{kept_fields, Kept};
use super::{kind, leaves, shift};
use crate::fusion::tree::{vectors, Function, Module, Param, Scalar};
use crate::fusion::wasm::{self, sleb, uleb, F32, F64, I32, I64};

/// Where a script's kept struct is while its step runs: in the module's own 64 KiB.
pub(super) const KEPT: i64 = 1024;
/// The step's locals for a kept number on its way to being a thing: as it crossed, and whole.
const NUMBER: u8 = 4;
const WHOLE: u8 = 5;

/// One script of the game: its step, and for each columns parameter of it which of the
/// parts it is lent this is and where each field's column is in that part.
pub struct Script {
    pub step: String,
    /// Its other ways in, when it has them: its `OnScene`, and its `OnRestore`.
    pub ways: [Option<String>; 2],
    pub lent: HashMap<String, (u32, HashMap<String, u32>)>,
}

struct Code(Vec<u8>);

impl Code {
    fn op(&mut self, op: u8) -> &mut Self {
        self.0.push(op);
        self
    }
    fn get(&mut self, local: u32) -> &mut Self {
        self.0.push(0x20);
        uleb(&mut self.0, u64::from(local));
        self
    }
    fn double(&mut self, value: f64) -> &mut Self {
        self.0.push(0x44);
        self.0.extend_from_slice(&value.to_le_bytes());
        self
    }
    fn whole(&mut self, value: i64) -> &mut Self {
        self.0.push(0x41);
        sleb(&mut self.0, value);
        self
    }
    /// A load or a store: the instruction, how its place is aligned, how far on it is.
    fn memory(&mut self, op: u8, align: u32, offset: u32) -> &mut Self {
        self.0.push(op);
        uleb(&mut self.0, u64::from(align));
        uleb(&mut self.0, u64::from(offset));
        self
    }
    /// If the first parameter (or the word it points at) is `script`: opens the `if`.
    fn is(&mut self, script: usize, pointed: bool) -> &mut Self {
        self.get(0);
        if pointed {
            self.memory(0x28, 2, 0);
        }
        self.whole(script as i64).op(0x46).op(0x04).op(wasm::EMPTY)
    }
    fn done(&mut self) -> &mut Self {
        self.whole(0).op(0x0F).op(0x0B)
    }
}

fn function<'a>(module: &'a Module, name: &str) -> Result<&'a Function, String> {
    module.functions.iter().find(|f| f.name == name).ok_or_else(|| format!("no method is called `{name}`"))
}

fn keeps(module: &Module, function: &Function) -> Result<Vec<Kept>, String> {
    let Some(of) = function.params.iter().find_map(|param| match param {
        Param::State(_, of) => Some(of),
        _ => None,
    }) else {
        return Ok(Vec::new());
    };
    Ok(kept_fields(module, of)?.into_iter().map(|(_, kept)| kept).collect())
}

/// The three lists after a part's own fields, by the name the columns have for each.
pub const LISTS: [&str; 3] = ["SlotOfRow", "RowOfSlot", "UsesOfSlot"];

/// `frost_count`, `frost_fresh` and `frost_step` for these scripts, to go after the module's
/// own functions. When the scripts take from the step's arena, a step begins with it empty,
/// where the loan's words 8 and 9 say it is.
pub fn door(
    module: &Module,
    index: &HashMap<String, usize>,
    scripts: &[Script],
    arena: bool,
    base: u32,
    statics: Option<(u32, u32, Option<u32>)>,
    fields: (u32, bool),
) -> Result<Vec<wasm::Function>, String> {
    // The count as a whole number of any size: written as one byte, it was one up to 63,
    // and a game of more scripts was refused and went to .NET.
    let mut counted = Code(Vec::new());
    counted.whole(scripts.len() as i64);
    let count = wasm::Function {
        params: Vec::new(),
        results: vec![I32],
        locals: Vec::new(),
        code: counted.0,
        export: Some("frost_count".to_owned()),
    };

    let mut fresh = Code(Vec::new());
    let mut one = Code(Vec::new());
    // A module that asks the engine keeps the ring its sets are written down in.
    if base > 0 {
        super::written::lent(&mut one.0);
    }
    if arena {
        super::heap::lent(&mut one.0);
    }
    // A module with static fields: where its area is, and its classes begun before any
    // step. A step of the script after the last is that alone, and answers 1.
    if let Some((_, starter, _)) = statics {
        super::statics::lent(&mut one.0, starter);
    }
    // And what collects its persistent heap, when it has one (`statics.rs`).
    let collector = statics.and_then(|(_, _, collector)| collector);
    // The loan's words, read once: the kept numbers, the columns, the rows.
    for (local, offset) in [(1u32, 12u32), (2, 4), (3, 8)] {
        one.get(0).memory(0x28, 2, offset).op(0x21);
        uleb(&mut one.0, u64::from(local));
    }
    // The static fields by value, for the world to keep (`fusion/kept.rs`). A step of the
    // script `count + 1 + at` hands out those of script `at`: the loan's words 1 and 2 are
    // then where the numbers are (in the room past the area) and how many. A step of the
    // script `2 * count + 1` empties the statics area, for the fields to be put back; and
    // one of the script `2 * count + 2 + at` takes those of script `at` back from the
    // numbers the loan's words 1 and 2 say, which the player puts at the room's top (what
    // it makes on the way is below them). Each answers 0.
    let many = scripts.len();
    if module.saves.iter().any(Option::is_some) {
        // Whether the area wants to be larger, the fields, and the heap's limit after them
        // (0: collected before the next step); not how large the area is, which is the
        // player's word.
        let (bytes, heap) = fields;
        let bytes = bytes + if heap { super::statics::LIMIT_BYTES } else { 0 };
        let grow = super::statics::GROW;
        one.is(2 * many + 1, true);
        one.op(0x23).op(super::statics::BASE as u8).whole(i64::from(grow)).op(0x6A).whole(0);
        one.whole(i64::from(bytes) - i64::from(grow));
        one.op(0xFC).op(0x0B).op(0x00);
        if heap {
            one.op(0x23).op(super::statics::BASE as u8).op(0x23).op(super::statics::BASE as u8);
            one.whole(i64::from(bytes)).op(0x6A).memory(0x36, 2, 4);
        }
        one.done();
    }
    for (at, saves) in module.saves.iter().enumerate() {
        let Some((keep, back)) = saves else { continue };
        let called = |name: &String| -> Result<u64, String> {
            let at = index.get(name).ok_or_else(|| format!("no method is called `{name}`"))?;
            Ok(*at as u64 + u64::from(base))
        };
        one.is(many + 1 + at, true);
        super::statics::room(&mut one.0, None);
        one.op(0x10);
        uleb(&mut one.0, called(keep)?);
        // The list's array, past its length, and the list's count.
        one.op(0x21).op(1);
        one.get(0)
            .get(1)
            .memory(0x28, 2, 4)
            .whole(i64::from(super::heap::ELEMENTS))
            .op(0x6A)
            .memory(0x36, 2, 4);
        one.get(0).get(1).memory(0x28, 2, 0).memory(0x36, 2, 8);
        one.done();
        one.is(2 * many + 2 + at, true);
        super::statics::room(&mut one.0, Some(2));
        one.get(2).get(3).op(0x10);
        uleb(&mut one.0, called(back)?);
        one.done();
    }
    for (at, script) in scripts.iter().enumerate() {
        let step = function(module, &script.step)?;
        let kept = keeps(module, step)?;

        // Before any step a script keeps nothing but zeros: the walk refuses a struct that
        // would start at anything else.
        fresh.is(at, false);
        for (number, kept) in kept.iter().enumerate() {
            // Zeros, and no thing: -1.
            fresh.get(1).double(if matches!(kept, Kept::Thing(_)) { -1.0 } else { 0.0 }).memory(
                0x39,
                3,
                number as u32 * 8,
            );
        }
        fresh.done();

        let mut ways = vec![(at, step)];
        for (by, name) in (3..).zip(&script.ways).filter_map(|(by, name)| Some((by, name.as_ref()?))) {
            ways.push((by * many + 2 + at, function(module, name)?));
        }
        for (way, function) in ways {
            let kept = keeps(module, function)?;
            one.is(way, true);
            if let Some(collector) = collector {
                // Before a step, with nothing running and the arena empty, the persistent
                // heap is collected if more than half of it is used (`statics.rs`); what that
                // copied through the room is the heap's after it, and the arena lent again.
                super::statics::room(&mut one.0, None);
                one.op(0x10);
                uleb(&mut one.0, u64::from(collector));
                super::heap::lent(&mut one.0);
            }
            for (number, kept) in kept.iter().enumerate() {
                let number = number as u32 * 8;
                match kept {
                    Kept::List(_) => {}
                    Kept::Number(offset, scalar) => {
                        one.whole(KEPT).get(1).memory(0x2B, 3, number);
                        match scalar {
                            Scalar::I32 => one.op(0xFC).op(0x02),
                            Scalar::U32 => one.op(0xFC).op(0x03),
                            Scalar::F32 => one.op(0xB6),
                            Scalar::F64 => &mut one,
                            Scalar::Bool => one.double(0.0).op(0x62),
                            // Not met: `game.rs` refuses a script that keeps a `long`, which
                            // a `double` cannot carry whole.
                            Scalar::I64 => one.op(0xFC).op(0x06),
                            Scalar::U64 => one.op(0xFC).op(0x07),
                            // Not met: `game.rs` refuses a script that keeps a `char` or a vector.
                            Scalar::Char | vectors!() => one.op(0xFC).op(0x03),
                        };
                        let store = match scalar {
                            Scalar::Bool => 0x3A,
                            Scalar::I32 | Scalar::U32 => 0x36,
                            Scalar::Char | vectors!() => 0x3B,
                            Scalar::F32 => 0x38,
                            Scalar::F64 => 0x39,
                            Scalar::I64 | Scalar::U64 => 0x37,
                        };
                        one.memory(store, shift(*scalar), *offset);
                    }
                    Kept::Thing(offset) => {
                        // Below zero is no thing: a place of 0. Else the low half and one more
                        // is the place, the high half the uses.
                        one.get(1).memory(0x2B, 3, number).op(0x22).op(NUMBER).double(0.0).op(0x63);
                        one.op(0x04).op(wasm::EMPTY);
                        one.whole(KEPT).whole(0).memory(0x36, 2, *offset).whole(KEPT).whole(0).memory(
                            0x36,
                            2,
                            offset + 4,
                        );
                        one.op(0x05);
                        one.get(u32::from(NUMBER)).op(0xFC).op(0x07).op(0x21).op(WHOLE);
                        one.whole(KEPT)
                            .get(u32::from(WHOLE))
                            .op(0xA7)
                            .whole(1)
                            .op(0x6A)
                            .memory(0x36, 2, *offset);
                        one.whole(KEPT).get(u32::from(WHOLE)).op(0x42).op(32).op(0x88).op(0xA7).memory(
                            0x36,
                            2,
                            offset + 4,
                        );
                        one.op(0x0B);
                    }
                }
            }
            for param in &function.params {
                match param {
                    Param::Value(name, of) => {
                        if leaves(module, of)?.iter().map(|(_, scalar)| kind(*scalar)).collect::<Vec<_>>()
                            != [F32]
                        {
                            return Err(format!(
                                "`{}`: a step is given dt, a `float`, and `{name}` is something else",
                                function.name
                            ));
                        }
                        one.get(0).memory(0x2A, 2, 16);
                    }
                    Param::State(..) => {
                        one.whole(KEPT);
                    }
                    Param::Columns(name, fields) => {
                        let (part, places) = script.lent.get(name).ok_or_else(|| {
                            format!("`{}`: nothing says which part `{name}` is", function.name)
                        })?;
                        for column in fields {
                            let place = places.get(&column.name).ok_or_else(|| {
                                format!(
                                    "`{}`: the part `{name}` stands for has no `{}`",
                                    function.name, column.name
                                )
                            })?;
                            one.get(2).memory(0x28, 2, part * 4).memory(0x28, 2, place * 4);
                            if column.own && column.name == LISTS[1] {
                                // How long the part's list by slot is: the second of its two counts.
                                one.get(3).memory(0x28, 2, part * 8 + 4);
                            } else if column.own {
                                // How many slots the world has: the loan's last word.
                                one.get(0).memory(0x28, 2, 20);
                            }
                        }
                        one.get(3).memory(0x28, 2, part * 8);
                    }
                }
            }
            one.op(0x10);
            uleb(&mut one.0, index[&function.name] as u64 + u64::from(base));
            for (number, kept) in kept.iter().enumerate() {
                let number = number as u32 * 8;
                if matches!(kept, Kept::List(_)) {
                    continue;
                }
                one.get(1);
                match kept {
                    Kept::List(_) => unreachable!(),
                    Kept::Number(offset, scalar) => {
                        let load = match scalar {
                            Scalar::Bool => 0x2D,
                            Scalar::I32 | Scalar::U32 => 0x28,
                            Scalar::Char | vectors!() => 0x2F,
                            Scalar::F32 => 0x2A,
                            Scalar::F64 => 0x2B,
                            Scalar::I64 | Scalar::U64 => 0x29,
                        };
                        one.whole(KEPT).memory(load, shift(*scalar), *offset);
                        match scalar {
                            Scalar::I32 => one.op(0xB7),
                            Scalar::U32 | Scalar::Bool | Scalar::Char | vectors!() => one.op(0xB8),
                            Scalar::F32 => one.op(0xBB),
                            Scalar::F64 => &mut one,
                            Scalar::I64 => one.op(0xB9),
                            Scalar::U64 => one.op(0xBA),
                        };
                    }
                    Kept::Thing(offset) => {
                        one.whole(KEPT).memory(0x28, 2, *offset).op(0x45).op(0x04).op(F64);
                        one.double(-1.0).op(0x05);
                        if base > 0 {
                            // A module that asks the engine may keep a thing its step made
                            // (`World.Spawn`), which is in the world only when the step has
                            // returned: a place below zero, kept as the place less one (-2 for
                            // the first made), which the host turns into the thing it became,
                            // as it does for a script .NET runs (`Keeping::arrived`).
                            one.whole(KEPT).memory(0x28, 2, *offset).whole(0).op(0x48).op(0x04).op(F64);
                            one.whole(KEPT).memory(0x28, 2, *offset).op(0xB7).double(1.0).op(0xA1).op(0x05);
                        }
                        one.whole(KEPT).memory(0x28, 2, offset + 4).op(0xAD).op(0x42).op(32).op(0x86);
                        one.whole(KEPT).memory(0x28, 2, *offset).whole(1).op(0x6B).op(0xAD).op(0x84).op(0xBA);
                        if base > 0 {
                            one.op(0x0B);
                        }
                        one.op(0x0B);
                    }
                }
                one.memory(0x39, 3, number);
            }
            one.done();
        }
    }
    fresh.whole(1);
    one.whole(1);
    Ok(vec![
        count,
        wasm::Function {
            params: vec![I32, I32],
            results: vec![I32],
            locals: Vec::new(),
            code: fresh.0,
            export: Some("frost_fresh".to_owned()),
        },
        wasm::Function {
            params: vec![I32],
            results: vec![I32],
            locals: vec![I32, I32, I32, F64, I64],
            code: one.0,
            export: Some("frost_step".to_owned()),
        },
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signatures_and_all_six_loan_words() {
        let source="(fn step entry (params (value dt f32) (columns p (X f32) (RowOfSlot i32 own) (UsesOfSlot i32 own))) (returns))";
        let module = crate::fusion::read::read(&crate::fusion::text::parse(source).unwrap()).unwrap();
        let scripts = vec![Script {
            step: "step".into(),
            ways: [None, None],
            lent: HashMap::from([(
                "p".into(),
                (0, HashMap::from([("X".into(), 0), ("RowOfSlot".into(), 1), ("UsesOfSlot".into(), 2)])),
            )]),
        }];
        let functions =
            door(&module, &HashMap::from([("step".into(), 0)]), &scripts, false, 0, None, (0, false))
                .unwrap();
        assert_eq!(
            functions
                .iter()
                .map(|f| (f.export.as_deref().unwrap(), f.params.clone(), f.results.clone()))
                .collect::<Vec<_>>(),
            [
                ("frost_count", vec![], vec![I32]),
                ("frost_fresh", vec![I32, I32], vec![I32]),
                ("frost_step", vec![I32], vec![I32])
            ]
        );
        // Each of the six words is read from parameter 0 with the declared offset.
        for (offset, op) in [(0, 0x28), (4, 0x28), (8, 0x28), (12, 0x28), (16, 0x2a), (20, 0x28)] {
            assert!(
                functions[2].code.windows(5).any(|bytes| bytes == [0x20, 0, op, 2, offset]),
                "loan word {offset}"
            );
        }
        assert_eq!(functions[0].code, [0x41, 1]);
        assert_eq!(functions[1].code, [0x20, 0, 0x41, 0, 0x46, 4, 0x40, 0x41, 0, 0x0f, 0x0b, 0x41, 1]);
    }
    #[test]
    fn every_door_refusal_is_a_sentence() {
        let module =
            |source: &str| crate::fusion::read::read(&crate::fusion::text::parse(source).unwrap()).unwrap();
        let script = |step: &str| Script { step: step.to_owned(), ways: [None, None], lent: HashMap::new() };
        let index = HashMap::from([("step".to_owned(), 0)]);
        let empty = module("");
        // The count at the edges of one and two bytes of its number, and past them.
        let stepping = module("(fn step entry (params (value dt f32)) (returns))");
        for many in [63, 64, 65, 127, 128, 129, 300, 8_192, 8_193] {
            let scripts = (0..many).map(|_| script("step")).collect::<Vec<_>>();
            let made = door(&stepping, &index, &scripts, false, 0, None, (0, false)).unwrap();
            let mut said = vec![0x41];
            crate::fusion::wasm::sleb(&mut said, many as i64);
            assert_eq!(made[0].code, said, "{many} scripts");
        }
        assert_eq!(
            door(&empty, &index, &[script("missing")], false, 0, None, (0, false)).err().unwrap(),
            "no method is called `missing`"
        );
        for (source, sentence) in [
            ("(fn step entry (params (value dt f64)) (returns))", "`step`: a step is given dt, a `float`, and `dt` is something else"),
            ("(fn step entry (params (columns b)) (returns))", "`step`: nothing says which part `b` is"),
            ("(struct Pair (A i64)) (struct Game (P Pair)) (fn step entry (params (state g Game)) (returns))", "what a script keeps is numbers, truths, things, lists of numbers and structs of numbers, and `P` of `Game` is something else"),
        ] {
            assert_eq!(door(&module(source), &index, &[script("step")], false, 0, None, (0, false)).err().unwrap(), sentence);
        }
        let mut s = script("step");
        s.lent.insert("b".to_owned(), (0, HashMap::new()));
        assert_eq!(
            door(
                &module("(fn step entry (params (columns b (X f32))) (returns))"),
                &index,
                &[s],
                false,
                0,
                None,
                (0, false)
            )
            .err()
            .unwrap(),
            "`step`: the part `b` stands for has no `X`"
        );
    }
}
