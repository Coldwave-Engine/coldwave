//! The screens' logic lowered straight to the engine's form (`frost_ui::screens::form`).
//! The lowering writes each screen's values and statements as the form's own `Expr` and
//! `Stmt` (`L`, `Ls` here), with every name an id of the screen's names (`id`): a slot
//! names one, a component call names its component, a local or a loop its variables, a
//! function its parameters (in `captures`, until resolved). `piece` resolves them where
//! they stand, as the evaluator has them: a function's captures first, then its
//! parameters and locals in order, each name the nearest one declared before it; a name
//! declared in no function is the screen's constant of that name.

use std::collections::HashMap;
use std::rc::Rc;

use frost_ui::screens::form::{Entry, Func, Lib, Op, Quick};

pub(crate) use frost_ui::screens::form::{Expr as L, Stmt as Ls};

/// A name of the lowering, by its number among the screen's names: a local, a
/// parameter, a constant or a component.
pub(crate) type Name = u16;

type Hasher = std::hash::BuildHasherDefault<Quick>;

/// The names of the screen being lowered, each once.
#[derive(Default)]
struct Names {
    list: Vec<Rc<str>>,
    at: HashMap<Rc<str>, Name, Hasher>,
    /// A name being put together (`v_` and an author's local).
    made: String,
}

thread_local! {
    static NAMES: std::cell::RefCell<Names> = Default::default();
}

/// Starts the names of a screen.
pub(crate) fn begin() {
    NAMES.with_borrow_mut(|names| {
        names.list.clear();
        names.at.clear();
    });
}

/// The screen's names, by number, once it is lowered.
pub(crate) fn taken() -> Vec<Rc<str>> {
    NAMES.with_borrow_mut(|names| {
        names.at.clear();
        std::mem::take(&mut names.list)
    })
}

fn number(names: &mut Names, text: &str) -> Name {
    if let Some(at) = names.at.get(text) {
        return *at;
    }
    let at = Name::try_from(names.list.len()).expect("fewer than 65,536 names in a screen");
    let text: Rc<str> = text.into();
    names.list.push(Rc::clone(&text));
    names.at.insert(text, at);
    at
}

/// The number of a name.
pub(crate) fn id(text: &str) -> Name {
    NAMES.with_borrow_mut(|names| number(names, text))
}

/// The number of a name written in parts, put together only when it is new.
pub(crate) fn id_of(parts: &[&str]) -> Name {
    NAMES.with_borrow_mut(|names| {
        let mut made = std::mem::take(&mut names.made);
        made.clear();
        parts.iter().for_each(|part| made.push_str(part));
        let at = number(names, &made);
        names.made = made;
        at
    })
}

/// A number as the form keeps it (no negative zero).
pub(crate) fn num(n: f64) -> L {
    L::Num(if n == 0.0 { 0.0 } else { n })
}

pub(crate) fn text(s: &str) -> L {
    L::Str(s.into())
}

type Words = HashMap<&'static str, Rc<str>, std::hash::BuildHasherDefault<frost_ui::screens::form::Quick>>;

/// A word the compiler writes itself (a component's or a field's name): one string for
/// every use of it in the program.
pub(crate) fn word(s: &'static str) -> L {
    thread_local! {
        static WORDS: std::cell::RefCell<Words> = Default::default();
    }
    L::Str(WORDS.with_borrow_mut(|words| Rc::clone(words.entry(s).or_insert_with(|| s.into()))))
}

/// A name, read.
pub(crate) fn name(s: &str) -> L {
    L::Slot(id(s))
}

pub(crate) fn lib(lib: Lib, args: Vec<L>) -> L {
    L::Lib(lib, args)
}

pub(crate) fn bin(op: Op, a: L, b: L) -> L {
    L::Bin(op, Box::new(a), Box::new(b))
}

pub(crate) fn index(a: L, k: L) -> L {
    L::Index(Box::new(a), Box::new(k))
}

/// `-x`: a written number is that number negated.
pub(crate) fn neg(x: L) -> L {
    match x {
        L::Num(n) => L::Num(-n),
        x => L::Neg(Box::new(x)),
    }
}

