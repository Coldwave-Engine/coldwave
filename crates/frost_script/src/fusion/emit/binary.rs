//! Operations of two numbers.
use super::*;
impl<'a> Writer<'a> {
    pub(super) fn binary(&mut self, op: Binary, of: Scalar, left: &Expr, right: &Expr) -> Result<(), String> {
        use Binary::{Add, And, Div, Eq, Ge, Gt, Le, Lt, Mul, Ne, Or, Rem, Shl, Shr, ShrU, Sub, Xor};
        if of.lane().is_some() {
            return self.lanes_binary(op, of, left, right);
        }
        if matches!(op, Div | Rem) && matches!(kind(of), I32 | I64) {
            return self.division(op, of, left, right);
        }
        if matches!(op, Binary::Min | Binary::Max) && kind(of) == I32 {
            // Of whole numbers: both worked out once, then picked with no branch.
            let (a, b) = (self.fresh(I32), self.fresh(I32));
            self.expr(left)?;
            self.set(a);
            self.expr(right)?;
            self.set(b);
            for local in [a, b, a, b] {
                self.get(local);
            }
            self.op(match (op, of) {
                (Binary::Min, Scalar::U32) => 0x49,
                (Binary::Min, _) => 0x48,
                (_, Scalar::U32) => 0x4B,
                _ => 0x4A,
            });
            self.op(0x1B);
            return Ok(());
        }
        for operand in [left, right] {
            match self.held_bits(op, of, operand) {
                Some(bits) if of == Scalar::F64 => {
                    self.wide(bits as i64);
                    self.op(0xBF);
                }
                Some(bits) => {
                    self.whole(bits as u32 as i32);
                    self.op(0xBE);
                }
                None => self.expr(operand)?,
            }
        }
        let byte = match (kind(of), of, op) {
            (F32, _, Binary::Min) => 0x96,
            (F32, _, Binary::Max) => 0x97,
            (F64, _, Binary::Min) => 0xA4,
            (F64, _, Binary::Max) => 0xA5,
            (I32, _, Add) => 0x6A,
            (I32, _, Sub) => 0x6B,
            (I32, _, Mul) => 0x6C,
            (I32, _, And) => 0x71,
            (I32, _, Or) => 0x72,
            (I32, _, Xor) => 0x73,
            (I32, _, Shl) => 0x74,
            (I32, Scalar::I32, Shr) => 0x75,
            (I32, _, Shr | ShrU) => 0x76,
            (I32, _, Eq) => 0x46,
            (I32, _, Ne) => 0x47,
            (I32, Scalar::U32, Lt) => 0x49,
            (I32, Scalar::U32, Gt) => 0x4B,
            (I32, Scalar::U32, Le) => 0x4D,
            (I32, Scalar::U32, Ge) => 0x4F,
            (I32, _, Lt) => 0x48,
            (I32, _, Gt) => 0x4A,
            (I32, _, Le) => 0x4C,
            (I32, _, Ge) => 0x4E,
            (I64, _, Add) => 0x7C,
            (I64, _, Sub) => 0x7D,
            (I64, _, Mul) => 0x7E,
            (I64, _, And) => 0x83,
            (I64, _, Or) => 0x84,
            (I64, _, Xor) => 0x85,
            (I64, _, Shl) => 0x86,
            (I64, Scalar::I64, Shr) => 0x87,
            (I64, _, Shr | ShrU) => 0x88,
            (I64, _, Eq) => 0x51,
            (I64, _, Ne) => 0x52,
            (I64, Scalar::U64, Lt) => 0x54,
            (I64, Scalar::U64, Gt) => 0x56,
            (I64, Scalar::U64, Le) => 0x58,
            (I64, Scalar::U64, Ge) => 0x5A,
            (I64, _, Lt) => 0x53,
            (I64, _, Gt) => 0x55,
            (I64, _, Le) => 0x57,
            (I64, _, Ge) => 0x59,
            (F32, _, Eq) => 0x5B,
            (F32, _, Ne) => 0x5C,
            (F32, _, Lt) => 0x5D,
            (F32, _, Gt) => 0x5E,
            (F32, _, Le) => 0x5F,
            (F32, _, Ge) => 0x60,
            (F32, _, Add) => 0x92,
            (F32, _, Sub) => 0x93,
            (F32, _, Mul) => 0x94,
            (F32, _, Div) => 0x95,
            (F64, _, Eq) => 0x61,
            (F64, _, Ne) => 0x62,
            (F64, _, Lt) => 0x63,
            (F64, _, Gt) => 0x64,
            (F64, _, Le) => 0x65,
            (F64, _, Ge) => 0x66,
            (F64, _, Add) => 0xA0,
            (F64, _, Sub) => 0xA1,
            (F64, _, Mul) => 0xA2,
            (F64, _, Div) => 0xA3,
            _ => return Err(format!("{op:?} on a {of:?} is not a thing")),
        };
        self.op(byte);
        Ok(())
    }
}

