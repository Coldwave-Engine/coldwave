//! Which of the things a script makes last past the step: the proof's other half.
//!
//! What a step makes comes from the step's arena, emptied when the next step begins
//! (`escape.rs`). A static field outlives every step, so what it can reach may not be in
//! the arena: it is made in the module's **persistent heap**, after the static fields in
//! the statics area (`emit/statics.rs`), which is never emptied. The rule that makes the
//! two safe together: **an address of the arena is never stored into the statics area or
//! the persistent heap.** It is kept by where things are made, not by a check while the
//! step runs: every `new` whose result may be stored there is found here, before a module
//! is made, and made in the persistent heap from the start ([`settle`] writes it
//! `(lasting ...)`; [`held`] is the proof read back over the trees `emit` is handed).
//!
//! How it is found (all of the program is here: the world is closed). Each place a value
//! can be is a node: a local of a method, what a method gives back, a static field, a
//! field of a struct or a class (one node for every object of the class), the elements of
//! every array, list and span of one type. Each `new` is a node too. An assignment, an
//! argument, a `return`, a store into a field or an element is an edge from what is
//! stored to where. A `new` that reaches a static field's node lasts. So does one that
//! reaches a field of a class any lasting `new` makes, the elements of an array or a list
//! one makes, or a field of a struct that lies in any of those, until no more are found.
//! It errs towards lasting: a `new` that sometimes feeds a static field always lasts.
//! A list grows where it is (`emit/heap.rs` looks at the list's own address).

use std::collections::{HashMap, HashSet};

use super::tree::{Arg, Builtin, Expr, Function, Module, Param, Stmt, Type};

#[derive(Clone, PartialEq, Eq, Hash)]
enum Node {
    Local(usize, String),
    Returned(usize),
    /// What a method folded into its caller gives back: the address of its trees.
    Folded(usize),
    Static(String),
    Field(String, String),
    /// The elements of every array, list and span of one type.
    Elements(String),
    /// A `new`, by the address of its tree.
    Made(usize),
}

/// What a `new` makes, as far as what it can hold goes.
enum Kind {
    Object(String),
    Of(Type),
    Text,
}

struct Flow<'a> {
    module: &'a Module,
    index: HashMap<&'a str, usize>,
    nodes: HashMap<Node, u32>,
    edges: Vec<(u32, u32)>,
    /// Each `new`: its node, what it makes, and whether the trees say it lasts.
    made: Vec<(u32, Kind, bool)>,
    function: usize,
    locals: HashMap<String, Type>,
    /// Where a `return` gives its value to, innermost last.
    returns: Vec<u32>,
}

fn key(expr: &Expr) -> usize {
    std::ptr::from_ref(expr) as usize
}

/// The type an array, a list or a span is of.
fn element(of: &Type) -> Option<&Type> {
    match of {
        Type::Array(of) | Type::List(of) | Type::Span(of) => Some(of),
        _ => None,
    }
}

impl<'a> Flow<'a> {
    fn node(&mut self, node: Node) -> u32 {
        let next = self.nodes.len() as u32;
        *self.nodes.entry(node).or_insert(next)
    }

    fn local(&mut self, name: &str) -> u32 {
        self.node(Node::Local(self.function, name.to_owned()))
    }

    fn elements(&mut self, of: &Type) -> u32 {
        self.node(Node::Elements(format!("{of:?}")))
    }

    fn flows(&mut self, from: &[u32], to: u32) {
        self.edges.extend(from.iter().map(|from| (*from, to)));
    }

    /// The node of a field of a struct or a class. A class above or below another, or with
    /// an interface, keeps the number of its class first; the fields of every such class
    /// are one node for each name, whatever class of a line the object is held as: a
    /// field written through `Square` and read through `Shape` is one field. (By the
    /// class's own name they were two nodes, and what a static field came to hold through
    /// the second was left in the step's arena.) It errs towards lasting: two lines with
    /// a field of one name share its node.
    fn field(&mut self, held: &str, name: &str) -> u32 {
        let line = self.fields(held).first().is_some_and(|(first, _)| first == "class.id");
        self.node(Node::Field(if line { "class.id".to_owned() } else { held.to_owned() }, name.to_owned()))
    }

