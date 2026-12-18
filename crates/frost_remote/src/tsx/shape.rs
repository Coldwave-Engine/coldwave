//! A screen's components compiled: each function component once, as a function of the
//! engine's form that renders it under a name prefix and a state path it is given, and as
//! a template of its elements, which `nodes.rs` lays out as the scene form.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::rc::Rc;

use frost_ui::screens::form::{Entry, Lib, Op};

use super::classes::{self, Style};
use super::exprs::{mangle, record, Bound, Lower, Val, FROST, HOOKS};
use super::lowered::{
    self, all, bin, chain, func, id, id_of, index, lib, name as named, num, text, Block, Component, Ls, L,
};
use super::nodes::{Expander, Template, Templates};
use super::theme::Theme;
use super::tree::*;
use super::{did_you_mean, Fault, Game, Ty};

/// What a screen compiles to: its nodes and its logic.
pub(crate) struct Shaped {
    pub(crate) toml: String,
    pub(crate) block: Block,
}

/// A component's render statements as they are lowered.
pub(crate) type Render = Vec<Ls>;

/// The root nodes a row of a call of `component` under `local` has at its top.
fn row_roots_of(component: &str, local: &str, templates: &Templates) -> Vec<Rc<str>> {
    super::nodes::rows_of(component, local, templates).into_iter().map(Rc::from).collect()
}

/// Every row's roots (`lowered::row_roots`) of a component's statements written as the
/// list they stand for, each noted in `rows` (its component, local and roots).
fn rooted(stmts: &mut [Ls], templates: &Templates, rows: &mut Vec<lowered::Row>) {
    for stmt in stmts {
        match stmt {
            Ls::Do(L::Lib(Lib::Rows, args)) => {
                if let Some((component, local)) = args.get(3).and_then(lowered::roots) {
                    let roots = row_roots_of(&component, &local, templates);
                    args[3] = L::List(roots.iter().map(|root| L::Str(Rc::clone(root))).collect());
                    rows.push((component, local, roots));
                }
            }
            Ls::If(_, a, b) => {
                rooted(a, templates, rows);
                rooted(b, templates, rows);
            }
            Ls::Each(_, _, _, body) => rooted(body, templates, rows),
            _ => {}
        }
    }
}

/// What a screen's components were compiled to, kept for its next compile by each one's
/// text: while the file's context (`screen`: its imports, constants, helpers, functions'
/// names, theme and game) is as it was, a component whose text is as it was is not
/// lowered, resolved or written again, unless the roots of a row it renders changed.
#[derive(Default)]
pub(crate) struct Keeping {
    context: String,
    components: HashMap<Box<str>, Rc<Component>>,
    /// How many components the last compile made afresh (not kept): a count of its work.
    pub(crate) afresh: usize,
    /// The components the last compile that succeeded was made of: a compile that keeps
    /// each of them, in order, makes what it made (`screen` answers `None`).
    last: Vec<Rc<Component>>,
}

thread_local! {
    /// The number of the next screen's compile, by which a call's expansion kept is known
    /// to be placed by the last (`nodes::Expansion`).
    static COMPILE: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
}

/// Rows a list of state renders at most.
pub(crate) const MOST_ROWS: usize = 32;

fn refused(at: At, said: impl Into<String>) -> Fault {
    Fault::new(at, "E0493", said)
}

/// A value written with literals and other `const`s, worked out now.
fn constant(e: &Expr, known: &HashMap<String, Val>) -> Option<Val> {
    Some(match &e.kind {
        Kind::Number(n) => Val::Num(*n),
        Kind::Text(s) => Val::Str(s.to_string()),
        Kind::Truth(b) => Val::Truth(*b),
        Kind::Name(name) => known.get(*name)?.clone(),
        Kind::List(items) => {
            Val::List(items.iter().map(|item| constant(item, known)).collect::<Option<_>>()?)
        }
        Kind::Object(fields) => Val::Obj(
            fields.iter().map(|(k, v)| Some((k.to_string(), constant(v, known)?))).collect::<Option<_>>()?,
        ),
        Kind::Template(texts, values) if values.is_empty() => Val::Str(texts.concat()),
        Kind::Template(texts, values) => {
            let mut out = String::new();
            for (at, text) in texts.iter().enumerate() {
                out.push_str(text);
                if let Some(value) = values.get(at) {
                    match constant(value, known)? {
                        Val::Str(s) => out.push_str(&s),
                        Val::Num(n) => out.push_str(&super::exprs::number(n)),
                        _ => return None,
                    }
                }
            }
            Val::Str(out)
        }
        _ => return None,
    })
}

