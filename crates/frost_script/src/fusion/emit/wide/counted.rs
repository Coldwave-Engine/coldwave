//! A `for` the walk could not call counted, looked at again: `for (int i = from; i < end;
//! i++)` whose end is not a whole number read once in the trees (a `long`, or a field the
//! walk could not see would stay as it is). Where the body is of the shape that goes four
//! rows at a time, it can write nothing but its own rows, so an end that names no local
//! the body writes, no counter and nothing that can stop is the same at every turn: it is
//! read once for the four-row loop, and the loop as written goes on from the row that one
//! left, reading its end at every turn as before. The proof is the body's shape, not a
//! word from its author.

use super::super::stmt::rebinds;
use super::super::Writer;
use super::names::{columned, indexed, rowed};
use crate::fusion::tree::{Binary, Expr, Scalar, Stmt, Type};
use crate::fusion::wasm::{I32, I64};
use crate::fusion::Why;

impl Writer<'_> {
    /// Writes the four-row loop of such a `for`, when it is one, before the loop as written.
    pub(in crate::fusion::emit) fn count_wide(
        &mut self,
        line: u32,
        before: &[Stmt],
        condition: Option<&Expr>,
        after: &[Stmt],
        body: &[Stmt],
    ) -> Result<(), String> {
        let touches = |counter: &str| columned(body) || indexed(counter, body);
        let shape = match (before, condition, after) {
            (
                [Stmt::Let(_, counter, Type::Scalar(Scalar::I32), _)],
                Some(Expr::Binary(Binary::Lt, of, left, end)),
                [Stmt::Set(_, Expr::Local(stepped), Expr::Binary(Binary::Add, Scalar::I32, again, by))],
            ) => {
                let counts = |one: &Expr| matches!(one, Expr::Local(name) if name == counter);
                let compared = match (of, &**left) {
                    (Scalar::I32, one) => counts(one),
                    (Scalar::I64, Expr::Conv(Scalar::I32, Scalar::I64, one)) => counts(one),
                    _ => false,
                };
                let by_one = matches!(&**by, Expr::Const(Scalar::I32, 1));
                (stepped == counter && counts(again) && by_one && compared).then_some((counter, *of, &**end))
            }
            _ => None,
        };
        let Some((counter, of, end)) =
            shape.filter(|(counter, ..)| !body.iter().any(|stmt| rebinds(stmt, counter)))
        else {
            if columned(body) {
                self.said.push((line, Some(Why::NotCounting.said(&[]).into())));
            }
            return Ok(());
        };
        if !touches(counter) {
            return Ok(());
        }
        let part = rowed(counter, body).unwrap_or_default();
        let Some(steps) = self.widen(counter, &part, body, Some(end))? else {
            self.said.push((line, self.why.take()));
            return Ok(());
        };
        let (i, most) = (self.value(counter)?.0, self.fresh(I32));
        self.expr(end)?;
        if of == Scalar::I64 {
            // A `long` end, held to what a counter can be: the rows it does four at a
            // time end at an array's or a part's length anyway.
            let long = self.fresh(I64);
            for (edge, compare) in [(i64::from(i32::MAX), 0x53), (i64::from(i32::MIN), 0x55)] {
                self.set(long);
                self.get(long);
                self.wide(edge);
                self.get(long);
                self.wide(edge);
                self.op(compare);
                self.op(0x1B);
            }
            self.op(0xA7);
        }
        self.set(most);
        let most = self.within(i, most, &part)?;
        let chunks = self.cut.chunks.len();
        self.four(i, most, &part, &steps)?;
        self.summed_up()?;
        self.widened += 1;
        self.said.push((line, None));
        self.looks.said(line);
        if self.cut.chunks.len() > chunks {
            self.cut.lines.push(line);
        }
        Ok(())
    }

    /// For a loop whose end is not its part's row count, or which does not start at a
    /// written number: the end of the rows it may do four at a time, which is the lesser
    /// of its end and the part's rows, and nothing when it starts below zero. The rows
    /// after are the one-row loop's, which stops the step where there is no such row.
    pub(in crate::fusion::emit) fn within(&mut self, i: u32, end: u32, part: &str) -> Result<u32, String> {
        let most = self.fresh(I32);
        // And of every array and list it goes over, the least of their lengths.
        let mut least: Vec<u32> = std::mem::take(&mut self.arrays).iter().map(|rows| rows.count).collect();
        if !part.is_empty() {
            least.push(self.part(part)?.rows);
        }
        self.get(end);
        self.set(most);
        for rows in least {
            self.get(most);
            self.get(rows);
            self.get(most);
            self.get(rows);
            self.op(0x48);
            self.op(0x1B);
            self.set(most);
        }
        self.get(i);
        self.get(most);
        self.get(i);
        self.whole(0);
        self.op(0x48);
        self.op(0x1B);
        self.set(most);
        Ok(most)
    }
}
