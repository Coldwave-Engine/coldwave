//! The two ways through a tree: written again with something changed ([`Rewrite`]), and only
//! read ([`each`]), in one order.

use crate::fusion::tree::{Arg, Expr, Stmt, Type};

/// A way of writing a tree again with something changed.
pub(super) trait Rewrite {
    fn name(&mut self, name: &str) -> String {
        name.to_owned()
    }
    fn state(&mut self, name: &str) -> String {
        name.to_owned()
    }
    fn part(&mut self, name: &str) -> String {
        name.to_owned()
    }
    fn kind(&mut self, of: &Type) -> Type {
        of.clone()
    }
    /// Called on every expression once what is inside it has been written again.
    fn after(&mut self, expr: Expr) -> Expr {
        expr
    }
}

pub(super) fn expr(r: &mut dyn Rewrite, e: &Expr) -> Expr {
    let inner = |r: &mut dyn Rewrite, e: &Expr| Box::new(expr(r, e));
    let again = match e {
        Expr::Const(..) | Expr::Text(_) | Expr::Filled(..) | Expr::Static(_) => e.clone(),
        Expr::NewObject(_) | Expr::Out(_) | Expr::Area(_) => e.clone(),
        Expr::Local(name) => Expr::Local(r.name(name)),
        Expr::Field(of, name) => Expr::Field(inner(r, of), name.clone()),
        Expr::Kept(state, name) => Expr::Kept(r.state(state), name.clone()),
        Expr::Lasting(made) => Expr::Lasting(inner(r, made)),
        Expr::At(part, name, index) => Expr::At(r.part(part), name.clone(), inner(r, index)),
        Expr::Rows(part) => Expr::Rows(r.part(part)),
        Expr::Len(part, name) => Expr::Len(r.part(part), name.clone()),
        Expr::Call(name, given) => {
            let given = given
                .iter()
                .map(|arg| match arg {
                    Arg::Value(value) => Arg::Value(expr(r, value)),
                    Arg::State(state) => Arg::State(r.state(state)),
                    Arg::Columns(part) => Arg::Columns(r.part(part)),
                })
                .collect();
            Expr::Call(name.clone(), given)
        }
        Expr::New(name, set) => Expr::New(
            name.clone(),
            set.iter().map(|(field, value)| (field.clone(), expr(r, value))).collect(),
        ),
        Expr::Conv(from, to, of) => Expr::Conv(*from, *to, inner(r, of)),
        Expr::Bits(from, to, of) => Expr::Bits(*from, *to, inner(r, of)),
        Expr::Unary(op, of, value) => Expr::Unary(*op, *of, inner(r, value)),
        Expr::Binary(op, of, left, right) => {
            let left = inner(r, left);
            Expr::Binary(*op, *of, left, inner(r, right))
        }
        Expr::AndAlso(left, right) => {
            let left = inner(r, left);
            Expr::AndAlso(left, inner(r, right))
        }
        Expr::OrElse(left, right) => {
            let left = inner(r, left);
            Expr::OrElse(left, inner(r, right))
        }
        Expr::If(of, condition, yes, no) => {
            let condition = inner(r, condition);
            let yes = inner(r, yes);
            Expr::If(r.kind(of), condition, yes, inner(r, no))
        }
        Expr::Block(first, value, of) => {
            let first = block(r, first);
            Expr::Block(first, value.as_ref().map(|value| inner(r, value)), of.as_ref().map(|of| r.kind(of)))
        }
        Expr::Body(body, of) => Expr::Body(block(r, body), of.as_ref().map(|of| r.kind(of))),
        Expr::Null(of) => Expr::Null(r.kind(of)),
        Expr::IsNull(of) => Expr::IsNull(inner(r, of)),
        Expr::NotNull(of) => Expr::NotNull(inner(r, of)),
        Expr::NewArray(of, length) => Expr::NewArray(r.kind(of), inner(r, length)),
        Expr::Stackalloc(of, length) => Expr::Stackalloc(r.kind(of), inner(r, length)),
        Expr::NewList(of, capacity) => Expr::NewList(r.kind(of), inner(r, capacity)),
        Expr::Index(of, at) => {
            let of = inner(r, of);
            Expr::Index(of, inner(r, at))
        }
        Expr::Length(of) => Expr::Length(inner(r, of)),
        Expr::Ref(of) => Expr::Ref(inner(r, of)),
        Expr::Builtin(what, given) => Expr::Builtin(*what, given.iter().map(|one| expr(r, one)).collect()),
        Expr::Engine(op, line, numbers, texts) => Expr::Engine(
            *op,
            *line,
            numbers.iter().map(|(at, value)| (*at, expr(r, value))).collect(),
            texts.iter().map(|text| expr(r, text)).collect(),
        ),
        Expr::Addr(of) => Expr::Addr(inner(r, of)),
        Expr::As(kind, of) => Expr::As(r.kind(kind), inner(r, of)),
        Expr::Math(which, given) => Expr::Math(*which, given.iter().map(|one| expr(r, one)).collect()),
        Expr::Vector(op, of, given) => Expr::Vector(*op, *of, given.iter().map(|one| expr(r, one)).collect()),
    };
    r.after(again)
}

