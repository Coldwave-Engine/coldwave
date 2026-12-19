//! A four-row loop's rows cut into chunks of a fixed size, each done by a function of its
//! own, which the door may run on several threads (docs/fusion-native.md, "Threads").
//!
//! Chunk `k` is the rows from `first + k * C` up to `C` further, or to the loop's last
//! whole four, where `C` is `passes::CHUNK_ROWS`. The size is the module's,
//! whatever the number of threads, and every row of such a loop reads and writes only its
//! own row of the columns and arrays found before it (`shape.rs`), so a chunk does the same work on the same numbers on any thread
//! and in any order: the same bits on one thread as on eight. The loop hands its chunks the
//! locals they read in the module's own memory, at [`FRAME`]: the engine's call buffers,
//! which nothing uses while such a loop runs, as it calls nothing. Then it reads where
//! every chunk ends, once, on its own thread, and asks the door (`env.chunks`) to run them;
//! the door calls each through the module's `frost_chunk(which, k)`. A chunk reads where
//! its own rows end again before them, so each function proves its own accesses inside the
//! memory (`csharp/covered.rs`), and it cannot stop: the loop's read before it has already
//! stopped the step if any row would be outside. A local the loop set from a number written
//! in the code is not handed over: the chunk makes it again from the same number.
use super::super::Writer;
use super::shape::Step;
use crate::fusion::tree::{Expr, Scalar};
use crate::fusion::wasm::{sleb, uleb, Function, F32, F64, I32, I64};
use std::collections::HashMap;

/// Where the loop hands its chunks their locals, sixteen bytes each.
const FRAME: u32 = 64;
/// How many locals that has room for: up to the kept struct (`door.rs`).
const SLOTS: usize = ((super::super::door::KEPT as u32 - FRAME) / 16) as usize;
/// How many workers the door may run chunks on at once (`door.c`): each whole-number sum
/// has a place for each, after the locals.
const WORKERS: u32 = 8;

impl Step {
    /// Whether a loop with it in its body is not cut ([`Writer::cuts`]).
    fn uncut(&self) -> bool {
        match self {
            Step::Fold(..) | Step::Changed(_) | Step::Turns(..) | Step::Look(_) => true,
            Step::When(_, steps) => steps.iter().any(Step::uncut),
            _ => false,
        }
    }
}

/// A function's loops cut into chunks.
#[derive(Default)]
pub(in crate::fusion::emit) struct Cutting {
    /// The lines of its four-row loops whose rows were cut.
    pub lines: Vec<u32>,
    /// Each chunk's code, and the locals of the function its loop is in.
    pub chunks: Vec<(Vec<u8>, Vec<u8>)>,
    /// How many chunks the functions before it have.
    pub before: u32,
    /// In a chunk: the locals it reads before it writes them (while `fetching`, as its rows
    /// are written), and every local it met, in order (`code.rs`).
    pub fetching: bool,
    pub fetched: Option<(Vec<u32>, Vec<u32>)>,
    /// The locals the loop being widened set once from numbers written in the code (one
    /// spread over the lanes, or a local named for one), each with the code that leaves
    /// its value: a chunk makes such a local again and is not handed it, so the C compiler
    /// knows in the chunk's function what it knows in the loop's (two that are equal, a
    /// compare of them made once).
    pub made: HashMap<u32, Vec<u8>>,
}