/// `a .. b .. c`: joined from the right, as Luau's `..` is.
pub(crate) fn chain(parts: impl IntoIterator<Item = L>) -> L {
    let mut parts: Vec<L> = parts.into_iter().collect();
    let mut out = parts.pop().expect("a part");
    while let Some(part) = parts.pop() {
        out = bin(Op::Concat, part, out);
    }
    out
}

/// `a and b and c`: from the left.
pub(crate) fn all(parts: impl IntoIterator<Item = L>) -> L {
    let mut parts = parts.into_iter();
    let mut out = parts.next().expect("a part");
    for part in parts {
        out = bin(Op::And, out, part);
    }
    out
}

/// A function: its parameters by name (kept in `captures` until `piece` resolves it).
pub(crate) fn func(params: Vec<Name>, body: Vec<Ls>) -> L {
    let count = params.len() as u16;
    L::Func(Rc::new(Func { captures: params, params: count, slots: 0, body }))
}

/// The roots of a row a call of `component` under `local` makes, in `R.rows` until every
/// component of the screen is known (`shape::screen` writes them in, `roots`).
pub(crate) fn row_roots(component: &str, local: &str) -> L {
    L::Component(id(component), vec![text(local)])
}

/// The local a placeholder of `row_roots` names, when these are its arguments: a real
/// call has three (its props, where it is and its hooks), a placeholder one string.
fn row_local(args: &[L]) -> Option<&Rc<str>> {
    match args {
        [L::Str(local)] => Some(local),
        _ => None,
    }
}

/// The component and its local a placeholder of `row_roots` stands for.
pub(crate) fn roots(e: &L) -> Option<(Rc<str>, Rc<str>)> {
    let L::Component(component, args) = e else { return None };
    let local = row_local(args)?;
    let component = NAMES.with_borrow(|names| Rc::clone(&names.list[usize::from(*component)]));
    Some((component, Rc::clone(local)))
}

/// Each name `e` reads, wherever it stands (in its functions too).
pub(crate) fn names(e: &L, each: &mut dyn FnMut(Name)) {
    let all = |es: &[L], each: &mut dyn FnMut(Name)| es.iter().for_each(|e| names(e, each));
    match e {
        L::Slot(n) => each(*n),
        L::Index(a, b) | L::Bin(_, a, b) => {
            names(a, each);
            names(b, each);
        }
        L::Call(f, args) => {
            names(f, each);
            all(args, each);
        }
        L::Lib(_, args) | L::Component(_, args) | L::List(args) => all(args, each),
        L::Not(a) | L::Neg(a) | L::Len(a) => names(a, each),
        L::If(c, a, b) => {
            names(c, each);
            names(a, each);
            names(b, each);
        }
        L::Record(fields) => fields.iter().for_each(|(_, v)| names(v, each)),
        L::Func(f) => f.body.iter().for_each(|s| stmt_names(s, each)),
        L::Nil | L::Bool(_) | L::Num(_) | L::Str(_) | L::Konst(_) => {}
    }
}

fn stmt_names(s: &Ls, each: &mut dyn FnMut(Name)) {
    match s {
        Ls::Local(_, e) | Ls::Do(e) | Ls::Return(Some(e)) => names(e, each),
        Ls::Return(None) => {}
        Ls::If(c, a, b) => {
            names(c, each);
            a.iter().chain(b).for_each(|s| stmt_names(s, each));
        }
        Ls::Each(_, _, list, body) => {
            names(list, each);
            body.iter().for_each(|s| stmt_names(s, each));
        }
    }
}

/// A screen's logic: its constants (top `const`s, then helpers) resolved, each component
/// (made now or kept from the screen's last compile), and its entry with the component it
/// renders.
#[derive(Debug)]
pub(crate) struct Block {
    pub(crate) konsts: Konsts,
    pub(crate) components: Vec<Rc<Component>>,
    pub(crate) entry: Entry,
    pub(crate) renders: Rc<str>,
    /// How many values and statements it held as lowered (for the count of a compile's work).
    #[cfg(test)]
    pub(crate) size: usize,
}

