//! Coroutines as state machines (`dotnet/Fusion.Coroutines.cs` says what the walk hands
//! over; `dotnet/lib/Coroutine.cs` runs them). A coroutine method `M` comes from the walk as
//! a function of its own body, its K-th `yield return W` written `(do LINE (call
//! coroutine.yield (i32 K) W))` (`W` what it waits for, as `Coroutine` counts it) and its
//! `yield break` `(do LINE (call coroutine.break))`, and a line
//! `(coroutine M ID (params ...) (locals ...) (live K SLOT...)...)`: its class's number, its
//! slots (each parameter, then each local read after some `yield` before it is written), and
//! which slots are live where it stops at each `yield`. Here it becomes:
//!
//! - a class `M.coroutine` under the class `coroutine` (what an `IEnumerator` is in the
//!   trees): its number, `state` (0 not started, K at its K-th `yield`, -1 running or ended)
//!   and a field for each slot, in that order, which is how the world keeps it on every
//!   route;
//! - `M` itself: a new object of that class, its parameters set;
//! - `M.coroutine.next`: `M`'s body, each slot read and written as a field, run from where
//!   it stopped to its next `yield` (giving back what it waits for, a slot that is not live
//!   there made zero first, so the world keeps zeros where .NET keeps nothing) or its end
//!   (giving back 0). It is entered again at the top: a statement before the one that holds
//!   the `yield` it stopped at is passed over, a loop that holds it is entered without its
//!   condition, an `if` takes the branch that holds it, and at that `yield` the body goes on.
//!   Every slot being a field, nothing passed over is read again; every other local is
//!   declared once at the top, so a declaration passed over leaves nothing undeclared;
//! - `coroutine.next`, which runs the `next` of an object's class, by its number.
//!
//! So the trees stay structured, and a page's module and machine code need nothing new.

use std::collections::{BTreeSet, HashMap, HashSet};

use super::fold::{self, Rewrite};
use super::read::number;
use super::text::S;
use super::tree::{Arg, Binary, Expr, Function, Module, Param, Scalar, Stmt, Struct, Type};

/// A `yield return`: `(call coroutine.yield K W)` until it is lowered.
pub(super) const YIELD: &str = "coroutine.yield";
/// A `yield break`.
pub(super) const BREAK: &str = "coroutine.break";
/// The class above every coroutine's: what `IEnumerator` is in the trees.
const BASE: &str = "coroutine";
/// What runs a coroutine to its next `yield`, whatever its class.
const NEXT: &str = "coroutine.next";
/// The locals of a coroutine's `next`: where it stood when it was called (0 once it goes on
/// from there), and what it waits for, worked out before its slots are made zero.
const RESUME: &str = "resume.at";
const GIVEN: &str = "resume.given";
const THIS: &str = "this";
/// Where a coroutine stands, a field of its object, and the object while it is made. A name
/// of the engine's has a dot in it, which none of the script's own parameters and locals has:
/// they are the fields and the locals beside these.
const STATE: &str = "resume.state";
const MADE: &str = "resume.made";

/// What the walk says of a coroutine.
struct Declared {
    function: String,
    id: u32,
    params: Vec<String>,
    locals: Vec<String>,
    /// For each `yield` (from 1), the slots live where it stops.
    live: HashMap<u32, Vec<usize>>,
}

/// `(coroutine M ID (params ...) (locals ...) (live K SLOT...)...)`, after its head.
fn declared_of(rest: &[S]) -> Result<Declared, String> {
    let [name, id, params, locals, live @ ..] = rest else {
        return Err("a coroutine has a name, a number, its parameters and its locals".to_owned());
    };
    let names = |list: &S, head: &str| -> Result<Vec<String>, String> {
        let (said, items) = list.form()?;
        if said != head {
            return Err(format!("a coroutine's `{head}` is missing: {list}"));
        }
        items.iter().map(|one| one.word().map(str::to_owned)).collect()
    };
    let mut at = HashMap::new();
    for one in live {
        let (said, items) = one.form()?;
        let [k, slots @ ..] = items else { return Err(format!("a coroutine's `live` has a place: {one}")) };
        if said != "live" {
            return Err(format!("this is not where a coroutine's slots are live: {one}"));
        }
        at.insert(number::<u32>(k)?, slots.iter().map(number::<usize>).collect::<Result<_, _>>()?);
    }
    Ok(Declared {
        function: name.word()?.to_owned(),
        id: number(id)?,
        params: names(params, "params")?,
        locals: names(locals, "locals")?,
        live: at,
    })
}