/// A screen compiled: `text` is its file, which `module` was read from, and `outside`
/// what it was compiled with beside it (its theme and the game, as text), which with its
/// file's top is the context its kept components (`keeping`) are kept under.
pub(crate) fn screen(
    name: &str,
    module: &Module,
    text: &str,
    outside: &str,
    keeping: &mut Keeping,
    theme: &Theme,
    game: &Game,
) -> Result<Option<Shaped>, Vec<Fault>> {
    lowered::begin();
    let mut faults = Vec::new();
    let mut base: HashMap<String, Bound> = HashMap::new();
    for import in &module.imports {
        for (imported, local) in &import.names {
            let bound = match &*import.from {
                "preact/hooks" => {
                    match HOOKS.iter().find(|hook| *hook == imported) {
                        Some(hook) => Bound::Import(hook),
                        None => {
                            let refusal = match *imported {
                                "useRef" | "useContext" | "useReducer" | "useLayoutEffect"
                                | "useCallback" | "useId" => {
                                    format!("`{imported}` is not taken: `useState`, `useEffect` and `useMemo` are")
                                }
                                _ => format!(
                                    "`preact/hooks` has no `{imported}` here.{}",
                                    did_you_mean(imported, HOOKS.iter().copied())
                                ),
                            };
                            faults.push(refused(import.at, refusal));
                            continue;
                        }
                    }
                }
                "frost" => match FROST.iter().find(|name| *name == imported) {
                    Some(name) => Bound::Import(name),
                    None => {
                        faults.push(refused(
                            import.at,
                            format!(
                                "`frost` has no `{imported}`: it has {}.{}",
                                FROST.join(", "),
                                did_you_mean(imported, FROST.iter().copied())
                            ),
                        ));
                        continue;
                    }
                },
                "frost/components" => match game.components.iter().find(|(part, _)| part == imported) {
                    Some(_) => Bound::Part(imported.to_string()),
                    None => {
                        faults.push(Fault::new(import.at, "E0497", format!("the game has no component `{imported}`: declare it under `[components]` in game.toml.{}", did_you_mean(imported, game.components.iter().map(|(n, _)| n.as_str())))));
                        continue;
                    }
                },
                "preact" => continue,
                from if from.ends_with(".css") => continue,
                from => {
                    faults.push(refused(import.at, format!("`{from}` cannot be imported here: `preact/hooks`, `frost`, `frost/components`, the theme (`./theme.css`) and files under `ui/`")));
                    continue;
                }
            };
            base.insert(local.to_string(), bound);
        }
    }
    let mut known = HashMap::new();
    let mut konsts = Vec::new();
    let mut context = String::with_capacity(outside.len() + 1024);
    context.push_str(name);
    context.push('\n');
    context.push_str(outside);
    for import in &module.imports {
        let _ = write!(context, "\nimport {}", import.from);
        import.names.iter().for_each(|(imported, local)| context.extend([" ", imported, " ", local]));
    }
    for (at, name, value) in &module.constants {
        match constant(value, &known) {
            Some(val) => {
                let _ = write!(context, "\nconst {name} {val:?}");
                konsts.push((konst(name), val.l()));
                base.insert(name.to_string(), Bound::Const(konst(name), val.clone()));
                known.insert(name.to_string(), val);
            }
            None => faults.push(refused(*at, format!("`const {name}` at the top of a screen is written with literals and other such `const`s; work a value out inside a component"))),
        }
    }
    // A function named with a capital is a component; any other is a helper, worked out
    // where it is called (`function clock(seconds: number) { ... }`).
    let helper = |function: &&Function| !function.name.starts_with(|c: char| c.is_ascii_uppercase());
    for function in &module.functions {
        context.extend(["\nfunction ", function.name]);
        if helper(&function) {
            context.extend([" ", &text[function.at..function.end]]);
        }
        let bound = if helper(&function) {
            Bound::Func(id_of(&["h_", function.name]))
        } else {
            Bound::Component(function.name.to_string())
        };
        base.insert(function.name.to_string(), bound);
    }
    for function in module.functions.iter().filter(helper) {
        let mut lower = Lower::new(&base, game, false);
        match lower.function(&function.params, &Body::Block(function.body.clone()), &[]) {
            Ok(l) if lower.timers.is_empty() => konsts.push((id_of(&["h_", function.name]), l)),
            Ok(_) => faults.push(refused(
                function.at,
                "a helper function starts no timeout: start one in a component's effect or handler",
            )),
            Err(fault) => faults.push(fault),
        }
    }
    // A helper's calls go to helpers of the file, never round to itself: the evaluator
    // keeps no count of how deep calls go, so a call too deep would end the game.
    let helpers: Vec<&Function> = module.functions.iter().filter(helper).collect();
    let calls: Vec<Vec<usize>> = helpers
        .iter()
        .map(|function| {
            let mut called = Vec::new();
            if let Some((_, l)) = konsts.iter().find(|(n, _)| *n == id_of(&["h_", function.name])) {
                lowered::names(l, &mut |n| {
                    if let Some(at) = helpers.iter().position(|h| n == id_of(&["h_", h.name])) {
                        called.push(at);
                    }
                });
            }
            called
        })
        .collect();
    for (at, function) in helpers.iter().enumerate() {
        // Through which helpers `at` comes back to itself, if it does.
        let mut path = vec![at];
        let mut seen = vec![false; helpers.len()];
        let back = round(at, &calls, &mut path, &mut seen);
        if back {
            let through: Vec<String> =
                path[1..path.len() - 1].iter().map(|h| format!("`{}`", helpers[*h].name)).collect();
            let how =
                if through.is_empty() { String::new() } else { format!(" (through {})", through.join(", ")) };
            faults.push(refused(function.at, format!("`{}` calls itself{how}: a screen's functions do not call themselves, since the engine keeps no limit on how deep calls go; work the value out with `map`, `filter` or `reduce`", function.name)));
        }
    }
    let Some(root) = module.default else {
        faults.push(refused(0, "a screen has one `export default function` component: the screen"));
        return Err(faults);
    };
    if !module.functions.iter().any(|function| function.name == root) {
        faults.push(refused(0, format!("`export default {root}` names no function component of this file")));
        return Err(faults);
    }
    let _ = write!(context, "\ndefault {root}");
    if keeping.context != context {
        keeping.context = context;
        keeping.components.clear();
        keeping.last.clear();
    }
    // Each component kept from the last compile while its text is as it was, else made.
    enum Made {
        Kept(Box<str>, Rc<Component>),
        Fresh(Vec<Template>, Render),
    }
    let lowering = frost_profile::span("tsx.components");
    let functions: Vec<&Function> = module.functions.iter().filter(|function| !helper(function)).collect();
    let lower = |function: &Function, faults: &mut Vec<Fault>| {
        let mut def = Def::new(name, theme, game, &base);
        match def.component(function) {
            Ok(templates) => Some(Made::Fresh(templates, std::mem::take(&mut def.out))),
            Err(found) => {
                faults.extend(found);
                None
            }
        }
    };
    let mut made: Vec<Option<Made>> = Vec::with_capacity(functions.len());
    for function in &functions {
        let written = &text[function.at..function.end];
        made.push(match keeping.components.remove_entry(written) {
            Some((text, kept)) => Some(Made::Kept(text, kept)),
            None => lower(function, &mut faults),
        });
    }
    drop(lowering);
    // A screen that does not compile keeps the components it kept, for the save that
    // mends it.
    let restore = |made: Vec<Option<Made>>, keeping: &mut Keeping| {
        keeping.last.clear();
        keeping.components.extend(made.into_iter().filter_map(|made| match made {
            Some(Made::Kept(text, kept)) => Some((text, kept)),
            _ => None,
        }));
    };
    if !faults.is_empty() {
        restore(made, keeping);
        return Err(faults);
    }
    // Every component as the last compile had it: the screen is what that compile made.
    let same = made.len() == keeping.last.len()
        && made.iter().zip(&keeping.last).all(|(made, last)| match made {
            Some(Made::Kept(_, kept)) => Rc::ptr_eq(kept, last),
            _ => false,
        });
    if same {
        keeping.afresh = 0;
        keeping.components = made
            .into_iter()
            .filter_map(|made| match made {
                Some(Made::Kept(text, kept)) => Some((text, kept)),
                _ => None,
            })
            .collect();
        return Ok(None);
    }
    keeping.last.clear();
    fn templates_of<'t>(functions: &[&'t Function], made: &'t [Option<Made>]) -> Templates<'t> {
        let template = |made: &'t Made| match made {
            Made::Kept(_, kept) => &kept.templates[..],
            Made::Fresh(templates, _) => &templates[..],
        };
        functions.iter().zip(made).filter_map(|(f, made)| Some((f.name, template(made.as_ref()?)))).collect()
    }
    // A kept component whose rows' roots changed is made again.
    let stale: Vec<usize> = {
        let templates = templates_of(&functions, &made);
        let stale = |made: &Option<Made>| match made {
            Some(Made::Kept(_, kept)) => kept
                .rows
                .iter()
                .any(|(component, local, roots)| row_roots_of(component, local, &templates) != *roots),
            _ => false,
        };
        (0..made.len()).filter(|at| stale(&made[*at])).collect()
    };
    for at in stale {
        made[at] = lower(functions[at], &mut faults);
    }
    let mut bodies: Vec<Option<Render>> = made
        .iter_mut()
        .map(|made| match made {
            Some(Made::Fresh(_, body)) => Some(std::mem::take(body)),
            _ => None,
        })
        .collect();
    let templates = templates_of(&functions, &made);
    let mut fresh = Vec::new();
    let mut rows = Vec::new();
    for (function, body) in functions.iter().zip(&mut bodies) {
        if let Some(mut body) = body.take() {
            let mut found = Vec::new();
            rooted(&mut body, &templates, &mut found);
            let params = ["props", "P", "H"].map(lowered::id).to_vec();
            fresh.push((id(function.name), func(params, body)));
            rows.push(found);
        }
    }
    drop(templates);
    #[cfg(test)]
    let size = {
        let values = konsts.iter().chain(&fresh).map(|(_, value)| value);
        lowered::size(&values.collect::<Vec<_>>())
    };
    let names = lowered::taken();
    let konst_names: Vec<lowered::Name> = konsts.iter().map(|(name, _)| *name).collect();
    let konsts = lowered::konsts(konsts, &names);
    let resolved = match &konsts {
        Ok(known) => lowered::alone(&konst_names, &known.1, fresh, &names),
        Err(why) => fresh.iter().map(|_| Err(why.clone())).collect(),
    };
    let mut resolved = resolved.into_iter().zip(rows);
    let mut components = Vec::with_capacity(functions.len());
    let mut kept = HashMap::with_capacity(functions.len());
    keeping.afresh = 0;
    for (function, made) in functions.iter().zip(made) {
        let component = match made {
            Some(Made::Kept(text, component)) => {
                kept.insert(text, Rc::clone(&component));
                component
            }
            Some(Made::Fresh(templates, _)) => {
                keeping.afresh += 1;
                let (resolved, rows) = resolved.next().expect("each component made is resolved");
                let roots = templates.iter().filter_map(root_local).map(|l| l.as_str().into()).collect();
                let expanded = Default::default();
                let component = Rc::new(Component {
                    name: function.name.into(),
                    templates,
                    roots,
                    rows,
                    resolved,
                    expanded,
                });
                if component.resolved.is_ok() {
                    kept.insert(text[function.at..function.end].into(), Rc::clone(&component));
                }
                component
            }
            None => unreachable!("a component not made is a fault"),
        };
        components.push(component);
    }
    keeping.components = kept;
    // The expansion, each call of a component that is as it was placed as it was.
    let nodes = frost_profile::span("tsx.nodes");
    let compile = COMPILE.with(|n| n.replace(n.get() + 1));
    let by_name: BTreeMap<&str, &Rc<Component>> = components.iter().map(|c| (&*c.name, c)).collect();
    let templates: Templates = components.iter().map(|c| (&*c.name, &c.templates[..])).collect();
    let expanded = Expander {
        screen: name,
        templates: &templates,
        toml: String::with_capacity(16 * 1024),
        scratch: Default::default(),
        named: Default::default(),
        parents: Vec::new(),
        faults: Vec::new(),
        focus: Vec::new(),
        dialogs: Vec::new(),
        controls: Vec::new(),
        components: &by_name,
        compile,
        taken: Vec::new(),
    }
    .screen(root);
    for component in &components {
        component.expanded.borrow_mut().retain(|_, e| e.used_by(compile));
    }
    let expanded = match expanded {
        Ok(expanded) if !expanded.roots.is_empty() => expanded,
        failed => {
            return Err(failed
                .err()
                .unwrap_or_else(|| vec![refused(0, "the screen's component returns no element")]));
        }
    };
    drop(nodes);
    let last = components.iter().map(Rc::clone).collect();
    let block = Block {
        konsts,
        components,
        entry: Entry {
            root: Rc::clone(&expanded.roots[0]),
            component: 0,
            name: name.into(),
            focus: expanded.focus,
            dialogs: expanded.dialogs,
            controls: expanded.controls,
            parents: expanded.parents,
        },
        renders: root.into(),
        #[cfg(test)]
        size,
    };
    keeping.last = last;
    Ok(Some(Shaped { toml: expanded.toml, block }))
}

