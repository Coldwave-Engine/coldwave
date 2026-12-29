//! .NET's own vectors written by hand (`Vector128<T>`, `Vector4`; `dotnet/Fusion.Lanes.cs`):
//! each operation one instruction of WebAssembly's 128-bit set, the same ones the loops
//! four rows at a time use (`wide/shape.rs`), so each lane gets the bits its one-lane
//! instruction gives, as .NET's own vectors do on every processor. Two lanes of a `double`
//! or a `long` are only the engine's own routines' (`lanes.ir`), which no load or store
//! needs.
use super::places::Gone;
use super::wide::codes::{binary_code, unary_code};
use super::wide::Lane;
use super::*;

/// The lanes of a kind, as the loops four rows at a time name them; a `long`'s have none
/// there.
fn lane_of(of: Scalar) -> Option<Lane> {
    match of {
        Scalar::F32x4 => Some(Lane::F32),
        Scalar::F64x2 => Some(Lane::F64),
        Scalar::I64x2 => None,
        _ => Some(Lane::I32),
    }
}

/// The two-lane instruction of `op` on longs: wrapping arithmetic, and compares that give
/// a mask (signed: a `long` is).
fn longs(op: Binary) -> Option<u32> {
    Some(match op {
        Binary::Add => 0xCE,
        Binary::Sub => 0xD1,
        Binary::Mul => 0xD5,
        Binary::Eq => 0xD6,
        Binary::Ne => 0xD7,
        Binary::Lt => 0xD8,
        Binary::Gt => 0xD9,
        Binary::Le => 0xDA,
        Binary::Ge => 0xDB,
        _ => return None,
    })
}

impl<'a> Writer<'a> {
    /// The address of the four elements from `place` on, in a local, and how far on from it
    /// the first is, having stopped the step unless all four are there: unless `at` is not
    /// below zero and `at + 4` is not past the length, worked out wide so that nothing
    /// wraps (a negative `at` is a large one there).
    ///
    /// Also whether the access is covered: in a loop written by hand four rows a turn whose
    /// rows from the counter on are known inside (`sure.rs`, `strided`), the counter's four
    /// rows of a column are not compared again, and the column's last byte is read before
    /// the loop (`reach` in `wide/write.rs`).
    fn elements(&mut self, of: Scalar, place: &Expr) -> Result<(u32, u32, bool), String> {
        let lane = of.lane().unwrap_or(of);
        let at = self.fresh(I32);
        let (base, offset, length) = match place {
            Expr::At(part, name, index) => {
                let (pointer, element) = self.column(part, name)?;
                if element != lane {
                    return Err(format!("`{part}.{name}` is not a column of {lane:?}"));
                }
                if !self.part(part)?.lengths.contains_key(name) && self.stays_for(part, index, 4) {
                    sure::count(sure::Check::IndexProved);
                    let covered = self.reached.is_some();
                    if let Some(bases) = self.reached.as_mut().filter(|bases| !bases.contains(&pointer)) {
                        bases.push(pointer);
                    }
                    let address = self.fresh(I32);
                    let Expr::Local(counter) = &**index else { unreachable!("`stays_for` took a local") };
                    let counter = self.value(counter)?.0;
                    self.get(pointer);
                    self.row_on(counter);
                    self.set(address);
                    return Ok((address, 0, covered));
                }
                let rows = self.part(part)?.lengths.get(name).copied().unwrap_or(self.part(part)?.rows);
                self.expr(index)?;
                self.set(at);
                (pointer, 0, Err(rows))
            }
            Expr::Index(array, index) => {
                let (gone, element) = self.element(array)?;
                if element != Type::Scalar(lane) {
                    return Err(format!("four lanes of {lane:?} are read from what is not of {lane:?}"));
                }
                let array = &*self.begun_past(array, std::slice::from_ref(index))?;
                let base = match gone {
                    Gone::Array => self.pointer(array)?,
                    Gone::Span => self.local_of(array)?,
                    Gone::List => {
                        return Err(
                            "four lanes are read from a list's own array, which Fusion has not".to_owned()
                        )
                    }
                };
                self.expr(index)?;
                self.set(at);
                match gone {
                    Gone::Span => (base, 0, Err(base + 1)),
                    _ => (base, heap::ELEMENTS, Ok(base)),
                }
            }
            _ => return Err("four lanes are read and written at an element or a row".to_owned()),
        };
        sure::count(sure::Check::Index);
        self.get(at);
        self.op(0xAD);
        self.wide(4);
        self.op(0x7C);
        match length {
            Ok(array) => self.load32(array, heap::COUNT),
            Err(local) => self.get(local),
        }
        self.op(0xAD);
        self.op(0x56);
        self.stop_if();
        let address = self.fresh(I32);
        self.get(base);
        self.get(at);
        self.whole(2);
        self.op(0x74);
        self.op(0x6A);
        self.set(address);
        Ok((address, offset, false))
    }