fn i32(value: i32) -> Expr {
    Expr::Const(Scalar::I32, value as u32 as u64)
}

fn f32(value: f32) -> Expr {
    Expr::Const(Scalar::F32, u64::from(value.to_bits()))
}

fn local(name: &str) -> Expr {
    Expr::Local(name.to_owned())
}

fn field(name: &str) -> Expr {
    Expr::Field(Box::new(local(THIS)), name.to_owned())
}

fn eq(left: Expr, right: Expr) -> Expr {
    Expr::Binary(Binary::Eq, Scalar::I32, Box::new(left), Box::new(right))
}

/// Whether `resume.at` is one of these places.
fn among(places: &BTreeSet<u32>) -> Expr {
    let mut tests = places.iter().map(|k| eq(local(RESUME), i32(*k as i32)));
    let first = tests.next().unwrap_or(Expr::Const(Scalar::Bool, 0));
    tests.fold(first, |all, one| Expr::OrElse(Box::new(all), Box::new(one)))
}

/// What a value of this type is before anything is put in it.
fn zero(of: &Type, structs: &[Struct]) -> Result<Expr, String> {
    Ok(match of {
        Type::Scalar(scalar) => match scalar {
            Scalar::F32x4 | Scalar::I32x4 | Scalar::U32x4 => {
                let lane = scalar.lane().unwrap_or(Scalar::I32);
                Expr::Vector(super::tree::Vector::Splat, *scalar, vec![Expr::Const(lane, 0)])
            }
            _ => Expr::Const(*scalar, 0),
        },
        Type::Struct(name) => match structs.iter().find(|one| &one.name == name) {
            Some(one) if one.object => Expr::Null(of.clone()),
            Some(one) => Expr::New(
                name.clone(),
                one.fields
                    .iter()
                    .map(|(field, of)| Ok((field.clone(), zero(of, structs)?)))
                    .collect::<Result<_, String>>()?,
            ),
            None => Expr::Null(of.clone()),
        },
        Type::Span(_) | Type::Ref(_) => {
            return Err(format!("a coroutine keeps a `{of:?}`; this is a fault of the engine's"))
        }
        _ => Expr::Null(of.clone()),
    })
}

/// The `yield`s a statement holds, by their places.
fn places(body: &[Stmt]) -> BTreeSet<u32> {
    let mut found = BTreeSet::new();
    for one in body {
        match one {
            Stmt::Do(_, Expr::Call(name, given)) if name == YIELD => {
                if let Some(Arg::Value(Expr::Const(_, k))) = given.first() {
                    found.insert(*k as u32);
                }
            }
            Stmt::If(_, _, yes, no) => {
                found.extend(places(yes));
                found.extend(places(no));
            }
            Stmt::While(_, _, body) | Stmt::For(_, _, _, _, body) | Stmt::Each(_, _, _, _, body) => {
                found.extend(places(body))
            }
            Stmt::Loop(_, before, _, after, body) => {
                found.extend(places(before));
                found.extend(places(after));
                found.extend(places(body));
            }
            _ => {}
        }
    }
    found
}

/// Each slot read and written as a field of the coroutine.
struct Slots<'a>(&'a HashSet<String>);

impl Rewrite for Slots<'_> {
    fn after(&mut self, expr: Expr) -> Expr {
        match expr {
            Expr::Local(name) if self.0.contains(&name) => field(&name),
            other => other,
        }
    }
}

struct Lowering<'a> {
    slots: &'a HashSet<String>,
    /// Every other local, declared once at the top.
    others: Vec<(String, Type)>,
    /// Each slot by its place among them, with its type.
    order: Vec<(String, Type)>,
    live: &'a HashMap<u32, Vec<usize>>,
    structs: &'a [Struct],
}