/// Whether helper `from` calls round to `path[0]`, the path it takes kept in `path`.
fn round(from: usize, calls: &[Vec<usize>], path: &mut Vec<usize>, seen: &mut [bool]) -> bool {
    for &next in &calls[from] {
        if next == path[0] {
            path.push(next);
            return true;
        }
        if !seen[next] {
            seen[next] = true;
            path.push(next);
            if round(next, calls, path, seen) {
                return true;
            }
            path.pop();
        }
    }
    false
}

fn root_local(template: &Template) -> Option<String> {
    match template {
        Template::Element { local, .. } if !local.starts_with('#') => Some(local.clone()),
        _ => None,
    }
}

fn konst(name: &str) -> lowered::Name {
    id_of(&["k_", name])
}

/// One component being compiled.
pub(crate) struct Def<'a> {
    pub(crate) screen: String,
    /// The values a component names at its top, for a class list that names one.
    pub(crate) exprs: HashMap<&'a str, &'a Expr<'a>>,
    pub(crate) lower: Lower<'a>,
    pub(crate) theme: &'a Theme,
    /// The component's statements.
    out: Vec<Ls>,
    count: usize,
    /// The names of the prefixes in force: the component's `P`, then each row's.
    prefixes: Vec<lowered::Name>,
    faults: Vec<Fault>,
}

