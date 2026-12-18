//! Arrays of linked lists: whole numbers each -1 or below `n` (docs/fusion-native.md,
//! "Checks proved away": the value-range proof).
//!
//! A list kept in arrays (Boids' `heads` and `nexts`: each element the next index, or -1
//! at the end) is walked by `while (j != -1) { ..xs[j].. j = nexts[j]; }`, and every `xs[j]`
//! compared `j` with `n` although every element of both arrays is -1 or below `n`. This
//! finds such a family of arrays in a method ([`family`]), and `sure.rs` then knows a local
//! given one of their elements as -1 or below `n` (**ranged**), and below `n` inside a
//! `while` on it being not -1, whose body writes it only with such elements.
//!
//! An `int[]` local is of the family for `n` when all of this holds of the method's trees:
//!
//! 1. it is named once, made `new int[n]` with `n` a local named once and never written,
//!    or `new int[k]` whose zeros a fill overwrites (4.), and never written itself;
//! 2. it never leaves: its name, or another name given to it (a local named once with it
//!    and never written), is only ever the array of an element read or written, of a
//!    length, of a test for none, or what such another name is given. Not given to a call
//!    (one not folded), not taken by `ref`, not returned, stored or compared;
//! 3. every element written is given -1, an element of an array of the family, or the
//!    counter of a counted loop around the write from a written number not below zero to
//!    `n` (each through locals named once with them and never written): a fixpoint drops
//!    an array with any other write, and those that wrote its elements;
//! 4. made `new int[k]`, the first statement after it that names it is `Array.Fill(a, -1)`
//!    as folded: names given to it, a test for none that stops, and one counted loop from 0
//!    to its length that writes each element -1, before any other use. Made `new int[n]`,
//!    its zeros are below `n` whenever it has an element.
//!
//! The step stops where it would have (an index past an array, a none) all the same: the
//! proof only removes the compare of an index it shows is below `n`.
use super::stmt::inside;
use crate::fusion::tree::{Arg, Expr, Module, Param, Scalar, Stmt, Type};
use std::collections::HashMap;

/// A counted loop around a place: its counter, from, to.
type Around<'t> = (&'t str, &'t Expr, &'t Expr);

/// What the walk of a method found.
#[derive(Default)]
struct Seen<'t> {
    /// The module, whose `Array.Fill` of whole numbers a call may be ([`filling`]).
    module: Option<&'t Module>,
    /// Each local's `let`s, with their values.
    lets: HashMap<&'t str, Vec<&'t Expr>>,
    /// Locals written, or named by a loop or a `foreach`.
    written: Vec<&'t str>,
    /// How often each local is read, and how often as an array's own name (2. above).
    read: HashMap<&'t str, usize>,
    placed: HashMap<&'t str, usize>,
    /// The counters of counted loops, once a loop.
    counters: Vec<&'t str>,
    /// Locals taken by `ref` through an element.
    taken: Vec<&'t str>,
    /// Each element written: the array's local, the value, the counted loops around it.
    stores: Vec<(&'t str, &'t Expr, Vec<Around<'t>>)>,
}

impl<'t> Seen<'t> {
    fn stmts(&mut self, body: &'t [Stmt], around: &mut Vec<Around<'t>>) {
        for stmt in body {
            self.stmt(stmt, around);
        }
    }

