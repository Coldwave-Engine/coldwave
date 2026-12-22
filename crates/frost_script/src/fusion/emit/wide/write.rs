//! Write four independent rows, leaving the counter at the scalar remainder.
use super::super::Writer;
use super::shape::{Node, Step, Wider};
use crate::fusion::tree::Scalar;
use crate::fusion::wasm::{uleb, EMPTY, F64, I32, I64, V128};
impl Node {
    /// Whether it reads rows from memory.
    fn reads(&self) -> bool {
        match self {
            Node::Load(_) | Node::Element(_) | Node::Gather(..) => true,
            Node::Counter | Node::Get(..) | Node::Wider(..) => false,
            Node::One(_, of) | Node::Shift(_, of, _) | Node::Narrower(_, of, _) => of.reads(),
            Node::Each(_, of, _) => of.reads(),
            Node::Two(_, left, right) => left.reads() || right.reads(),
            Node::Pick(yes, no, truth) => yes.reads() || no.reads() || truth.reads(),
        }
    }
}

impl Step {
    /// Whether its turn reads rows from memory.
    fn reads(&self) -> bool {
        match self {
            Step::Hold(_, _, node) | Step::Store(_, node) | Step::Put(_, node) => node.reads(),
            Step::Fold(_, _, node, _, _) | Step::Scatter(.., node) => node.reads(),
            Step::Look(_) => true,
            Step::When(_, steps) => steps.iter().any(Step::reads),
            Step::Changed(_) | Step::Turns(..) => false,
        }
    }
}

