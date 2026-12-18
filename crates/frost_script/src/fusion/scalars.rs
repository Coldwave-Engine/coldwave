//! An object that never leaves its method is its fields (docs/fusion-native.md, "The
//! optimiser"): `new C(...)` held in a local, and only ever read and written field by
//! field through that local or another name for it, takes nothing from the step's arena.
//! Its local becomes a struct of the class's fields, which the emitter keeps in locals of
//! the function, and every other name for it becomes that one name.
//!
//! It runs over the trees after folding, when a constructor and the small methods called
//! on the object are in the method's own trees, and what they do with `this` can be seen.
//!
//! **What is proved of the object's local** (`root`), in one walk of the method in the
//! order it runs:
//!
//! - it is named once in the method, by `let root C = new C`, and never written (a name
//!   the method has twice, in two blocks, is left alone: the trees know a local by its
//!   name alone);
//! - every use of it is one of: a field read or written through it (`root.F`,
//!   `root.F = v`, however deep in a struct held in a field); or giving it another name,
//!   `let other C = root`, where `other` is itself named once, never written, and used
//!   only in these ways. A use of any other kind lets it leave (given to a call that was
//!   not folded, returned, put in a field, an array or a list, compared with none, taken
//!   by `ref`, picked by a condition, gone over, handed to the engine) and the object
//!   stays an object;
//! - every use is reached only after the `let` that named it, in the same turn of
//!   whatever loop it is in: a name made in an arm of an `if`, in a loop's body, in a
//!   `try`, on the right of `&&` or in a folded method that may `return` early is not
//!   known after it. So no use can see the object of an earlier turn, or none where the
//!   `let` did not run.
//!
//! Then the two forms cannot be told apart: a new object's fields are zero and so are the
//! struct's; a field is one place under every name, and so is the struct's field once
//! the names are one; and none of the names is ever none, so the checks that leave with
//! the object never stopped a step. One thing does differ, and is .NET's way: a step that
//! made so many of these objects that the arena was full stopped on Fusion's own mark
//! (.NET has no such stop), and now goes on.
//!
//! The idea is NetWasm's (`Analysis/Allocations/NonEscapingAllocationReplacer.cs`, and
//! `Analysis/AddressTakenValues/StructLocalScalarReplacer.cs` for the struct a local
//! becomes; its Community License: nothing of it is copied). There a constructor is read
//! by the pass itself and a merge of two objects stops it; here folding has already put
//! the constructor in the method, and a name is one object or the pass leaves it alone.
use std::collections::{HashMap, HashSet};

use crate::fusion::fold::{self, Rewrite};
use crate::fusion::tree::{Arg, Builtin, Expr, Function, Module, Param, Stmt, Type};

/// How the value of an expression is used by what holds it.
#[derive(Clone, Copy)]
enum Use<'u> {
    /// A field of it is read or written.
    Field,
    /// It is given this name, of this type, by a `let`.
    Named(&'u str, &'u Type),
    /// Anything else: it may leave.
    Other,
}

#[derive(Default)]
struct Found {
    /// The locals made by `let NAME C = new C`, and the class.
    roots: HashMap<String, String>,
    /// Another name for a root's object, and the root.
    names: HashMap<String, String>,
    /// The names that can be used here: named before, on every way here.
    scope: Vec<String>,
    /// The roots whose object may leave, or be met where its `let` did not run.
    left: HashSet<String>,
    /// How many times each name is named in the method, the names written, and the names
    /// used before they were named.
    named: HashMap<String, usize>,
    written: HashSet<String>,
    early: HashSet<String>,
}

impl Found {
    fn root_of(&self, name: &str) -> Option<&String> {
        self.roots.get_key_value(name).map(|(root, _)| root).or_else(|| self.names.get(name))
    }

    fn name(&mut self, name: &str) {
        *self.named.entry(name.to_owned()).or_default() += 1;
    }

    /// What is named inside may not have been when what follows runs.
    fn apart(&mut self, inside: impl FnOnce(&mut Self)) {
        let mark = self.scope.len();
        inside(self);
        self.scope.truncate(mark);
    }

