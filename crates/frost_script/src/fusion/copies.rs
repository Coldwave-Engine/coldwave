//! The second copy of each method a `try` can reach, in which a stop goes back to the
//! caller instead of trapping (`emit/caught.rs` writes them and says why).
use std::collections::{HashMap, HashSet};

use super::fold::{block, calls, expr as again, Calls, Rewrite};
use crate::fusion::tree::{Arg, Binary, Builtin, Expr, Function, Module, Param, Scalar, Stmt, Type};

/// What a copy of a method that gives a stop back to its caller is named after
/// (`emit/caught.rs`): no name of a script's has `~` in it.
pub const CAUGHT: &str = "~caught";

/// Every call inside a `try`.
struct Tried(Vec<String>);

impl Rewrite for Tried {
    fn after(&mut self, expr: Expr) -> Expr {
        if let Expr::Builtin(Builtin::Try, given) = &expr {
            let mut found = Calls(Vec::new());
            given.iter().for_each(|one| drop(again(&mut found, one)));
            self.0.extend(found.0);
        }
        expr
    }
}

/// Every call of one of `these` made a call of its copy.
struct Copies<'a>(&'a HashSet<String>);

impl Rewrite for Copies<'_> {
    fn after(&mut self, expr: Expr) -> Expr {
        match expr {
            Expr::Call(name, given) if self.0.contains(&name) => Expr::Call(name + CAUGHT, given),
            other => other,
        }
    }
}

/// The same, inside each `try` only.
struct Within<'a>(&'a HashSet<String>);

impl Rewrite for Within<'_> {
    fn after(&mut self, expr: Expr) -> Expr {
        match expr {
            Expr::Builtin(Builtin::Try, given) => {
                Expr::Builtin(Builtin::Try, given.iter().map(|one| again(&mut Copies(self.0), one)).collect())
            }
            other => other,
        }
    }
}

/// Every method a `try` can reach: what one calls, and what those call.
fn reached(module: &Module) -> HashSet<String> {
    let by: HashMap<&str, &Function> = module.functions.iter().map(|f| (f.name.as_str(), f)).collect();
    let mut next = Vec::new();
    for function in &module.functions {
        let mut tried = Tried(Vec::new());
        block(&mut tried, &function.body);
        next.extend(tried.0);
    }
    let mut reached: HashSet<String> = HashSet::new();
    while let Some(name) = next.pop() {
        if let Some(function) = by.get(name.as_str()).filter(|_| reached.insert(name.clone())) {
            next.extend(calls(function));
        }
    }
    reached
}

/// What the version of a method that gives back what it had written when it stopped is
/// named after (`emit/caught.rs`).
pub const GIVEN: &str = "~given";

/// A method that hands values back beside what it returns, as the walk writes one: its
/// result is a struct with `Self` (a struct's method that changes the struct) or `O0`,
/// `O1`... (a `ref` or an `out`), each returned from a local of that name.
struct Gives {
    /// How many parameters the method itself has.
    takes: usize,
    /// Each `out`: its field of the result, its local, its type, and its first value. A
    /// `ref` and `this` are parameters already; an `out` is a local the method begins.
    outs: Vec<(String, String, Type, Expr)>,
    /// What the result is made of when the method stopped: every field as it stood.
    left: Expr,
}

fn handed(field: &str) -> bool {
    field == "Self"
        || (field.len() > 1 && field.starts_with('O') && field[1..].bytes().all(|b| b.is_ascii_digit()))
}

/// The value of a type that is nothing: what a result the caller never reads is given.
fn zero(module: &Module, of: &Type) -> Option<Expr> {
    Some(match of {
        Type::Scalar(scalar) => Expr::Const(*scalar, 0),
        Type::Struct(name) => {
            let fields = &module.structure(name).filter(|one| !one.object)?.fields;
            let set: Option<Vec<_>> =
                fields.iter().map(|(field, of)| Some((field.clone(), zero(module, of)?))).collect();
            Expr::New(name.clone(), set?)
        }
        Type::Object(_) | Type::Array(_) | Type::List(_) | Type::Str => Expr::Null(of.clone()),
        Type::Span(element) => Expr::Builtin(Builtin::Span, vec![Expr::Null(Type::Array(element.clone()))]),
        Type::Ref(_) => return None,
    })
}