const SWAPPED: [u8; 16] = [8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7];
impl Writer<'_> {
    fn shuffle(&mut self, lanes: [u8; 16]) {
        self.simd(0x0D);
        self.code.extend_from_slice(&lanes);
    }

    /// Four rows read (or written) at the address on the stack, or as many rows further on
    /// as the vector is ahead of the counter. In a loop whose end was reached before it,
    /// the mark of that: an alignment of one byte (`csharp/covered.rs`).
    fn rows(&mut self, store: bool) {
        self.simd(if store { 0x0B } else { 0x00 });
        self.code.extend_from_slice(&[if self.reached.is_some() { 0x00 } else { 0x02 }]);
        uleb(&mut self.code, u64::from(self.ahead * 4));
    }

    /// The loop goes up from the address in `base`.
    fn up_from(&mut self, base: u32) {
        self.get(base);
        if let Some(bases) = self.reached.as_mut().filter(|bases| !bases.contains(&base)) {
            bases.push(base);
        }
    }

    /// Before a loop that does the rows up to `last` four at a time: one read of the last
    /// byte it touches from each address it goes up from, which stops the step if that is
    /// outside the memory. The sum is made in 64 bits, where it cannot wrap; one that does
    /// not fit an address is read at the first byte past every memory (all ones, one on).
    /// The loop does rows from zero or more, each lower than `last`, so no load or store
    /// of it ends further on.
    pub(in crate::fusion::emit) fn reach(&mut self, i: u32, last: u32, bases: &[u32]) {
        let (bytes, end) = (self.fresh(I64), self.fresh(I64));
        self.get(i);
        self.get(last);
        self.op(0x48);
        self.open(0x04, EMPTY);
        self.get(last);
        self.op(0xAD);
        self.wide(2);
        self.op(0x86);
        self.set(bytes);
        for base in bases {
            self.get(*base);
            self.op(0xAD);
            self.get(bytes);
            self.op(0x7C);
            self.set(end);
            self.get(end);
            self.op(0xA7);
            self.whole(2);
            self.op(0x6B);
            // Nothing when the end fits, all ones when it does not.
            self.get(end);
            self.wide(32);
            self.op(0x88);
            self.op(0x50);
            self.whole(1);
            self.op(0x6B);
            self.op(0x72);
            self.code.extend_from_slice(&[0x2D, 0x00, 0x01, 0x1A]);
        }
        self.close();
    }

    fn wide_address(&mut self, i: u32, part: &str, name: &str) -> Result<(), String> {
        let pointer = self.column(part, name)?.0;
        self.up_from(pointer);
        self.row_on(i);
        Ok(())
    }

    fn element_address(&mut self, i: u32, first: u32) {
        self.up_from(first);
        self.row_on(i);
    }

    /// Leaves a value's vector on the stack: for a pair, its low half or its high half.
    pub(super) fn node(&mut self, i: u32, part: &str, node: &Node, high: bool) -> Result<(), String> {
        match node {
            Node::Load(name) => {
                self.wide_address(i, part, name)?;
                self.rows(false);
            }
            Node::Counter => {
                self.get(i);
                self.simd(0x11);
                self.simd(0x0C);
                for lane in 0..4u32 {
                    self.code.extend_from_slice(&(self.ahead + lane).to_le_bytes());
                }
                self.simd(0xAE);
            }
            Node::Element(first) => {
                self.element_address(i, *first);
                self.rows(false);
            }
            Node::Get(lo, hi) => self.get(if high { *hi } else { *lo }),
            Node::One(op, of) => {
                self.node(i, part, of, high)?;
                self.simd(*op);
            }
            Node::Two(op, left, right) => {
                self.node(i, part, left, high)?;
                self.node(i, part, right, high)?;
                self.simd(*op);
            }
            Node::Shift(op, of, count) => {
                self.node(i, part, of, high)?;
                self.get(*count);
                self.simd(*op);
            }
            Node::Pick(yes, no, truth) => {
                self.node(i, part, yes, high)?;
                self.node(i, part, no, high)?;
                self.node(i, part, truth, high)?;
                self.simd(0x52);
            }
            Node::Wider(Wider::Truth, held) => {
                self.get(*held);
                self.simd(if high { 0xC8 } else { 0xC7 });
            }
            Node::Wider(how, held) => {
                self.get(*held);
                if high {
                    // The instruction reads the low two lanes: bring the high two there.
                    self.get(*held);
                    self.shuffle(SWAPPED);
                }
                self.simd(match how {
                    Wider::Promote => 0x5F,
                    Wider::Signed => 0xFE,
                    _ => 0xFF,
                });
            }
            Node::Narrower(op, of, lanes) => {
                for half in [false, true] {
                    self.node(i, part, of, half)?;
                    if let Some(op) = op {
                        self.simd(*op);
                    }
                }
                self.shuffle(*lanes);
            }
            Node::Gather(pointer, element, rows) => self.gather(i, *pointer, *element, *rows),
            Node::Each(op, of, by) => self.by_lane(i, part, (*op, of, *by), high)?,
        }
        Ok(())
    }

    /// The rows from `i` up to the last whole four before `end`, four at a time. It
    /// leaves `i` at the first row it did not do, for the loop that follows. Where they end
    /// is read once before them ([`Self::reach`]).
    pub(in crate::fusion::emit) fn four(
        &mut self,
        i: u32,
        end: u32,
        part: &str,
        body: &[Step],
    ) -> Result<(), String> {
        let last = self.fresh(I32);
        self.get(i);
        self.get(end);
        self.op(0x48);
        self.open(0x04, EMPTY);
        self.get(i);
        self.get(end);
        self.get(i);
        self.op(0x6B);
        self.whole(-4);
        self.op(0x71);
        self.op(0x6A);
        self.set(last);
        // Cut into chunks the door may run on several threads (`chunks.rs`), where it can be.
        if self.cuts(body) && self.chunked(i, last, part, body)? {
            self.close();
            return Ok(());
        }
        // The loops are written apart: what they go up from is known once they are written.
        let before = std::mem::take(&mut self.code);
        self.reached = self.passes.covered.then(Vec::new);
        self.turned_looked(i, last, part, body)?;
        let turns = std::mem::replace(&mut self.code, before);
        if let Some(bases) = self.reached.take() {
            self.reach(i, last, &bases);
        }
        self.cover_looked(i, last, body);
        self.code.extend(turns);
        self.close();
        Ok(())
    }

    /// The rows from `i` up to `last`, a whole number of fours on, as turns of a loop.
    pub(in crate::fusion::emit) fn turned(
        &mut self,
        i: u32,
        last: u32,
        part: &str,
        body: &[Step],
    ) -> Result<(), String> {
        // A list counts each write to it (its version), which nothing in such a loop reads
        // and which cannot stop it: so the turns count nothing, and the rows they did are
        // added to each list's count once after them, a row a write as the turns would have
        // (whole numbers wrap, so the sum is the same in any order). With no turn done
        // nothing is added, so a list that is none is not read.
        let lists: Vec<u32> = body
            .iter()
            .filter_map(|step| if let Step::Changed(list) = step { Some(*list) } else { None })
            .collect();
        let start = (!lists.is_empty()).then(|| self.fresh(I32));
        if let Some(start) = start {
            self.get(i);
            self.set(start);
        }
        self.turning(i, last, part, body)?;
        if let Some(start) = start {
            self.get(i);
            self.get(start);
            self.op(0x47);
            self.open(0x04, EMPTY);
            for list in lists {
                self.get(list);
                self.get(list);
                self.memory(true, Scalar::I32, 8);
                self.get(i);
                self.get(start);
                self.op(0x6B);
                self.op(0x6A);
                self.memory(false, Scalar::I32, 8);
            }
            self.close();
        }
        Ok(())
    }

    /// The turns of [`Self::turned`].
    fn turning(&mut self, i: u32, last: u32, part: &str, body: &[Step]) -> Result<(), String> {
        // A loop that only writes, where nothing is asked of a store: sixteen rows a turn
        // first, four vectors one after the other as four turns would do them. One that
        // reads too, written so, was slower (the C compiler keeps each vector's loads after
        // the stores before it): one that writes arrays alone has its loads first instead.
        let writes = !body.iter().any(Step::reads);
        let puts = body.iter().all(|step| matches!(step, Step::Put(..) | Step::Changed(_)));
        // And two vectors a turn where a turn only holds values, adds whole numbers up and
        // writes its own rows: the second vector's steps after the first's, each as a
        // turn of its own would do them, so every operation is done on the same numbers
        // in the same order and only the counting between them goes. Not a turn that adds
        // floats up (`Step::Fold`: one row after the other, never two sums), looks rows
        // up, has an `if`'s arm or calls a routine.
        let twice = body
            .iter()
            .all(|step| matches!(step, Step::Hold(..) | Step::Store(..) | Step::Put(..) | Step::Changed(_)));
        let rows = match (self.reached.is_some(), writes || puts, twice && self.reaches()) {
            (true, true, _) => 16,
            (true, false, true) => 8,
            _ => 4,
        };
        if rows > 4 {
            let most = self.fresh(I32);
            self.get(i);
            self.get(last);
            self.get(i);
            self.op(0x6B);
            self.whole(-rows);
            self.op(0x71);
            self.op(0x6A);
            self.set(most);
            match (writes, rows) {
                (true, _) => self.turns(i, most, part, body, 4)?,
                (false, 16) => self.loaded(i, most, part, body)?,
                _ => self.turns(i, most, part, body, 2)?,
            }
        }
        self.turns(i, last, part, body, 1)
    }

    /// Sixteen rows a turn of a loop that writes arrays' elements alone and reads anything:
    /// each step's four vectors worked out first, each into a local of its own, and then
    /// written, step after step. Each row's steps stay in their order. Only the order of
    /// rows within a step changes (a later row read before an earlier one is written), and
    /// no row reads what another wrote: an element is read and written at the counter's
    /// own index alone and two arrays are one allocation or two that never overlap
    /// (`arrays.rs`), so no array is read at another row than the one being written.
    fn loaded(&mut self, i: u32, last: u32, part: &str, body: &[Step]) -> Result<(), String> {
        let turn = self.turn_opened(i, last, 16);
        for step in body {
            let Step::Put(first, node) = step else { continue };
            let values = [(); 4].map(|()| self.fresh(V128));
            for (vector, value) in (0..).zip(values) {
                self.ahead = 4 * vector;
                self.node(i, part, node, false)?;
                self.set(value);
            }
            for (vector, value) in (0..).zip(values) {
                self.ahead = 4 * vector;
                self.element_address(i, *first);
                self.get(value);
                self.rows(true);
            }
        }
        self.ahead = 0;
        self.turn_closed(i, turn);
        Ok(())
    }

    /// A loop of `vectors` times four rows a turn, from `i` while it is below `last`.
    fn turns(&mut self, i: u32, last: u32, part: &str, body: &[Step], vectors: u32) -> Result<(), String> {
        let turn = self.turn_opened(i, last, 4 * vectors);
        for vector in 0..vectors {
            self.ahead = 4 * vector;
            for step in body {
                self.turn_step(i, part, step, turn.out)?;
            }
        }
        self.ahead = 0;
        self.turn_closed(i, turn);
        Ok(())
    }

    /// One step of a turn; `out` is the block the four-row loop leaves by.
    fn turn_step(&mut self, i: u32, part: &str, step: &Step, out: u32) -> Result<(), String> {
        match step {
            Step::Hold(lo, hi, value) => {
                self.node(i, part, value, false)?;
                self.set(*lo);
                if let Some(hi) = hi {
                    self.node(i, part, value, true)?;
                    self.set(*hi);
                }
            }
            Step::Store(name, value) => {
                self.wide_address(i, part, name)?;
                self.node(i, part, value, false)?;
                self.rows(true);
            }
            Step::Put(first, value) => {
                self.element_address(i, *first);
                self.node(i, part, value, false)?;
                self.rows(true);
            }
            // The routine gives a half's two sines and then its two cosines. It is called
            // in one place, the low half and then the high half in a loop of two turns,
            // so the C compiler folds it into this loop and makes its constants once.
            Step::Turns(routine, (xlo, xhi), (slo, shi), (clo, chi)) => {
                let (x, turns) = (self.fresh(V128), self.fresh(I32));
                let given = [(); 4].map(|()| self.fresh(F64));
                self.get(*xlo);
                self.set(x);
                self.whole(2);
                self.set(turns);
                self.open(0x03, EMPTY);
                self.get(x);
                self.with(0x10, *routine);
                for at in given.iter().rev() {
                    self.set(*at);
                }
                // What the low half gave moves down as the high half's comes.
                for (low, high, [first, second]) in
                    [(slo, shi, [given[0], given[1]]), (clo, chi, [given[2], given[3]])]
                {
                    self.get(*high);
                    self.set(*low);
                    self.get(first);
                    self.simd(0x14);
                    self.get(second);
                    self.simd(0x22);
                    self.op(1);
                    self.set(*high);
                }
                self.get(*xhi);
                self.set(x);
                self.get(turns);
                self.whole(1);
                self.op(0x6B);
                self.set(turns);
                self.get(turns);
                self.op(0x0D);
                self.op(0);
                self.close();
            }
            Step::Look(look) => self.look(i, look, out)?,
            // Done where any of the four rows takes the arm: where none does, it writes nothing.
            Step::When((_, lo, hi), steps) => {
                self.get(*lo);
                if lo != hi {
                    self.get(*hi);
                    self.simd(0x50);
                }
                self.simd(0x4D);
                self.simd(0xA3);
                self.op(0x45);
                self.open(0x04, EMPTY);
                for step in steps {
                    self.turn_step(i, part, step, out)?;
                }
                self.close();
            }
            Step::Scatter(at, element, rows, value) => {
                self.scatter(i, part, (*at, *element, *rows), value)?
            }
            // Counted once after the turns ([`Self::turned`]).
            Step::Changed(_) => {}
            // Added one row after the other, in the rows' order, by the one-row
            // instruction: a lane is taken out whole, as a load takes a number.
            Step::Fold(sum, op, value, lo, hi) => {
                self.node(i, part, value, false)?;
                self.set(*lo);
                if let Some(hi) = hi {
                    self.node(i, part, value, true)?;
                    self.set(*hi);
                }
                for row in 0..4u8 {
                    self.get(*sum);
                    match hi {
                        Some(hi) => {
                            self.get(if row < 2 { *lo } else { *hi });
                            self.simd(0x21);
                            self.op(row % 2);
                        }
                        None => {
                            self.get(*lo);
                            self.simd(0x1F);
                            self.op(row);
                        }
                    }
                    self.op(*op);
                    self.set(*sum);
                }
            }
        }
        Ok(())
    }

    /// After the rows done four at a time: each whole-number sum's four lanes added into
    /// its local. They wrap, so the order they are added in is no matter.
    pub(in crate::fusion::emit) fn summed_up(&mut self) -> Result<(), String> {
        for (name, sum) in std::mem::take(&mut self.sums) {
            let local = self.value(&name)?.0;
            self.get(local);
            for lane in 0..4u8 {
                self.get(sum);
                self.simd(0x1B);
                self.op(lane);
                self.op(0x6A);
            }
            self.set(local);
        }
        Ok(())
    }
}