    /// The struct the running function keeps under the name `state`.
    fn kept(&self, state: &str) -> Option<String> {
        self.module.functions[self.function].params.iter().find_map(|param| match param {
            Param::State(name, of) if name == state => Some(of.clone()),
            _ => None,
        })
    }

    fn fields(&self, name: &str) -> &'a [(String, Type)] {
        self.module.structure(name).map_or(&[], |one| one.fields.as_slice())
    }

    /// The type of a value, as far as this needs it: none for a number.
    fn kind(&self, expr: &Expr) -> Option<Type> {
        Some(match expr {
            Expr::Local(name) => match self.locals.get(name)? {
                Type::Ref(of) => (**of).clone(),
                of => of.clone(),
            },
            Expr::Static(name) => self.module.statics.iter().find(|(known, _)| known == name)?.1.clone(),
            Expr::Field(of, name) => match self.kind(of)? {
                Type::Struct(held) | Type::Object(held) => {
                    self.fields(&held).iter().find(|(field, _)| field == name)?.1.clone()
                }
                _ => return None,
            },
            // What gives back a `ref` stands for what it points at, as a `ref` local does.
            Expr::Call(name, _) => {
                match self.module.functions[*self.index.get(name.as_str())?].returns.clone()? {
                    Type::Ref(of) => *of,
                    of => of,
                }
            }
            Expr::New(name, _) => Type::Struct(name.clone()),
            Expr::If(of, ..) | Expr::Null(of) => of.clone(),
            Expr::Block(_, _, of) | Expr::Body(_, of) => of.clone()?,
            Expr::NotNull(of) | Expr::Lasting(of) => self.kind(of)?,
            Expr::Builtin(Builtin::Slice, given) => self.kind(&given[0])?,
            Expr::NewArray(of, _) => Type::Array(Box::new(of.clone())),
            Expr::Filled(of, _) => Type::Array(Box::new(Type::Scalar(*of))),
            Expr::Stackalloc(of, _) => Type::Span(Box::new(of.clone())),
            Expr::NewList(of, _) => Type::List(Box::new(of.clone())),
            Expr::NewObject(name) => Type::Object(name.clone()),
            Expr::Index(of, _) => element(&self.kind(of)?)?.clone(),
            Expr::Ref(of) => Type::Ref(Box::new(self.kind(of)?)),
            Expr::As(of, _) => of.clone(),
            Expr::Builtin(Builtin::Span, given) => {
                Type::Span(Box::new(element(&self.kind(&given[0])?)?.clone()))
            }
            Expr::Builtin(Builtin::FromChars, _) | Expr::Text(_) => Type::Str,
            _ => return None,
        })
    }

    /// The nodes a place to write is, having read what finds it.
    fn place(&mut self, place: &Expr) -> Vec<u32> {
        match place {
            Expr::Local(name) => vec![self.local(name)],
            Expr::Static(name) => vec![self.node(Node::Static(name.clone()))],
            // A field of the kept struct: a list a way in made (`lists.rs`).
            Expr::Kept(state, name) => match self.kept(state) {
                Some(held) => vec![self.field(&held, name)],
                None => Vec::new(),
            },
            Expr::Field(of, name) => {
                self.value(of);
                match self.kind(of) {
                    Some(Type::Struct(held) | Type::Object(held)) => {
                        vec![self.field(&held, name)]
                    }
                    _ => Vec::new(),
                }
            }
            Expr::Index(of, at) => {
                self.value(of);
                self.value(at);
                match self.kind(of).as_ref().and_then(element) {
                    Some(of) => vec![self.elements(of)],
                    None => Vec::new(),
                }
            }
            other => self.value(other),
        }
    }

    fn makes(&mut self, expr: &Expr, kind: Kind, lasts: bool) -> Vec<u32> {
        let node = self.node(Node::Made(key(expr)));
        self.made.push((node, kind, lasts));
        vec![node]
    }

    /// The nodes whose things a value may be, having read everything inside it.
    fn value(&mut self, expr: &Expr) -> Vec<u32> {
        self.valued(expr, false)
    }

    fn valued(&mut self, expr: &Expr, lasts: bool) -> Vec<u32> {
        match expr {
            Expr::Local(_) | Expr::Static(_) | Expr::Kept(..) | Expr::Field(..) | Expr::Index(..) => {
                self.place(expr)
            }
            Expr::Lasting(of) => self.valued(of, true),
            Expr::NotNull(of) | Expr::Ref(of) => self.value(of),
            Expr::Call(name, given) => {
                let Some(callee) = self.index.get(name.as_str()).copied() else { return Vec::new() };
                let params: &'a [Param] = &self.module.functions[callee].params;
                for (param, arg) in params.iter().zip(given) {
                    if let (Param::Value(param, _), Arg::Value(value)) = (param, arg) {
                        let from = self.value(value);
                        let to = self.node(Node::Local(callee, param.clone()));
                        self.flows(&from, to);
                    }
                }
                vec![self.node(Node::Returned(callee))]
            }
            Expr::New(name, set) => {
                for (field, value) in set {
                    let from = self.value(value);
                    let to = self.field(name, field);
                    self.flows(&from, to);
                }
                Vec::new()
            }
            Expr::If(_, condition, yes, no) => {
                self.value(condition);
                let mut all = self.value(yes);
                all.extend(self.value(no));
                all
            }
            Expr::Block(body, value, _) => {
                self.block(body);
                value.as_ref().map_or_else(Vec::new, |value| self.value(value))
            }
            Expr::Body(body, _) => {
                let gives = self.node(Node::Folded(key(expr)));
                self.returns.push(gives);
                self.block(body);
                self.returns.pop();
                vec![gives]
            }
            Expr::NewArray(of, length) | Expr::NewList(of, length) => {
                self.value(length);
                self.makes(expr, Kind::Of(of.clone()), lasts)
            }
            Expr::NewObject(name) => self.makes(expr, Kind::Object(name.clone()), lasts),
            Expr::Text(_) => self.makes(expr, Kind::Text, lasts),
            Expr::Filled(of, _) => self.makes(expr, Kind::Of(Type::Scalar(*of)), lasts),
            Expr::Builtin(what, given) => {
                let read: Vec<Vec<u32>> = given.iter().map(|one| self.value(one)).collect();
                match what {
                    Builtin::Span | Builtin::Slice => read.into_iter().next().unwrap_or_default(),
                    Builtin::FromChars => self.makes(expr, Kind::Text, lasts),
                    Builtin::ListAdd => {
                        if let Some(of) = self.kind(&given[0]).as_ref().and_then(element) {
                            let to = self.elements(of);
                            self.flows(&read[1], to);
                        }
                        Vec::new()
                    }
                    _ => Vec::new(),
                }
            }
            Expr::At(_, _, of)
            | Expr::Conv(_, _, of)
            | Expr::Bits(_, _, of)
            | Expr::Unary(_, _, of)
            | Expr::IsNull(of)
            | Expr::Stackalloc(_, of)
            | Expr::Addr(of)
            | Expr::As(_, of)
            | Expr::Length(of) => {
                self.value(of);
                Vec::new()
            }
            Expr::Binary(_, _, left, right) | Expr::AndAlso(left, right) | Expr::OrElse(left, right) => {
                self.value(left);
                self.value(right);
                Vec::new()
            }
            Expr::Engine(_, _, numbers, _) => {
                numbers.iter().for_each(|(_, value)| drop(self.value(value)));
                Vec::new()
            }
            Expr::Math(_, given) | Expr::Vector(_, _, given) => {
                given.iter().for_each(|value| drop(self.value(value)));
                Vec::new()
            }
            Expr::Const(..)
            | Expr::Rows(_)
            | Expr::Len(..)
            | Expr::Null(_)
            | Expr::Area(_)
            | Expr::Out(_) => Vec::new(),
        }
    }

    fn block(&mut self, body: &[Stmt]) {
        for stmt in body {
            match stmt {
                Stmt::Let(_, name, of, value) => {
                    let from = self.value(value);
                    self.locals.insert(name.clone(), of.clone());
                    let to = self.local(name);
                    self.flows(&from, to);
                    // A `ref` stands for the place it was taken of: what is written
                    // through it is written there.
                    if matches!(of, Type::Ref(_)) {
                        from.iter().for_each(|place| self.edges.push((to, *place)));
                    }
                }
                Stmt::Set(_, place, value) => {
                    let from = self.value(value);
                    for to in self.place(place) {
                        self.flows(&from, to);
                    }
                }
                Stmt::Do(_, value) => drop(self.value(value)),
                Stmt::Return(_, value) => {
                    let from = value.as_ref().map_or_else(Vec::new, |value| self.value(value));
                    let to = match self.returns.last() {
                        Some(to) => *to,
                        None => self.node(Node::Returned(self.function)),
                    };
                    self.flows(&from, to);
                }
                Stmt::If(_, condition, yes, no) => {
                    self.value(condition);
                    self.block(yes);
                    self.block(no);
                }
                Stmt::While(_, condition, body) => {
                    self.value(condition);
                    self.block(body);
                }
                Stmt::For(_, counter, from, to, body) => {
                    self.value(from);
                    self.value(to);
                    self.locals.insert(counter.clone(), Type::Scalar(super::tree::Scalar::I32));
                    self.block(body);
                }
                Stmt::Loop(_, before, condition, after, body) => {
                    self.block(before);
                    if let Some(condition) = condition {
                        self.value(condition);
                    }
                    self.block(body);
                    self.block(after);
                }
                Stmt::Each(_, name, of, over, body) => {
                    self.value(over);
                    self.locals.insert(name.clone(), of.clone());
                    let (from, to) = (self.elements(of), self.local(name));
                    self.edges.push((from, to));
                    self.block(body);
                }
                Stmt::Break(_) | Stmt::Continue(_) | Stmt::Stop(_) => {}
            }
        }
    }

    fn function(&mut self, at: usize, function: &Function) {
        self.function = at;
        self.locals.clear();
        for param in &function.params {
            if let Param::Value(name, of) = param {
                self.locals.insert(name.clone(), of.clone());
            }
        }
        self.block(&function.body);
    }

    /// The structs that lie, as values, in a value of this type.
    fn lies(&self, of: &Type, found: &mut Vec<String>) {
        if let Type::Struct(name) = of {
            if !found.contains(name) {
                found.push(name.clone());
                self.fields(name).iter().for_each(|(_, of)| self.lies(of, found));
            }
        }
    }
}

