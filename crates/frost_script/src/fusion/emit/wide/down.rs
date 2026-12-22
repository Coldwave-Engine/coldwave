//! A loop of whole turns counted down, its rows' addresses summed in 64 bits
//! (docs/fusion-native.md, "Against C and Burst": the loop's shape).
//!
//! A four-row loop was `while (i < last) { ..; i += 4; }` with each row's address the
//! column's plus `i * 4`, all in WebAssembly's 32-bit numbers, and the C compiler kept it
//! so: a counter that, for all it knew, wrapped, so every address was built again from it
//! each turn, and the counter compared each turn. Here, in machine code's module, where
//! the loop's end is read before it (`reach` in `write.rs`), the turns are counted once
//! and counted down, and the counter has a twin in 64 bits an address is summed from. The
//! C compiler then walks one pointer a column and tests the count alone.
//!
//! No check goes: `reach` is the bound, read once before the loop as before, and it is
//! what makes the sum sound. It stops the step unless the column's address plus four
//! bytes for each row below `last` ends inside the memory, which is shorter than 4 GiB.
//! The twin is a row from the loop's first (zero or more) to below `last`, so the address
//! plus four times the twin is below that end: the sum in 64 bits has no high half and is
//! the address the 32-bit sum was. `csharp/scaled.rs` hands the C compiler that sum for a
//! covered access, and the oracle's C stops where one ever had a high half.
use super::super::Writer;
use crate::fusion::wasm::{EMPTY, I64};

/// A loop of whole turns, open: the block it leaves by, the loop, how many rows a turn,
/// and, where it is counted down, the twin and the turns left.
pub(in crate::fusion::emit) struct Turn {
    pub(in crate::fusion::emit) out: u32,
    top: u32,
    rows: u32,
    down: Option<(u32, u32)>,
    /// What was walked around it.
    walked: Option<(u32, u32)>,
}

impl Writer<'_> {
    /// Opens a loop from `i` while it is below `last`, `rows` rows a turn, for a body that
    /// writes neither. Counted down (above), the turns are `last - i` rounded up to whole
    /// turns, worked out in 64 bits where nothing wraps: as many as the test `i < last`
    /// would have passed, since `i` goes up by `rows` a turn and nothing else writes it.
    pub(in crate::fusion::emit) fn turn_opened(&mut self, i: u32, last: u32, rows: u32) -> Turn {
        let out = self.open(0x02, EMPTY);
        let down = self.reaches() && self.reached.is_some();
        if !down {
            self.open(0x03, EMPTY);
        }
        let top = self.depth + u32::from(down);
        self.get(i);
        self.get(last);
        self.op(0x4E);
        self.jump(0x0D, out);
        if !down {
            return Turn { out, top, rows, down: None, walked: self.walked };
        }
        let (twin, left) = (self.fresh(I64), self.fresh(I64));
        self.get(i);
        self.op(0xAD);
        self.set(twin);
        self.get(last);
        self.op(0xAC);
        self.get(i);
        self.op(0xAC);
        self.op(0x7D);
        self.wide(i64::from(rows) - 1);
        self.op(0x7C);
        self.wide(i64::from(rows));
        self.op(0x80);
        self.set(left);
        self.open(0x03, EMPTY);
        let walked = self.walked.replace((i, twin));
        Turn { out, top, rows, down: Some((twin, left)), walked }
    }

    /// Ends a turn of [`Self::turn_opened`]'s loop, and the loop.
    pub(in crate::fusion::emit) fn turn_closed(&mut self, i: u32, turn: Turn) {
        self.get(i);
        self.whole(turn.rows as i32);
        self.op(0x6A);
        self.set(i);
        match turn.down {
            None => self.jump(0x0C, turn.top),
            Some((twin, left)) => {
                self.walked = turn.walked;
                self.stepped(twin, left, turn.rows);
                self.jump(0x0D, turn.top);
            }
        }
        self.close();
        self.close();
    }

    /// The twin moved on by a turn's rows and a turn taken off those left: whether any is
    /// left is on the stack.
    pub(in crate::fusion::emit) fn stepped(&mut self, twin: u32, left: u32, rows: u32) {
        self.get(twin);
        self.wide(i64::from(rows));
        self.op(0x7C);
        self.set(twin);
        self.get(left);
        self.wide(1);
        self.op(0x7D);
        self.set(left);
        self.get(left);
        self.wide(0);
        self.op(0x52);
    }

    /// The address of row `i` on from the address on the stack, four bytes a row: in the
    /// turns of a loop counted down, from the counter's twin, the whole sum in 64 bits.
    pub(in crate::fusion::emit) fn row_on(&mut self, i: u32) {
        match self.walked {
            Some((counter, twin)) if counter == i => {
                self.op(0xAD);
                self.get(twin);
                self.wide(2);
                self.op(0x86);
                self.op(0x7C);
                self.op(0xA7);
            }
            _ => {
                self.get(i);
                self.whole(2);
                self.op(0x74);
                self.op(0x6A);
            }
        }
    }

    /// Inside the test of a loop written by hand `k` rows a turn, `i + k <= rows` then
    /// `i += s` (`sure.rs`, `strided`), which has just passed: the turns from here that
    /// the test will pass are counted, in 64 bits, and an inner loop does them counting
    /// down, the counter's twin beside it; then the test as written is asked again, and
    /// fails. Counted are `(rows - k - i) / s + 1`: each of those turns has
    /// `i + k <= rows` as whole numbers, so the test as written would have passed it.
    /// Where that count is not above zero (the test's sum wrapped: never in a loop that
    /// reads a covered row, `strided`) one turn is done and the test asked, as written.
    /// Gives the twin and the turns left, the inner loop open.
    pub(in crate::fusion::emit) fn strides_opened(
        &mut self,
        i: u32,
        rows: u32,
        k: u32,
        s: u32,
    ) -> (u32, u32) {
        let (twin, left) = (self.fresh(I64), self.fresh(I64));
        self.get(i);
        self.op(0xAD);
        self.set(twin);
        self.get(rows);
        self.op(0xAC);
        self.get(i);
        self.op(0xAC);
        self.op(0x7D);
        self.wide(i64::from(k));
        self.op(0x7D);
        self.wide(i64::from(s));
        self.op(0x7F);
        self.wide(1);
        self.op(0x7C);
        self.set(left);
        self.get(left);
        self.wide(1);
        self.get(left);
        self.wide(0);
        self.op(0x55);
        self.op(0x1B);
        self.set(left);
        self.open(0x03, EMPTY);
        (twin, left)
    }
}
