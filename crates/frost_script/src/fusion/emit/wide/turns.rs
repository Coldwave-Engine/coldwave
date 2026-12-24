//! How many vectors a turn of a loop of four rows at a time does, and into which sums: several
//! where the machine code's module gains by it (docs/fusion-native.md, "Sums side by side").
use super::super::Writer;
use super::shape::Step;
use crate::fusion::wasm::{I32, V128};

impl Writer<'_> {
    /// The turns of [`Self::turned`].
    pub(super) fn turning(&mut self, i: u32, last: u32, part: &str, body: &[Step]) -> Result<(), String> {
        // A loop that only writes, where nothing is asked of a store: sixteen rows a turn
        // first, four vectors one after the other as four turns would do them. So does one
        // that writes arrays alone and reads, its loads first ([`Self::together`]).
        let writes = !body.iter().any(Step::reads);
        let puts = body.iter().all(|step| matches!(step, Step::Put(..) | Step::Changed(_)));
        // And several vectors a turn where a turn only holds values, adds whole numbers up and
        // writes its own rows: each vector's steps after those of the one before, as turns of
        // their own would do them, so every operation is done on the same numbers and only
        // the counting between them goes. Not a turn that adds floats up (`Step::Fold`: one
        // row after the other, never two sums), looks rows up, has an `if`'s arm or calls a
        // routine.
        let several = body
            .iter()
            .all(|step| matches!(step, Step::Hold(..) | Step::Store(..) | Step::Put(..) | Step::Changed(_)));
        // Eight where it writes nothing: the C compiler then loads two of a column at once.
        // Two where it writes: more cost more, each column's pointer is then stepped apart.
        let holds = body.iter().all(|step| matches!(step, Step::Hold(..)));
        let vectors: u32 = match self.reached.is_some() {
            true if writes || puts => 4,
            true if several && self.reaches() => {
                if holds {
                    8
                } else {
                    2
                }
            }
            _ => 1,
        };
        if vectors > 1 {
            let most = self.fresh(I32);
            self.get(i);
            self.get(last);
            self.get(i);
            self.op(0x6B);
            self.whole(-4 * vectors.cast_signed());
            self.op(0x71);
            self.op(0x6A);
            self.set(most);
            self.turns(i, most, part, body, vectors)?;
        }
        self.turns(i, last, part, body, 1)
    }

    /// A loop of `vectors` times four rows a turn, from `i` while it is below `last`. In
    /// machine code's module every other vector of a turn has a sum of its own:
    /// added into one, each waits for the one before it. Whole numbers wrap, so the sums
    /// added up after the loop are the one sum.
    pub(super) fn turns(
        &mut self,
        i: u32,
        last: u32,
        part: &str,
        body: &[Step],
        vectors: u32,
    ) -> Result<(), String> {
        let (mut own, mut sums) = (vec![Vec::new(); vectors as usize], Vec::new());
        if self.reaches() && self.reached.is_some() && vectors > 1 {
            for sum in self.sums.iter().map(|(_, sum)| *sum).collect::<Vec<_>>() {
                let other = self.fresh(V128);
                self.whole(0);
                self.simd(0x11);
                self.set(other);
                own.iter_mut().skip(1).step_by(2).for_each(|own| own.push((sum, other)));
                sums.push((sum, other));
            }
        }
        // A turn that reads and writes does each step's vectors together.
        let together = vectors > 1
            && body.iter().any(Step::reads)
            && body.iter().any(|step| matches!(step, Step::Store(..) | Step::Put(..)));
        if together {
            for step in body {
                let Step::Hold(lo, hi, _) = step else { continue };
                for held in [Some(*lo), *hi].into_iter().flatten() {
                    if sums.iter().all(|(sum, _)| *sum != held) {
                        own.iter_mut().skip(1).for_each(|own| own.push((held, self.fresh(V128))));
                    }
                }
            }
        }
        let turn = self.turn_opened(i, last, 4 * vectors);
        if together {
            for step in body {
                self.together(i, part, step, &own, turn.out)?;
            }
        } else {
            for (ahead, own) in (0..).step_by(4).zip(&own) {
                (self.ahead, self.apart) = (ahead, own.clone());
                for step in body {
                    self.turn_step(i, part, step, turn.out)?;
                }
            }
        }
        self.ahead = 0;
        self.apart.clear();
        self.turn_closed(i, turn);
        for (sum, other) in sums {
            self.get(sum);
            self.get(other);
            self.simd(0xAE);
            self.set(sum);
        }
        Ok(())
    }

    /// One step of a turn of several vectors, each vector with its `own` locals: what is
    /// written is worked out for every vector first, and then written, so the C compiler
    /// loads and stores two vectors at once. Each row's steps stay in their order. Only the
    /// order of rows within a step changes (a later row read before an earlier one is
    /// written), and no row reads what another wrote: a column's row, or an array's
    /// element, is read and written at the counter's own index alone, and two columns, or two
    /// arrays, are one place or two that never overlap (`arrays.rs`).
    fn together(
        &mut self,
        i: u32,
        part: &str,
        step: &Step,
        own: &[Vec<(u32, u32)>],
        out: u32,
    ) -> Result<(), String> {
        let (Step::Store(_, node) | Step::Put(_, node)) = step else {
            for (ahead, own) in (0..).step_by(4).zip(own) {
                (self.ahead, self.apart) = (ahead, own.clone());
                self.turn_step(i, part, step, out)?;
            }
            return Ok(());
        };
        let mut values = Vec::new();
        for (ahead, own) in (0..).step_by(4).zip(own) {
            (self.ahead, self.apart) = (ahead, own.clone());
            let value = self.fresh(V128);
            self.node(i, part, node, false)?;
            self.set(value);
            values.push(value);
        }
        for (ahead, value) in (0..).step_by(4).zip(values) {
            self.ahead = ahead;
            match step {
                Step::Store(name, _) => self.wide_address(i, part, name)?,
                Step::Put(first, _) => self.element_address(i, *first),
                _ => {}
            }
            self.get(value);
            self.rows(true);
        }
        Ok(())
    }

    /// The local this vector of a turn holds in place of `held`: its own, or `held`.
    pub(super) fn its(&self, held: u32) -> u32 {
        self.apart.iter().find(|(of, _)| *of == held).map_or(held, |(_, own)| *own)
    }
}
