//! What the lowering's program gets before it is written (`lowered::program`): its
//! functions' slots renumbered, and the tables only the engine reads made constants.

use std::rc::Rc;

use frost_ui::screens::form::{literal, Expr, Func, Lib, Stmt};

/// The children of an expression, each to be changed where it is.
fn inner(e: &mut Expr, each: &mut impl FnMut(&mut Expr)) {
    match e {
        Expr::Index(a, b) => {
            each(a);
            each(b);
        }
        Expr::Call(f, args) => {
            each(f);
            args.iter_mut().for_each(each);
        }
        Expr::Lib(_, args) | Expr::Component(_, args) | Expr::List(args) => args.iter_mut().for_each(each),
        Expr::Not(a) | Expr::Neg(a) | Expr::Len(a) => each(a),
        Expr::Bin(_, a, b) => {
            each(a);
            each(b);
        }
        Expr::If(c, a, b) => {
            each(c);
            each(a);
            each(b);
        }
        Expr::Record(fields) => fields.iter_mut().for_each(|(_, v)| each(v)),
        Expr::Func(_)
        | Expr::Nil
        | Expr::Bool(_)
        | Expr::Num(_)
        | Expr::Str(_)
        | Expr::Slot(_)
        | Expr::Konst(_) => {}
    }
}

/// The expressions and statements a statement holds, each to be changed where it is.
fn inner_stmt(s: &mut Stmt, expr: &mut impl FnMut(&mut Expr), stmt: &mut impl FnMut(&mut Stmt)) {
    match s {
        Stmt::Local(_, e) | Stmt::Do(e) | Stmt::Return(Some(e)) => expr(e),
        Stmt::Return(None) => {}
        Stmt::If(c, a, b) => {
            expr(c);
            a.iter_mut().chain(b.iter_mut()).for_each(stmt);
        }
        Stmt::Each(_, _, list, body) => {
            expr(list);
            body.iter_mut().for_each(stmt);
        }
    }
}

fn renumber(e: &mut Expr, map: &[u16]) {
    match e {
        Expr::Slot(at) => *at = map[*at as usize],
        // A function inside names this one's slots only by its captures.
        Expr::Func(f) => {
            let f = Rc::make_mut(f);
            f.captures.iter_mut().for_each(|at| *at = map[*at as usize]);
        }
        e => inner(e, &mut |e| renumber(e, map)),
    }
}

pub(crate) fn renumber_stmt(s: &mut Stmt, map: &[u16]) {
    match s {
        Stmt::Local(at, _) => *at = map[*at as usize],
        Stmt::Each(at, item, _, _) => (*at, *item) = (map[*at as usize], map[*item as usize]),
        _ => {}
    }
    inner_stmt(s, &mut |e| renumber(e, map), &mut |s| renumber_stmt(s, map));
}

/// The tables a component's function gives `R.look` and `R.rows`, made constants (below)
/// into `k`, numbered after the screen's `own` constants: equal tables are one constant in
/// the whole program (`frost_ui::screens::form::assemble`).
pub(crate) fn hoist(f: &mut Func, own: usize, k: &mut Vec<Expr>) {
    hoisted_func(f, &mut (own, k));
}

// The tables the lowering writes as arguments of `R.look` (a node's looks) and `R.rows` (a
// row's root nodes) are made once, as constants, not at every render. Only those two
// calls ever read them and neither keeps them, so no screen's code can hold one or compare
// it: what a table literal the author wrote is (a fresh value each render) is untouched.

fn hoisted_func(f: &mut Func, k: &mut (usize, &mut Vec<Expr>)) {
    f.body.iter_mut().for_each(|s| hoisted_stmt(s, k));
}

fn hoisted_stmt(s: &mut Stmt, k: &mut (usize, &mut Vec<Expr>)) {
    match s {
        Stmt::Local(_, e) | Stmt::Do(e) | Stmt::Return(Some(e)) => hoisted(e, k),
        Stmt::Return(None) => {}
        Stmt::If(c, a, b) => {
            hoisted(c, k);
            a.iter_mut().chain(b.iter_mut()).for_each(|s| hoisted_stmt(s, k));
        }
        Stmt::Each(_, _, list, body) => {
            hoisted(list, k);
            body.iter_mut().for_each(|s| hoisted_stmt(s, k));
        }
    }
}

fn hoisted(e: &mut Expr, k: &mut (usize, &mut Vec<Expr>)) {
    match e {
        Expr::Lib(lib @ (Lib::Look | Lib::Rows), args) => {
            let table = if *lib == Lib::Look { 2 } else { 3 };
            for (at, arg) in args.iter_mut().enumerate() {
                match arg {
                    Expr::List(_) | Expr::Record(_) if at == table && literal(arg) => {
                        let made = std::mem::replace(arg, Expr::Konst((k.0 + k.1.len()) as u16));
                        k.1.push(made);
                    }
                    arg => hoisted(arg, k),
                }
            }
        }
        Expr::Func(f) => hoisted_func(Rc::make_mut(f), k),
        e => inner(e, &mut |e| hoisted(e, k)),
    }
}