    fn stmt(&mut self, stmt: &'t Stmt, around: &mut Vec<Around<'t>>) {
        match stmt {
            Stmt::Let(_, name, _, value) => {
                self.lets.entry(name).or_default().push(value);
                if let Expr::Local(given) = value {
                    *self.placed.entry(given).or_default() += 1;
                }
                self.expr(value, around);
            }
            Stmt::Set(_, place, value) => {
                match place {
                    Expr::Local(name) => self.written.push(name),
                    Expr::Index(of, _) => {
                        if let Expr::Local(array) = &**of {
                            self.stores.push((array, value, around.clone()));
                        }
                    }
                    _ => {}
                }
                if !matches!(place, Expr::Local(_)) {
                    self.expr(place, around);
                }
                self.expr(value, around);
            }
            Stmt::Do(_, value) => self.expr(value, around),
            Stmt::Return(_, value) => value.iter().for_each(|value| self.expr(value, around)),
            Stmt::If(_, condition, yes, no) => {
                self.expr(condition, around);
                self.stmts(yes, around);
                self.stmts(no, around);
            }
            Stmt::While(_, condition, body) => {
                self.expr(condition, around);
                self.stmts(body, around);
            }
            Stmt::For(_, counter, from, to, body) => {
                self.written.push(counter);
                self.counters.push(counter);
                self.expr(from, around);
                self.expr(to, around);
                around.push((counter, from, to));
                self.stmts(body, around);
                around.pop();
            }
            Stmt::Loop(_, before, condition, after, body) => {
                self.stmts(before, around);
                condition.iter().for_each(|condition| self.expr(condition, around));
                self.stmts(after, around);
                self.stmts(body, around);
            }
            Stmt::Each(_, name, _, over, body) => {
                self.written.push(name);
                self.expr(over, around);
                self.stmts(body, around);
            }
            Stmt::Break(_) | Stmt::Continue(_) | Stmt::Stop(_) => {}
        }
    }

    fn expr(&mut self, expr: &'t Expr, around: &mut Vec<Around<'t>>) {
        match expr {
            Expr::Local(name) => *self.read.entry(name).or_default() += 1,
            Expr::Index(of, _) | Expr::Length(of) | Expr::IsNull(of) => {
                if let Expr::Local(array) = &**of {
                    *self.placed.entry(array).or_default() += 1;
                }
            }
            Expr::Ref(of) => {
                if let Expr::Index(array, _) = &**of {
                    if let Expr::Local(array) = &**array {
                        self.taken.push(array);
                    }
                }
            }
            _ => {}
        }
        if let Some((Expr::Local(array), value)) = self.module.and_then(|module| filling(module, expr)) {
            *self.placed.entry(array).or_default() += 1;
            self.stores.push((array, value, around.clone()));
        }
        let mut inner: Vec<&'t Expr> = Vec::new();
        let mut bodies: Vec<&'t [Stmt]> = Vec::new();
        match expr {
            Expr::Const(..) | Expr::Text(_) | Expr::Filled(..) | Expr::Static(_) | Expr::NewObject(_) => {}
            Expr::Out(_)
            | Expr::Area(_)
            | Expr::Local(_)
            | Expr::Kept(..)
            | Expr::Rows(_)
            | Expr::Len(..) => {}
            Expr::Null(_) => {}
            Expr::Field(of, _) | Expr::Lasting(of) | Expr::At(_, _, of) | Expr::Conv(_, _, of) => {
                inner.push(of)
            }
            Expr::Bits(_, _, of) | Expr::Unary(_, _, of) | Expr::IsNull(of) | Expr::NotNull(of) => {
                inner.push(of)
            }
            Expr::NewArray(_, of) | Expr::Stackalloc(_, of) | Expr::NewList(_, of) | Expr::Length(of) => {
                inner.push(of)
            }
            Expr::Ref(of) | Expr::Addr(of) | Expr::As(_, of) => inner.push(of),
            Expr::Binary(_, _, a, b) | Expr::AndAlso(a, b) | Expr::OrElse(a, b) | Expr::Index(a, b) => {
                inner.extend([&**a, &**b]);
            }
            Expr::If(_, a, b, c) => inner.extend([&**a, &**b, &**c]),
            Expr::Call(_, given) => {
                inner.extend(given.iter().filter_map(|arg| match arg {
                    Arg::Value(value) => Some(value),
                    _ => None,
                }));
            }
            Expr::New(_, set) => inner.extend(set.iter().map(|(_, value)| value)),
            Expr::Block(first, value, _) => {
                bodies.push(first);
                inner.extend(value.iter().map(|value| &**value));
            }
            Expr::Body(body, _) => bodies.push(body),
            Expr::Builtin(_, given) | Expr::Math(_, given) | Expr::Vector(_, _, given) => inner.extend(given),
            Expr::Engine(_, _, numbers, texts) => {
                inner.extend(numbers.iter().map(|(_, value)| value));
                inner.extend(texts);
            }
        }
        for one in inner {
            self.expr(one, around);
        }
        for body in bodies {
            self.stmts(body, around);
        }
    }

