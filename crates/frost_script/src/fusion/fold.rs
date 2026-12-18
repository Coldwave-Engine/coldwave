//! Before any code is written: a method that runs straight through (no branch, no loop, one
//! `return` at its end), or a small one, is folded into every caller (one that gives back a
//! `ref` never is: a place is meant there). What nothing calls any more is left out.

use std::collections::{HashMap, HashSet};

use crate::fusion::tree::{Arg, Binary, Builtin, Expr, Function, Module, Param, Scalar, Stmt, Type};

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
        Expr::As(kind, of) => Expr::As(kind.clone(), inner(r, of)),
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

/// Every method and struct of a script named again, so that two scripts of one game can
/// each have a `Game` and a `Step`.
struct Named<'a>(&'a str);

/// A name that starts with `frost.` is the engine's (`dotnet-random/random.ir`), shared by
/// every script of a game: no script's own name can have a dot in it.
fn engines(name: &str) -> bool {
    name.starts_with("frost.")
}

impl Rewrite for Named<'_> {
    fn kind(&mut self, of: &Type) -> Type {
        let prefix = self.0;
        of.map(&|named| match named {
            Type::Struct(name) if !engines(name) => Type::Struct(format!("{prefix}{name}")),
            Type::Object(name) if !engines(name) => Type::Object(format!("{prefix}{name}")),
            other => other.clone(),
        })
    }
    fn after(&mut self, expr: Expr) -> Expr {
        match expr {
            Expr::Call(name, given) if !engines(&name) => Expr::Call(format!("{}{name}", self.0), given),
            Expr::New(name, set) => Expr::New(format!("{}{name}", self.0), set),
            Expr::NewObject(name) if !engines(&name) => Expr::NewObject(format!("{}{name}", self.0)),
            Expr::Static(name) => Expr::Static(format!("{}{name}", self.0)),
            other => other,
        }
    }
}

/// Every type of a module again, as `kind` gives it: its structs' fields, its methods'
/// parameters and returns, and every type their trees name.
pub(super) fn types(module: &mut Module, rewrite: &mut dyn Rewrite) {
    for one in &mut module.structs {
        for (_, of) in &mut one.fields {
            *of = rewrite.kind(of);
        }
    }
    for (_, of) in &mut module.statics {
        *of = rewrite.kind(of);
    }
    for function in &mut module.functions {
        for param in &mut function.params {
            if let Param::Value(_, of) = param {
                *of = rewrite.kind(of);
            }
        }
        function.returns = function.returns.as_ref().map(|of| rewrite.kind(of));
        function.body = block(rewrite, &function.body);
    }
}

/// A class is named in the text as a struct is: once all are read, each is an object.
pub(super) struct Objects(pub(super) HashSet<String>);

impl Rewrite for Objects {
    fn kind(&mut self, of: &Type) -> Type {
        of.map(&|named| match named {
            Type::Struct(name) if self.0.contains(name) => Type::Object(name.clone()),
            other => other.clone(),
        })
    }
}

/// Makes every type that names one of the module's classes an object.
pub fn objects(module: &mut Module) {
    let classes: HashSet<String> =
        module.structs.iter().filter(|one| one.object).map(|one| one.name.clone()).collect();
    if !classes.is_empty() {
        types(module, &mut Objects(classes));
    }
}

/// Puts `prefix` before the name of every method and struct of a script's module.
pub fn named(module: &mut Module, prefix: &str) {
    types(module, &mut Named(prefix));
    for one in &mut module.structs {
        one.name = format!("{prefix}{}", one.name);
    }
    for function in &mut module.functions {
        function.name = format!("{prefix}{}", function.name);
        for param in &mut function.params {
            if let Param::State(_, of) = param {
                *of = format!("{prefix}{of}");
            }
        }
    }
    for step in &mut module.steps {
        step.function = format!("{prefix}{}", step.function);
    }
    for (name, _) in &mut module.statics {
        *name = format!("{prefix}{name}");
    }
    for name in module.inits.iter_mut().chain(&mut module.scenes).chain(&mut module.restores) {
        *name = format!("{prefix}{name}");
    }
    for (name, _) in &mut module.kinds {
        *name = format!("{prefix}{name}");
    }
}

/// `%` on floats is a method the module carries; from here on it is a call like any other.
struct Remainders;