pub(super) fn block(r: &mut dyn Rewrite, body: &[Stmt]) -> Vec<Stmt> {
    body.iter().map(|s| stmt(r, s)).collect()
}

fn stmt(r: &mut dyn Rewrite, s: &Stmt) -> Stmt {
    match s {
        Stmt::Let(line, name, of, value) => {
            let value = expr(r, value);
            Stmt::Let(*line, r.name(name), r.kind(of), value)
        }
        Stmt::Set(line, place, value) => {
            let place = expr(r, place);
            Stmt::Set(*line, place, expr(r, value))
        }
        Stmt::Do(line, call) => Stmt::Do(*line, expr(r, call)),
        Stmt::If(line, condition, yes, no) => {
            let condition = expr(r, condition);
            let yes = block(r, yes);
            Stmt::If(*line, condition, yes, block(r, no))
        }
        Stmt::While(line, condition, body) => {
            let condition = expr(r, condition);
            Stmt::While(*line, condition, block(r, body))
        }
        Stmt::For(line, counter, from, to, body) => {
            let from = expr(r, from);
            let to = expr(r, to);
            Stmt::For(*line, r.name(counter), from, to, block(r, body))
        }
        Stmt::Loop(line, before, condition, after, body) => {
            let before = block(r, before);
            let condition = condition.as_ref().map(|condition| expr(r, condition));
            let after = block(r, after);
            Stmt::Loop(*line, before, condition, after, block(r, body))
        }
        Stmt::Return(line, value) => Stmt::Return(*line, value.as_ref().map(|value| expr(r, value))),
        Stmt::Break(line) => Stmt::Break(*line),
        Stmt::Continue(line) => Stmt::Continue(*line),
        Stmt::Stop(line) => Stmt::Stop(*line),
        Stmt::Each(line, name, of, over, body) => {
            let over = expr(r, over);
            Stmt::Each(*line, r.name(name), r.kind(of), over, block(r, body))
        }
    }
}

/// Whether these statements ask the engine the call `asked` (`dotnet/lib/Calls.cs`'s number).
pub(super) fn asks(body: &[Stmt], asked: u32) -> bool {
    let mut found = false;
    each(body, &mut |expr| {
        found |= matches!(expr, Expr::Engine(op, ..) if op & !super::tree::ENGINE_BACK == asked);
    });
    found
}

/// The line of the first statement that has a number's bits as another number, or an address
/// as a whole number: what only the engine's own trees may (`emit/held.rs`, `kept.rs`). Asked
/// of the trees as they were read, where a name of the script's is a name: in their text a
/// parameter `bits` begins its list just as the operation does.
pub(super) fn casts(body: &[Stmt]) -> Option<u32> {
    body.iter().find_map(|stmt| {
        let mut found = false;
        each(std::slice::from_ref(stmt), &mut |expr| {
            found |= matches!(expr, Expr::Bits(..) | Expr::Addr(_) | Expr::As(..) | Expr::Area(_));
        });
        let (line, blocks) = stmt.parts();
        found.then(|| blocks.into_iter().find_map(casts).unwrap_or(line))
    })
}

