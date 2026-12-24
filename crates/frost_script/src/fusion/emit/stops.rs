//! A checked row or whole-number division stops on the statement's line.
use super::*;
impl<'a> Writer<'a> {
    /// The line being written is this one. Line 0 is what the engine wrote for the script
    /// (a part's `Row`, `Thing`, `Slot`) and what a folded method was given: it is on the
    /// line of whoever called, so a stop there names the script's own line.
    pub(super) fn at(&mut self, line: u32) {
        if line != 0 {
            self.line = line;
        }
    }

    /// Stops the step, naming the line being written.
    /// Inside a `try`, or in a copy a `try` reaches, it goes to who catches it (`caught.rs`).
    pub(super) fn stop(&mut self) {
        self.checked();
    }

    /// Whether `index` is a counter known to stay inside `part`'s rows.
    pub(super) fn stays(&self, part: &str, index: &Expr) -> bool {
        self.stays_for(part, index, 1)
    }

    /// Whether `index` is a counter known to stay inside `part`'s rows with `rows` rows
    /// from it on: four for a vector's lanes.
    pub(super) fn stays_for(&self, part: &str, index: &Expr, rows: u32) -> bool {
        matches!(index, Expr::Local(counter)
            if self.inside.iter().any(|(c, p, many)| c == counter && p == part && *many >= rows))
    }

    /// The part whose row count the whole number `value` is not above, if that is known: the
    /// count itself (a parameter nothing writes), a local known so, the lesser of one such
    /// and any other, or a pick between two that is one written out: `a < b ? a : b`, where
    /// `a` and `b` only read, so that what is picked is what was compared.
    pub(super) fn rows_over(&self, value: &Expr) -> Option<String> {
        if !self.passes.checks {
            return None;
        }
        match value {
            Expr::Rows(part) => Some(part.clone()),
            Expr::Local(_) => {
                let name = self.own(value)?;
                self.sure.rowed.iter().find(|(some, _)| some == name).map(|(_, part)| part.clone())
            }
            Expr::Binary(Binary::Min, Scalar::I32, a, b) => self.rows_over(a).or_else(|| self.rows_over(b)),
            Expr::If(Type::Scalar(Scalar::I32), condition, yes, no) => {
                let Expr::Binary(op, Scalar::I32, a, b) = &**condition else { return None };
                // Where it is true `less` is not above `more`, and where it is not, the other way.
                let (less, more) = match op {
                    Binary::Lt | Binary::Le => (a, b),
                    Binary::Gt | Binary::Ge => (b, a),
                    _ => return None,
                };
                if !sure::still(less) || !sure::still(more) {
                    return None;
                }
                let over = |picked: &Expr, least: &Expr, most: &Expr| {
                    self.rows_over(picked).or_else(|| self.rows_over(most).filter(|_| picked == least))
                };
                let part = over(yes, less, more)?;
                (over(no, more, less)? == part).then_some(part)
            }
            _ => None,
        }
    }

    /// Leaves the address of `part.name[index]` on the stack, having stopped the step if
    /// there is no such row, and says what a row is.
    ///
    /// Every index is held to the rows (or the list's own length) here, as an unsigned
    /// compare, so -1 is refused as 4,294,967,295 is, and the step stops on the C# line,
    /// as .NET's span throws. The one index not compared is a counted loop's counter from
    /// zero to the part's rows, which the loop itself keeps inside, and which `stmt.rs`
    /// trusts only when nothing in the loop's body writes or names again that counter.
    /// wasm2c's check of the memory stands behind this compare in a native player.
    ///
    /// Says too whether the access is covered: in a counted loop, a row known inside its
    /// part's rows here (the counter, or a row compared just above) of a column whose last
    /// byte the loop reads before it is entered ([`Writer::cover`]).
    pub(super) fn address(&mut self, part: &str, name: &str, index: &Expr) -> Result<(Scalar, bool), String> {
        let (pointer, element) = self.column(part, name)?;
        let own = self.part(part)?.lengths.get(name).copied();
        let row = if own.is_none() && self.stays(part, index) {
            sure::count(sure::Check::IndexProved);
            let Expr::Local(counter) = index else { unreachable!() };
            self.value(counter)?.0
        } else {
            sure::count(sure::Check::Index);
            let rows = own.unwrap_or(self.part(part)?.rows);
            let row = self.fresh(I32);
            self.expr(index)?;
            self.with(0x22, row);
            self.get(rows);
            self.op(0x4F);
            self.open(0x04, EMPTY);
            self.stop();
            self.close();
            row
        };
        let covered = own.is_none() && self.cover(pointer, part, element)?;
        self.get(pointer);
        self.get(row);
        if shift(element) > 0 {
            self.whole(shift(element) as i32);
            self.op(0x74);
        }
        self.op(0x6A);
        Ok((element, covered))
    }

    /// `part.name[index]` read in a lane's lookup (`wide/looked.rs`): a row outside marks the
    /// lane and stops nothing, and is read as 0. Covered where the four-row loop read the
    /// column's last byte before it (`covered`).
    pub(super) fn probed(
        &mut self,
        part: &str,
        name: &str,
        index: &Expr,
        fail: u32,
        covered: bool,
    ) -> Result<(), String> {
        let (pointer, element) = self.column(part, name)?;
        let rows = self.part(part)?.lengths.get(name).copied().unwrap_or(self.part(part)?.rows);
        let row = self.fresh(I32);
        self.expr(index)?;
        self.with(0x22, row);
        self.get(rows);
        self.op(0x49);
        self.open(0x04, kind(element));
        self.get(pointer);
        self.get(row);
        self.whole(shift(element) as i32);
        self.op(0x74);
        self.op(0x6A);
        self.access(true, element, 0, covered);
        self.op(0x05);
        self.whole(1);
        self.set(fail);
        self.whole(0);
        self.close();
        Ok(())
    }