impl Rewrite for Remainders {
    fn after(&mut self, expr: Expr) -> Expr {
        match expr {
            Expr::Binary(Binary::Rem, Scalar::F32, left, right) => {
                Expr::Call("frost_rem_f32".to_owned(), vec![Arg::Value(*left), Arg::Value(*right)])
            }
            Expr::Binary(Binary::Rem, Scalar::F64, left, right) => {
                Expr::Call("frost_rem_f64".to_owned(), vec![Arg::Value(*left), Arg::Value(*right)])
            }
            other => other,
        }
    }
}

/// The names of the methods a tree calls.
pub(super) struct Calls(pub(super) Vec<String>);

impl Rewrite for Calls {
    fn after(&mut self, expr: Expr) -> Expr {
        if let Expr::Call(name, _) = &expr {
            self.0.push(name.clone());
        }
        expr
    }
}

pub(super) fn calls(function: &Function) -> Vec<String> {
    let mut found = Calls(Vec::new());
    block(&mut found, &function.body);
    found.0
}

/// A method's names, each given a mark of its own so that it meets nothing of the caller's.
struct Moved {
    mark: usize,
    locals: HashMap<String, String>,
    states: HashMap<String, String>,
    parts: HashMap<String, String>,
}

impl Rewrite for Moved {
    fn name(&mut self, name: &str) -> String {
        let mark = self.mark;
        self.locals.entry(name.to_owned()).or_insert_with(|| format!("{name}~{mark}")).clone()
    }
    fn state(&mut self, name: &str) -> String {
        self.states[name].clone()
    }
    fn part(&mut self, name: &str) -> String {
        self.parts[name].clone()
    }
}

/// Whether a method runs straight through: only `let`, assignments and calls, and at its
/// end the one `return` if it returns a value.
fn straight(function: &Function) -> bool {
    let (last, before) = match function.body.split_last() {
        Some((last, before)) => (Some(last), before),
        None => (None, &function.body[..]),
    };
    // A `try` has a body of its own, which may `return`: it is not straight through.
    let tries = |s: &Stmt| matches!(s, Stmt::Do(_, Expr::Builtin(Builtin::Try, _)));
    let plain = |s: &Stmt| matches!(s, Stmt::Let(..) | Stmt::Set(..) | Stmt::Do(..)) && !tries(s);
    before.iter().all(plain)
        && match (last, &function.returns) {
            (Some(Stmt::Return(_, Some(_))), Some(_)) => true,
            (Some(Stmt::Return(_, None)), None) | (None, None) => true,
            (Some(other), None) => plain(other),
            _ => false,
        }
}

/// How much there is of a method: its statements and expressions, counted.
struct Size(usize);

impl Rewrite for Size {
    fn after(&mut self, expr: Expr) -> Expr {
        self.0 += 1;
        expr
    }
}

/// A method with branches or loops in it is folded into its callers when it is no
/// bigger than this; a bigger one stays a call. One that runs straight through is
/// folded whatever its size: it is what a loop of four rows at a time can see through.
const SMALL: usize = 40;

fn size(function: &Function) -> usize {
    let mut size = Size(0);
    block(&mut size, &function.body);
    size.0
}

struct Folder<'a> {
    done: &'a HashMap<String, Function>,
    marks: &'a mut usize,
    /// Methods called from one place only (folding one makes the module smaller), and from
    /// two when no bigger than twice [`SMALL`] as folded (one copy more), by their callers.
    once: &'a HashMap<String, usize>,
}

impl Rewrite for Folder<'_> {
    fn after(&mut self, expr: Expr) -> Expr {
        let Expr::Call(name, given) = &expr else { return expr };
        let Some(callee) = self.done.get(name).filter(|f| f.params.len() == given.len() && f.folds()) else {
            return expr;
        };
        let whole = !straight(callee); // Two callers: measured as folded (a chain doubled).
        let shared = |callers: &usize| *callers == 1 || size(callee) <= 2 * SMALL;
        if whole && size(callee) > SMALL && !self.once.get(name).is_some_and(shared) {
            return expr;
        }
        *self.marks += 1;
        let mut moved = Moved {
            mark: *self.marks,
            locals: HashMap::new(),
            states: HashMap::new(),
            parts: HashMap::new(),
        };
        let mut first = Vec::new();
        for (param, arg) in callee.params.iter().zip(given) {
            match (param, arg) {
                // What it is given is worked out where the call stood, in the order written.
                // Line 0: the line the caller is on.
                (Param::Value(name, of), Arg::Value(value)) => {
                    first.push(Stmt::Let(0, moved.name(name), of.clone(), value.clone()))
                }
                (Param::State(name, _), Arg::State(mine)) => {
                    drop(moved.states.insert(name.clone(), mine.clone()))
                }
                (Param::Columns(name, _), Arg::Columns(mine)) => {
                    drop(moved.parts.insert(name.clone(), mine.clone()))
                }
                _ => return expr,
            }
        }
        if whole {
            first.extend(block(&mut moved, &callee.body));
            return Expr::Body(first, callee.returns.clone());
        }
        let (body, value) = match callee.body.split_last() {
            Some((Stmt::Return(_, value), before)) => (before, value.as_ref()),
            _ => (&callee.body[..], None),
        };
        first.extend(block(&mut moved, body));
        let value = value.map(|value| Box::new(self::expr(&mut moved, value)));
        Expr::Block(first, value, callee.returns.clone())
    }
}