impl Lowering<'_> {
    fn expr(&mut self, e: &Expr) -> Expr {
        fold::expr(&mut Slots(self.slots), e)
    }

    /// A statement as it is when it holds no `yield`: its slots as fields, its locals
    /// declared at the top.
    fn plain(&mut self, s: &Stmt) -> Result<Stmt, String> {
        Ok(match s {
            Stmt::Let(line, name, of, value) => {
                let value = self.expr(value);
                if self.slots.contains(name) {
                    Stmt::Set(*line, field(name), value)
                } else {
                    if !self.others.iter().any(|(known, _)| known == name) {
                        self.others.push((name.clone(), of.clone()));
                    }
                    Stmt::Set(*line, local(name), value)
                }
            }
            Stmt::If(line, condition, yes, no) => {
                Stmt::If(*line, self.expr(condition), self.plains(yes)?, self.plains(no)?)
            }
            Stmt::While(line, condition, body) => {
                Stmt::While(*line, self.expr(condition), self.plains(body)?)
            }
            Stmt::For(line, counter, from, to, body) if self.slots.contains(counter) => {
                self.counted(*line, counter, from, to, body, false)?
            }
            Stmt::For(line, counter, from, to, body) => {
                Stmt::For(*line, counter.clone(), self.expr(from), self.expr(to), self.plains(body)?)
            }
            Stmt::Loop(line, before, condition, after, body) => Stmt::Loop(
                *line,
                self.plains(before)?,
                condition.as_ref().map(|c| self.expr(c)),
                self.plains(after)?,
                self.plains(body)?,
            ),
            Stmt::Each(line, name, of, over, body) => {
                Stmt::Each(*line, name.clone(), of.clone(), self.expr(over), self.plains(body)?)
            }
            Stmt::Do(_, Expr::Call(name, _)) if name == BREAK => Stmt::Return(0, Some(f32(0.0))),
            other => fold::block(&mut Slots(self.slots), std::slice::from_ref(other)).remove(0),
        })
    }

    fn plains(&mut self, body: &[Stmt]) -> Result<Vec<Stmt>, String> {
        body.iter().map(|s| self.plain(s)).collect()
    }

    /// A counted loop as C# writes it: `to` read again before each turn, as it is when
    /// other code runs between two turns.
    fn counted(
        &mut self,
        line: u32,
        counter: &str,
        from: &Expr,
        to: &Expr,
        body: &[Stmt],
        resumed: bool,
    ) -> Result<Stmt, String> {
        let start = Stmt::Let(line, counter.to_owned(), Type::Scalar(Scalar::I32), from.clone());
        let condition = Expr::Binary(Binary::Lt, Scalar::I32, Box::new(local(counter)), Box::new(to.clone()));
        let step = Stmt::Set(
            line,
            local(counter),
            Expr::Binary(Binary::Add, Scalar::I32, Box::new(local(counter)), Box::new(i32(1))),
        );
        let general = Stmt::Loop(line, vec![start], Some(condition), vec![step], body.to_vec());
        if resumed {
            self.resumed(&general)
        } else {
            self.plain(&general)
        }
    }

    /// The statements of a body that holds a `yield`, entered afresh or at a `yield`.
    fn body(&mut self, body: &[Stmt]) -> Result<Vec<Stmt>, String> {
        let mut out = Vec::new();
        let mut passed = Vec::new();
        for one in body {
            if places(std::slice::from_ref(one)).is_empty()
                && !matches!(one, Stmt::Do(_, Expr::Call(name, _)) if name == YIELD)
            {
                passed.push(self.plain(one)?);
                continue;
            }
            if !passed.is_empty() {
                out.push(Stmt::If(0, eq(local(RESUME), i32(0)), std::mem::take(&mut passed), Vec::new()));
            }
            out.push(self.resumed(one)?);
        }
        if !passed.is_empty() {
            out.push(Stmt::If(0, eq(local(RESUME), i32(0)), passed, Vec::new()));
        }
        Ok(out)
    }

    /// A statement that holds a `yield`.
    fn resumed(&mut self, s: &Stmt) -> Result<Stmt, String> {
        let fresh = || eq(local(RESUME), i32(0));
        Ok(match s {
            Stmt::Do(line, Expr::Call(name, given)) if name == YIELD => {
                let [Arg::Value(Expr::Const(_, k)), Arg::Value(waits)] = &given[..] else {
                    return Err("a `yield` is its place and what it waits for; this is a fault of the engine's".to_owned());
                };
                let k = *k as u32;
                let mut stop = vec![Stmt::Set(*line, local(GIVEN), self.expr(waits))];
                let live = self.live.get(&k).cloned().unwrap_or_default();
                for (at, (slot, of)) in self.order.iter().enumerate() {
                    if !live.contains(&at) {
                        stop.push(Stmt::Set(*line, field(slot), zero(of, self.structs)?));
                    }
                }
                stop.push(Stmt::Set(*line, field(STATE), i32(k as i32)));
                stop.push(Stmt::Return(*line, Some(local(GIVEN))));
                let goes = vec![Stmt::Set(*line, local(RESUME), i32(0))];
                Stmt::If(*line, fresh(), stop, vec![Stmt::If(*line, eq(local(RESUME), i32(k as i32)), goes, Vec::new())])
            }
            Stmt::If(line, condition, yes, no) => {
                let holds = among(&places(yes));
                let choose = Expr::If(Type::Scalar(Scalar::Bool), Box::new(fresh()), Box::new(self.expr(condition)), Box::new(holds));
                Stmt::If(*line, choose, self.body(yes)?, self.body(no)?)
            }
            Stmt::While(line, condition, body) => {
                let holds = among(&places(body));
                let goes = Expr::If(Type::Scalar(Scalar::Bool), Box::new(fresh()), Box::new(self.expr(condition)), Box::new(holds));
                Stmt::While(*line, goes, self.body(body)?)
            }
            Stmt::For(line, counter, from, to, body) => self.counted(*line, counter, from, to, body, true)?,
            Stmt::Loop(line, before, condition, after, body) => {
                if !places(before).is_empty() || !places(after).is_empty() {
                    return Err("a `yield` in a `for`'s own parts; this is a fault of the engine's".to_owned());
                }
                let holds = among(&places(body));
                let condition = condition.as_ref().map(|c| self.expr(c)).unwrap_or(Expr::Const(Scalar::Bool, 1));
                let goes = Expr::If(Type::Scalar(Scalar::Bool), Box::new(fresh()), Box::new(condition), Box::new(holds));
                let before = self.plains(before)?;
                let before = vec![Stmt::If(*line, fresh(), before, Vec::new())];
                Stmt::Loop(*line, before, Some(goes), self.plains(after)?, self.body(body)?)
            }
            _ => return Err("a `yield` inside a `foreach`, a `try` or a block of its own; this is a fault of the engine's".to_owned()),
        })
    }
}

