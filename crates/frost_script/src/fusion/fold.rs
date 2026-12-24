//! Before any code is written: a method that runs straight through (no branch, no loop, one
//! `return` at its end), or a small one, is folded into every caller (one that gives back a
//! `ref` never is: a place is meant there). What nothing calls any more is left out.

use std::collections::{HashMap, HashSet};

pub(super) use super::rewrite::{block, each, expr, within, Rewrite};
use crate::at_once::at_once;
use crate::fusion::tree::{Arg, Binary, Builtin, Expr, Function, Module, Param, Scalar, Stmt, Type};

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

impl Objects {
    fn of(module: &Module) -> Self {
        Self(module.structs.iter().filter(|one| one.object).map(|one| one.name.clone()).collect())
    }

    fn name(mut self, module: &mut Module) {
        if !self.0.is_empty() {
            types(module, &mut self);
        }
    }
}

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
    Objects::of(module).name(module);
}

/// Makes every type of `module` that names one of `engine`'s classes an object.
pub fn objects_of(module: &mut Module, engine: &Module) {
    Objects::of(engine).name(module);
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

/// The names of the methods a method calls, in the order it calls them.
pub(super) fn calls(function: &Function) -> Vec<&str> {
    let mut found = Vec::new();
    each(&function.body, &mut |expr| {
        if let Expr::Call(name, _) = expr {
            found.push(name.as_str());
        }
    });
    found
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

/// A method with branches or loops in it is folded into its callers when it is no
/// bigger than this; a bigger one stays a call. One that runs straight through is
/// folded whatever its size: it is what a loop of four rows at a time can see through.
const SMALL: usize = 40;

/// How much there is of a method: its expressions, counted.
fn size(function: &Function) -> usize {
    let mut size = 0;
    each(&function.body, &mut |_| size += 1);
    size
}

struct Folder<'a> {
    /// The methods settled so far, and the engine's, settled before any script's.
    done: &'a HashMap<String, Function>,
    engine: &'a HashMap<String, Function>,
    marks: &'a mut usize,
    /// Methods called from one place only (folding one makes the module smaller), and from
    /// two when no bigger than twice [`SMALL`] as folded (one copy more), by their callers.
    once: [&'a HashMap<String, usize>; 2],
}

impl Folder<'_> {
    /// The method a call is of and whether it is folded whole (its branches with it), when
    /// it is folded at all.
    fn folded(&self, name: &str, given: &[Arg]) -> Option<(&Function, bool)> {
        let callee = self.done.get(name).or_else(|| self.engine.get(name))?;
        if callee.params.len() != given.len() || !callee.folds() {
            return None;
        }
        if straight(callee) {
            return Some((callee, false));
        }
        // Two callers: measured as folded (a chain doubled).
        let shared = |callers: &usize| *callers == 1 || size(callee) <= 2 * SMALL;
        let once = || self.once.iter().find_map(|once| once.get(name)).is_some_and(shared);
        (size(callee) <= SMALL || once()).then_some((callee, true))
    }
}

impl Rewrite for Folder<'_> {
    fn after(&mut self, expr: Expr) -> Expr {
        let Expr::Call(name, given) = &expr else { return expr };
        let Some((callee, whole)) = self.folded(name, given) else { return expr };
        let mut moved = Moved {
            mark: *self.marks + 1,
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
        let folded = if whole {
            first.extend(block(&mut moved, &callee.body));
            Expr::Body(first, callee.returns.clone())
        } else {
            let (body, value) = match callee.body.split_last() {
                Some((Stmt::Return(_, value), before)) => (before, value.as_ref()),
                _ => (&callee.body[..], None),
            };
            first.extend(block(&mut moved, body));
            let value = value.map(|value| Box::new(self::expr(&mut moved, value)));
            Expr::Block(first, value, callee.returns.clone())
        };
        *self.marks += 1;
        folded
    }
}

/// The script of a game's module a name is of, as [`named`] puts it before the name
/// (`s0.`), and none for a method of the engine's, or of trees that are no game's.
fn script(name: &str) -> Option<&str> {
    let digits = name.strip_prefix('s')?.bytes().take_while(u8::is_ascii_digit).count();
    (digits > 0 && name[1 + digits..].starts_with('.')).then(|| &name[..digits + 2])
}

/// The methods of one script, or the engine's: what folds among itself. A script calls its
/// own methods and the engine's, never another script's, so each is folded alone, at once
/// with the others, and what it becomes does not depend on them but where a method of the
/// engine's has one caller or two in the whole game.
#[derive(Default)]
struct Group {
    from: HashMap<String, Function>,
    /// Its methods' names, in the module's order.
    order: Vec<String>,
    /// How many calls were folded: each one's mark (`Moved`).
    marks: usize,
    /// Its methods called from one place or two ([`Folder::once`]).
    once: HashMap<String, usize>,
}

/// The calls of the engine's methods some methods make, by how many.
type Sites = HashMap<String, usize>;

impl Group {
    fn settle(
        &mut self,
        name: &str,
        done: &mut HashMap<String, Function>,
        engine: Option<&Group>,
        none: &(HashMap<String, Function>, Sites),
    ) {
        // Taken: a method that calls itself, however far round, is met while it is not in
        // either and stays a call.
        let Some(mut function) = self.from.remove(name) else { return };
        // What it calls is settled first.
        for callee in calls(&function) {
            self.settle(callee, done, engine, none);
        }
        let engine = engine.map_or((&none.0, &none.1), |engine| (&engine.from, &engine.once));
        let mut folder =
            Folder { done, engine: engine.0, marks: &mut self.marks, once: [&self.once, engine.1] };
        let mut folds = false;
        each(&function.body, &mut |expr| {
            folds |=
                matches!(expr, Expr::Call(name, given) if !folds && folder.folded(name, given).is_some());
        });
        if folds {
            function.body = block(&mut folder, &function.body);
        }
        done.insert(name.to_owned(), function);
    }

    /// Folds every call that may be, once through: the engine's methods are `engine`'s.
    fn round(&mut self, engine: Option<&Group>) {
        let mut done = HashMap::with_capacity(self.from.len());
        let none = (HashMap::new(), HashMap::new());
        for name in std::mem::take(&mut self.order) {
            self.settle(&name, &mut done, engine, &none);
            self.order.push(name);
        }
        self.from = done;
    }

    /// Its methods its entries reach and those of `roots` that are its own.
    fn reached<'a>(&'a self, roots: impl Iterator<Item = &'a str>) -> HashSet<&'a str> {
        let entries = self.from.values().filter(|f| f.entry).map(|f| f.name.as_str());
        let mut next: Vec<&str> = roots.chain(entries).collect();
        let mut reached = HashSet::new();
        while let Some(name) = next.pop() {
            if let Some(function) = self.from.get(name).filter(|_| reached.insert(name)) {
                next.extend(calls(function));
            }
        }
        reached.retain(|name| self.from.contains_key(*name));
        reached
    }

    /// Counts who is called from one place or two, for the next round: of the calls its
    /// methods that are reached make, and those of `asked`, made from elsewhere. Gives the
    /// calls of methods that are not its own.
    fn count(&mut self, roots: &[&str], asked: Sites) -> Sites {
        let mut sites: HashMap<&str, usize> =
            asked.iter().map(|(name, count)| (name.as_str(), *count)).collect();
        for name in self.reached(roots.iter().copied().chain(asked.keys().map(String::as_str))) {
            for callee in calls(&self.from[name]) {
                // A method that calls itself is never folded.
                *sites.entry(callee).or_default() += if callee == name { 2 } else { 1 };
            }
        }
        let folded =
            |f: &Function, count: usize| f.once() && (count == 1 || count == 2 && size(f) <= 2 * SMALL);
        let (mut once, mut others) = (HashMap::new(), HashMap::new());
        for (name, count) in sites {
            match self.from.get(name) {
                Some(f) if !roots.contains(&name) && folded(f, count) => {
                    once.insert(name.to_owned(), count);
                }
                Some(_) => {}
                None => drop(others.insert(name.to_owned(), count)),
            }
        }
        self.once = once;
        others
    }
}

/// `%` on floats a call and an array written out one form ([`Remainders`], `filled.rs`), in
/// a method that has either.
fn first(function: &mut Function) {
    let mut any = false;
    each(&function.body, &mut |expr| {
        any |= match expr {
            Expr::Binary(Binary::Rem, of, ..) => matches!(of, Scalar::F32 | Scalar::F64),
            Expr::Block(body, ..) => super::filled::may(body),
            _ => false,
        };
    });
    if any {
        function.body = block(&mut super::filled::Filled, &block(&mut Remainders, &function.body));
    }
}

/// Makes `%` on floats a call, folds methods into their callers when `folding`, and drops
/// what the entries can no longer reach.
///
/// Folded: what runs straight through, what is small, and, round after round until a round
/// folds none, what has one caller, or two (`Find`'s) and is no bigger than twice [`SMALL`].
pub fn fold(module: &mut Module, folding: bool) {
    super::copies::given(module); // First: every call is still a call (`copies.rs`).
    let order: Vec<String> = module.functions.iter().map(|f| f.name.clone()).collect();
    // What the module's beginning runs, and what the door reaches beside the steps.
    let roots: Vec<&str> = module.inits.iter().chain(&module.reached).map(String::as_str).collect();
    // Each script's methods and the engine's; one group when any calls into another's.
    let own = |f: &Function| {
        calls(f).iter().filter_map(|callee| script(callee)).all(|of| script(&f.name) == Some(of))
    };
    let apart = module.functions.iter().all(own);
    let mut engine = Group::default();
    let mut places: HashMap<String, usize> = HashMap::new();
    let mut scripts: Vec<Group> = Vec::new();
    for function in module.functions.drain(..) {
        let group = match script(&function.name).filter(|_| apart) {
            None => &mut engine,
            Some(of) => {
                let next = scripts.len();
                let at = *places.entry(of.to_owned()).or_insert(next);
                if at == next {
                    scripts.push(Group::default());
                }
                &mut scripts[at]
            }
        };
        group.order.push(function.name.clone());
        group.from.insert(function.name.clone(), function);
    }
    engine.from.values_mut().for_each(first);
    scripts = at_once(scripts, |mut group| {
        group.from.values_mut().for_each(first);
        group
    });
    // What every script asks of the engine's methods, by how many calls.
    let together = |groups: Vec<(Group, Sites)>| {
        let (mut scripts, mut sites) = (Vec::with_capacity(groups.len()), Sites::new());
        for (group, asked) in groups {
            asked.into_iter().for_each(|(name, count)| *sites.entry(name).or_default() += count);
            scripts.push(group);
        }
        (scripts, sites)
    };
    let mut before = None;
    loop {
        if !folding {
            break;
        }
        engine.round(None);
        let (settled, asked) = together(at_once(scripts, |mut group| {
            group.round(Some(&engine));
            let asked = group.count(&roots, Sites::new());
            (group, asked)
        }));
        scripts = settled;
        engine.count(&roots, asked);
        let marks: usize = engine.marks + scripts.iter().map(|group| group.marks).sum::<usize>();
        let done = engine.once.is_empty() && scripts.iter().all(|group| group.once.is_empty());
        if done || before.replace(marks) == Some(marks) {
            break;
        }
    }
    let (mut scripts, asked) = together(at_once(scripts, |mut group| {
        let live: HashSet<String> =
            group.reached(roots.iter().copied()).into_iter().map(str::to_owned).collect();
        group.from.retain(|name, _| live.contains(name));
        let asked = group.count(&roots, Sites::new());
        (group, asked)
    }));
    let live: HashSet<String> = engine
        .reached(roots.iter().copied().chain(asked.keys().map(String::as_str)))
        .into_iter()
        .map(str::to_owned)
        .collect();
    engine.from.retain(|name, _| live.contains(name));
    let mut left = |name: &String| match script(name).and_then(|of| places.get(of)) {
        Some(at) => scripts[*at].from.remove(name),
        None => engine.from.remove(name),
    };
    let functions = order.iter().filter_map(&mut left).collect();
    module.functions = functions;
}