/// The screen's constants resolved, with what they are known to be for the components'
/// bindings (`form::konsts`), or why they do not resolve.
pub(crate) type Konsts = Result<Rc<(Vec<L>, frost_ui::screens::form::Konsts)>, String>;

/// A component compiled on its own: what the screen's next compile keeps of it while its
/// text and the file's context are as they were (`shape::screen`).
#[derive(Debug)]
pub(crate) struct Component {
    pub(crate) name: Rc<str>,
    pub(crate) templates: Vec<super::nodes::Template>,
    /// Its root nodes' locals.
    pub(crate) roots: Vec<Rc<str>>,
    /// The roots written into each of its rows (`shape::rooted`): the row's component, its
    /// local and the roots, which it is kept only while they stay.
    pub(crate) rows: Vec<Row>,
    /// Its function resolved alone, or why it is not.
    pub(crate) resolved: Result<Resolved, String>,
    /// Its calls as they were expanded (`nodes::Expansion`).
    pub(crate) expanded: std::cell::RefCell<HashMap<Box<str>, super::expansion::Expansion>>,
}

/// A row's roots written into a component: the row's component, its local and the roots.
pub(crate) type Row = (Rc<str>, Rc<str>, Vec<Rc<str>>);

/// A component's function resolved alone (`alone`): its components numbered by its own
/// order of first appearance (`calls`, itself among them), its tables made constants after
/// the screen's own (`form::hoist`), whether it reads its props whole, and what it was last
/// written as, with whether each of its components read its props whole then.
#[derive(Debug)]
pub(crate) struct Resolved {
    pub(crate) func: Rc<Func>,
    pub(crate) calls: Vec<Rc<str>>,
    pub(crate) tables: Vec<L>,
    pub(crate) whole: bool,
    pub(crate) written: std::cell::RefCell<Option<(Vec<bool>, Rc<frost_ui::screens::form::Alone>)>>,
}

/// One function being resolved: its scopes of names to slots, and what it captured.
#[derive(Default)]
struct Scope {
    names: Vec<(Name, u16)>,
    /// Where each scope of `names` starts.
    starts: Vec<usize>,
    captures: Vec<(Name, u16)>,
    slots: u16,
}

struct Resolve<'b> {
    funcs: Vec<Scope>,
    /// Each name's constant, and its component's number, by the name's number.
    konsts: Vec<Option<u16>>,
    components: Vec<Option<u16>>,
    order: Vec<Name>,
    names: &'b [Rc<str>],
}

type Res<X> = Result<X, String>;

impl<'b> Resolve<'b> {
    fn new(names: &'b [Rc<str>]) -> Self {
        let count = names.len();
        Resolve {
            funcs: vec![Scope::default()],
            konsts: vec![None; count],
            components: vec![None; count],
            order: Vec::new(),
            names,
        }
    }

    fn declare(&mut self, name: Name) -> u16 {
        let f = self.funcs.last_mut().expect("a function");
        let slot = f.slots;
        f.slots += 1;
        f.names.push((name, slot));
        slot
    }

    fn open(&mut self) {
        let f = self.funcs.last_mut().expect("a function");
        f.starts.push(f.names.len());
    }

    fn close(&mut self) {
        let f = self.funcs.last_mut().expect("a function");
        let start = f.starts.pop().expect("a scope");
        f.names.truncate(start);
    }

    /// The slot of `name` in function `depth`, capturing it from those around it.
    fn find(&mut self, name: Name, depth: usize) -> Option<u16> {
        let f = &self.funcs[depth];
        if let Some((_, slot)) = f.names.iter().rev().find(|(n, _)| *n == name) {
            return Some(*slot);
        }
        if let Some((_, slot)) = f.captures.iter().find(|(n, _)| *n == name) {
            return Some(*slot);
        }
        if depth == 0 {
            return None;
        }
        self.find(name, depth - 1)?;
        let f = &mut self.funcs[depth];
        let slot = f.slots;
        f.slots += 1;
        f.captures.push((name, slot));
        Some(slot)
    }