fn settle(
    name: &str,
    from: &HashMap<String, Function>,
    done: &mut HashMap<String, Function>,
    busy: &mut HashSet<String>,
    marks: &mut usize,
    once: &HashMap<String, usize>,
) {
    if done.contains_key(name) || !busy.insert(name.to_owned()) {
        return;
    }
    let Some(function) = from.get(name) else { return };
    // What it calls is settled first; a method that calls itself, however far round, is
    // met while it is busy and stays a call.
    for callee in calls(function) {
        settle(&callee, from, done, busy, marks, once);
    }
    let body = block(&mut Folder { done, marks, once }, &function.body);
    busy.remove(name);
    done.insert(
        name.to_owned(),
        Function {
            name: function.name.clone(),
            entry: function.entry,
            params: function.params.clone(),
            returns: function.returns.clone(),
            body,
        },
    );
}

/// The methods the entries reach, by name, and those the module's beginning does.
fn reached(order: &[String], from: &HashMap<String, Function>, inits: &[String]) -> HashSet<String> {
    let mut reached: HashSet<String> = HashSet::new();
    let mut next: Vec<String> = order.iter().filter(|name| from[*name].entry).cloned().collect();
    next.extend(inits.iter().cloned());
    while let Some(name) = next.pop() {
        if let Some(function) = from.get(&name).filter(|_| reached.insert(name.clone())) {
            next.extend(calls(function));
        }
    }
    reached
}

/// Makes `%` on floats a call, folds methods into their callers when `folding`, and drops
/// what the entries can no longer reach.
///
/// Folded: what runs straight through, what is small, and, round after round until a round
/// folds none, what has one caller, or two (`Find`'s) and is no bigger than twice [`SMALL`].
pub fn fold(module: &mut Module, folding: bool) {
    super::copies::given(module); // First: every call is still a call (`copies.rs`).
    for function in &mut module.functions {
        function.body = block(&mut super::filled::Filled, &block(&mut Remainders, &function.body));
    }
    let order: Vec<String> = module.functions.iter().map(|f| f.name.clone()).collect();
    // What the module's beginning runs, and what the door reaches beside the steps.
    let roots: Vec<String> = module.inits.iter().chain(&module.reached).cloned().collect();
    let mut from: HashMap<String, Function> =
        module.functions.drain(..).map(|f| (f.name.clone(), f)).collect();
    let mut once: HashMap<String, usize> = HashMap::new();
    let (mut marks, mut round) = (0, usize::MAX);
    if folding {
        loop {
            let (mut done, mut busy) = (HashMap::new(), HashSet::new());
            for name in &order {
                settle(name, &from, &mut done, &mut busy, &mut marks, &once);
            }
            from = done;
            let live = reached(&order, &from, &roots);
            let mut sites: HashMap<String, usize> = HashMap::new();
            for name in &live {
                for callee in calls(&from[name]) {
                    // A method that calls itself is never folded.
                    *sites.entry(callee.clone()).or_default() += if callee == *name { 2 } else { 1 };
                }
            }
            let folded = |name: &String, count: usize| {
                from.get(name).is_some_and(|f| f.once() && (count == 1 || count == 2 && size(f) <= 2 * SMALL))
            };
            once = sites
                .into_iter()
                .filter(|(name, count)| !roots.contains(name) && folded(name, *count))
                .collect();
            if once.is_empty() || marks == round {
                break;
            }
            round = marks;
        }
    }
    let live = reached(&order, &from, &roots);
    module.functions =
        order.iter().filter(|name| live.contains(*name)).filter_map(|name| from.remove(name)).collect();
}
