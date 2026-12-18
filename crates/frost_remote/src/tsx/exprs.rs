//! TypeScript values and statements lowered for the engine's form (`lowered.rs`), with the
//! types the subset checks: a
//! condition is true or false, `+` joins two strings or adds two numbers, a field of the
//! game has the type its component gives it (`E0495`).

use std::collections::HashMap;
use std::rc::Rc;

use frost_ui::screens::form::{Lib, Op};

use super::lowered::{bin, chain, func, id, id_of, index, lib, name, neg, num, text, Ls, Name, L};
use super::tree::*;
use super::{did_you_mean, Fault};

/// A value lowered for the form, and its type.
pub(crate) type Out = (L, Ty);

/// A value known when the screen is compiled: a `const` written with literals.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Val {
    Num(f64),
    Str(String),
    Truth(bool),
    List(Vec<Val>),
    Obj(Vec<(String, Val)>),
}

impl Val {
    pub(crate) fn ty(&self) -> Ty {
        match self {
            Val::Num(_) => Ty::Number,
            Val::Str(_) => Ty::Text,
            Val::Truth(_) => Ty::Truth,
            Val::List(items) => Ty::List(Box::new(items.first().map_or(Ty::Any, Val::ty))),
            Val::Obj(fields) => Ty::Object(fields.iter().map(|(k, v)| (k.clone(), v.ty())).collect()),
        }
    }

    /// The value for the form.
    pub(crate) fn l(&self) -> L {
        match self {
            Val::Num(n) => num(*n),
            Val::Str(s) => text(s),
            Val::Truth(b) => L::Bool(*b),
            Val::List(items) => L::List(items.iter().map(Val::l).collect()),
            Val::Obj(fields) if fields.is_empty() => L::List(Vec::new()),
            Val::Obj(fields) => L::Record(fields.iter().map(|(k, v)| (k.as_str().into(), v.l())).collect()),
        }
    }
}

/// A number as Luau writes it back the same.
pub(crate) fn number(n: f64) -> String {
    let mut out = String::new();
    number_into(&mut out, n);
    out
}

/// [`number`], written at the end of `out`.
pub(crate) fn number_into(out: &mut String, n: f64) {
    use std::fmt::Write as _;
    let _ =
        if n.fract() == 0.0 && n.abs() < 1e15 { write!(out, "{}", n as i64) } else { write!(out, "{n:?}") };
}