    /// A component's number, in order of first appearance.
    fn component(&mut self, name: Name) -> u16 {
        let at = &mut self.components[usize::from(name)];
        match at {
            Some(at) => *at,
            None => {
                let n = self.order.len() as u16;
                *at = Some(n);
                self.order.push(name);
                n
            }
        }
    }

    fn exprs(&mut self, all: &mut [L]) -> Res<()> {
        all.iter_mut().try_for_each(|e| self.expr(e))
    }

    fn expr(&mut self, e: &mut L) -> Res<()> {
        match e {
            L::Nil | L::Bool(_) | L::Num(_) | L::Str(_) | L::Konst(_) => {}
            L::Slot(name) => {
                let depth = self.funcs.len() - 1;
                if let Some(slot) = self.find(*name, depth) {
                    *name = slot;
                } else if let Some(k) = self.konsts[usize::from(*name)] {
                    *e = L::Konst(k);
                } else {
                    return Err(format!(
                        "`{}` is not known to the engine's form",
                        self.names[usize::from(*name)]
                    ));
                }
            }
            L::Index(a, b) | L::Bin(_, a, b) => {
                self.expr(a)?;
                self.expr(b)?;
            }
            L::Call(f, args) => {
                self.expr(f)?;
                self.exprs(args)?;
            }
            L::Lib(_, args) | L::List(args) => self.exprs(args)?,
            L::Component(_, args) if row_local(args).is_some() => {
                return Err("a row's roots left unknown".into());
            }
            L::Component(name, args) => {
                self.exprs(args)?;
                *name = self.component(*name);
            }
            L::Not(a) | L::Neg(a) | L::Len(a) => self.expr(a)?,
            L::If(c, a, b) => {
                self.expr(c)?;
                self.expr(a)?;
                self.expr(b)?;
            }
            L::Record(fields) => fields.iter_mut().try_for_each(|(_, v)| self.expr(v))?,
            L::Func(f) => self.function(Rc::make_mut(f))?,
        }
        Ok(())
    }

    fn block(&mut self, stmts: &mut [Ls]) -> Res<()> {
        self.open();
        let out = stmts.iter_mut().try_for_each(|s| self.stmt(s));
        self.close();
        out
    }

    fn stmt(&mut self, s: &mut Ls) -> Res<()> {
        match s {
            Ls::Local(name, e) => {
                self.expr(e)?;
                *name = self.declare(*name);
            }
            Ls::Do(e) | Ls::Return(Some(e)) => self.expr(e)?,
            Ls::Return(None) => {}
            Ls::If(c, then, other) => {
                self.expr(c)?;
                self.block(then)?;
                self.block(other)?;
            }
            Ls::Each(at, item, list, body) => {
                self.expr(list)?;
                self.open();
                (*at, *item) = (self.declare(*at), self.declare(*item));
                let body = self.block(body);
                self.close();
                body?;
            }
        }
        Ok(())
    }

    /// A function resolved where it stands: its parameters, by name in `captures`, then
    /// its body; its slots numbered as the evaluator has them.
    fn function(&mut self, f: &mut Func) -> Res<()> {
        self.funcs.push(Scope::default());
        for p in std::mem::take(&mut f.captures) {
            self.declare(p);
        }
        let body = self.block(&mut f.body);
        let scope = self.funcs.pop().expect("this function");
        body?;
        // The slots as the evaluator has them: captures first, then the rest in order.
        let mut map: Vec<u16> = vec![0; scope.slots as usize];
        let mut next = 0u16;
        for (_, slot) in &scope.captures {
            map[*slot as usize] = next;
            next += 1;
        }
        for slot in 0..scope.slots {
            if !scope.captures.iter().any(|(_, s)| *s == slot) {
                map[slot as usize] = next;
                next += 1;
            }
        }
        // Where each capture is found in the function around this one.
        let depth = self.funcs.len() - 1;
        let mut from = Vec::with_capacity(scope.captures.len());
        for (name, _) in &scope.captures {
            from.push(self.find(*name, depth).ok_or("a capture with no source")?);
        }
        f.body.iter_mut().for_each(|s| super::form::renumber_stmt(s, &map));
        f.captures = from;
        f.slots = scope.slots;
        Ok(())
    }
}

