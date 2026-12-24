//! Arrays of numbers written in the script, from here on one form of the trees: what the
//! walk writes as a new array and a `set` of each element is made [`Expr::Filled`] before
//! any code is written (`fold.rs` runs it), which the emitter copies from the module's data.

use crate::fusion::fold::Rewrite;
use crate::fusion::tree::{Expr, Scalar, Stmt, Type};

/// `new T[] { 1, 2, x }`, which the walk writes as a new array and a `set` of each element
/// in order, is from here on an array of the numbers written in the script, copied whole
/// from the module's data ([`Expr::Filled`]), a zero in the place of each other value, which
/// is still set after it in order: nothing sees the array before it is whole.
pub(super) struct Filled;

/// Whether the statements of a block may be an array written out.
pub(super) fn may(body: &[Stmt]) -> bool {
    matches!(body.first(), Some(Stmt::Let(_, _, _, Expr::NewArray(..) | Expr::Lasting(_))))
}

impl Rewrite for Filled {
    fn after(&mut self, expr: Expr) -> Expr {
        let Expr::Block(body, Some(value), of) = &expr else { return expr };
        let (Some(Stmt::Let(line, held, kind, made)), Expr::Local(given)) = (body.first(), &**value) else {
            return expr;
        };
        let (lasting, made) = match made {
            Expr::Lasting(made) => (true, &**made),
            made => (false, made),
        };
        let Expr::NewArray(Type::Scalar(element), length) = made else { return expr };
        let (Expr::Const(Scalar::I32, count), true) = (&**length, given == held) else { return expr };
        let sets = &body[1..];
        if sets.len() as u64 != *count {
            return expr;
        }
        let (mut values, mut rest) = (Vec::new(), Vec::new());
        for (at, set) in sets.iter().enumerate() {
            let Stmt::Set(_, Expr::Index(array, index), value) = set else { return expr };
            let (Expr::Local(array), Expr::Const(Scalar::I32, index)) = (&**array, &**index) else {
                return expr;
            };
            if array != held || *index != at as u64 {
                return expr;
            }
            match value {
                Expr::Const(scalar, bits) if scalar == element => values.push(*bits),
                _ => {
                    values.push(0);
                    rest.push(set.clone());
                }
            }
        }
        if rest.len() == sets.len() {
            return expr;
        }
        let filled = Expr::Filled(*element, values);
        let filled = if lasting { Expr::Lasting(Box::new(filled)) } else { filled };
        if rest.is_empty() {
            return filled;
        }
        let mut body = vec![Stmt::Let(*line, held.clone(), kind.clone(), filled)];
        body.extend(rest);
        Expr::Block(body, Some(value.clone()), of.clone())
    }
}