/// Lowers each coroutine the trees declare, then tells classes from structs, which are
/// named alike until every one is known.
pub(super) fn lower(module: &mut Module, forms: &[S]) -> Result<(), String> {
    let mut declared = Vec::new();
    for form in forms {
        if let Ok(("coroutine", rest)) = form.form() {
            declared.push(declared_of(rest).map_err(|error| form.error(error))?);
        }
    }
    lowered(module, &declared)?;
    fold::objects(module);
    Ok(())
}

fn lowered(module: &mut Module, declared: &[Declared]) -> Result<(), String> {
    if declared.is_empty() {
        return Ok(());
    }
    let base = Type::Struct(BASE.to_owned());
    module.structs.push(Struct {
        name: BASE.to_owned(),
        fields: vec![("class.id".to_owned(), Type::Scalar(Scalar::I32))],
        object: true,
    });
    let mut choose = vec![Stmt::Let(0, "class.0".to_owned(), Type::Scalar(Scalar::I32), field("class.id"))];
    for one in declared {
        let at = module.functions.iter().position(|f| f.name == one.function).ok_or_else(|| {
            format!("the coroutine `{}` has no function; this is a fault of the engine's", one.function)
        })?;
        let function = module.functions.remove(at);
        let class = format!("{}.coroutine", one.function);
        let mut order = Vec::new();
        for name in &one.params {
            let of = function.params.iter().find_map(|p| match p {
                Param::Value(known, of) if known == name => Some(of.clone()),
                _ => None,
            });
            order.push((
                name.clone(),
                of.ok_or_else(|| format!("`{name}` is no parameter of the coroutine `{}`", one.function))?,
            ));
        }
        for name in &one.locals {
            let of = declared_type(&function.body, name)
                .ok_or_else(|| format!("`{name}` is not declared in the coroutine `{}`", one.function))?;
            order.push((name.clone(), of));
        }
        let mut fields = vec![
            ("class.id".to_owned(), Type::Scalar(Scalar::I32)),
            (STATE.to_owned(), Type::Scalar(Scalar::I32)),
        ];
        fields.extend(order.iter().cloned());
        module.structs.push(Struct { name: class.clone(), fields, object: true });
        module.kinds.push((class.clone(), one.id));
        // The coroutine made, not started.
        let set = |name: &str, value: Expr| {
            Stmt::Set(0, Expr::Field(Box::new(local(MADE)), name.to_owned()), value)
        };
        let mut start = vec![
            Stmt::Let(0, MADE.to_owned(), Type::Struct(class.clone()), Expr::NewObject(class.clone())),
            set("class.id", i32(one.id as i32)),
            set(STATE, i32(0)),
        ];
        for name in &one.params {
            start.push(set(name, local(name)));
        }
        start.push(Stmt::Return(0, Some(local(MADE))));
        module.functions.push(Function {
            name: function.name.clone(),
            entry: false,
            params: function.params.clone(),
            returns: Some(base.clone()),
            body: start,
        });
        // Its body, from where it stood to its next `yield`.
        let slots: HashSet<String> = order.iter().map(|(name, _)| name.clone()).collect();
        let mut lowering = Lowering {
            slots: &slots,
            others: Vec::new(),
            order: order.clone(),
            live: &one.live,
            structs: &module.structs,
        };
        let body = lowering.body(&function.body)?;
        let mut next = Vec::new();
        for (name, of) in &lowering.others {
            next.push(Stmt::Let(0, name.clone(), of.clone(), zero(of, &module.structs)?));
        }
        next.push(Stmt::Let(0, RESUME.to_owned(), Type::Scalar(Scalar::I32), field(STATE)));
        next.push(Stmt::Let(0, GIVEN.to_owned(), Type::Scalar(Scalar::F32), f32(0.0)));
        next.push(Stmt::Set(0, field(STATE), i32(-1)));
        next.extend(body);
        next.push(Stmt::Return(0, Some(f32(0.0))));
        let runs = format!("{class}.next");
        module.functions.push(Function {
            name: runs.clone(),
            entry: false,
            params: vec![Param::Value(THIS.to_owned(), Type::Struct(class.clone()))],
            returns: Some(Type::Scalar(Scalar::F32)),
            body: next,
        });
        choose.push(Stmt::If(
            0,
            eq(local("class.0"), i32(one.id as i32)),
            vec![Stmt::Return(0, Some(Expr::Call(runs, vec![Arg::Value(local(THIS))])))],
            Vec::new(),
        ));
    }
    choose.push(Stmt::Return(0, Some(f32(0.0))));
    module.functions.push(Function {
        name: NEXT.to_owned(),
        entry: false,
        params: vec![Param::Value(THIS.to_owned(), base.clone())],
        returns: Some(Type::Scalar(Scalar::F32)),
        body: choose,
    });
    Ok(())
}

/// The type a function's body declares a local of this name with.
fn declared_type(body: &[Stmt], name: &str) -> Option<Type> {
    for one in body {
        let found = match one {
            Stmt::Let(_, known, of, _) if known == name => return Some(of.clone()),
            Stmt::For(_, counter, ..) if counter == name => return Some(Type::Scalar(Scalar::I32)),
            Stmt::If(_, _, yes, no) => declared_type(yes, name).or_else(|| declared_type(no, name)),
            Stmt::While(_, _, body) | Stmt::For(_, _, _, _, body) | Stmt::Each(_, _, _, _, body) => {
                declared_type(body, name)
            }
            Stmt::Loop(_, before, _, after, body) => declared_type(before, name)
                .or_else(|| declared_type(after, name))
                .or_else(|| declared_type(body, name)),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
    }
    None
}
