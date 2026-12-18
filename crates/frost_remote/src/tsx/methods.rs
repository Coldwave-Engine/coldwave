//! The methods of an array or a string a screen calls (`list.map(...)`, `text.trim()`),
//! lowered as `exprs.rs` lowers the rest.

use std::collections::HashMap;

use frost_ui::screens::form::Lib;

use super::exprs::{mangle, refused, Bound, Lower, Out};
use super::lowered::{lib, num, L};
use super::tree::*;
use super::Fault;

impl Lower<'_> {
    /// A method of an array or a string, never one that changes it in place.
    pub(crate) fn method(
        &mut self,
        at: At,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Result<Out, Fault> {
        let changes = [
            ("push", "[...list, x]"),
            ("pop", "list.slice(0, -1)"),
            ("shift", "list.slice(1)"),
            ("unshift", "[x, ...list]"),
            ("splice", "list.filter((_, j) => j !== i)"),
            ("sort", "a list kept in the order wanted"),
            ("reverse", "a list kept in the order wanted"),
            ("fill", "a new array"),
        ];
        if let Some((_, instead)) = changes.iter().find(|(name, _)| *name == method) {
            return Err(refused(at, format!("`.{method}` changes the array in place, which a screen never does: make a new one, `{instead}`, and give it to the setter")));
        }
        if method == "find" {
            return Err(refused(at, "`.find` can give `undefined`, which a screen has not: use `findIndex` and `list[i]`, or `filter`"));
        }
        let (this, ty) = self.expr(object)?;
        let item = match &ty {
            Ty::List(item) => (**item).clone(),
            _ => Ty::Any,
        };
        // A callback: its parameters are the item and its index from 0.
        let callback = |lower: &mut Self| -> Result<Out, Fault> {
            let Some(Expr { kind: Kind::Arrow(params, body), .. }) = args.first() else {
                return Err(refused(
                    at,
                    format!("`.{method}` takes an arrow function written there: `item => ...`"),
                ));
            };
            let kinds = [item.clone(), Ty::Number];
            let result_ty = match body {
                Body::Expr(value) => {
                    lower.scopes.push(HashMap::new());
                    for (param, ty) in params.iter().zip(&kinds) {
                        if let Pattern::Name(n) = &param.pattern {
                            lower.bind(n, Bound::Value(L::Slot(mangle(n)), ty.clone()));
                        }
                    }
                    let ty = lower.expr(value).map(|(_, t)| t).unwrap_or(Ty::Any);
                    lower.scopes.pop();
                    ty
                }
                Body::Block(_) => Ty::Any,
            };
            Ok((lower.function_typed(params, body, &kinds)?, result_ty))
        };
        let list = matches!(ty, Ty::List(_))
            || (ty == Ty::Any
                && !matches!(method, "toUpperCase" | "toLowerCase" | "trim" | "startsWith" | "endsWith"));
        // The engine's call of the list and the arguments' values.
        let with = |lower: &mut Self, f: Lib| -> Result<L, Fault> {
            let mut values = lower.values(args)?;
            values.insert(0, this.clone());
            Ok(lib(f, values))
        };
        let given = |lower: &mut Self, f: Lib| -> Result<Out, Fault> {
            let (made, result) = callback(lower)?;
            Ok((lib(f, vec![this.clone(), made]), result))
        };
        Ok(match method {
            "map" if list => {
                let (l, result) = given(self, Lib::Map)?;
                (l, Ty::List(Box::new(result)))
            }
            "filter" if list => (given(self, Lib::Filter)?.0, ty.clone()),
            "findIndex" if list => (given(self, Lib::FindIndex)?.0, Ty::Number),
            "some" if list => (given(self, Lib::Some)?.0, Ty::Truth),
            "every" if list => (given(self, Lib::Every)?.0, Ty::Truth),
            "reduce" if list => {
                // `(sum, item, i) => ...` from a first value: the sum is of that value's kind.
                let (Some(Expr { kind: Kind::Arrow(params, body), .. }), Some(first)) =
                    (args.first(), args.get(1))
                else {
                    return Err(refused(
                        at,
                        "`.reduce` takes an arrow and a first value: `list.reduce((sum, x) => sum + x, 0)`",
                    ));
                };
                let (start, kind) = self.expr(first)?;
                let made = self.function_typed(params, body, &[kind.clone(), item.clone(), Ty::Number])?;
                (lib(Lib::Reduce, vec![this.clone(), made, start]), kind)
            }
            // Asked for nothing, JavaScript looks for `undefined`, which no list of a screen holds.
            "indexOf" if args.is_empty() => (num(-1.0), Ty::Number),
            "includes" if args.is_empty() => (L::Bool(false), Ty::Truth),
            "indexOf" => (with(self, Lib::IndexOf)?, Ty::Number),
            "includes" => (with(self, Lib::Includes)?, Ty::Truth),
            "slice" => (with(self, Lib::Slice)?, ty.clone()),
            "concat" => (with(self, Lib::Cat)?, ty.clone()),
            "join" => (with(self, Lib::Join)?, Ty::Text),
            "startsWith" => (with(self, Lib::Starts)?, Ty::Truth),
            "endsWith" => (with(self, Lib::Ends)?, Ty::Truth),
            "toUpperCase" => (lib(Lib::Upper, vec![this.clone()]), Ty::Text),
            "padStart" => (with(self, Lib::PadStart)?, Ty::Text),
            "padEnd" => (with(self, Lib::PadEnd)?, Ty::Text),
            "toLowerCase" => (lib(Lib::Lower, vec![this.clone()]), Ty::Text),
            "trim" => (lib(Lib::Trim, vec![this.clone()]), Ty::Text),
            other => {
                return Err(refused(
                    at,
                    format!(
                    "`.{other}(...)` is not taken in a screen: the language table of the guide lists what is"
                ),
                ))
            }
        })
    }

    /// A callback whose parameters have the given types.
    pub(crate) fn function_typed(&mut self, params: &[Param], body: &Body, kinds: &[Ty]) -> Result<L, Fault> {
        let typed: Vec<Param> = params
            .iter()
            .zip(kinds.iter().map(Some).chain(std::iter::repeat(None)))
            .map(|(param, kind)| match kind {
                Some(ty) => Param { ty: Some(ty.clone()), ..param.clone() },
                None => param.clone(),
            })
            .collect();
        self.function(&typed, body, &[])
    }
}