    fn local(&mut self, name: &str, used: Use) {
        let Some(root) = self.root_of(name).cloned() else {
            self.early.insert(name.to_owned());
            return;
        };
        if !self.scope.iter().any(|one| one == name) {
            self.left.insert(root);
            return;
        }
        match used {
            Use::Field => {}
            Use::Named(other, Type::Object(class))
                if self.roots.get(&root) == Some(class) && !self.early.contains(other) =>
            {
                // A name that already stands for an object (the same name in another
                // block of the method) is two things under one name: both stay objects.
                match self.root_of(other).cloned() {
                    Some(before) => {
                        self.left.insert(before);
                        self.left.insert(root);
                    }
                    None => {
                        self.names.insert(other.to_owned(), root);
                        self.scope.push(other.to_owned());
                    }
                }
            }
            _ => {
                self.left.insert(root);
            }
        }
    }

    fn all(&mut self, exprs: &[Expr]) {
        for expr in exprs {
            self.value(expr, Use::Other);
        }
    }

    fn value(&mut self, expr: &Expr, used: Use) {
        match expr {
            Expr::Local(name) => self.local(name, used),
            // Not none is said of the same object.
            Expr::NotNull(of) if matches!(**of, Expr::Local(_)) => self.value(of, used),
            // A folded method that runs straight through: what it names is named after it.
            Expr::Block(first, value, _) => {
                self.block(first);
                if let Some(value) = value {
                    self.value(value, used);
                }
            }
            Expr::Field(of, _) => self.value(of, Use::Field),
            // A `ref` to a field would be a `ref` to a local: the object stays one.
            Expr::Ref(of) => {
                let mut base = &**of;
                while let Expr::Field(inner, _) | Expr::NotNull(inner) = base {
                    base = inner;
                }
                if let Expr::Local(name) = base {
                    if let Some(root) = self.root_of(name).cloned() {
                        self.left.insert(root);
                    }
                }
                self.value(of, Use::Other);
            }
            Expr::Body(body, _) => self.apart(|found| found.block(body)),
            Expr::AndAlso(left, right) | Expr::OrElse(left, right) => {
                self.value(left, Use::Other);
                self.apart(|found| found.value(right, Use::Other));
            }
            Expr::If(_, condition, yes, no) => {
                self.value(condition, Use::Other);
                self.apart(|found| found.value(yes, Use::Other));
                self.apart(|found| found.value(no, Use::Other));
            }
            Expr::Builtin(Builtin::Try, given) => {
                if let [Expr::Local(name), body] = &given[..] {
                    self.name(name);
                    self.apart(|found| found.value(body, Use::Other));
                } else {
                    self.all(given);
                }
            }
            Expr::Const(..)
            | Expr::Text(_)
            | Expr::Filled(..)
            | Expr::Kept(..)
            | Expr::Static(_)
            | Expr::Rows(_)
            | Expr::Len(..)
            | Expr::Null(_)
            | Expr::NewObject(_)
            | Expr::Out(_)
            | Expr::Area(_) => {}
            Expr::Lasting(of)
            | Expr::At(_, _, of)
            | Expr::Conv(_, _, of)
            | Expr::Bits(_, _, of)
            | Expr::Unary(_, _, of)
            | Expr::IsNull(of)
            | Expr::NotNull(of)
            | Expr::NewArray(_, of)
            | Expr::Stackalloc(_, of)
            | Expr::NewList(_, of)
            | Expr::Length(of)
            | Expr::Addr(of)
            | Expr::As(_, of) => self.value(of, Use::Other),
            Expr::Binary(_, _, left, right) | Expr::Index(left, right) => {
                self.value(left, Use::Other);
                self.value(right, Use::Other);
            }
            Expr::Call(_, given) => {
                for arg in given {
                    if let Arg::Value(value) = arg {
                        self.value(value, Use::Other);
                    }
                }
            }
            Expr::New(_, set) => {
                for (_, value) in set {
                    self.value(value, Use::Other);
                }
            }
            Expr::Builtin(_, given) | Expr::Math(_, given) | Expr::Vector(_, _, given) => self.all(given),
            Expr::Engine(_, _, numbers, texts) => {
                for (_, value) in numbers {
                    self.value(value, Use::Other);
                }
                self.all(texts);
            }
        }
    }

    fn block(&mut self, body: &[Stmt]) {
        for stmt in body {
            self.stmt(stmt);
        }
    }

