//! What a loop's body names and writes, which part its counter is a row of, and what to
//! tell its author when it does not go four rows at a time (`shape.rs`, `body.rs`).

use std::collections::HashMap;

use super::super::stmt::root;
use super::super::Writer;
use crate::fusion::fold::{self, Rewrite};
use crate::fusion::tree::{Binary, Expr, Scalar, Stmt};
use crate::fusion::{Said, Why};

/// How often each name is used in a loop's body, how often each is written, and the
/// locals that only hold another local (`let dict.1 = squares`, a method folded in's
/// `this~3 = dict.1`), by what they hold.
#[derive(Default)]
pub(super) struct Names {
    pub(super) used: HashMap<String, usize>,
    pub(super) set: HashMap<String, usize>,
    pub(super) held: HashMap<String, String>,
}

impl Names {
    pub(super) fn sets(&mut self, body: &[Stmt]) {
        for stmt in body {
            match stmt {
                Stmt::Set(_, place, _) => {
                    if let Some(name) = root(place) {
                        *self.set.entry(name.to_owned()).or_default() += 1;
                    }
                }
                Stmt::Let(_, name, _, Expr::Local(of)) => {
                    self.held.insert(name.clone(), of.clone());
                }
                Stmt::Let(_, name, _, Expr::NotNull(of)) => {
                    if let Expr::Local(of) = &**of {
                        self.held.insert(name.clone(), of.clone());
                    }
                }
                Stmt::If(_, _, yes, no) => {
                    self.sets(yes);
                    self.sets(no);
                }
                Stmt::While(_, _, body) | Stmt::For(_, _, _, _, body) | Stmt::Each(_, _, _, _, body) => {
                    self.sets(body)
                }
                Stmt::Loop(_, before, _, after, body) => {
                    self.sets(before);
                    self.sets(after);
                    self.sets(body);
                }
                _ => {}
            }
        }
    }
}

impl Rewrite for Names {
    fn name(&mut self, name: &str) -> String {
        *self.used.entry(name.to_owned()).or_default() += 1;
        name.to_owned()
    }
    fn after(&mut self, expr: Expr) -> Expr {
        // The statements of a method folded in: `fold::block` has been through what they hold.
        if let Expr::Block(body, ..) | Expr::Body(body, _) = &expr {
            self.sets(body);
        }
        expr
    }
}

/// The part whose columns a loop's body reads or writes at its counter's row: the first met.
struct Rowed<'a>(&'a str, Option<String>);

impl Rewrite for Rowed<'_> {
    fn after(&mut self, expr: Expr) -> Expr {
        if let Expr::At(part, _, index) = &expr {
            if self.1.is_none() && matches!(&**index, Expr::Local(i) if i == self.0) {
                self.1 = Some(part.clone());
            }
        }
        expr
    }
}

/// The part a loop's counter is a row of, by what its body reads and writes.
pub(in crate::fusion::emit) fn rowed(counter: &str, body: &[Stmt]) -> Option<String> {
    let mut found = Rowed(counter, None);
    fold::block(&mut found, body);
    found.1
}

/// Whether a loop's body reads or writes a column at all.
struct Columned(bool);

impl Rewrite for Columned {
    fn after(&mut self, expr: Expr) -> Expr {
        self.0 |= matches!(expr, Expr::At(..));
        expr
    }
}

/// Whether a loop's body reads or writes an element at its counter: `a[i]`.
struct Indexed<'a>(&'a str, bool);

impl Rewrite for Indexed<'_> {
    fn after(&mut self, expr: Expr) -> Expr {
        if let Expr::Index(_, at) = &expr {
            self.1 |= matches!(&**at, Expr::Local(i) if i == self.0);
        }
        expr
    }
}

pub(in crate::fusion::emit) fn indexed(counter: &str, body: &[Stmt]) -> bool {
    let mut found = Indexed(counter, false);
    fold::block(&mut found, body);
    found.1
}

pub(in crate::fusion::emit) fn columned(body: &[Stmt]) -> bool {
    let mut found = Columned(false);
    fold::block(&mut found, body);
    found.0
}