/// A string as the scene form writes it, at the end of `out`.
pub(crate) fn quoted_into(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\{}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// What a name is bound to in a component.
#[derive(Clone, Debug)]
pub(crate) enum Bound {
    /// A value, by what reads it.
    Value(L, Ty),
    /// A `const` of the file: its constant's name and its value.
    Const(Name, Val),
    /// A state's or a field's setter.
    /// A setter, and the type of what it keeps: `setN(n => n + 1)` reads `n` as that.
    Setter(Name, Ty),
    /// A function the component made (`const toggle = () => ...`), or a helper.
    Func(Name),
    /// A component of the file.
    Component(String),
    /// A name imported from `preact/hooks` or `frost`.
    Import(&'static str),
    /// A component of the game, imported from `frost/components`.
    Part(String),
    /// The event of an `onChange`: what kind of control sent it.
    Change(&'static str, Name),
    /// The event a `useEvent` handler is given, with its value's type.
    Event(Name, Ty),
}

/// The imports a screen may name, by module.
pub(crate) const HOOKS: &[&str] = &["useState", "useEffect", "useMemo"];
pub(crate) const FROST: &[&str] = &[
    "useField",
    "useEvent",
    "usePress",
    "useAction",
    "useTuning",
    "useKeys",
    "useActions",
    "useFocused",
    "useFrame",
    "send",
    "scene",
];

pub(crate) struct Lower<'a> {
    /// What the screen's file names at its top, shared by every component of it.
    pub(crate) base: &'a HashMap<String, Bound>,
    /// The names bound inside, the component's own first.
    pub(crate) scopes: Vec<HashMap<String, Bound>>,
    pub(crate) game: &'a super::Game,
    /// Each timeout's key under the component's path, and its function, made at the
    /// component's top so a put-back game has it.
    pub(crate) timers: Vec<(String, L)>,
    /// The name of the path the hooks of what is lowered are kept under: `H`, or `HR`
    /// in a row of a list.
    pub(crate) hooks: &'static str,
    /// Whether the statements being written are a component's top (hooks allowed).
    pub(crate) top: bool,
    pub(crate) hook: usize,
    pub(crate) faults: Vec<Fault>,
}

fn typed(at: At, said: impl Into<String>) -> Fault {
    Fault::new(at, "E0495", said)
}

pub(crate) fn refused(at: At, said: impl Into<String>) -> Fault {
    Fault::new(at, "E0493", said)
}

/// The form's name of an author's local: apart from the lowering's own (`props`, `P`).
pub(crate) fn mangle(name: &str) -> Name {
    if name.contains('$') {
        id(&format!("v_{}", name.replace('$', "_S_")))
    } else {
        id_of(&["v_", name])
    }
}

impl<'a> Lower<'a> {
    /// A lowering under the names a screen's file binds at its top, at a component's top
    /// (`top`, where hooks are taken) or in a helper.
    pub(crate) fn new(base: &'a HashMap<String, Bound>, game: &'a super::Game, top: bool) -> Self {
        let (timers, hook, faults) = (Vec::new(), 0, Vec::new());
        Lower { base, scopes: vec![HashMap::new()], game, timers, hooks: "H", top, hook, faults }
    }

    pub(crate) fn find(&self, name: &str) -> Option<&Bound> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name)).or_else(|| self.base.get(name))
    }

    pub(crate) fn bind(&mut self, name: &str, bound: Bound) {
        self.scopes.last_mut().expect("a scope").insert(name.to_owned(), bound);
    }

    fn names(&self) -> Vec<String> {
        std::iter::once(self.base).chain(&self.scopes).flat_map(|scope| scope.keys().cloned()).collect()
    }

    fn unknown(&self, at: At, name: &str) -> Fault {
        let browser = [
            "document",
            "window",
            "fetch",
            "console",
            "localStorage",
            "setInterval",
            "requestAnimationFrame",
        ];
        if browser.contains(&name) {
            return refused(at, format!("`{name}` is the browser's: a screen has the world, not a page"));
        }
        let names = self.names();
        refused(
            at,
            format!("`{name}` is not defined here.{}", did_you_mean(name, names.iter().map(String::as_str))),
        )
    }

    /// A value for the form, and its type.
    pub(crate) fn expr(&mut self, e: &Expr) -> Result<Out, Fault> {
        Ok(match &e.kind {
            Kind::Number(n) => (num(*n), Ty::Number),
            Kind::Text(s) => (text(s), Ty::Text),
            Kind::Truth(b) => (L::Bool(*b), Ty::Truth),
            Kind::Name(n) => match self.find(n) {
                Some(Bound::Value(l, ty)) => (l.clone(), ty.clone()),
                Some(Bound::Const(local, val)) => (L::Slot(*local), val.ty()),
                Some(Bound::Setter(local, _))
                | Some(Bound::Func(local))
                | Some(Bound::Change(_, local))
                | Some(Bound::Event(local, _)) => (L::Slot(*local), Ty::Any),
                Some(_) => return Err(refused(e.at, format!("`{n}` cannot be used as a value here"))),
                None if *n == "Infinity" => (num(f64::INFINITY), Ty::Number),
                None => return Err(self.unknown(e.at, n)),
            },
            Kind::Template(texts, values) => {
                let mut parts = Vec::new();
                for (at, t) in texts.iter().enumerate() {
                    if !t.is_empty() {
                        parts.push(text(t));
                    }
                    if let Some(value) = values.get(at) {
                        let (l, _) = self.expr(value)?;
                        parts.push(lib(Lib::Str, vec![l]));
                    }
                }
                if parts.is_empty() {
                    parts.push(text(""));
                }
                (chain(parts), Ty::Text)
            }
            Kind::List(items) => {
                let mut parts = Vec::new();
                let mut plain = Vec::new();
                let mut ty = Ty::Any;
                let mut spread = false;
                for item in items {
                    if let Kind::Spread(inner) = &item.kind {
                        spread = true;
                        let (l, list_ty) = self.expr(inner)?;
                        if let Ty::List(item_ty) = list_ty {
                            if *item_ty != Ty::Any {
                                ty = *item_ty;
                            }
                        }
                        if !plain.is_empty() {
                            parts.push(L::List(std::mem::take(&mut plain)));
                        }
                        parts.push(l);
                    } else {
                        let (l, item_ty) = self.expr(item)?;
                        if item_ty != Ty::Any {
                            ty = item_ty;
                        }
                        plain.push(l);
                    }
                }
                if !spread {
                    return Ok((L::List(plain), Ty::List(Box::new(ty))));
                }
                if !plain.is_empty() {
                    parts.push(L::List(plain));
                }
                (lib(Lib::Cat, parts), Ty::List(Box::new(ty)))
            }
            Kind::Spread(_) => {
                return Err(refused(
                    e.at,
                    "`...` spreads into an array or an object: `[...list, x]`, `{ ...item, count: 2 }`",
                ))
            }
            Kind::Object(fields) => {
                let mut out = Vec::new();
                let mut types: Vec<(String, Ty)> = Vec::new();
                let mut base = None;
                for (key, value) in fields {
                    if key.is_empty() {
                        let (l, ty) = self.expr(value)?;
                        if let Ty::Object(fields) = ty {
                            types = fields;
                        }
                        base = Some(l);
                        continue;
                    }
                    let (l, ty) = self.expr(value)?;
                    out.push(((&**key).into(), l));
                    types.retain(|(k, _)| k != key);
                    types.push((key.to_string(), ty));
                }
                let made = record(out);
                match base {
                    Some(base) => (lib(Lib::Merge, vec![base, made]), Ty::Object(types)),
                    None => (made, Ty::Object(types)),
                }
            }
            Kind::Member(object, name) => self.member(e.at, object, name)?,
            Kind::Index(list, at) => {
                let (list, ty) = self.expr(list)?;
                let (at, index_ty) = self.expr(at)?;
                if !matches!(index_ty, Ty::Number | Ty::Any) {
                    return Err(typed(e.at, "an index is a number"));
                }
                let item = match ty {
                    Ty::List(item) => *item,
                    _ => Ty::Any,
                };
                // A list is from 1 in the form.
                (index(list, bin(Op::Add, at, num(1.0))), item)
            }
            Kind::Call(callee, args) => self.call(e.at, callee, args)?,
            Kind::Generic(inner, _) => self.expr(inner)?,
            Kind::Unary(op, value) => {
                let (l, ty) = self.expr(value)?;
                match *op {
                    "!" => {
                        self.truth(value.at, &ty, "`!`")?;
                        (L::Not(Box::new(l)), Ty::Truth)
                    }
                    "-" => {
                        self.number(value.at, &ty, "-")?;
                        (neg(l), Ty::Number)
                    }
                    _ => {
                        self.number(value.at, &ty, op)?;
                        (l, Ty::Number)
                    }
                }
            }
            Kind::Binary(op, left, right) => self.binary(e.at, op, left, right)?,
            Kind::If(test, then, other) => {
                let (test_l, test_ty) = self.expr(test)?;
                self.truth(test.at, &test_ty, "the test of `?:`")?;
                let (then, ty) = self.expr(then)?;
                let (other, _) = self.expr(other)?;
                (L::If(Box::new(test_l), Box::new(then), Box::new(other)), ty)
            }
            Kind::Arrow(params, body) => (self.function(params, body, &[])?, Ty::Any),
            Kind::Element(_) => {
                return Err(refused(
                    e.at,
                    "an element here is not taken: elements go in what a component returns",
                ))
            }
        })
    }

    /// Requires a condition to be true or false.
    pub(crate) fn truth(&self, at: At, ty: &Ty, what: &str) -> Result<(), Fault> {
        match ty {
            Ty::Truth | Ty::Any => Ok(()),
            other => Err(typed(at, format!("{what} must be true or false, and this is {}: compare it, as in `count > 0` or `name !== \"\"`", other.said()))),
        }
    }

    fn binary(&mut self, at: At, op: &str, left: &Expr, right: &Expr) -> Result<Out, Fault> {
        let (a, a_ty) = self.expr(left)?;
        let (b, b_ty) = self.expr(right)?;
        Ok(match op {
            "&&" | "||" => {
                self.truth(left.at, &a_ty, &format!("each side of `{op}`"))?;
                self.truth(right.at, &b_ty, &format!("each side of `{op}`"))?;
                (bin(if op == "&&" { Op::And } else { Op::Or }, a, b), Ty::Truth)
            }
            "??" => return Err(refused(at, "`??` is not taken: a screen's values are always there")),
            "===" | "==" => (bin(Op::Eq, a, b), Ty::Truth),
            "!==" | "!=" => (bin(Op::Ne, a, b), Ty::Truth),
            "<" | ">" | "<=" | ">=" => {
                if matches!((&a_ty, &b_ty), (Ty::Number, Ty::Text) | (Ty::Text, Ty::Number)) {
                    return Err(typed(at, format!("`{op}` between a number and a string: make the string one with `Number(text)`")));
                }
                let compare = match op {
                    "<" => Op::Lt,
                    ">" => Op::Gt,
                    "<=" => Op::Le,
                    _ => Op::Ge,
                };
                (bin(compare, a, b), Ty::Truth)
            }
            "+" => match (&a_ty, &b_ty) {
                (Ty::Text, Ty::Text) => (bin(Op::Concat, a, b), Ty::Text),
                (Ty::Text, _) | (_, Ty::Text) => {
                    return Err(typed(at, "`+` between a string and another value is not taken: join them in a template string, `` `${a}${b}` ``"))
                }
                (Ty::Any, Ty::Any) => {
                    return Err(typed(at, "`+` of two values whose types are not known: give the prop's type (`props: { price: number }`), or join strings in a template string"))
                }
                _ => {
                    self.number(left.at, &a_ty, op)?;
                    self.number(right.at, &b_ty, op)?;
                    (bin(Op::Add, a, b), Ty::Number)
                }
            },
            "%" => {
                self.number(left.at, &a_ty, op)?;
                self.number(right.at, &b_ty, op)?;
                (lib(Lib::Fmod, vec![a, b]), Ty::Number)
            }
            _ => {
                self.number(left.at, &a_ty, op)?;
                self.number(right.at, &b_ty, op)?;
                let arithmetic = match op {
                    "-" => Op::Sub,
                    "*" => Op::Mul,
                    _ => Op::Div,
                };
                (bin(arithmetic, a, b), Ty::Number)
            }
        })
    }

    /// Each side of arithmetic is a number: Luau would make a string of digits one
    /// silently (`"5" + 1` is 6), and a browser would not (`"5" + 1` is `"51"`).
    fn number(&self, at: At, ty: &Ty, op: &str) -> Result<(), Fault> {
        match ty {
            Ty::Number => Ok(()),
            Ty::Text => Err(typed(at, format!("`{op}` takes numbers, and this is a string: make it one with `Number(text)`, or keep the number in state and show it with a template string"))),
            Ty::Any => Err(typed(at, format!("`{op}` takes numbers, and what this is is not known: give its type (`props: {{ count: number }}`, `useState<number>(...)`), or write `Number(value)`"))),
            other => Err(typed(at, format!("`{op}` takes numbers, and this is {}", other.said()))),
        }
    }

    fn member(&mut self, at: At, object: &Expr, field: &str) -> Result<Out, Fault> {
        if let Kind::Name(base) = &object.kind {
            match self.find(base).cloned() {
                Some(Bound::Change(kind, e)) => {
                    return Err(refused(
                        at,
                        format!(
                            "read the {kind}'s value as `{base}.currentTarget.{}`",
                            if kind == "checkbox" { "checked" } else { "value" }
                        ),
                    ))
                    .or_else(|fault| {
                        if field == "value" && kind != "checkbox" || field == "checked" && kind == "checkbox"
                        {
                            Ok(change_value(kind, &e))
                        } else {
                            Err(fault)
                        }
                    })
                }
                Some(Bound::Event(e, ty)) => {
                    return match field {
                        "value" => Ok((index(L::Slot(e), text("value")), ty)),
                        "entity" => Ok((index(L::Slot(e), text("entity")), Ty::Number)),
                        other => {
                            Err(refused(at, format!("an event has `value` and `entity`, not `{other}`")))
                        }
                    }
                }
                Some(Bound::Import("scene")) => {
                    return Err(refused(at, "`scene.load(...)` is called: `scene` has nothing else"));
                }
                None if *base == "Math" => {
                    return match field {
                        "PI" => Ok((num(std::f64::consts::PI), Ty::Number)),
                        "E" => Ok((num(std::f64::consts::E), Ty::Number)),
                        other => Err(refused(
                            at,
                            format!("`Math.{other}` is not taken as a value: `Math.PI` and `Math.E` are"),
                        )),
                    };
                }
                _ => {}
            }
        }
        // `e.currentTarget.value`
        if let Kind::Member(inner, target) = &object.kind {
            if let (Kind::Name(base), "currentTarget" | "target") = (&inner.kind, *target) {
                if let Some(Bound::Change(kind, e)) = self.find(base).cloned() {
                    let wanted = if kind == "checkbox" { "checked" } else { "value" };
                    if field != wanted {
                        return Err(refused(
                            at,
                            format!("a {kind} input's value is `{base}.currentTarget.{wanted}`"),
                        ));
                    }
                    return Ok(change_value(kind, &e));
                }
            }
        }
        let (l, ty) = self.expr(object)?;
        if field == "length" {
            return match ty {
                Ty::List(_) | Ty::Text | Ty::Any => Ok((L::Len(Box::new(l)), Ty::Number)),
                other => Err(typed(at, format!("`.length` of {}", other.said()))),
            };
        }
        let field_ty = match &ty {
            Ty::Object(fields) => match fields.iter().find(|(key, _)| key == field) {
                Some((_, ty)) => ty.clone(),
                None => {
                    return Err(typed(
                        at,
                        format!(
                            "this object has no `{field}`.{}",
                            did_you_mean(field, fields.iter().map(|(k, _)| k.as_str()))
                        ),
                    ))
                }
            },
            Ty::Any => Ty::Any,
            other => return Err(typed(at, format!("`.{field}` of {}", other.said()))),
        };
        Ok((index(l, text(field)), field_ty))
    }

    fn call(&mut self, at: At, callee: &Expr, args: &[Expr]) -> Result<Out, Fault> {
        // A type given to a call outside a hook says nothing more here.
        let callee = match &callee.kind {
            Kind::Generic(inner, _) => &**inner,
            _ => callee,
        };
        // `Math.floor(x)`, `x.toFixed(1)`, `scene.load(...)`
        if let Kind::Member(object, method) = &callee.kind {
            if let Kind::Name(base) = &object.kind {
                if *base == "Math" && self.find("Math").is_none() {
                    let values = self.values(args)?;
                    let call = match *method {
                        "floor" => lib(Lib::Floor, values),
                        "abs" => lib(Lib::Abs, values),
                        "min" => lib(Lib::Min, values),
                        "max" => lib(Lib::Max, values),
                        "sqrt" => lib(Lib::Sqrt, values),
                        "ceil" => lib(Lib::Ceil, values),
                        "round" => lib(Lib::Round, values.into_iter().take(1).collect()),
                        other => return Err(refused(at, format!("`Math.{other}` is not taken: `floor`, `round`, `ceil`, `min`, `max`, `abs`, `sqrt`"))),
                    };
                    return Ok((call, Ty::Number));
                }
                if let Some(Bound::Import("scene")) = self.find(base) {
                    if *method != "load" {
                        return Err(refused(at, "`scene` has `load` only"));
                    }
                    let values = self.values(args)?;
                    return Ok((lib(Lib::Load, values), Ty::Any));
                }
            }
            if *method == "toFixed" {
                let (value, _) = self.expr(object)?;
                let digits = match args.first().map(|a| &a.kind) {
                    Some(Kind::Number(n)) if n.fract() == 0.0 && (0.0..=10.0).contains(n) => *n,
                    None => 0.0,
                    _ => {
                        return Err(refused(
                            at,
                            "`toFixed` takes a written whole number of digits, `toFixed(1)`",
                        ))
                    }
                };
                return Ok((lib(Lib::Fixed, vec![value, num(digits)]), Ty::Text));
            }
            return self.method(at, object, method, args);
        }
        let Kind::Name(called) = &callee.kind else {
            return Err(refused(at, "only a named function is called here"));
        };
        match self.find(called).cloned() {
            Some(Bound::Setter(local, kept)) => {
                // An updater's parameter is what the state keeps.
                let values = match args {
                    [Expr { kind: Kind::Arrow(params, body), .. }] => {
                        vec![self.function_typed(params, body, &[kept])?]
                    }
                    [one] => {
                        let (value, given) = self.expr(one)?;
                        let known = |ty: &Ty| matches!(ty, Ty::Number | Ty::Text | Ty::Truth);
                        if known(&kept) && known(&given) && kept != given {
                            return Err(typed(one.at, format!("`{called}` keeps {}, and this is {}: {}", kept.said(), given.said(), match (&kept, &given) {
                                (Ty::Number, Ty::Text) => "make it one with `Number(text)`",
                                (Ty::Text, Ty::Number) => "make it one with `String(n)`",
                                _ => "give it a value of that kind",
                            })));
                        }
                        vec![value]
                    }
                    _ => self.values(args)?,
                };
                Ok((L::Call(Box::new(L::Slot(local)), values), Ty::Any))
            }
            Some(Bound::Func(local)) => {
                let values = self.values(args)?;
                Ok((L::Call(Box::new(L::Slot(local)), values), Ty::Any))
            }
            Some(Bound::Import("send")) => {
                let values = self.values(args)?;
                if values.is_empty() || values.len() > 2 {
                    return Err(refused(at, "`send(\"name\", value?)`: an event's name, and a number, string or true or false"));
                }
                Ok((lib(Lib::Send, values), Ty::Any))
            }
            Some(Bound::Import(hook)) if HOOKS.contains(&hook) || hook.starts_with("use") => Err(refused(
                at,
                format!("`{hook}` is a hook: call it at the top of a component, `const [a, setA] = {hook}(...)`, never in a function or a condition"),
            )),
            Some(Bound::Component(component)) => {
                Err(refused(at, format!("`{component}` is a component: write it as an element, `<{component} />`")))
            }
            Some(_) => Err(refused(at, format!("`{called}` cannot be called"))),
            None => match *called {
                "String" => {
                    let values = self.values(args)?;
                    Ok((lib(Lib::Str, values), Ty::Text))
                }
                "Number" | "parseFloat" | "parseInt" => {
                    let first = args.first().ok_or_else(|| refused(at, "a value to read"))?;
                    // Text written there that is no number is a mistake to say now: at run
                    // time it would read as 0 (TypeScript: NaN).
                    if let Kind::Text(t) = &first.kind {
                        if *called == "Number" && !numeric(t) {
                            return Err(typed(first.at, format!("`Number(\"{t}\")` is no number: TypeScript makes it NaN, and a screen has none")));
                        }
                    }
                    let (value, _) = self.expr(first)?;
                    let call = match *called {
                        "Number" => lib(Lib::Num, vec![value]),
                        "parseFloat" => lib(Lib::Float, vec![value]),
                        _ => match args.get(1).map(|a| &a.kind) {
                            None => lib(Lib::Int, vec![value]),
                            Some(Kind::Number(radix)) if radix.fract() == 0.0 && (2.0..=36.0).contains(radix) => {
                                lib(Lib::Int, vec![value, num(*radix)])
                            }
                            Some(_) => return Err(refused(at, "`parseInt`'s radix is a whole number from 2 to 36 written there, `parseInt(text, 16)`")),
                        },
                    };
                    Ok((call, Ty::Number))
                }
                "setTimeout" => self.timeout(at, args),
                "clearTimeout" => {
                    let values = self.values(args)?;
                    Ok((lib(Lib::Stop, values), Ty::Any))
                }
                "setInterval" => Err(refused(at, "`setInterval` is not taken: start a `setTimeout` again from its own function, or from an effect")),
                _ => Err(self.unknown(at, called)),
            },
        }
    }

    pub(crate) fn values(&mut self, args: &[Expr]) -> Result<Vec<L>, Fault> {
        args.iter().map(|arg| self.expr(arg).map(|(l, _)| l)).collect()
    }

    /// `setTimeout(() => ..., ms)`: the function is made at the component's top, under a
    /// key of its own, and the call starts the count of steps.
    fn timeout(&mut self, at: At, args: &[Expr]) -> Result<Out, Fault> {
        let [function, ms] = args else {
            return Err(refused(
                at,
                "`setTimeout(() => ..., ms)`: a function and how many milliseconds of the game's time",
            ));
        };
        let Kind::Arrow(params, body) = &function.kind else {
            return Err(refused(
                function.at,
                "`setTimeout` takes an arrow function written there, `() => setShown(false)`",
            ));
        };
        let key = format!(":{}", self.timers.len() + 1);
        // Made with the component's names only: what a handler or an effect has of its own
        // is gone when the time comes. It is made at the component's top, under `H`.
        let inner = self.scopes.len();
        let kept: Vec<_> = self.scopes.drain(1.min(inner)..).collect();
        let hooks = std::mem::replace(&mut self.hooks, "H");
        let made = self.function(params, body, &[]);
        self.hooks = hooks;
        self.scopes.extend(kept);
        let made = made.map_err(|fault| {
            if fault.said.contains("is not defined") {
                Fault::new(fault.at, fault.code, format!("{} A timeout's function uses the component's own values and setters, not those of the function that starts it.", fault.said))
            } else {
                fault
            }
        })?;
        self.timers.push((key.clone(), made));
        let (ms, _) = self.expr(ms)?;
        Ok((lib(Lib::Start, vec![chain([name(self.hooks), text(&key)]), ms]), Ty::Text))
    }

    /// An arrow function. `kinds` binds its parameters to what calls it gives (an
    /// `onChange`'s event, a `useEvent`'s).
    pub(crate) fn function(&mut self, params: &[Param], body: &Body, kinds: &[Bound]) -> Result<L, Fault> {
        let top = std::mem::replace(&mut self.top, false);
        self.scopes.push(HashMap::new());
        let mut names = Vec::new();
        for (at, param) in params.iter().enumerate() {
            let Pattern::Name(param_name) = &param.pattern else {
                self.scopes.pop();
                self.top = top;
                return Err(refused(param.at, "a function here takes plain parameters"));
            };
            let local = mangle(param_name);
            let bound = match kinds.get(at) {
                Some(Bound::Change(kind, _)) => Bound::Change(kind, local),
                Some(Bound::Event(_, ty)) => Bound::Event(local, ty.clone()),
                _ => Bound::Value(L::Slot(local), param.ty.clone().unwrap_or(Ty::Any)),
            };
            self.bind(param_name, bound);
            names.push(local);
        }
        let out = match body {
            Body::Expr(value) => self.expr(value).map(|(l, _)| vec![Ls::Return(Some(l))]),
            Body::Block(stmts) => self.block(stmts),
        };
        self.scopes.pop();
        self.top = top;
        Ok(func(names, out?))
    }

    pub(crate) fn block(&mut self, stmts: &[Stmt]) -> Result<Vec<Ls>, Fault> {
        let mut out = Vec::new();
        for stmt in stmts {
            self.stmt(stmt, &mut out)?;
        }
        Ok(out)
    }

    fn stmt(&mut self, stmt: &Stmt, out: &mut Vec<Ls>) -> Result<(), Fault> {
        match stmt {
            Stmt::Let { at, pattern, value, .. } => {
                let (l, ty) = self.expr(value)?;
                match pattern {
                    Pattern::Name(n) => {
                        let local = mangle(n);
                        let bound = if matches!(value.kind, Kind::Arrow(..)) {
                            Bound::Func(local)
                        } else {
                            Bound::Value(L::Slot(local), ty)
                        };
                        self.bind(n, bound);
                        out.push(Ls::Local(local, l));
                    }
                    Pattern::Object(fields) => {
                        let whole: Name = id("_o");
                        out.push(Ls::Local(whole, l));
                        for (key, n) in fields {
                            let field_ty = match &ty {
                                Ty::Object(types) => {
                                    types.iter().find(|(k, _)| k == key).map_or(Ty::Any, |(_, t)| t.clone())
                                }
                                _ => Ty::Any,
                            };
                            let local = mangle(n);
                            out.push(Ls::Local(local, index(L::Slot(whole), text(key))));
                            self.bind(n, Bound::Value(L::Slot(local), field_ty));
                        }
                    }
                    Pattern::List(_) => {
                        return Err(refused(
                            *at,
                            "`const [a, b] = ...` is for hooks, at the top of a component",
                        ))
                    }
                }
            }
            Stmt::Expr(value) => match &value.kind {
                Kind::Call(..) => out.push(Ls::Do(self.expr(value)?.0)),
                Kind::Binary("&&", test, then) if matches!(then.kind, Kind::Call(..)) => {
                    let (test_l, ty) = self.expr(test)?;
                    self.truth(test.at, &ty, "the left of `&&`")?;
                    let (then, _) = self.expr(then)?;
                    out.push(Ls::If(test_l, vec![Ls::Do(then)], Vec::new()));
                }
                _ => return Err(refused(value.at, "a statement here is a call, `setOpen(true)`")),
            },
            Stmt::If(test, then, other) => {
                let (test_l, ty) = self.expr(test)?;
                self.truth(test.at, &ty, "the test of `if`")?;
                self.scopes.push(HashMap::new());
                let then = self.block(then);
                self.scopes.pop();
                self.scopes.push(HashMap::new());
                let other = self.block(other);
                self.scopes.pop();
                out.push(Ls::If(test_l, then?, other?));
            }
            Stmt::Return(_, None) => out.push(Ls::Return(None)),
            Stmt::Return(_, Some(value)) => out.push(Ls::Return(Some(self.expr(value)?.0))),
        }
        Ok(())
    }
}