impl Writer<'_> {
    /// Whether a four-row loop with this body may be cut into chunks: not one that adds up
    /// a float (its sum is kept in the rows' order), nor one that marks a list changed
    /// (every row would write the same word). A whole-number sum may be: it wraps, so each
    /// worker's own part of it, added up in any order, is the same. Nor one inside another
    /// loop: it would hand its rows over once for each turn of the loop around it, and the
    /// benchmark's `nested` (768 turns of a loop of 768 rows) took 18% longer so on one
    /// thread, where no chunk is ever handed to another. Nor one that asks musl's sine or
    /// cosine (`musl.rs`): a lane beyond the routine's own reduction goes to the script's
    /// one-row `RemPio2`, which may take from the step's arena, and the arena is the step's
    /// own thread's. Nor one that looks up its rows (`looked.rs`): a turn may leave the rest
    /// to the one-row loop.
    pub(in crate::fusion::emit) fn cuts(&self, body: &[Step]) -> bool {
        self.passes.machine && self.loops.is_empty() && !body.iter().any(Step::uncut)
    }

    /// The code that leaves `expr`'s number with no local read, where it is a number
    /// written in the code or a local this loop's widening named for one ([`Cutting::made`]).
    pub(super) fn again(&mut self, expr: &Expr) -> Result<Option<Vec<u8>>, String> {
        Ok(match expr {
            Expr::Const(..) => {
                let outer = std::mem::take(&mut self.code);
                let made = self.expr(expr);
                let number = std::mem::replace(&mut self.code, outer);
                made?;
                Some(number)
            }
            Expr::Local(name) => self.value(name).ok().and_then(|(at, _)| self.cut.made.get(at).cloned()),
            _ => None,
        })
    }

    /// `expr`'s number on the stack: from the code that makes it, or worked out.
    pub(super) fn number(&mut self, expr: &Expr, written: &Option<Vec<u8>>) -> Result<(), String> {
        match written {
            Some(code) => {
                self.code.extend_from_slice(code);
                Ok(())
            }
            None => self.expr(expr),
        }
    }

    /// The local's type in the loop's function.
    fn kind(&self, local: u32) -> u8 {
        let params = self.params.len();
        match local as usize {
            at if at < params => self.params[at],
            at => self.locals[at - params],
        }
    }

    /// The local's number as a load or a store moves it.
    fn moved(&self, local: u32) -> Scalar {
        match self.kind(local) {
            I32 => Scalar::I32,
            I64 => Scalar::I64,
            F32 => Scalar::F32,
            F64 => Scalar::F64,
            _ => Scalar::I32x4,
        }
    }

    /// The rows from `i` up to `last` (a whole number of fours on), as chunks: the chunk's
    /// function is written, and here the loop that hands them over. False when its chunks
    /// would read more locals than [`FRAME`] has room for: then nothing is written.
    pub(in crate::fusion::emit) fn chunked(
        &mut self,
        i: u32,
        last: u32,
        part: &str,
        body: &[Step],
    ) -> Result<bool, String> {
        let (outer, depth) = (std::mem::take(&mut self.code), self.depth);
        (self.depth, self.cut.fetching, self.cut.fetched) = (0, true, Some((Vec::new(), Vec::new())));
        self.reached = self.passes.covered.then(Vec::new);
        let turned = self.turned(i, last, part, body);
        self.cut.fetching = false;
        let fetched = self.cut.fetched.as_ref().map(|(fetched, _)| fetched.clone()).unwrap_or_default();
        // What the chunk makes again itself is not handed over (`Cutting::made`).
        let (remade, fetched): (Vec<u32>, Vec<u32>) =
            fetched.into_iter().partition(|local| self.cut.made.contains_key(local));
        let (turns, bases) = (std::mem::take(&mut self.code), self.reached.take());
        // Each whole-number sum: its four lanes, a place for each worker after the locals.
        let sums: Vec<u32> = self.sums.iter().map(|(_, sum)| *sum).collect();
        let fits = turned.is_ok() && fetched.len() + sums.len() * WORKERS as usize <= SLOTS;
        let parts = FRAME + 16 * fetched.len() as u32;
        let which = self.cut.before + self.cut.chunks.len() as u32;
        #[cfg(test)]
        let rows = crate::fusion::passes::TEST_CHUNK_ROWS.with(std::cell::Cell::get) as i32;
        #[cfg(not(test))]
        let rows = crate::fusion::passes::CHUNK_ROWS as i32;
        if fits {
            for (slot, local) in fetched.iter().enumerate() {
                self.whole(0);
                let moved = self.moved(*local);
                self.memory(true, moved, FRAME + 16 * slot as u32);
                self.set(*local);
            }
            for local in &remade {
                self.code.extend_from_slice(&self.cut.made[local]);
                self.set(*local);
            }
            // Its rows: from `i + k * C`, to `C` further or to the loop's last.
            self.get(i);
            self.code.extend_from_slice(&[0x20, 0x00]);
            self.whole(rows);
            self.op(0x6C);
            self.op(0x6A);
            self.set(i);
            self.get(i);
            self.whole(rows);
            self.op(0x6A);
            self.get(last);
            self.get(last);
            self.get(i);
            self.op(0x6B);
            self.whole(rows);
            self.op(0x4B);
            self.op(0x1B);
            self.set(last);
            if let Some(bases) = &bases {
                self.reach(i, last, bases);
            }
            self.code.extend(turns);
            // This chunk's part of each sum, added to its worker's (`local 1`): no other
            // chunk adds to that place while this one runs.
            for (at, sum) in sums.iter().enumerate() {
                let place = parts + 16 * WORKERS * at as u32;
                for _ in 0..2 {
                    self.code.extend_from_slice(&[0x20, 0x01]);
                    self.whole(4);
                    self.op(0x74);
                }
                self.memory(true, Scalar::I32x4, place);
                self.get(*sum);
                self.simd(0xAE);
                self.memory(false, Scalar::I32x4, place);
            }
            let chunk = std::mem::take(&mut self.code);
            let met = self.cut.fetched.as_ref().map(|(_, met)| met.clone()).unwrap_or_default();
            let locals = met.iter().map(|local| self.kind(*local)).collect();
            self.cut.chunks.push((chunk, locals));
        }
        (self.code, self.depth, self.cut.fetched) = (outer, depth, None);
        turned?;
        if !fits {
            return Ok(false);
        }
        if let Some(bases) = &bases {
            self.reach(i, last, bases);
        }
        for (slot, local) in fetched.iter().enumerate() {
            self.whole(0);
            self.get(*local);
            let moved = self.moved(*local);
            self.memory(false, moved, FRAME + 16 * slot as u32);
        }
        // Every worker's part of every sum, from nothing.
        if !sums.is_empty() {
            self.whole(parts as i32);
            self.whole(0);
            self.whole((16 * WORKERS * sums.len() as u32) as i32);
            self.code.extend_from_slice(&[0xFC, 0x0B, 0x00]);
        }
        // `env.chunks(which, count)`, the count rounded up; then the rows are done.
        self.whole(which as i32);
        self.get(last);
        self.get(i);
        self.op(0x6B);
        self.whole(rows - 1);
        self.op(0x6A);
        self.whole(rows);
        self.op(0x6E);
        self.with(0x10, self.base.saturating_sub(1));
        self.get(last);
        self.set(i);
        // And each sum is what the workers' parts add up to (they wrap: any order is one).
        for (at, sum) in sums.iter().enumerate() {
            self.get(*sum);
            for worker in 0..WORKERS {
                self.whole(0);
                self.memory(true, Scalar::I32x4, parts + 16 * (WORKERS * at as u32 + worker));
                self.simd(0xAE);
            }
            self.set(*sum);
        }
        Ok(true)
    }
}