/// Every expression of these statements, each after what is inside it: the order [`block`]
/// gives them to [`Rewrite::after`]. For what only reads a tree: nothing is made again.
pub(super) fn each<'a>(body: &'a [Stmt], seen: &mut dyn FnMut(&'a Expr)) {
    for stmt in body {
        match stmt {
            Stmt::Let(_, _, _, value) | Stmt::Do(_, value) | Stmt::Return(_, Some(value)) => {
                within(value, seen)
            }
            Stmt::Set(_, place, value) => {
                within(place, seen);
                within(value, seen);
            }
            Stmt::If(_, condition, yes, no) => {
                within(condition, seen);
                each(yes, seen);
                each(no, seen);
            }
            Stmt::While(_, condition, body) | Stmt::Each(_, _, _, condition, body) => {
                within(condition, seen);
                each(body, seen);
            }
            Stmt::For(_, _, from, to, body) => {
                within(from, seen);
                within(to, seen);
                each(body, seen);
            }
            Stmt::Loop(_, before, condition, after, body) => {
                each(before, seen);
                condition.iter().for_each(|condition| within(condition, seen));
                each(after, seen);
                each(body, seen);
            }
            Stmt::Return(_, None) | Stmt::Break(_) | Stmt::Continue(_) | Stmt::Stop(_) => {}
        }
    }
}

/// [`each`] of one expression: what is inside it, then itself.
pub(super) fn within<'a>(of: &'a Expr, seen: &mut dyn FnMut(&'a Expr)) {
    match of {
        Expr::Const(..) | Expr::Text(_) | Expr::Filled(..) | Expr::Static(_) | Expr::NewObject(_) => {}
        Expr::Out(_) | Expr::Area(_) | Expr::Local(_) | Expr::Kept(..) | Expr::Rows(_) => {}
        Expr::Len(..) | Expr::Null(_) => {}
        Expr::Field(of, _)
        | Expr::Lasting(of)
        | Expr::At(_, _, of)
        | Expr::Conv(_, _, of)
        | Expr::Bits(_, _, of)
        | Expr::Unary(_, _, of)
        | Expr::IsNull(of)
        | Expr::NotNull(of)
        | Expr::NewArray(_, of)
        | Expr::Stackalloc(_, of)
        | Expr::NewList(_, of)
        | Expr::Length(of)
        | Expr::Ref(of)
        | Expr::Addr(of)
        | Expr::As(_, of) => within(of, seen),
        Expr::Binary(_, _, left, right)
        | Expr::AndAlso(left, right)
        | Expr::OrElse(left, right)
        | Expr::Index(left, right) => {
            within(left, seen);
            within(right, seen);
        }
        Expr::If(_, condition, yes, no) => {
            within(condition, seen);
            within(yes, seen);
            within(no, seen);
        }
        Expr::Block(first, value, _) => {
            each(first, seen);
            value.iter().for_each(|value| within(value, seen));
        }
        Expr::Body(body, _) => each(body, seen),
        Expr::Call(_, given) => {
            for arg in given {
                if let Arg::Value(value) = arg {
                    within(value, seen);
                }
            }
        }
        Expr::New(_, set) => set.iter().for_each(|(_, value)| within(value, seen)),
        Expr::Builtin(_, given) | Expr::Math(_, given) | Expr::Vector(_, _, given) => {
            given.iter().for_each(|one| within(one, seen));
        }
        Expr::Engine(_, _, numbers, texts) => {
            numbers.iter().for_each(|(_, value)| within(value, seen));
            texts.iter().for_each(|text| within(text, seen));
        }
    }
    seen(of);
}