/// The first `return` of the method's own result in these statements: what it is made of.
fn returned<'a>(body: &'a [Stmt], result: &str) -> Option<&'a [(String, Expr)]> {
    body.iter().find_map(|one| match one {
        Stmt::Return(_, Some(Expr::New(name, set))) if name == result => Some(set.as_slice()),
        Stmt::If(_, _, yes, no) => returned(yes, result).or_else(|| returned(no, result)),
        Stmt::While(_, _, body) | Stmt::For(_, _, _, _, body) | Stmt::Each(_, _, _, _, body) => {
            returned(body, result)
        }
        Stmt::Loop(_, before, _, bottom, body) => {
            returned(before, result).or_else(|| returned(bottom, result)).or_else(|| returned(body, result))
        }
        Stmt::Do(_, Expr::Builtin(Builtin::Try, given)) => match given.as_slice() {
            [_, Expr::Block(body, _, _)] => returned(body, result),
            _ => None,
        },
        _ => None,
    })
}

fn gives(module: &Module, function: &Function) -> Option<Gives> {
    let Some(Type::Struct(result)) = &function.returns else { return None };
    let fields = &module.structure(result).filter(|one| !one.object)?.fields;
    if !fields.iter().any(|(field, _)| handed(field)) {
        return None;
    }
    let made = returned(&function.body, result)?;
    let mut outs = Vec::new();
    let mut left = Vec::new();
    for (field, of) in fields {
        if !handed(field) {
            left.push((field.clone(), zero(module, of)?));
            continue;
        }
        let Some((_, Expr::Local(local))) = made.iter().find(|(name, _)| name == field) else { return None };
        left.push((field.clone(), Expr::Local(local.clone())));
        let mine = |param: &Param| matches!(param, Param::Value(name, _) if name == local);
        if function.params.iter().any(mine) {
            continue;
        }
        // An `out`: a local the method begins with nothing in it.
        let begun = function.body.iter().find_map(|one| match one {
            Stmt::Let(_, name, of, first) if name == local => Some((of.clone(), first.clone())),
            _ => None,
        });
        let (of, first) = begun?;
        outs.push((field.clone(), local.clone(), of, first));
    }
    Some(Gives { takes: function.params.len(), outs, left: Expr::New(result.clone(), left) })
}

/// Every call of one of `these` that is written as the walk writes one (`(let CALL RESULT
/// (call F ...))`, then what the method handed back written where it goes) made a call of
/// the version that gives back what it had written: handed where each `out` goes as it is
/// now, its stop taken up after the call and thrown again after what was handed back is
/// written.
struct Sites<'a>(&'a HashMap<String, Gives>);

impl Rewrite for Sites<'_> {
    fn after(&mut self, expr: Expr) -> Expr {
        let Expr::Block(body, value, of) = expr else { return expr };
        let back = |one: &Stmt, call: &str| match one {
            Stmt::Set(_, _, Expr::Field(from, field)) | Stmt::Let(_, _, _, Expr::Field(from, field)) => {
                handed(field) && **from == Expr::Local(call.to_owned())
            }
            _ => false,
        };
        let mut written = Vec::with_capacity(body.len());
        let mut rest = body.into_iter().peekable();
        while let Some(one) = rest.next() {
            let (line, call, result, name, mut given) = match one {
                Stmt::Let(line, call, result, Expr::Call(name, given))
                    if self.0.get(&name).is_some_and(|gives| gives.takes == given.len()) =>
                {
                    (line, call, result, name, given)
                }
                other => {
                    written.push(other);
                    continue;
                }
            };
            let mut afters = Vec::new();
            while let Some(after) = rest.next_if(|after| back(after, &call)) {
                afters.push(after);
            }
            for (field, _, _, first) in &self.0[&name].outs {
                let place = afters.iter().find_map(|after| match after {
                    Stmt::Set(_, place, Expr::Field(_, from)) if from == field => Some(place.clone()),
                    _ => None,
                });
                given.push(Arg::Value(place.unwrap_or_else(|| first.clone())));
            }
            let took = format!("{call}~took");
            written.push(Stmt::Let(line, call, result, Expr::Call(name + GIVEN, given)));
            written.push(Stmt::Do(line, Expr::Builtin(Builtin::Take, vec![Expr::Local(took.clone())])));
            written.extend(afters);
            let any = Expr::Binary(
                Binary::Ne,
                Scalar::I32,
                Box::new(Expr::Local(took.clone())),
                Box::new(Expr::Const(Scalar::I32, 0)),
            );
            let again = Stmt::Do(line, Expr::Builtin(Builtin::Rethrow, vec![Expr::Local(took)]));
            written.push(Stmt::If(line, any, vec![again], Vec::new()));
        }
        Expr::Block(written, value, of)
    }
}