/// The `new`s of a module that must last, by the address of each one's tree, and those
/// among them the trees do not say last.
fn found(module: &Module) -> (HashSet<usize>, usize) {
    let index = module.functions.iter().enumerate().map(|(at, f)| (f.name.as_str(), at)).collect();
    let mut flow = Flow {
        module,
        index,
        nodes: HashMap::new(),
        edges: Vec::new(),
        made: Vec::new(),
        function: 0,
        locals: HashMap::new(),
        returns: Vec::new(),
    };
    for (at, function) in module.functions.iter().enumerate() {
        flow.function(at, function);
    }
    // Which `new`s reach each node, by going back along the edges from it.
    let mut into: HashMap<u32, Vec<u32>> = HashMap::new();
    for (from, to) in &flow.edges {
        into.entry(*to).or_default().push(*from);
    }
    let made: HashMap<u32, usize> = flow.made.iter().enumerate().map(|(at, one)| (one.0, at)).collect();
    let mut lasting: HashSet<usize> = HashSet::new();
    let mut seen: HashSet<u32> = HashSet::new();
    // The nodes whose things last: the static fields, then what lasting things hold.
    let mut next: Vec<u32> = Vec::new();
    let mut resident: Vec<String> = Vec::new();
    for (name, of) in &module.statics {
        next.push(flow.node(Node::Static(name.clone())));
        flow.lies(of, &mut resident);
    }
    let mut held = 0;
    loop {
        // A struct that lies in lasting memory: what its fields hold lasts.
        while held < resident.len() {
            let name = resident[held].clone();
            for (field, _) in flow.fields(&name) {
                next.push(flow.field(&name, field));
            }
            held += 1;
        }
        let Some(node) = next.pop() else { break };
        if !seen.insert(node) {
            continue;
        }
        next.extend(into.get(&node).into_iter().flatten().copied());
        let Some(at) = made.get(&node).copied().filter(|at| lasting.insert(*at)) else { continue };
        match &flow.made[at].1 {
            Kind::Object(name) => {
                let name = name.clone();
                for (field, of) in flow.fields(&name) {
                    next.push(flow.field(&name, field));
                    flow.lies(of, &mut resident);
                }
            }
            Kind::Of(of) => {
                let of = of.clone();
                next.push(flow.elements(&of));
                flow.lies(&of, &mut resident);
            }
            Kind::Text => {}
        }
    }
    let unsaid = lasting.iter().filter(|at| !flow.made[**at].2).count();
    let keys: HashMap<u32, usize> = flow
        .nodes
        .iter()
        .filter_map(|(node, id)| match node {
            Node::Made(key) => Some((*id, *key)),
            _ => None,
        })
        .collect();
    (lasting.iter().map(|at| keys[&flow.made[*at].0]).collect(), unsaid)
}

