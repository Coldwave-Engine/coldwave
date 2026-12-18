//! Instructions and locals of one function.
use super::*;
impl<'a> Writer<'a> {
    pub(super) fn fresh(&mut self, kind: u8) -> u32 {
        self.locals.push(kind);
        (self.params.len() + self.locals.len() - 1) as u32
    }

    pub(super) fn op(&mut self, byte: u8) {
        self.code.push(byte);
    }

    pub(super) fn with(&mut self, byte: u8, operand: u32) {
        self.code.push(byte);
        uleb(&mut self.code, u64::from(operand));
    }

    pub(super) fn get(&mut self, local: u32) {
        let at = self.met(local, true);
        self.with(0x20, at);
    }

    pub(super) fn set(&mut self, local: u32) {
        let at = self.met(local, false);
        self.with(0x21, at);
    }

    /// The local's place in the function being written. In a chunk of rows
    /// (`wide/chunks.rs`) that is the chunk's own: its two parameters, then each local of
    /// the loop's function in the order the chunk first meets it, so the chunk has only the
    /// locals it uses; and one it reads before it has written it is one its loop hands it.
    fn met(&mut self, local: u32, read: bool) -> u32 {
        let fetching = self.cut.fetching;
        let Some((fetched, met)) = &mut self.cut.fetched else { return local };
        let at = met.iter().position(|one| *one == local).unwrap_or_else(|| {
            if read && fetching {
                fetched.push(local);
            }
            met.push(local);
            met.len() - 1
        });
        at as u32 + 2
    }

    pub(super) fn whole(&mut self, value: i32) {
        self.code.push(0x41);
        sleb(&mut self.code, i64::from(value));
    }

    /// A 64-bit constant.
    pub(super) fn wide(&mut self, value: i64) {
        self.code.push(0x42);
        sleb(&mut self.code, value);
    }

    pub(super) fn simd(&mut self, code: u32) {
        self.code.push(0xFD);
        uleb(&mut self.code, u64::from(code));
    }

    pub(super) fn open(&mut self, byte: u8, gives: u8) -> u32 {
        self.code.extend_from_slice(&[byte, gives]);
        self.depth += 1;
        self.depth
    }

    pub(super) fn close(&mut self) {
        self.code.push(0x0B);
        self.depth -= 1;
    }

    /// A jump out of (a block) or back to (a loop) the construct opened at `to`.
    pub(super) fn jump(&mut self, byte: u8, to: u32) {
        let label = self.depth - to;
        self.with(byte, label);
    }

    pub(super) fn memory(&mut self, load: bool, of: Scalar, offset: u32) {
        self.access(load, of, offset, false);
    }

    /// A load or a store; if `covered`, marked so by an alignment of one byte
    /// (`csharp/covered.rs`): a checked access has already ended at or beyond its end.
    pub(super) fn access(&mut self, load: bool, of: Scalar, offset: u32, covered: bool) {
        if of.lane().is_some() {
            // `v128.load` and `v128.store`, said to be as aligned as a lane: four lanes are
            // read from a column's or an array's elements as well as from a value's place.
            self.simd(if load { 0x00 } else { 0x0B });
            uleb(&mut self.code, if covered { 0 } else { 2 });
            uleb(&mut self.code, u64::from(offset));
            return;
        }
        let byte = match (load, of) {
            (true, Scalar::I32 | Scalar::U32) => 0x28,
            (true, Scalar::F32) => 0x2A,
            (true, Scalar::F64) => 0x2B,
            (true, Scalar::Bool) => 0x2D,
            (true, Scalar::Char) => 0x2F,
            (false, Scalar::Char) => 0x3B,
            (true, Scalar::I64 | Scalar::U64) => 0x29,
            (false, Scalar::I64 | Scalar::U64) => 0x37,
            (false, Scalar::I32 | Scalar::U32) => 0x36,
            (false, Scalar::F32) => 0x38,
            (false, Scalar::F64) => 0x39,
            (false, Scalar::Bool) => 0x3A,
            (_, vectors!()) => unreachable!("a vector is written above"),
        };
        self.code.push(byte);
        uleb(&mut self.code, if covered { 0 } else { u64::from(shift(of)) });
        uleb(&mut self.code, u64::from(offset));
    }

    /// Takes the numbers of a value off the stack into new locals, and says the first.
    pub(super) fn park(&mut self, of: &Type) -> Result<u32, String> {
        let all = leaves(self.module, of)?;
        let first = (self.params.len() + self.locals.len()) as u32;
        for (_, scalar) in &all {
            self.fresh(kind(*scalar));
        }
        for at in (0..all.len() as u32).rev() {
            self.set(first + at);
        }
        Ok(first)
    }
}