/// A type by its C# name.
pub(super) fn spelled(of: Scalar) -> &'static str {
    match of {
        Scalar::I32 => "int",
        Scalar::U32 => "uint",
        Scalar::F32 => "float",
        Scalar::F64 => "double",
        Scalar::Bool => "bool",
        Scalar::I64 => "long",
        Scalar::U64 => "ulong",
        Scalar::Char => "char",
        Scalar::F32x4 => "Vector128<float>",
        Scalar::I32x4 => "Vector128<int>",
        Scalar::U32x4 => "Vector128<uint>",
        Scalar::F64x2 => "Vector128<double>",
        Scalar::I64x2 => "Vector128<long>",
    }
}

impl Writer<'_> {
    /// None, and why `expr` has no lanes: an object it reads by the author's local.
    pub(super) fn no_lanes<T>(&mut self, expr: &Expr) -> Option<T> {
        let why = object(expr, &self.held).unwrap_or_else(|| called(expr));
        self.no(|| why)
    }
}

/// What an expression that reads an object, an array or a struct (`squares.buckets`, a
/// dictionary walked into and folded) has no lanes for, said by the author's own local:
/// the one the walk's and the folded methods' locals hold, through every such `let`.
pub(super) fn object(expr: &Expr, held: &HashMap<String, String>) -> Option<Said> {
    let (Expr::Field(of, _) | Expr::IsNull(of) | Expr::NotNull(of)) = expr else { return None };
    let Expr::Local(name) = &**of else { return object(of, held) };
    let name = author(name, held);
    Some(Why::Object.said(&[name]))
}

/// The locals of a method that only hold another, by what they hold: the walk's (`dict.1`,
/// which may stand before the loop that reads it) and a folded method's (`this~3`).
pub(in crate::fusion::emit) fn held(body: &[Stmt]) -> HashMap<String, String> {
    let mut names = Names::default();
    names.sets(body);
    fold::block(&mut names, body);
    names.held
}

/// The local `name` holds through every `let` that only holds another (`held`). A field
/// of an object kept as locals (`scalars.rs`: `squares.buckets`, a name no script's local
/// has) is said by its object's.
pub(super) fn author<'a>(mut name: &'a str, held: &'a HashMap<String, String>) -> &'a str {
    loop {
        for _ in 0..held.len() {
            match held.get(name) {
                Some(of) => name = of,
                None => break,
            }
        }
        match name.rsplit_once('.') {
            Some((object, field)) if !field.starts_with(|c: char| c.is_ascii_digit()) => name = object,
            _ => return name,
        }
    }
}

/// What an expression that has no lanes is, in a game author's words.
pub(super) fn called(expr: &Expr) -> Said {
    match expr {
        // musl's routines (`dotnet/lib/Musl.cs`; docs/fusion-native.md, "Maths in the module").
        // musl's sine and cosine go four rows at a time (`lanes.ir`); a call of one is
        // named here only when what it is asked has no lanes, which is said first.
        Expr::Call(name, _) if name.rsplit('.').next().is_some_and(|own| own.starts_with("musl_")) => {
            Why::Musl.said(&[])
        }
        Expr::Call(name, _) => Why::Call.said(&[name]),
        Expr::At(part, name, _) => Why::AtOther.said(&[&format!("{part}.{name}")]),
        Expr::Local(name) => Why::Carried.said(&[name]),
        Expr::Binary(Binary::Div | Binary::Rem, ..) => Why::Divided.said(&[]),
        Expr::Binary(op, of, ..) => Why::OpNoLanes.said(&[&format!("{op:?}"), spelled(*of)]),
        Expr::Unary(op, of, _) => Why::OpNoLanes.said(&[&format!("{op:?}"), spelled(*of)]),
        Expr::Conv(from, to, _) => Why::ConvNoLanes.said(&[spelled(*from), spelled(*to)]),
        // Folded in, a routine of musl's is first of all the read of its number's bits.
        Expr::Bits(..) => Why::Bits.said(&[]),
        Expr::Math(..) => Why::Maths.said(&[]),
        Expr::Engine(..) | Expr::Out(_) => Why::Engine.said(&[]),
        Expr::Vector(..) => Why::Vector.said(&[]),
        Expr::Index(..) => Why::IndexOther.said(&[]),
        Expr::Length(_) => Why::Length.said(&[]),
        Expr::Kept(..) | Expr::Static(_) => Why::MayWritten.said(&[]),
        Expr::Rows(_) | Expr::Len(..) => Why::RowCount.said(&[]),
        Expr::Body(..) | Expr::Block(..) => Why::Gives.said(&[]),
        Expr::If(..) => Why::Pick.said(&[]),
        _ => Why::Makes.said(&[]),
    }
}