    fn stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Let(_, name, of, value) => {
                self.name(name);
                match (of, value) {
                    (Type::Object(class), Expr::NewObject(made))
                        if class == made && !self.early.contains(name) && self.root_of(name).is_none() =>
                    {
                        self.roots.insert(name.clone(), class.clone());
                        self.scope.push(name.clone());
                    }
                    _ => self.value(value, Use::Named(name, of)),
                }
            }
            Stmt::Set(_, place, value) => {
                if let Expr::Local(name) = place {
                    self.written.insert(name.clone());
                }
                self.value(place, Use::Other);
                self.value(value, Use::Other);
            }
            Stmt::Do(_, value) => self.value(value, Use::Other),
            Stmt::Return(_, value) => {
                if let Some(value) = value {
                    self.value(value, Use::Other);
                }
            }
            Stmt::If(_, condition, yes, no) => {
                self.value(condition, Use::Other);
                self.apart(|found| found.block(yes));
                self.apart(|found| found.block(no));
            }
            Stmt::While(_, condition, body) => self.apart(|found| {
                found.value(condition, Use::Other);
                found.block(body);
            }),
            Stmt::For(_, counter, from, to, body) => {
                self.value(from, Use::Other);
                self.value(to, Use::Other);
                self.name(counter);
                self.apart(|found| found.block(body));
            }
            Stmt::Loop(_, before, condition, after, body) => {
                self.block(before);
                self.apart(|found| {
                    if let Some(condition) = condition {
                        found.value(condition, Use::Other);
                    }
                    // A `continue` comes to what is at the bottom past the rest of the body.
                    found.apart(|found| found.block(body));
                    found.block(after);
                });
            }
            Stmt::Each(_, name, _, over, body) => {
                self.value(over, Use::Other);
                self.name(name);
                self.apart(|found| found.block(body));
            }
            Stmt::Break(_) | Stmt::Continue(_) | Stmt::Stop(_) => {}
        }
    }
}

/// Whether a value of this type can be held in locals with every part zero: not a span or
/// a `ref`, which no field is.
fn plain(module: &Module, of: &Type) -> bool {
    match of {
        Type::Span(_) | Type::Ref(_) => false,
        Type::Struct(name) => {
            fields(module, name).is_some_and(|all| all.iter().all(|(_, of)| plain(module, of)))
        }
        _ => true,
    }
}

fn fields<'a>(module: &'a Module, name: &str) -> Option<&'a [(String, Type)]> {
    module.structure(name).map(|one| one.fields.as_slice())
}

/// The name of the struct of a class's fields: the class's own name stands for an object
/// wherever the trees have it (`fold::objects`), so the struct has another, which no
/// class or struct of a script can have.
fn held(class: &str) -> String {
    format!("{class}~held")
}

/// A struct called `named` of the fields of `name`, with every field zero, as a new
/// object's are.
fn zero(module: &Module, name: &str, named: String) -> Expr {
    let set = fields(module, name).unwrap_or(&[]).iter().map(|(field, of)| {
        let value = match of {
            Type::Scalar(scalar) => Expr::Const(*scalar, 0),
            Type::Struct(inner) => zero(module, inner, inner.clone()),
            other => Expr::Null(other.clone()),
        };
        (field.clone(), value)
    });
    Expr::New(named, set.collect())
}

/// The statements of an expression that gives one of the object's names: a folded method
/// that made it, or one inside another.
fn done(value: Expr) -> Vec<Stmt> {
    match value {
        Expr::Block(mut first, value, _) => {
            first.extend(value.map(|value| done(*value)).unwrap_or_default());
            first
        }
        _ => Vec::new(),
    }
}

struct Replaced<'a> {
    module: &'a Module,
    /// The roots that become structs, with their classes, and every other name of each.
    roots: HashMap<String, String>,
    names: HashMap<String, String>,
}

impl Replaced<'_> {
    fn is_root(&self, expr: &Expr) -> Option<&String> {
        match expr {
            Expr::Local(name) => self.roots.get(name),
            _ => None,
        }
    }
}

impl Rewrite for Replaced<'_> {
    fn after(&mut self, expr: Expr) -> Expr {
        match expr {
            Expr::Local(name) => match self.names.get(&name) {
                Some(root) => Expr::Local(root.clone()),
                None => Expr::Local(name),
            },
            // The struct is never none.
            Expr::NotNull(of) if self.is_root(&of).is_some() => *of,
            // What a folded method gave was the object: now it is the struct.
            Expr::Block(first, Some(value), of) => {
                let of = match self.is_root(&value) {
                    Some(class) => Some(Type::Struct(held(class))),
                    None => of,
                };
                Expr::Block(self.lets(first), Some(value), of)
            }
            Expr::Block(first, None, of) => Expr::Block(self.lets(first), None, of),
            Expr::Body(body, of) => Expr::Body(self.lets(body), of),
            other => other,
        }
    }
}