    /// A local named once and never written: its one value.
    fn once(&self, name: &str) -> Option<&'t Expr> {
        match self.lets.get(name).map(Vec::as_slice) {
            Some([value]) if !self.written.contains(&name) => Some(value),
            _ => None,
        }
    }

    /// What `value` is, through locals named once with it and never written.
    fn through(&self, mut value: &'t Expr) -> &'t Expr {
        for _ in 0..16 {
            match value {
                Expr::Local(name) => match self.once(name) {
                    Some(given) => value = given,
                    None => return value,
                },
                _ => return value,
            }
        }
        value
    }

    /// The array a local is another name of (or itself).
    fn root<'a>(&'a self, name: &'a str) -> &'a str {
        let mut at = name;
        for _ in 0..16 {
            match self.once(at) {
                Some(Expr::Local(given)) => at = given,
                _ => break,
            }
        }
        at
    }
}

/// `Array.Fill(array, value)` of whole numbers, by what the called method is: a counted loop
/// from 0 to its array's length that writes each element the value and does nothing else
/// (the engine's `FusedList.Fill`, a call where it is not folded). Its array and value.
fn filling<'t>(module: &'t Module, call: &'t Expr) -> Option<(&'t Expr, &'t Expr)> {
    let Expr::Call(name, given) = call else { return None };
    let [Arg::Value(array), Arg::Value(value)] = &given[..] else { return None };
    let callee = module.functions.iter().find(|function| function.name == *name)?;
    let [Param::Value(a, Type::Array(element)), Param::Value(v, _)] = &callee.params[..] else { return None };
    let [Stmt::For(_, at, Expr::Const(Scalar::I32, 0), Expr::Length(to), body)] = &callee.body[..] else {
        return None;
    };
    let [Stmt::Set(_, Expr::Index(of, index), written)] = &body[..] else { return None };
    let local = |expr: &Expr, name: &str| matches!(expr, Expr::Local(one) if one == name);
    let fits = **element == Type::Scalar(Scalar::I32)
        && local(to, a)
        && local(of, a)
        && local(index, at)
        && local(written, v)
        && a != v
        && at != a
        && at != v;
    fits.then_some((array, value))
}

/// Whether `-1` is what `value` is.
fn minus_one(value: &Expr) -> bool {
    matches!(value, Expr::Const(Scalar::I32, bits) if *bits as u32 == u32::MAX)
}