    pub(super) fn lanes_unary(&mut self, op: Unary, of: Scalar, inner: &Expr) -> Result<(), String> {
        self.vectored = true;
        let lane = lane_of(of);
        let code = match op {
            // The bits of every lane flipped, whatever the lanes are.
            Unary::BitNot => 0x4D,
            _ => lane
                .and_then(|lane| unary_code(op, lane))
                .ok_or_else(|| format!("{op:?} of a {of:?} is not a thing"))?,
        };
        self.expr(inner)?;
        self.simd(code);
        Ok(())
    }

    pub(super) fn lanes_binary(
        &mut self,
        op: Binary,
        of: Scalar,
        left: &Expr,
        right: &Expr,
    ) -> Result<(), String> {
        self.vectored = true;
        // The bits of two vectors, whatever the lanes are, as of whole numbers.
        let lane = if matches!(op, Binary::And | Binary::Or | Binary::Xor) {
            Scalar::I32
        } else {
            of.lane().unwrap_or(of)
        };
        let code = match lane {
            Scalar::I64 => longs(op),
            _ => binary_code(lane, op).map(|(_, code)| code),
        }
        .ok_or_else(|| format!("{op:?} of two {of:?} is not a thing"))?;
        self.expr(left)?;
        self.expr(right)?;
        self.simd(code);
        Ok(())
    }

    pub(super) fn vector(&mut self, op: Vector, of: Scalar, given: &[Expr]) -> Result<(), String> {
        self.vectored = true;
        let fours = of.width() == 4;
        // `splat`, `extract_lane` and `replace_lane` of each kind of lane.
        let (splat, get, with) = match of {
            Scalar::F32x4 => (0x13, 0x1F, 0x20),
            Scalar::F64x2 => (0x14, 0x21, 0x22),
            Scalar::I64x2 => (0x12, 0x1D, 0x1E),
            _ => (0x11, 0x1B, 0x1C),
        };
        if let Vector::Get(at) | Vector::With(at) = op {
            if at >= of.width() {
                return Err(format!("a {of:?} has no lane {at}"));
            }
        }
        match (op, given) {
            (Vector::Splat, [x]) => {
                self.expr(x)?;
                self.simd(splat);
            }
            (Vector::Make, [first, rest @ ..]) => {
                self.expr(first)?;
                self.simd(splat);
                for (at, x) in rest.iter().enumerate() {
                    self.expr(x)?;
                    self.simd(with);
                    self.op(at as u8 + 1);
                }
            }
            (Vector::Get(at), [v]) => {
                self.expr(v)?;
                self.simd(get);
                self.op(at);
            }
            (Vector::With(at), [v, x]) => {
                self.expr(v)?;
                self.expr(x)?;
                self.simd(with);
                self.op(at);
            }
            (Vector::Select, [mask, yes, no]) => {
                // Worked out in the order written; `v128.bitselect` takes the mask last.
                let (m, y) = (self.fresh(V128), self.fresh(V128));
                self.expr(mask)?;
                self.set(m);
                self.expr(yes)?;
                self.set(y);
                self.get(y);
                self.expr(no)?;
                self.get(m);
                self.simd(0x52);
            }
            (Vector::AndNot, [a, b]) => {
                self.expr(a)?;
                self.expr(b)?;
                self.simd(0x4F);
            }
            // Of two lanes, a mask alone (`lanes.ir`): its halves are both nothing or both
            // all ones, so all four are something exactly where both lanes are.
            (Vector::All, [v]) if fours || of == Scalar::I64x2 => {
                self.expr(v)?;
                self.simd(0xA3);
            }
            (Vector::Sum, [v]) if matches!(of, Scalar::I32x4 | Scalar::U32x4) => {
                let held = self.fresh(V128);
                self.expr(v)?;
                self.set(held);
                for at in 0..4u8 {
                    self.get(held);
                    self.simd(get);
                    self.op(at);
                    if at > 0 {
                        self.op(0x6A);
                    }
                }
            }
            // Shifted by the count modulo the lane's bits.
            (Vector::Shl | Vector::Shr | Vector::ShrU, [v, count])
                if !matches!(of, Scalar::F32x4 | Scalar::F64x2) =>
            {
                self.expr(v)?;
                self.expr(count)?;
                let code = match op {
                    Vector::Shl => 0xAB,
                    Vector::Shr => 0xAC,
                    _ => 0xAD,
                };
                // The same three of longs are 0x20 on.
                self.simd(if of == Scalar::I64x2 { code + 0x20 } else { code });
            }
            (Vector::Load, [place]) if fours => {
                let (address, offset, covered) = self.elements(of, place)?;
                self.get(address);
                self.access(true, of, offset, covered);
            }
            (Vector::Store, [v, place]) if fours => {
                // The vector first, as C# works out `v.CopyTo(span)`.
                let held = self.fresh(V128);
                self.expr(v)?;
                self.set(held);
                let (address, offset, covered) = self.elements(of, place)?;
                self.get(address);
                self.get(held);
                self.access(false, of, offset, covered);
            }
            _ => return Err(format!("`{op:?}` of a {of:?} with {} given is not a thing", given.len())),
        }
        Ok(())
    }
}