impl<'a> Def<'a> {
    fn new(screen: &str, theme: &'a Theme, game: &'a Game, base: &'a HashMap<String, Bound>) -> Self {
        let lower = Lower::new(base, game, true);
        Self {
            screen: screen.to_owned(),
            exprs: HashMap::new(),
            lower,
            theme,
            out: Vec::new(),
            count: 0,
            prefixes: vec![id("P")],
            faults: Vec::new(),
        }
    }

    fn component(&mut self, function: &'a Function<'a>) -> Result<Vec<Template>, Vec<Fault>> {
        let mut body = vec![Ls::Local(id("s"), lib(Lib::Slot, vec![named("H")]))];
        match function.params.as_slice() {
            [] => {}
            [param] => match &param.pattern {
                Pattern::Name(name) => {
                    let ty = param.ty.clone().unwrap_or(Ty::Any);
                    self.lower.bind(name, Bound::Value(named("props"), ty));
                }
                Pattern::Object(fields) => {
                    for (key, local) in fields {
                        let ty = match &param.ty {
                            Some(Ty::Object(types)) => {
                                types.iter().find(|(k, _)| k == key).map_or(Ty::Any, |(_, t)| t.clone())
                            }
                            _ => Ty::Any,
                        };
                        body.push(Ls::Local(mangle(local), index(named("props"), text(key))));
                        self.lower.bind(local, Bound::Value(L::Slot(mangle(local)), ty));
                    }
                }
                Pattern::List(_) => {
                    return Err(vec![refused(param.at, "a component takes its props as one object")])
                }
            },
            [_, extra, ..] => {
                return Err(vec![refused(extra.at, "a component takes one parameter, its props")])
            }
        }
        let mut returned = None;
        for (at, stmt) in function.body.iter().enumerate() {
            match stmt {
                Stmt::Return(_, Some(value)) if at + 1 == function.body.len() => returned = Some(value),
                Stmt::Return(at, _) => return Err(vec![refused(*at, "a component returns its elements once, at its end: hide parts with `hidden` or `&&`, never an early `return`")]),
                Stmt::If(test, ..) => return Err(vec![refused(test.at, "`if` at the top of a component is not taken: choose a value with `?:`, show elements with `hidden` or `&&`")]),
                stmt => {
                    if let Err(fault) = self.top(stmt, &mut body) {
                        self.faults.push(fault);
                    }
                }
            }
        }
        let Some(returned) = returned else {
            return Err(vec![refused(
                function.at,
                format!("`{}` returns no elements: end it with `return (<div>...</div>);`", function.name),
            )]);
        };
        let mut templates = Vec::new();
        let mut render = Vec::new();
        let roots = self.children_of_value(returned, &mut render, &mut templates, &[], true);
        if let Err(fault) = roots {
            self.faults.push(fault);
        }
        for (key, made) in std::mem::take(&mut self.lower.timers) {
            body.push(Ls::Do(lib(Lib::Timer, vec![chain([named("H"), text(&key)]), made])));
        }
        body.extend(render);
        self.faults.append(&mut self.lower.faults);
        if !self.faults.is_empty() {
            return Err(std::mem::take(&mut self.faults));
        }
        self.out = body;
        Ok(templates)
    }