impl Replaced<'_> {
    /// The `let`s of these statements, and of those in them, written again: a root's makes
    /// the struct, and another name's is gone, what worked it out still done. What is
    /// inside an expression has been through this already ([`Rewrite::after`]).
    fn lets(&self, body: Vec<Stmt>) -> Vec<Stmt> {
        let again = |body: Vec<Stmt>| self.lets(body);
        body.into_iter()
            .map(|stmt| match stmt {
                Stmt::Let(line, name, _, Expr::NewObject(_)) if self.roots.contains_key(&name) => {
                    let class = self.roots[&name].clone();
                    let value = zero(self.module, &class, held(&class));
                    // Under the author's name when the walk's was put in its place.
                    let name = self.names.get(&name).cloned().unwrap_or(name);
                    Stmt::Let(line, name, Type::Struct(held(&class)), value)
                }
                Stmt::Let(line, name, _, value) if self.names.contains_key(&name) => {
                    Stmt::Do(line, Expr::Block(done(value), None, None))
                }
                Stmt::If(line, condition, yes, no) => Stmt::If(line, condition, again(yes), again(no)),
                Stmt::While(line, condition, body) => Stmt::While(line, condition, again(body)),
                Stmt::For(line, counter, from, to, body) => Stmt::For(line, counter, from, to, again(body)),
                Stmt::Loop(line, before, condition, after, body) => {
                    Stmt::Loop(line, again(before), condition, again(after), again(body))
                }
                Stmt::Each(line, name, of, over, body) => Stmt::Each(line, name, of, over, again(body)),
                other => other,
            })
            .collect()
    }
}

/// The method's trees with its objects that never leave it as structs, and their classes.
fn function(module: &Module, function: &Function) -> Option<(Vec<Stmt>, Vec<String>)> {
    let mut found = Found::default();
    for param in &function.params {
        let (Param::Value(name, _) | Param::State(name, _) | Param::Columns(name, _)) = param;
        found.name(name);
    }
    found.block(&function.body);
    let once = |name: &String| found.named.get(name) == Some(&1) && !found.written.contains(name);
    // A root stays an object if it, or any other name of it, is named twice or written.
    let mut left = found.left.clone();
    for (name, root) in &found.names {
        if !once(name) {
            left.insert(root.clone());
        }
    }
    let roots: HashMap<String, String> = found
        .roots
        .iter()
        .filter(|(root, class)| {
            once(root)
                && !left.contains(*root)
                && fields(module, class).is_some_and(|all| all.iter().all(|(_, of)| plain(module, of)))
        })
        .map(|(root, class)| (root.clone(), class.clone()))
        .collect();
    if roots.is_empty() {
        return None;
    }
    // A root the walk named (`dict.1` of `var squares = new Dictionary<int, int>()`) that
    // the author named once is that name, so what the inspector says of it is the author's
    // word: the struct takes the author's name and the walk's goes like any other.
    let authors: HashMap<String, String> = roots
        .keys()
        .filter(|root| root.contains('.'))
        .filter_map(|root| {
            let mut own = found.names.iter().filter(|(name, of)| *of == root && !name.contains(['.', '~']));
            let (author, _) = own.next()?;
            own.next().is_none().then(|| (root.clone(), author.clone()))
        })
        .collect();
    let mut names: HashMap<String, String> = found
        .names
        .iter()
        .filter(|(_, root)| roots.contains_key(*root))
        .map(|(name, root)| (name.clone(), authors.get(root).unwrap_or(root).clone()))
        .collect();
    let mut classes: Vec<String> = roots.values().cloned().collect();
    classes.sort();
    classes.dedup();
    let mut roots = roots;
    for (root, author) in &authors {
        names.insert(root.clone(), author.clone());
        roots.insert(author.clone(), roots[root].clone());
    }
    let mut replaced = Replaced { module, names, roots };
    let body = fold::block(&mut replaced, &function.body);
    Some((replaced.lets(body), classes))
}