/// Whether `stmt` is `Array.Fill(a, v)` of one of `names` (4. above), as a call or folded:
/// names given, a test for none that stops, then a counted loop from 0 to the length that
/// writes each element and does nothing else. What it writes is held as every element
/// written is (3.), so only -1 or a number below `n` keeps the array in the family.
fn fills(seen: &Seen, stmt: &Stmt, names: &[&str]) -> Option<bool> {
    let ours = |of: &Expr| matches!(of, Expr::Local(name) if names.contains(&seen.root(name)));
    match stmt {
        // Another name given to it, or a value that does not name it.
        Stmt::Let(_, _, _, Expr::Local(given)) if names.contains(&seen.root(given)) => Some(false),
        Stmt::Let(_, _, _, value) => (!mentions(value, names, seen)).then_some(false),
        Stmt::If(_, Expr::IsNull(of), yes, no)
            if ours(of) && matches!(yes[..], [Stmt::Stop(_)]) && no.is_empty() =>
        {
            Some(false)
        }
        Stmt::Do(_, call) if seen.module.and_then(|module| filling(module, call)).is_some() => {
            // Its value is held as every element written is (3.).
            let (array, _) = seen.module.and_then(|module| filling(module, call))?;
            ours(array).then_some(true)
        }
        Stmt::Do(_, Expr::Block(body, None, _) | Expr::Body(body, _)) => {
            for stmt in body {
                if fills(seen, stmt, names)? {
                    return Some(true);
                }
            }
            None
        }
        Stmt::For(_, at, Expr::Const(Scalar::I32, 0), Expr::Length(of), body) if ours(of) => {
            match &body[..] {
                [Stmt::Set(_, Expr::Index(array, index), _)]
                    if ours(array) && matches!(&**index, Expr::Local(i) if i == at) =>
                {
                    Some(true)
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether any of `names` (or another name of them) is in `expr`.
fn mentions(expr: &Expr, names: &[&str], seen: &Seen) -> bool {
    let mut look = Seen { module: seen.module, ..Seen::default() };
    look.expr(expr, &mut Vec::new());
    look.read.keys().chain(look.placed.keys()).any(|name| names.contains(&seen.root(name)))
}

/// Whether a statement names one of `names` (or another name of them).
fn named(stmt: &Stmt, names: &[&str], seen: &Seen) -> bool {
    let mut look = Seen { module: seen.module, ..Seen::default() };
    look.stmt(stmt, &mut Vec::new());
    look.read.keys().chain(look.placed.keys()).any(|name| names.contains(&seen.root(name)))
}

/// The statements after `let name = new int[k]` in the list it is in, wherever that is.
fn after_made<'t>(body: &'t [Stmt], name: &str) -> Option<&'t [Stmt]> {
    for (at, stmt) in body.iter().enumerate() {
        if matches!(stmt, Stmt::Let(_, bound, ..) if bound == name) {
            return Some(&body[at + 1..]);
        }
        let mut lists: Vec<&[Stmt]> = Vec::new();
        match stmt {
            Stmt::If(_, _, yes, no) => lists.extend([&yes[..], &no[..]]),
            Stmt::While(_, _, body) | Stmt::For(_, _, _, _, body) | Stmt::Each(_, _, _, _, body) => {
                lists.push(body)
            }
            Stmt::Loop(_, before, _, after, body) => lists.extend([&before[..], &after[..], &body[..]]),
            Stmt::Do(_, Expr::Block(body, ..) | Expr::Body(body, _)) => lists.push(body),
            _ => {}
        }
        if let Some(found) = lists.into_iter().find_map(|list| after_made(list, name)) {
            return Some(found);
        }
    }
    None
}

/// The arrays of a method whose every element is -1 or below a local, each with that
/// local: an array's own name and every other name given to it (above).
pub(super) fn family(module: &Module, body: &[Stmt]) -> Vec<(String, String)> {
    if !has_while(body) {
        return Vec::new();
    }
    let mut seen = Seen { module: Some(module), ..Seen::default() };
    seen.stmts(body, &mut Vec::new());
    let ints = |name: &str| matches!(seen.once(name), Some(Expr::NewArray(Type::Scalar(Scalar::I32), _)));
    let arrays: Vec<&str> = seen.lets.keys().copied().filter(|name| ints(name)).collect();
    let others = |array: &str| -> Vec<&str> {
        let mut all: Vec<&str> = seen.lets.keys().copied().filter(|name| seen.root(name) == array).collect();
        all.sort_unstable();
        all
    };
    // 1., 2.: named once, never written, never leaving under any of its names.
    let kept = |array: &str| {
        others(array).iter().all(|name| {
            !seen.written.contains(name)
                && !seen.taken.contains(name)
                && seen.read.get(name).copied().unwrap_or(0) == seen.placed.get(name).copied().unwrap_or(0)
        })
    };
    let mut found: Vec<(String, String)> = Vec::new();
    let mut lengths: Vec<&str> = arrays
        .iter()
        .filter_map(|array| match seen.once(array) {
            Some(Expr::NewArray(_, length)) => match &**length {
                Expr::Local(n) if seen.once(n).is_some() => Some(n.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    lengths.sort_unstable();
    lengths.dedup();
    for n in lengths {
        let mut members: Vec<&str> = arrays
            .iter()
            .copied()
            .filter(|array| kept(array) && found.iter().all(|(a, _)| a != array))
            .filter(|array| match seen.once(array) {
                Some(Expr::NewArray(_, length)) => match &**length {
                    Expr::Local(length) => length == n,
                    // 4.: its zeros overwritten before anything else names it.
                    _ => after_made(body, array).is_some_and(|after| {
                        let names = [*array];
                        after
                            .iter()
                            .find(|stmt| named(stmt, &names, &seen))
                            .is_some_and(|stmt| fills(&seen, stmt, &names) == Some(true))
                    }),
                },
                _ => false,
            })
            .collect();
        // 3.: a fixpoint over the elements written.
        loop {
            let fits = |value: &Expr, around: &[Around]| match seen.through(value) {
                value if minus_one(value) => true,
                Expr::Index(of, _) => matches!(&**of, Expr::Local(b) if members.contains(&seen.root(b))),
                // The innermost loop of that counter, which nothing else names or writes.
                Expr::Local(counter) => {
                    around.iter().rev().find(|(c, ..)| c == counter).is_some_and(|(c, from, to)| {
                        !seen.lets.contains_key(counter.as_str())
                            && seen.written.iter().filter(|w| *w == c).count()
                                == seen.counters.iter().filter(|w| *w == c).count()
                            && matches!(from, Expr::Const(Scalar::I32, bits) if (*bits as u32 as i32) >= 0)
                            && matches!(to, Expr::Local(bound) if bound == n)
                    })
                }
                _ => false,
            };
            let before = members.len();
            let dropped: Vec<&str> = members
                .iter()
                .copied()
                .filter(|array| {
                    seen.stores
                        .iter()
                        .any(|(stored, value, around)| seen.root(stored) == *array && !fits(value, around))
                })
                .collect();
            members.retain(|array| !dropped.contains(array));
            if members.len() == before {
                break;
            }
        }
        for array in members {
            for name in others(array) {
                found.push((name.to_owned(), n.to_owned()));
            }
        }
    }
    found
}

/// Whether there is a `while` among a method's statements (where a list is walked).
fn has_while(body: &[Stmt]) -> bool {
    body.iter().any(|stmt| match stmt {
        Stmt::While(..) => true,
        Stmt::If(_, _, yes, no) => has_while(yes) || has_while(no),
        Stmt::For(_, _, _, _, body) | Stmt::Each(_, _, _, _, body) => has_while(body),
        Stmt::Loop(_, before, _, after, body) => has_while(before) || has_while(after) || has_while(body),
        _ => false,
    })
}

/// Whether every write of `j` in a loop's body gives it an element of an array of the
/// family for `n`, and nothing else names it there.
pub(super) fn kept_ranged(body: &[Stmt], j: &str, n: &str, family: &[(String, String)]) -> bool {
    let ours = |value: &Expr| matches!(value, Expr::Index(of, _) if matches!(&**of, Expr::Local(b) if family.iter().any(|(a, m)| a == b && m == n)));
    body.iter().all(|stmt| match stmt {
        Stmt::Let(_, bound, _, value) => bound != j && !inside(value, j),
        Stmt::Set(_, Expr::Local(name), value) if name == j => ours(value) && !inside(value, j),
        Stmt::Set(_, place, value) => !inside(place, j) && !inside(value, j),
        Stmt::Do(_, value) => !inside(value, j),
        Stmt::Return(_, value) => value.as_ref().is_none_or(|value| !inside(value, j)),
        Stmt::If(_, condition, yes, no) => {
            !inside(condition, j) && kept_ranged(yes, j, n, family) && kept_ranged(no, j, n, family)
        }
        Stmt::While(_, condition, body) => !inside(condition, j) && kept_ranged(body, j, n, family),
        Stmt::For(_, counter, from, to, body) => {
            counter != j && !inside(from, j) && !inside(to, j) && kept_ranged(body, j, n, family)
        }
        Stmt::Loop(_, before, condition, after, body) => {
            condition.as_ref().is_none_or(|condition| !inside(condition, j))
                && [before, after, body].iter().all(|list| kept_ranged(list, j, n, family))
        }
        Stmt::Each(_, bound, _, over, body) => {
            bound != j && !inside(over, j) && kept_ranged(body, j, n, family)
        }
        Stmt::Break(_) | Stmt::Continue(_) | Stmt::Stop(_) => true,
    })
}

impl super::Writer<'_> {
    /// `name` was just named or written with `value`: given an element of an array of the
    /// family for `n`, it is -1 or below `n`.
    pub(super) fn learn_ranged(&mut self, name: &str, value: &Expr) {
        let Expr::Index(of, _) = value else { return };
        let Expr::Local(array) = &**of else { return };
        if let Some((_, n)) = self.family.iter().find(|(member, _)| member == array) {
            self.sure.range(name, n);
        }
    }

    /// Of a `while` about to be entered: each local -1 or below `n` that the condition says
    /// is not -1, the body writing it only with elements of the family and `n` not at all.
    /// Inside the body (after the condition) each is below `n` ([`Writer::enter_ranged`]).
    pub(super) fn ranged_while(&self, condition: &Expr, body: &[Stmt]) -> Vec<(String, String)> {
        let Expr::Binary(crate::fusion::tree::Binary::Ne, Scalar::I32, a, b) = condition else {
            return Vec::new();
        };
        let j = match (&**a, &**b) {
            (Expr::Local(j), other) | (other, Expr::Local(j)) if minus_one(other) => j,
            _ => return Vec::new(),
        };
        self.sure
            .ranged_of(j)
            .into_iter()
            .filter(|n| {
                kept_ranged(body, j, n, &self.family)
                    && !body.iter().any(|stmt| super::stmt::rebinds(stmt, n))
            })
            .map(|n| (j.clone(), n))
            .collect()
    }

    /// The body of a `while` that `ranged_while` gave these for, after its condition.
    pub(super) fn enter_ranged(&mut self, ranged: Vec<(String, String)>) {
        for (j, n) in ranged {
            self.sure.range(&j, &n);
            self.learn_below(&Expr::Local(j), &super::sure::Long::Local(n));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The family of each of `looked.cs`'s methods that walk lists (`tests/fusion_oracle`).
    fn families() -> Vec<(String, Vec<(String, String)>)> {
        let text = include_str!("../../../tests/fusion_oracle/looked.ir");
        let module = crate::fusion::read::read(&crate::fusion::text::parse(text).unwrap()).unwrap();
        ["looked_boids", "looked_spoilt", "looked_held"]
            .iter()
            .map(|name| {
                let function = module.functions.iter().find(|function| function.name == *name).unwrap();
                (name.to_string(), family(&module, &function.body))
            })
            .collect()
    }

    #[test]
    fn heads_filled_with_minus_one_and_nexts_given_heads_and_rows_are_a_family_and_a_head_written_past_is_not(
    ) {
        let found = families();
        let of = |name: &str| found.iter().find(|(function, _)| function == name).unwrap().1.clone();
        let mut boids = of("looked_boids");
        boids.sort();
        let named: Vec<(&str, &str)> = boids.iter().map(|(a, n)| (a.as_str(), n.as_str())).collect();
        assert!(named.contains(&("heads", "n")) && named.contains(&("nexts", "n")), "{named:?}");
        // `heads[7] = n - 1 + ...` by another path: heads is not of it, nor nexts, which it fills.
        assert!(of("looked_spoilt").is_empty(), "{:?}", of("looked_spoilt"));
        assert!(of("looked_held").is_empty());
    }
}