/// Whether every `new` that may be stored into the statics area or the persistent heap is
/// said to last: the rule that no address of the arena is ever stored there.
pub fn held(module: &Module) -> Result<(), String> {
    if module.statics.is_empty() {
        return Ok(());
    }
    match found(module).1 {
        0 => Ok(()),
        unsaid => Err(format!("{unsaid} of the things the script makes could be kept by a static field and are made in the step's arena, which is emptied when the step ends; this is a fault of the engine's")),
    }
}

fn mark(expr: &mut Expr, lasting: &HashSet<usize>) {
    if let Expr::Lasting(of) = expr {
        return inside(of, lasting);
    }
    inside(expr, lasting);
    let makes = matches!(
        expr,
        Expr::NewArray(..)
            | Expr::Filled(..)
            | Expr::NewList(..)
            | Expr::NewObject(_)
            | Expr::Text(_)
            | Expr::Builtin(Builtin::FromChars, _)
    );
    if makes && lasting.contains(&key(expr)) {
        let made = std::mem::replace(expr, Expr::Out(0));
        *expr = Expr::Lasting(Box::new(made));
    }
}

/// [`mark`] of everything inside an expression. The trees it is in do not move, so each
/// `new` is still where [`found`] met it.
fn inside(expr: &mut Expr, lasting: &HashSet<usize>) {
    match expr {
        Expr::Field(of, _)
        | Expr::At(_, _, of)
        | Expr::Conv(_, _, of)
        | Expr::Bits(_, _, of)
        | Expr::Unary(_, _, of)
        | Expr::IsNull(of)
        | Expr::NotNull(of)
        | Expr::NewArray(_, of)
        | Expr::Stackalloc(_, of)
        | Expr::NewList(_, of)
        | Expr::Addr(of)
        | Expr::As(_, of)
        | Expr::Length(of)
        | Expr::Lasting(of)
        | Expr::Ref(of) => mark(of, lasting),
        Expr::Binary(_, _, left, right)
        | Expr::AndAlso(left, right)
        | Expr::OrElse(left, right)
        | Expr::Index(left, right) => {
            mark(left, lasting);
            mark(right, lasting);
        }
        Expr::If(_, condition, yes, no) => {
            mark(condition, lasting);
            mark(yes, lasting);
            mark(no, lasting);
        }
        Expr::Block(body, value, _) => {
            marks(body, lasting);
            if let Some(value) = value {
                mark(value, lasting);
            }
        }
        Expr::Body(body, _) => marks(body, lasting),
        Expr::Call(_, given) => {
            for arg in given {
                if let Arg::Value(value) = arg {
                    mark(value, lasting);
                }
            }
        }
        Expr::New(_, set) => set.iter_mut().for_each(|(_, value)| mark(value, lasting)),
        Expr::Builtin(_, given) | Expr::Math(_, given) | Expr::Vector(_, _, given) => {
            given.iter_mut().for_each(|value| mark(value, lasting));
        }
        Expr::Engine(_, _, numbers, _) => numbers.iter_mut().for_each(|(_, value)| mark(value, lasting)),
        _ => {}
    }
}