/// Makes every object that never leaves its method a struct of its fields, in every
/// method of the module, and adds the struct of each class that has such an object.
pub fn replace(module: &mut Module) {
    let bodies: Vec<_> = module.functions.iter().map(|one| function(module, one)).collect();
    for (at, body) in bodies.into_iter().enumerate() {
        let Some((body, classes)) = body else { continue };
        module.functions[at].body = body;
        for class in classes {
            if module.structs.iter().all(|one| one.name != held(&class)) {
                let fields = fields(module, &class).unwrap_or(&[]).to_vec();
                module.structs.push(crate::fusion::tree::Struct {
                    name: held(&class),
                    fields,
                    object: false,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many objects of these trees' method `f` became structs.
    fn replaced(body: &str) -> usize {
        let source = format!(
            "(class C (X i32) (Next C))
(fn far (params (value c C) (value deep i32)) (returns i32)
  (if 1 (bin gt i32 (local deep) (i32 0)) ((return 1 (call far (local c) (bin sub i32 (local deep) (i32 1))))) ())
  (return 1 (field (local c) X)))
(fn f entry (params (value n i32)) (returns i32) {body})"
        );
        let mut module = crate::fusion::read::read(&crate::fusion::text::parse(&source).unwrap()).unwrap();
        fold::objects(&mut module);
        replace(&mut module);
        let f = module.functions.iter().find(|one| one.name == "f").unwrap();
        format!("{:?}", f.body).matches("Struct(\"C~held\"), New(").count()
    }

    #[test]
    fn an_object_is_its_fields_only_where_it_cannot_leave_and_its_name_is_one_object() {
        let made = "(let 1 o C (newobject C)) (set 2 (field (local o) X) (local n))";
        // Read and written by its fields, under two names.
        assert_eq!(replaced(&format!("{made} (let 3 p C (local o)) (set 3 (field (nonnull (local p)) X) (i32 2)) (return 4 (field (local o) X))")), 1);
        // And one made at every turn of a loop.
        assert_eq!(replaced(&format!("(let 0 t i32 (i32 0)) (for 1 i (i32 0) (local n) {made} (set 3 (local t) (field (local o) X))) (return 4 (local t))")), 1);
        for (why, body) in [
            ("returned", format!("{made} (return 3 (field (seq C () (local o)) X)) (return 4 (call far (local o) (i32 1)))")),
            ("given to a call", format!("{made} (return 3 (call far (local o) (i32 2)))")),
            ("compared with none", format!("{made} (if 3 (isnull (local o)) ((return 3 (i32 1))) ()) (return 4 (field (local o) X))")),
            ("put in a field", format!("{made} (let 3 p C (newobject C)) (set 3 (field (local o) Next) (local p)) (set 3 (field (local p) Next) (local o)) (return 4 (field (local o) X))")),
            ("put in a list", format!("{made} (let 3 all C[+] (newlist C (i32 0))) (do 3 (list.add (local all) (local o))) (return 4 (field (local o) X))")),
            ("taken by ref", format!("{made} (let 3 r i32& (ref (field (local o) X))) (set 3 (local r) (i32 5)) (return 4 (field (local o) X))")),
            ("written", format!("{made} (set 3 (local o) (newobject C)) (return 4 (field (local o) X))")),
            ("picked", format!("{made} (let 3 p C (if C (bin gt i32 (local n) (i32 0)) (local o) (null C))) (return 4 (field (local o) X))")),
            ("named twice", format!("{made} (let 3 o C (newobject C)) (return 4 (field (local o) X))")),
            ("another name named twice", format!("{made} (let 3 p C (local o)) (let 3 p C (newobject C)) (set 3 (field (local p) X) (i32 1)) (return 4 (field (local o) X))")),
            ("another name written", format!("{made} (let 3 p C (local o)) (set 3 (local p) (null C)) (return 4 (field (local o) X))")),
            ("named in an arm, used after", "(let 0 x i32 (i32 0)) (if 1 (bin gt i32 (local n) (i32 0)) ((let 1 o C (newobject C)) (set 1 (local x) (field (local o) X))) ()) (return 4 (field (local o) X))".to_owned()),
            ("another name in an arm, used after", format!("{made} (if 3 (bin gt i32 (local n) (i32 0)) ((let 3 p C (local o))) ()) (return 4 (field (local p) X))")),
            ("used before it is named, in a loop", "(let 0 t i32 (i32 0)) (for 1 i (i32 0) (local n) (if 2 (bin gt i32 (local i) (i32 0)) ((set 2 (local t) (field (local o) X))) ()) (let 3 o C (newobject C)) (set 3 (field (local o) X) (local i))) (return 4 (local t))".to_owned()),
            ("named in a loop, used after", "(for 1 i (i32 0) (local n) (let 1 o C (newobject C)) (set 2 (field (local o) X) (local i))) (return 4 (field (local o) X))".to_owned()),
            ("named in a try, used after", "(try 1 c (let 1 o C (newobject C)) (throw 2 5) (set 2 (field (local o) X) (i32 3))) (return 4 (field (local o) X))".to_owned()),
        ] {
            assert_eq!(replaced(&body), 0, "{why}");
        }
    }
}