/// A record of named values; with none, the empty table (a list).
pub(crate) fn record(fields: Vec<(Rc<str>, L)>) -> L {
    if fields.is_empty() {
        L::List(Vec::new())
    } else {
        L::Record(fields)
    }
}

/// What an `onChange` reads as `e.currentTarget.value` (or `.checked`).
fn change_value(kind: &str, e: &Name) -> Out {
    let value = || index(L::Slot(*e), text("value"));
    match kind {
        "range" => (value(), Ty::Number),
        "checkbox" => {
            (bin(Op::And, bin(Op::Ne, value(), num(0.0)), bin(Op::Ne, value(), L::Bool(false))), Ty::Truth)
        }
        _ => (index(L::Slot(*e), text("option")), Ty::Text),
    }
}

/// Whether `Number` reads the text as a number, by the guide's rule (`R.num`): empty, a
/// decimal number, `0x`, `0o` or `0b` digits, or `Infinity` with a sign.
fn numeric(text: &str) -> bool {
    let text = text.trim();
    let bare = text.strip_prefix(['-', '+']).unwrap_or(text);
    let based = [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)]
        .iter()
        .find_map(|(prefix, base)| text.strip_prefix(prefix).map(|digits| (digits, *base)));
    if let Some((digits, base)) = based {
        return !digits.is_empty() && digits.chars().all(|c| c.is_digit(base));
    }
    text.is_empty()
        || bare == "Infinity"
        || (bare.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '-' | '+'))
            && bare.chars().any(|c| c.is_ascii_digit())
            && bare.parse::<f64>().is_ok())
}