    /// A statement at the top of a component: a hook, or a value worked out each render.
    fn top(&mut self, stmt: &'a Stmt<'a>, out: &mut Vec<Ls>) -> Result<(), Fault> {
        let hook = |lower: &Lower, name: &str| match lower.find(name) {
            Some(Bound::Import(hook)) if hook.starts_with("use") => Some(*hook),
            _ => None,
        };
        match stmt {
            Stmt::Let { pattern, ty, value, .. } => {
                if let Some((callee, args, call_at, given)) = named_call(value) {
                    if let Some(hook) = hook(&self.lower, callee) {
                        let ty = ty.clone().or(given);
                        return self.hook(hook, args, call_at, Some(pattern), ty.as_ref(), out);
                    }
                }
                if let Pattern::Name(name) = pattern {
                    self.exprs.insert(*name, value);
                }
                self.lower.top = true;
                out.append(&mut self.lower.block(std::slice::from_ref(stmt))?);
                Ok(())
            }
            Stmt::Expr(value) => {
                if let Some((callee, args, call_at, given)) = named_call(value) {
                    if let Some(hook) = hook(&self.lower, callee) {
                        return self.hook(hook, args, call_at, None, given.as_ref(), out);
                    }
                }
                Err(refused(value.at, "at the top of a component this takes hooks and `const` values; a call that changes something goes in a handler or an effect"))
            }
            _ => Err(refused(0, "not taken at the top of a component")),
        }
    }