fn marks(body: &mut [Stmt], lasting: &HashSet<usize>) {
    for stmt in body {
        match stmt {
            Stmt::Let(_, _, _, value) | Stmt::Do(_, value) | Stmt::Return(_, Some(value)) => {
                mark(value, lasting)
            }
            Stmt::Set(_, place, value) => {
                mark(place, lasting);
                mark(value, lasting);
            }
            Stmt::If(_, condition, yes, no) => {
                mark(condition, lasting);
                marks(yes, lasting);
                marks(no, lasting);
            }
            Stmt::While(_, condition, body) => {
                mark(condition, lasting);
                marks(body, lasting);
            }
            Stmt::For(_, _, from, to, body) => {
                mark(from, lasting);
                mark(to, lasting);
                marks(body, lasting);
            }
            Stmt::Loop(_, before, condition, after, body) => {
                marks(before, lasting);
                if let Some(condition) = condition {
                    mark(condition, lasting);
                }
                marks(after, lasting);
                marks(body, lasting);
            }
            Stmt::Each(_, _, _, over, body) => {
                mark(over, lasting);
                marks(body, lasting);
            }
            Stmt::Return(..) | Stmt::Break(_) | Stmt::Continue(_) | Stmt::Stop(_) => {}
        }
    }
}

/// Says of every `new` that a static field may come to hold that it lasts: it is then made
/// in the persistent heap. A module with no static field is left as it is.
pub fn settle(module: &mut Module) {
    if module.statics.is_empty() {
        return;
    }
    let lasting = found(module).0;
    for function in &mut module.functions {
        marks(&mut function.body, &lasting);
    }
}