/// The same, inside each `try` only.
struct Tries<'a>(&'a HashMap<String, Gives>);

impl Rewrite for Tries<'_> {
    fn after(&mut self, expr: Expr) -> Expr {
        match expr {
            Expr::Builtin(Builtin::Try, given) => {
                Expr::Builtin(Builtin::Try, given.iter().map(|one| again(&mut Sites(self.0), one)).collect())
            }
            other => other,
        }
    }
}

/// What a method had written when it stopped is the caller's to see: under .NET a `ref`,
/// an `out` and the struct a method changes are the caller's own places, written as the
/// method writes them, and a `catch` or a `finally` finds them so. The trees hand such a
/// value back with what the method returns, which a method that stops never does. So
/// every such method a `try` can reach is given a version (named with [`GIVEN`]) that
/// catches its own stop, leaves it on its way and returns what it had written as it
/// stood; and every call of one, inside a `try` or in a method a `try` reaches, is made a
/// call of that version, which writes back what was handed back and then throws the stop
/// again. An `out` is handed in as it is where it goes, so that one the method never wrote
/// is written back as it was. A module with no such method under a `try` is left as it is.
/// Before folding: a folded method is statements of its caller's, and these with it.
pub fn given(module: &mut Module) {
    // Done once: a module that has its versions is left as it is.
    if module.functions.iter().any(|function| function.name.contains(GIVEN)) {
        return;
    }
    let reached = reached(module);
    let found: HashMap<String, Gives> = module
        .functions
        .iter()
        .filter(|function| reached.contains(&function.name))
        .filter_map(|function| Some((function.name.clone(), gives(module, function)?)))
        .collect();
    if found.is_empty() {
        return;
    }
    for function in &mut module.functions {
        function.body = if reached.contains(&function.name) {
            block(&mut Sites(&found), &function.body)
        } else {
            block(&mut Tries(&found), &function.body)
        };
    }
    let mut versions = Vec::new();
    for function in module.functions.iter().filter(|function| found.contains_key(&function.name)) {
        let gives = &found[&function.name];
        let mut params = function.params.clone();
        params.extend(gives.outs.iter().map(|(_, local, of, _)| Param::Value(local.clone(), of.clone())));
        let begins =
            |one: &Stmt| matches!(one, Stmt::Let(_, name, ..) if gives.outs.iter().any(|out| out.1 == *name));
        let body: Vec<Stmt> = function.body.iter().filter(|one| !begins(one)).cloned().collect();
        let stopped = "stopped~".to_owned();
        let tried =
            Expr::Builtin(Builtin::Try, vec![Expr::Local(stopped.clone()), Expr::Block(body, None, None)]);
        versions.push(Function {
            name: function.name.clone() + GIVEN,
            entry: false,
            params,
            returns: function.returns.clone(),
            body: vec![
                Stmt::Do(0, tried),
                Stmt::Do(0, Expr::Builtin(Builtin::Defer, vec![Expr::Local(stopped)])),
                Stmt::Return(0, Some(gives.left.clone())),
            ],
        });
    }
    module.functions.extend(versions);
}

/// A module whose every method a `try` can reach has a second copy, named with [`CAUGHT`],
/// which the `try` and the other copies call: a stop inside a copy goes back to its
/// caller, where one outside traps as it ever did. None for a module with no `try`
/// that calls anything: its methods are as they were.
pub fn copied(module: &Module) -> Option<Module> {
    let reached = reached(module);
    if reached.is_empty() {
        return None;
    }
    let mut copied = module.clone();
    for function in &mut copied.functions {
        function.body = block(&mut Within(&reached), &function.body);
    }
    for function in module.functions.iter().filter(|f| reached.contains(&f.name)) {
        copied.functions.push(Function {
            name: function.name.clone() + CAUGHT,
            entry: false,
            params: function.params.clone(),
            returns: function.returns.clone(),
            body: block(&mut Copies(&reached), &function.body),
        });
    }
    Some(copied)
}