/// A screen's constants resolved where they stand: a helper may call any helper of its
/// file (`shape::screen` refuses a loop). `konsts` are each constant's name and value.
pub(crate) fn konsts(konsts: Vec<(Name, L)>, names: &[Rc<str>]) -> Konsts {
    let mut r = Resolve::new(names);
    for (at, (name, _)) in konsts.iter().enumerate() {
        r.konsts[usize::from(*name)] = Some(at as u16);
    }
    let mut values = Vec::with_capacity(konsts.len());
    for (_, mut value) in konsts {
        r.expr(&mut value)?;
        values.push(value);
    }
    let (known, values) = frost_ui::screens::form::konsts(values);
    Ok(Rc::new((values, known)))
}

/// The screen's components made now, each resolved alone where it stands (`Resolved`):
/// the screen's constants by their names (`konsts`, their names), `components` each a
/// component's name and function.
pub(crate) fn alone(
    konsts: &[Name],
    known: &frost_ui::screens::form::Konsts,
    components: Vec<(Name, L)>,
    names: &[Rc<str>],
) -> Vec<Result<Resolved, String>> {
    let mut r = Resolve::new(names);
    for (at, name) in konsts.iter().enumerate() {
        r.konsts[usize::from(*name)] = Some(at as u16);
    }
    let own = konsts.len();
    components
        .into_iter()
        .map(|(name, mut value)| {
            for called in std::mem::take(&mut r.order) {
                r.components[usize::from(called)] = None;
            }
            r.expr(&mut value)?;
            r.component(name);
            let L::Func(mut func) = value else { return Err("F[name] is a function".into()) };
            let mut tables = Vec::new();
            super::form::hoist(Rc::make_mut(&mut func), own, &mut tables);
            let whole = frost_ui::screens::form::whole(&func, known);
            let calls = r.order.iter().map(|n| Rc::clone(&names[usize::from(*n)])).collect();
            Ok(Resolved { func, calls, tables, whole, written: Default::default() })
        })
        .collect()
}

/// A screen's block resolved and written as its piece of the program
/// (`frost_ui::screens::form::assemble`), with its components' names.
pub(crate) struct Piece {
    pub(crate) piece: frost_ui::screens::form::Piece,
    pub(crate) names: Vec<Rc<str>>,
}

/// Why a block does not resolve, and whether it is a component called and never made
/// (said only when no block has a name the form does not know).
pub(crate) type Unresolved = (bool, String);