    fn prefix(&self) -> lowered::Name {
        self.prefixes.last().cloned().unwrap_or_else(|| id("P"))
    }

    fn next_local(&mut self) -> String {
        self.count += 1;
        self.count.to_string()
    }

    /// The elements a value in JSX stands for: an element, a fragment, a condition, a
    /// list, or words. `render` gets the statements that keep them as the state says,
    /// `templates` what they are. `conds` are the conditions they are shown under.
    fn children_of_value(
        &mut self,
        value: &Expr,
        render: &mut Render,
        templates: &mut Vec<Template>,
        conds: &[L],
        root: bool,
    ) -> Result<(), Fault> {
        match &value.kind {
            Kind::Element(element) => self.element(element, render, templates, conds, root),
            Kind::Binary("&&", test, then) => {
                let (test, ty) = self.lower.expr(test)?;
                self.lower.truth(value.at, &ty, "the left of `&&` before an element")?;
                let mut conds = conds.to_vec();
                conds.push(test);
                self.children_of_value(then, render, templates, &conds, root)
            }
            Kind::If(test, then, other) => {
                let (test, ty) = self.lower.expr(test)?;
                self.lower.truth(value.at, &ty, "the test of `?:` between elements")?;
                let mut yes = conds.to_vec();
                yes.push(test.clone());
                self.children_of_value(then, render, templates, &yes, root)?;
                let mut no = conds.to_vec();
                no.push(L::Not(Box::new(test)));
                self.children_of_value(other, render, templates, &no, root)
            }
            Kind::Call(callee, args) if matches!(&callee.kind, Kind::Member(_, method) if *method == "map") => {
                self.rows(value.at, callee, args, render, templates, conds)
            }
            _ => Err(refused(value.at, "a component returns an element, `<div>...</div>`")),
        }
    }