#[cfg(test)]
mod tests {
    use super::{held, settle};
    use crate::fusion::{read::read, text::parse};

    fn trees(source: &str) -> crate::fusion::tree::Module {
        read(&parse(source).unwrap()).unwrap()
    }

    #[test]
    fn what_a_static_field_may_hold_lasts_and_what_it_cannot_reach_does_not() {
        let source = "(class Cell (N i32) (Next Cell)) (static S.cells Cell[+]) (static S.n i32)
            (fn make (params (value n i32)) (returns Cell)
              (let 1 c Cell (newobject Cell)) (set 1 (field (local c) N) (local n)) (return 1 (local c)))
            (fn keep entry (params (value n i32)) (returns i32)
              (let 2 temp i32[] (newarray i32 (local n)))
              (do 2 (list.add (static S.cells) (call make (local n))))
              (return 2 (length (local temp))))
            (fn init (params) (returns) (set 3 (static S.cells) (newlist Cell (i32 0))))
            (init init)";
        let mut module = trees(source);
        assert!(held(&module).unwrap_err().starts_with("2 of the things the script makes"));
        settle(&mut module);
        held(&module).unwrap();
        let said = format!("{:?}", module.functions);
        // The list and the cells last; the step's own array does not.
        assert_eq!(said.matches("Lasting(").count(), 2, "{said}");
        assert!(said.contains("Lasting(NewObject(\"Cell\"))") && said.contains("Lasting(NewList("), "{said}");
        // A module with no static field is as it was.
        let mut plain = trees("(fn f entry (params (value n i32)) (returns i32) (let 1 a i32[] (newarray i32 (local n))) (return 1 (length (local a))))");
        let before = plain.clone();
        settle(&mut plain);
        assert_eq!(plain, before);
    }
}