/// A screen's piece of the program: its constants, its components numbered in order of
/// first appearance (each written alone, or as it was written before while the components
/// it numbers read their props as they did), its entry, and the tables only the engine
/// reads made constants. Its components are named as `assemble` is told: a name an
/// earlier screen's file already has is `SCREEN/NAME` there, so two files' `Row`s are two
/// components.
pub(crate) fn piece(block: &Block) -> Result<Piece, Unresolved> {
    let early = |why: &String| (false, why.clone());
    let konsts = block.konsts.as_ref().map_err(early)?;
    let mut resolved = Vec::with_capacity(block.components.len());
    for component in &block.components {
        resolved.push(component.resolved.as_ref().map_err(early)?);
    }
    let names: Vec<Rc<str>> = block.components.iter().map(|c| Rc::clone(&c.name)).collect();
    let by_name = |name: &str| names.iter().position(|n| **n == *name);
    // The piece's components in order of first appearance, each function's after its own.
    let mut order: Vec<Rc<str>> = Vec::with_capacity(names.len());
    let number = |name: &Rc<str>, order: &mut Vec<Rc<str>>| match order.iter().position(|n| n == name) {
        Some(at) => at as u16,
        None => {
            order.push(Rc::clone(name));
            order.len() as u16 - 1
        }
    };
    for r in &resolved {
        for called in &r.calls {
            number(called, &mut order);
        }
    }
    let mut entry = block.entry.clone();
    entry.component = number(&block.renders, &mut order);
    let mut at = Vec::with_capacity(order.len());
    for name in &order {
        let made = by_name(name)
            .ok_or_else(|| (true, format!("the component `{name}` is called and never made")))?;
        at.push(made);
    }
    let numbers: Vec<Vec<u16>> = resolved
        .iter()
        .map(|r| r.calls.iter().map(|c| order.iter().position(|n| n == c).unwrap_or(0) as u16).collect())
        .collect();
    let mut tables = Vec::new();
    let mut alone = Vec::with_capacity(at.len());
    for &made in &at {
        let (r, component) = (resolved[made], &block.components[made]);
        let bases = tables.len() as u32;
        tables.extend(r.tables.iter().cloned());
        let whole: Vec<bool> = r.calls.iter().map(|c| by_name(c).is_none_or(|i| resolved[i].whole)).collect();
        let mut written = r.written.borrow_mut();
        let kept = written.as_ref().filter(|(was, _)| *was == whole).map(|(_, w)| Rc::clone(w));
        let w = kept.unwrap_or_else(|| {
            let _span = frost_profile::span("tsx.encode");
            let w = Rc::new(frost_ui::screens::form::alone(
                &component.name,
                &r.func,
                &component.roots,
                &konsts.1,
                &whole,
                &names,
            ));
            *written = Some((whole, Rc::clone(&w)));
            w
        });
        alone.push((w, made, bases));
    }
    let placing: Vec<frost_ui::screens::form::Placing> = alone
        .iter()
        .map(|(w, made, tables)| frost_ui::screens::form::Placing {
            alone: w,
            numbers: &numbers[*made],
            tables: *tables,
        })
        .collect();
    let piece = {
        let _span = frost_profile::span("tsx.encode");
        frost_ui::screens::form::piece(&konsts.0, tables, &placing, std::slice::from_ref(&entry), &names)
    };
    Ok(Piece { piece, names })
}

/// How many values and statements a screen's statements and values hold.
#[cfg(test)]
pub(crate) fn size(values: &[&L]) -> usize {
    fn value(e: &L) -> usize {
        1 + match e {
            L::Index(a, b) | L::Bin(_, a, b) => value(a) + value(b),
            L::Call(f, args) => value(f) + args.iter().map(value).sum::<usize>(),
            L::Lib(_, args) | L::Component(_, args) | L::List(args) => args.iter().map(value).sum(),
            L::Not(a) | L::Neg(a) | L::Len(a) => value(a),
            L::If(c, a, b) => value(c) + value(a) + value(b),
            L::Record(fields) => fields.iter().map(|(_, v)| value(v)).sum(),
            L::Func(f) => f.body.iter().map(stmt).sum(),
            _ => 0,
        }
    }
    fn stmt(s: &Ls) -> usize {
        1 + match s {
            Ls::Local(_, e) | Ls::Do(e) | Ls::Return(Some(e)) => value(e),
            Ls::Return(None) => 0,
            Ls::If(c, a, b) => value(c) + a.iter().chain(b).map(stmt).sum::<usize>(),
            Ls::Each(_, _, list, body) => value(list) + body.iter().map(stmt).sum::<usize>(),
        }
    }
    values.iter().map(|e| value(e)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row's roots placeholder that `shape::rooted` did not replace is an error, never a
    /// call of the component it names.
    #[test]
    fn a_row_s_roots_left_unknown_are_refused() {
        begin();
        let main = id("Main");
        let rows = lib(Lib::Rows, vec![L::List(Vec::new()), num(32.0), text("P-1-"), row_roots("Row", "1")]);
        let names = taken();
        let Ok(konsts) = konsts(Vec::new(), &names) else { panic!("no constants resolve") };
        match alone(&[], &konsts.1, vec![(main, func(Vec::new(), vec![Ls::Do(rows)]))], &names).pop() {
            Some(Err(why)) => assert_eq!(why, "a row's roots left unknown"),
            Some(Ok(_)) => panic!("a row's roots left unknown resolved as a call"),
            None => panic!("no component"),
        }
    }
}