    fn rows(
        &mut self,
        at: At,
        callee: &Expr,
        args: &[Expr],
        render: &mut Render,
        templates: &mut Vec<Template>,
        conds: &[L],
    ) -> Result<(), Fault> {
        let Kind::Member(list, _) = &callee.kind else { unreachable!("a map") };
        let Some(Expr { kind: Kind::Arrow(params, body), .. }) = args.first() else {
            return Err(refused(at, "`.map(item => <Row ... />)` takes an arrow function written there"));
        };
        let Body::Expr(row) = body else {
            return Err(refused(at, "a row is one element: `item => <Row key={item.id} ... />`"));
        };
        let fixed = match &list.kind {
            Kind::Name(name) => match self.lower.find(name) {
                Some(Bound::Const(_, Val::List(items))) => Some(items.len()),
                _ => None,
            },
            _ => None,
        };
        let (list, list_ty) = self.lower.expr(list)?;
        let item_ty = match list_ty {
            Ty::List(item) => *item,
            _ => Ty::Any,
        };
        let local = self.next_local();
        let parent_prefix = self.prefix();
        let row_prefix: lowered::Name = id(&format!("P{}", self.prefixes.len() + 1));
        self.lower.scopes.push(HashMap::new());
        let (item, index_of) = (params.first(), params.get(1));
        if let Some(Param { pattern: Pattern::Name(name), .. }) = item {
            self.lower.bind(name, Bound::Value(named("item"), item_ty));
        }
        if let Some(Param { pattern: Pattern::Name(name), .. }) = index_of {
            // The index from 0 of a list from 1.
            let at = bin(Op::Sub, named("at"), num(1.0));
            self.lower.bind(name, Bound::Value(at, Ty::Number));
        }
        self.prefixes.push(row_prefix);
        let saved = std::mem::replace(&mut self.count, 0);
        // What a row renders keeps its hooks under the row's path, `HR`.
        let parent_hooks = std::mem::replace(&mut self.lower.hooks, "HR");
        let mut row_render = Vec::new();
        let mut row_templates = Vec::new();
        let key = match &row.kind {
            Kind::Element(element) => {
                element.attrs.iter().find(|a| a.name == "key").and_then(|a| a.value.clone())
            }
            _ => None,
        };
        let result = self.children_of_value(row, &mut row_render, &mut row_templates, conds, true);
        self.lower.hooks = parent_hooks;
        self.count = saved;
        self.prefixes.pop();
        let key = match key {
            Some(key) => Some(self.lower.expr(&key)?.0),
            None => None,
        };
        self.lower.scopes.pop();
        result?;
        let [row_template] =
            <[Template; 1]>::try_from(row_templates).map_err(|_| refused(at, "a row is one element"))?;
        let roots = match &row_template {
            Template::Call { component, local } => lowered::row_roots(component, local),
            _ => L::List(root_local(&row_template).iter().map(|r| text(r)).collect()),
        };
        let slot = || [L::Slot(parent_prefix), text(&format!("-{local}-"))];
        let (count, hooks, after) = match fixed {
            Some(count) => {
                (count, chain([named(parent_hooks), text(&format!("-{local}-")), named("at")]), None)
            }
            None => {
                let Some(key) = key else {
                    return Err(refused(
                        at,
                        "a row of a list that changes needs a `key`: `<Row key={item.id} ... />`",
                    ));
                };
                let rows = lib(Lib::Rows, vec![list.clone(), num(MOST_ROWS as f64), chain(slot()), roots]);
                (
                    MOST_ROWS,
                    chain([named(parent_hooks), text(&format!("-{local}#")), lib(Lib::Str, vec![key])]),
                    Some(Ls::Do(rows)),
                )
            }
        };
        let mut body = vec![
            Ls::Local(row_prefix, chain(slot().into_iter().chain([named("at")]))),
            Ls::Local(id("HR"), hooks),
        ];
        body.extend(row_render);
        render.push(Ls::Each(id("at"), id("item"), list, body));
        render.extend(after);
        templates.push(Template::Rows { local, count, row: Box::new(row_template) });
        Ok(())
    }