    /// An element of the column at `pointer` is reached at a row inside `part`'s rows (the
    /// loop's counter, or a row the step has just compared with them and gone on): in a
    /// counted loop's body ([`Writer::cover_rows`] before it) the column is one the loop
    /// reads the last byte of before it starts, and the access is covered (`sure.rs`, "a
    /// column's rows"). A column of one-byte elements is never marked.
    fn cover(&mut self, pointer: u32, part: &str, element: Scalar) -> Result<bool, String> {
        let (rows, shift) = (self.part(part)?.rows, shift(element));
        // A chunk's code is a function of its own, which the loop's read is not in.
        let chunk = self.cut.fetched.is_some();
        let Some(columns) = self.firsts.columned.as_mut().filter(|_| shift > 0 && !chunk) else {
            return Ok(false);
        };
        if !columns.contains(&(pointer, rows, shift)) {
            columns.push((pointer, rows, shift));
        }
        Ok(true)
    }

    /// Before a counted loop, once it is known to be entered (`i < end`): for each column
    /// its body reached at a row inside its part, unless the part has no rows, one checked
    /// read of the column's last byte. The sum is made in 64 bits, where it cannot wrap;
    /// one that does not fit an address is read at the first byte past every memory (all
    /// ones, one on), as `wide/write.rs`'s `reach` does. A loop that is not entered reads
    /// nothing; one that is reads no byte of a column but those the column has.
    pub(super) fn cover_rows(&mut self, i: u32, end: u32, columns: &[(u32, u32, u32)]) {
        let (bytes, last) = (self.fresh(I64), self.fresh(I64));
        self.get(i);
        self.get(end);
        self.op(0x48);
        self.open(0x04, EMPTY);
        for &(base, rows, shift) in columns {
            self.get(rows);
            self.open(0x04, EMPTY);
            self.get(rows);
            self.op(0xAD);
            self.wide(i64::from(shift));
            self.op(0x86);
            self.set(bytes);
            self.get(base);
            self.op(0xAD);
            self.get(bytes);
            self.op(0x7C);
            self.set(last);
            self.last_byte(last);
            self.close();
        }
        self.close();
    }

    /// One checked read of the byte before `last` (a 64-bit local, the end of a stretch),
    /// read at the first byte past every memory when that end does not fit an address.
    pub(super) fn last_byte(&mut self, last: u32) {
        self.get(last);
        self.op(0xA7);
        self.whole(2);
        self.op(0x6B);
        // Nothing when the end fits, all ones when it does not.
        self.get(last);
        self.wide(32);
        self.op(0x88);
        self.op(0x50);
        self.whole(1);
        self.op(0x6B);
        self.op(0x72);
        self.code.extend_from_slice(&[0x2D, 0x00, 0x01, 0x1A]);
    }

    pub(super) fn division(
        &mut self,
        op: Binary,
        of: Scalar,
        left: &Expr,
        right: &Expr,
    ) -> Result<(), String> {
        // Dividing by zero stops the step, and so does the one division an `int` cannot
        // hold, the smallest by -1: C# throws for both, `/` and `%` alike.
        sure::count(sure::Check::Division);
        let wide = kind(of) == I64;
        let (a, b) = (self.fresh(kind(of)), self.fresh(kind(of)));
        self.expr(left)?;
        self.set(a);
        self.expr(right)?;
        self.set(b);
        if wide {
            // A `long` and a `ulong` the same way, with their own instructions.
            self.get(b);
            self.op(0x50);
            if of == Scalar::I64 {
                self.get(b);
                self.wide(-1);
                self.op(0x51);
                self.get(a);
                self.wide(i64::MIN);
                self.op(0x51);
                self.op(0x71);
                self.op(0x72);
            }
            self.open(0x04, EMPTY);
            self.stop();
            self.close();
            self.get(a);
            self.get(b);
            self.op(match (op, of) {
                (Binary::Div, Scalar::I64) => 0x7F,
                (Binary::Div, _) => 0x80,
                (_, Scalar::I64) => 0x81,
                _ => 0x82,
            });
            return Ok(());
        }
        if of == Scalar::I32 {
            // One test for the usual case: the divisor is neither 0 nor -1.
            self.get(b);
            self.whole(1);
            self.op(0x6A);
            self.whole(1);
            self.op(0x4D);
            self.open(0x04, EMPTY);
            self.get(b);
            self.op(0x45);
            self.get(a);
            self.whole(i32::MIN);
            self.op(0x46);
            self.op(0x72);
            self.open(0x04, EMPTY);
            self.stop();
            self.close();
            self.close();
        } else {
            self.get(b);
            self.op(0x45);
            self.open(0x04, EMPTY);
            self.stop();
            self.close();
        }
        self.get(a);
        self.get(b);
        self.op(match (op, of) {
            (Binary::Div, Scalar::I32) => 0x6D,
            (Binary::Div, _) => 0x6E,
            (_, Scalar::I32) => 0x6F,
            _ => 0x70,
        });
        Ok(())
    }
}
