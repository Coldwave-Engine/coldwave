//! A static field read once a loop (docs/fusion-native.md, "The optimiser"): a counted
//! loop that reads an array or a list a static field holds, and that cannot write the
//! field, is given the field's value in a local of its own before it starts, and reads
//! that. The local is then a local like any other, so the index its counter keeps inside
//! the array is proved there (`emit/sure.rs`) as it is for an array made in the method.
//!
//! **What is proved of the field `s`**, for one counted loop (`for` from, to, body):
//!
//! - it holds an array or a list: an address, whose length an array never changes and
//!   whose count `sure.rs` holds a list to as it does a local's;
//! - nothing in the bound or the body writes it: no `s = ...` there, in a method folded
//!   into it too, and no call of a method that was not folded (any of them may write any
//!   static field), nor the engine's own trees that find things by their address;
//! - no `ref` to it is taken anywhere in the method, so no local stands for it.
//!
//! Then each read of `s` in the loop gives what the read before the loop gave. Reading a
//! static field never stops a step, so the read moved before the loop stops nothing that
//! did not stop: what stopped on none, an index or a count stops where it did, on its own
//! line, since the check is still made where `s` is used.
//!
//! The idea is NetWasm's (`Analysis/LoopInvariantFields/`, a field a loop never writes read
//! once before it; its Community License: nothing of it is copied). There it is any field
//! of any object, with a proof of what the loop writes; here it is a static field alone,
//! which no other name can reach but a `ref` (refused here) and a call (refused here).
use crate::fusion::fold::{self, Rewrite};
use crate::fusion::tree::{Expr, Function, Module, Stmt, Type};

/// Whether anything in these trees may write the static field `name`, or is a call that
/// may.
struct Writes<'n> {
    name: &'n str,
    found: bool,
}

impl Rewrite for Writes<'_> {
    fn after(&mut self, expr: Expr) -> Expr {
        let static_ref = |of: &Expr| {
            let mut base = of;
            while let Expr::Field(inner, _) | Expr::Index(inner, _) | Expr::NotNull(inner) = base {
                base = inner;
            }
            matches!(base, Expr::Static(name) if name == self.name)
        };
        self.found |= match &expr {
            Expr::Call(..) | Expr::Addr(_) | Expr::As(..) | Expr::Area(_) => true,
            Expr::Ref(of) => static_ref(of),
            _ => false,
        };
        expr
    }
}

fn writes(name: &str, stmts: &[Stmt], exprs: &[&Expr]) -> bool {
    let mut found = Writes { name, found: false };
    fold::block(&mut found, stmts);
    for expr in exprs {
        fold::expr(&mut found, expr);
    }
    found.found
        || stmts.iter().any(|stmt| sets(stmt, name))
        || exprs.iter().any(|expr| inner_sets(expr, name))
}

/// Whether a statement, or one inside it, is `name = ...` of the static field.
fn sets(stmt: &Stmt, name: &str) -> bool {
    let all = |body: &[Stmt]| body.iter().any(|stmt| sets(stmt, name));
    match stmt {
        Stmt::Set(_, Expr::Static(set), value) => set == name || inner_sets(value, name),
        Stmt::Set(_, place, value) => inner_sets(place, name) || inner_sets(value, name),
        Stmt::Let(_, _, _, value) | Stmt::Do(_, value) => inner_sets(value, name),
        Stmt::Return(_, value) => value.as_ref().is_some_and(|value| inner_sets(value, name)),
        Stmt::If(_, condition, yes, no) => inner_sets(condition, name) || all(yes) || all(no),
        Stmt::While(_, condition, body) => inner_sets(condition, name) || all(body),
        Stmt::For(_, _, from, to, body) => inner_sets(from, name) || inner_sets(to, name) || all(body),
        Stmt::Loop(_, before, condition, after, body) => {
            all(before) || condition.as_ref().is_some_and(|c| inner_sets(c, name)) || all(after) || all(body)
        }
        Stmt::Each(_, _, _, over, body) => inner_sets(over, name) || all(body),
        Stmt::Break(_) | Stmt::Continue(_) | Stmt::Stop(_) => false,
    }
}

/// Whether an expression holds statements (a folded method) that set the field.
fn inner_sets(expr: &Expr, name: &str) -> bool {
    struct Found<'n>(&'n str, bool);
    impl Rewrite for Found<'_> {
        fn after(&mut self, expr: Expr) -> Expr {
            if let Expr::Block(body, ..) | Expr::Body(body, _) = &expr {
                self.1 |= body.iter().any(|stmt| sets(stmt, self.0));
            }
            expr
        }
    }
    let mut found = Found(name, false);
    fold::expr(&mut found, expr);
    found.1
}

/// Every read of the static field `from` written as the local `to`.
struct Renamed<'n> {
    from: &'n str,
    to: &'n str,
}

impl Rewrite for Renamed<'_> {
    fn after(&mut self, expr: Expr) -> Expr {
        match expr {
            Expr::Static(name) if name == self.from => Expr::Local(self.to.to_owned()),
            other => other,
        }
    }
}

/// The static fields `expr` and `body` read.
fn read(stmts: &[Stmt], exprs: &[&Expr]) -> Vec<String> {
    struct Read(Vec<String>);
    impl Rewrite for Read {
        fn after(&mut self, expr: Expr) -> Expr {
            if let Expr::Static(name) = &expr {
                if !self.0.contains(name) {
                    self.0.push(name.clone());
                }
            }
            expr
        }
    }
    let mut read = Read(Vec::new());
    fold::block(&mut read, stmts);
    for expr in exprs {
        fold::expr(&mut read, expr);
    }
    read.0
}