/// The chunks of rows after every other function, each with the locals of the function its
/// loop is in, and what the door calls each by.
pub(in crate::fusion::emit) fn appended(
    written: &mut Vec<Function>,
    chunks: Vec<(Vec<u8>, Vec<u8>)>,
    base: u32,
) {
    let (count, first) = (chunks.len() as u32, written.len() as u32 + base);
    if count > 0 {
        written.extend(chunks.into_iter().map(|(code, locals)| Function {
            params: vec![I32, I32],
            results: Vec::new(),
            locals,
            code,
            export: None,
        }));
        written.push(dispatch(first, count));
    }
}

/// `frost_chunk(which, k, worker)`: the door's way to chunk `k` of the `which`-th loop cut
/// so, of `count` from the function `first` on, run by `worker` (0 to 7).
fn dispatch(first: u32, count: u32) -> Function {
    let mut code = Vec::new();
    for which in 0..count {
        code.extend_from_slice(&[0x20, 0x00, 0x41]);
        sleb(&mut code, i64::from(which));
        code.extend_from_slice(&[0x46, 0x04, 0x40, 0x20, 0x01, 0x20, 0x02, 0x10]);
        uleb(&mut code, u64::from(first + which));
        code.extend_from_slice(&[0x0F, 0x0B]);
    }
    Function {
        params: vec![I32, I32, I32],
        results: Vec::new(),
        locals: Vec::new(),
        code,
        export: Some("frost_chunk".to_owned()),
    }
}