/// Whether `value` is one arm64's `fmov` writes from its immediate: ±(1 + m/16)·2^r, m in
/// 0..16, r in -3..=4.
fn immediate(value: f64) -> bool {
    let value = value.abs();
    (-3..=4).any(|r| (0..16).any(|m| value == (1.0 + f64::from(m) / 16.0) * 2f64.powi(r)))
}

impl Writer<'_> {
    /// In machine code's module, inside a `while` (a list walked, which no C compiler makes
    /// lanes of): a float written in the code that is compared with, added to, taken from or
    /// multiplied by another, that is not 0 and that arm64's `fmov` cannot write from its
    /// immediate, is written as its bits made a float (the same bits), which the C stage holds
    /// in a register for the loop (`csharp/constants.rs`). Its bits, or none.
    pub(super) fn held_bits(&self, op: Binary, of: Scalar, operand: &Expr) -> Option<u64> {
        if self.walking == 0 {
            return None;
        }
        self.holdable(op, of, operand)
    }

    /// In machine code's module, anywhere: the bits of a float written in the code that is
    /// compared with, added to, taken from or multiplied by another of its type, not 0, not
    /// infinite and not one `fmov` writes from its immediate; or none. `held_bits` asks it
    /// inside a `while`, and a loop four rows at a time of each such float it spreads over
    /// its lanes (`wide/shape.rs`, `held_lanes`).
    pub(in crate::fusion::emit) fn holdable(&self, op: Binary, of: Scalar, operand: &Expr) -> Option<u64> {
        use Binary::{Add, Eq, Ge, Gt, Le, Lt, Mul, Ne, Sub};
        let Expr::Const(kind, bits) = operand else { return None };
        let value = match kind {
            Scalar::F64 => f64::from_bits(*bits),
            Scalar::F32 => f64::from(f32::from_bits(*bits as u32)),
            _ => return None,
        };
        let fits = matches!(op, Add | Sub | Mul | Lt | Le | Gt | Ge | Eq | Ne) && *kind == of;
        (self.passes.machine && fits && value != 0.0 && value.is_finite() && !immediate(value))
            .then_some(*bits)
    }
}

#[cfg(test)]
mod tests {
    use crate::fusion::passes::Passes;
    use std::collections::HashMap;

    /// The module of these trees with these passes.
    fn bytes(source: &str, passes: Passes) -> Vec<u8> {
        let module = crate::fusion::read::read(&crate::fusion::text::parse(source).unwrap()).unwrap();
        let options = super::super::Options { vectors: true, exports: HashMap::new(), door: None, passes };
        super::super::emit(&module, &options).unwrap().bytes
    }

    #[test]
    fn a_walk_s_constant_is_its_bits_made_a_float_in_machine_code_s_module_alone() {
        let source = "(fn f entry (params (value n i32)) (returns f64)
  (let 1 s f64 (f64 0x0000000000000000))
  (for 2 i (i32 0) (local n)
    (set 3 (local s) (bin add f64 (local s) (f64 0x407e000000000000))))
  (let 4 k i32 (i32 0))
  (while 5 (bin lt i32 (local k) (local n))
    (set 6 (local s) (bin add f64 (local s) (f64 0x4099000000000000)))
    (set 6 (local s) (bin mul f64 (local s) (f64 0x3ff0000000000000)))
    (set 6 (local s) (bin div f64 (local s) (f64 0x4062000000000000)))
    (set 7 (local k) (bin add i32 (local k) (i32 1))))
  (return 8 (local s)))";
        let as_float = |bits: u64| [&[0x44][..], &bits.to_le_bytes()].concat();
        let has = |module: &[u8], what: &[u8]| module.windows(what.len()).any(|at| at == what);
        let machine = bytes(source, Passes { machine: true, ..Passes::ALL });
        // In the `while`: 1600 as its bits (i64.const, then f64.reinterpret_i64), not 1 (the
        // immediate holds it) nor 144 (a divisor); in the `for`, 480 as a float.
        let mut as_bits = vec![0x42];
        let mut value = 0x4099000000000000_i64;
        loop {
            let byte = (value & 0x7F) as u8;
            value >>= 7;
            let done = (value == 0 && byte & 0x40 == 0) || (value == -1 && byte & 0x40 != 0);
            as_bits.push(if done { byte } else { byte | 0x80 });
            if done {
                break;
            }
        }
        as_bits.push(0xBF);
        assert!(!has(&machine, &as_float(0x4099000000000000)) && has(&machine, &as_bits));
        assert!(has(&machine, &as_float(0x3ff0000000000000)) && has(&machine, &as_float(0x4062000000000000)));
        assert!(has(&machine, &as_float(0x407e000000000000)));
        let page = bytes(source, Passes::ALL);
        assert!(has(&page, &as_float(0x4099000000000000)) && !has(&page, &as_bits));
    }
}