struct Hoisting<'m> {
    module: &'m Module,
    /// The static fields a `ref` is taken to anywhere in the method.
    reffed: Vec<String>,
    /// How many locals were made, for their names.
    made: usize,
}

impl Hoisting<'_> {
    fn block(&mut self, body: Vec<Stmt>) -> Vec<Stmt> {
        let mut out = Vec::with_capacity(body.len());
        for stmt in body {
            match stmt {
                Stmt::For(line, counter, from, to, body) => {
                    let mut lets = Vec::new();
                    let (mut to, mut body) = (to, body);
                    for name in read(&body, &[&to]) {
                        let Some((_, of)) = self.module.statics.iter().find(|(known, _)| *known == name)
                        else {
                            continue;
                        };
                        if !matches!(of, Type::Array(_) | Type::List(_))
                            || self.reffed.contains(&name)
                            || writes(&name, &body, &[&to, &from])
                        {
                            continue;
                        }
                        self.made += 1;
                        let local = format!("{name}~once{}", self.made);
                        let mut renamed = Renamed { from: &name, to: &local };
                        to = fold::expr(&mut renamed, &to);
                        body = fold::block(&mut renamed, &body);
                        lets.push(Stmt::Let(line, local, of.clone(), Expr::Static(name)));
                    }
                    let body = self.block(body);
                    out.extend(lets);
                    out.push(Stmt::For(line, counter, from, to, body));
                }
                Stmt::If(line, condition, yes, no) => {
                    let yes = self.block(yes);
                    out.push(Stmt::If(line, condition, yes, self.block(no)));
                }
                Stmt::While(line, condition, body) => {
                    out.push(Stmt::While(line, condition, self.block(body)))
                }
                Stmt::Loop(line, before, condition, after, body) => {
                    let before = self.block(before);
                    let after = self.block(after);
                    out.push(Stmt::Loop(line, before, condition, after, self.block(body)));
                }
                Stmt::Each(line, name, of, over, body) => {
                    out.push(Stmt::Each(line, name, of, over, self.block(body)))
                }
                other => out.push(other),
            }
        }
        out
    }
}

/// The static fields a `ref` is taken to in a method.
fn reffed(function: &Function) -> Vec<String> {
    struct Reffed(Vec<String>);
    impl Rewrite for Reffed {
        fn after(&mut self, expr: Expr) -> Expr {
            if let Expr::Ref(of) = &expr {
                let mut base = &**of;
                while let Expr::Field(inner, _) | Expr::Index(inner, _) | Expr::NotNull(inner) = base {
                    base = inner;
                }
                if let Expr::Static(name) = base {
                    self.0.push(name.clone());
                }
            }
            expr
        }
    }
    let mut found = Reffed(Vec::new());
    fold::block(&mut found, &function.body);
    found.0
}

/// Every counted loop of the module that reads an array or a list a static field holds,
/// and cannot write the field, reads it once, before it starts.
pub fn hoist(module: &mut Module) {
    let bodies: Vec<Vec<Stmt>> = module
        .functions
        .iter()
        .map(|function| {
            let mut hoisting = Hoisting { module, reffed: reffed(function), made: 0 };
            hoisting.block(function.body.clone())
        })
        .collect();
    for (function, body) in module.functions.iter_mut().zip(bodies) {
        function.body = body;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many loops of these trees' method `f` read the static field `S.a` once.
    fn hoisted(body: &str) -> usize {
        let source = format!(
            "(static S.a i32[])
(fn far (params (value deep i32)) (returns i32)
  (if 1 (bin gt i32 (local deep) (i32 0)) ((return 1 (call far (bin sub i32 (local deep) (i32 1))))) ())
  (set 1 (static S.a) (newarray i32 (i32 1)))
  (return 1 (i32 0)))
(fn f entry (params (value n i32)) (returns i32)
  (let 0 t i32 (i32 0))
  {body}
  (return 9 (local t)))"
        );
        let mut module = crate::fusion::read::read(&crate::fusion::text::parse(&source).unwrap()).unwrap();
        hoist(&mut module);
        let f = module.functions.iter().find(|one| one.name == "f").unwrap();
        format!("{:?}", f.body).matches("Let(1, \"S.a~once").count()
    }

    #[test]
    fn a_static_array_is_read_once_a_loop_only_where_the_loop_cannot_write_the_field() {
        let read = "(set 2 (local t) (bin add i32 (local t) (index (static S.a) (local i))))";
        // Up to its length, or to another bound, and in a loop inside.
        assert_eq!(hoisted(&format!("(for 1 i (i32 0) (length (static S.a)) {read})")), 1);
        assert_eq!(hoisted(&format!("(for 1 i (i32 0) (local n) {read})")), 1);
        assert_eq!(hoisted(&format!("(for 1 r (i32 0) (local n) (for 2 i (i32 0) (local n) {read}))")), 1);
        for (why, body) in [
            ("written", format!("(for 1 i (i32 0) (local n) {read} (set 3 (static S.a) (newarray i32 (i32 1))))")),
            ("a call", format!("(for 1 i (i32 0) (local n) {read} (do 3 (call far (i32 2))))")),
            (
                "written by a folded method",
                format!("(for 1 i (i32 0) (local n) {read} (do 3 (seq i32 ((set 3 (static S.a) (newarray i32 (i32 1)))) (i32 0))))"),
            ),
            ("taken by ref", format!("(let 1 r i32[]& (ref (static S.a))) (for 1 i (i32 0) (local n) {read})")),
            ("not a loop that counts", format!("(while 1 (bin lt i32 (local t) (local n)) {read})")),
        ] {
            assert_eq!(hoisted(&body), 0, "{why}");
        }
    }
}