    fn element(
        &mut self,
        element: &Element,
        render: &mut Render,
        templates: &mut Vec<Template>,
        conds: &[L],
        root: bool,
    ) -> Result<(), Fault> {
        let tag = element.tag;
        if tag.is_empty() {
            for child in &element.children {
                self.child(child, render, templates, conds)?;
            }
            return Ok(());
        }
        if tag.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
            return self.call(element, render, templates, conds);
        }
        super::elements::element(self, element, render, templates, conds, root)
    }

    fn call(
        &mut self,
        element: &Element,
        render: &mut Render,
        templates: &mut Vec<Template>,
        conds: &[L],
    ) -> Result<(), Fault> {
        let name = &element.tag;
        if !matches!(self.lower.find(name), Some(Bound::Component(_))) {
            let base = self.lower.base;
            let components: Vec<String> = base
                .iter()
                .filter(|(_, b)| matches!(b, Bound::Component(_)))
                .map(|(n, _)| n.clone())
                .collect();
            return Err(refused(
                element.at,
                format!(
                    "`<{name}>` is no component of this file.{}",
                    did_you_mean(name, components.iter().map(String::as_str))
                ),
            ));
        }
        if !element.children.is_empty() {
            return Err(refused(
                element.at,
                "elements inside a component's tag (`children`) are not taken yet: pass values as props",
            ));
        }
        let mut props = Vec::new();
        for attr in &element.attrs {
            if attr.name == "key" {
                continue;
            }
            let value = match &attr.value {
                Some(value) => self.lower.expr(value)?.0,
                None => L::Bool(true),
            };
            props.push((attr.name.into(), value));
        }
        let local = self.next_local();
        let under = || chain([L::Slot(self.prefix()), text(&format!("-{local}"))]);
        let hooks = chain([named(self.lower.hooks), text(&format!("-{local}"))]);
        let call = Ls::Do(L::Component(id(name), vec![record(props), under(), hooks]));
        if conds.is_empty() {
            render.push(call);
        } else {
            let hide = Ls::Do(lib(Lib::Hide, vec![under(), text(name)]));
            render.push(Ls::If(all(conds.iter().cloned()), vec![call], vec![hide]));
        }
        templates.push(Template::Call { local, component: name.to_string() });
        Ok(())
    }

    /// One child of a container element.
    pub(crate) fn child(
        &mut self,
        child: &Child,
        render: &mut Render,
        templates: &mut Vec<Template>,
        conds: &[L],
    ) -> Result<(), Fault> {
        match child {
            Child::Element(element) => self.element(element, render, templates, conds, false),
            Child::Expr(value) => match &value.kind {
                Kind::Element(_) | Kind::Binary("&&", ..) | Kind::If(..) | Kind::Call(..)
                    if is_elements(value) =>
                {
                    self.children_of_value(value, render, templates, conds, false)
                }
                _ => {
                    // Words straight in a box: a text node of their own.
                    let span = Element {
                        at: value.at,
                        tag: "span",
                        attrs: Vec::new(),
                        children: vec![child.clone()],
                    };
                    self.element(&span, render, templates, conds, false)
                }
            },
            Child::Text(at, text) => {
                let span = Element {
                    at: *at,
                    tag: "span",
                    attrs: Vec::new(),
                    children: vec![Child::Text(*at, text.clone())],
                };
                self.element(&span, render, templates, conds, false)
            }
        }
    }
}

/// A call of a name, with the type it was given (`useEvent<string>(...)`).
fn named_call<'v, 's>(value: &'v Expr<'s>) -> Option<(&'s str, &'v [Expr<'s>], At, Option<Ty>)> {
    let Kind::Call(callee, args) = &value.kind else { return None };
    let (callee, given) = match &callee.kind {
        Kind::Generic(inner, ty) => (&**inner, Some(ty.clone())),
        _ => (&**callee, None),
    };
    let Kind::Name(name) = &callee.kind else { return None };
    Some((name, args, value.at, given))
}

/// Whether a value in JSX makes elements (rather than words).
fn is_elements(value: &Expr) -> bool {
    match &value.kind {
        Kind::Element(_) => true,
        Kind::Binary("&&", _, then) => is_elements(then),
        Kind::If(_, then, other) => is_elements(then) || is_elements(other),
        Kind::Call(callee, _) => matches!(&callee.kind, Kind::Member(_, method) if *method == "map"),
        _ => false,
    }
}

impl Def<'_> {
    pub(crate) fn local(&mut self) -> String {
        self.next_local()
    }

    pub(crate) fn prefix_var(&self) -> lowered::Name {
        self.prefix()
    }

    pub(crate) fn style(&self, list: &str, at: At) -> Result<Style, Fault> {
        let _span = frost_profile::span("tsx.classes");
        classes::kept(list, at, self.theme)
    }
}
