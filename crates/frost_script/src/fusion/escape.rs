//! The proof that nothing made in a step outlives it, held over the trees before a module
//! is made (the walk says the same of each method as it reads the C#, `Fusion.Heap.cs`).
//!
//! What a step makes with `new`, `stackalloc` or a `List` is in the step's arena, which is
//! emptied when the next step begins. Such a thing is reached only by its address, so the
//! proof is that no address of the arena is anywhere after the step:
//!
//! - **What outlives a step** is the world's columns, the struct the script keeps, and the
//!   script's static fields with what they hold, which is never of the arena: what a
//!   static field may come to hold is made in the persistent heap from the start
//!   (`lasting.rs` finds it and holds it). The trees have no other memory.
//! - **The columns hold numbers**: a column's element is a number by its type.
//! - **The kept struct holds numbers, truths and things** (held here, and by the door).
//! - **No way in or out of the module carries one**: a step, and a method called alone
//!   from outside, neither take nor give an array, a span, a list, an object, a `ref` or a
//!   struct holding one (held here).
//! - **No address becomes a number**: a script's trees have no form that makes one of an
//!   address (`game.rs` refuses `addr`, `as` and `area`, which only the engine's own trees
//!   that keep the static fields have, `kept.rs`: they make what they find again in the
//!   persistent heap and keep no address of the arena), and comparing two objects for
//!   being the same one is refused by the walk.
//!
//! So an address of the arena is only ever in a local, on the stack or in the arena
//! itself, and all three are gone when the step returns. A `ref` may only be a local, or
//! what a method called inside the step gives back: never a field, an element or a parameter.

use crate::fusion::tree::{Expr, Function, Module, Param, Stmt, Type};

/// How a type is written in C#, for a sentence.
fn said(of: &Type) -> String {
    match of {
        Type::Scalar(scalar) => format!("{scalar:?}").to_lowercase(),
        Type::Struct(name) | Type::Object(name) => name.rsplit('.').next().unwrap_or(name).to_owned(),
        Type::Array(element) => format!("{}[]", said(element)),
        Type::Span(element) => format!("Span<{}>", said(element)),
        Type::List(element) => format!("List<{}>", said(element)),
        Type::Ref(element) => format!("ref {}", said(element)),
        Type::Str => "string".to_owned(),
    }
}

fn fields<'a>(module: &'a Module) -> impl Fn(&str) -> Option<&'a [(String, Type)]> {
    move |name| module.structure(name).map(|one| one.fields.as_slice())
}

/// A `ref` that is not a local's own type.
fn inner_ref(of: &Type) -> bool {
    match of {
        Type::Array(element) | Type::Span(element) | Type::List(element) | Type::Ref(element) => {
            matches!(**element, Type::Ref(_)) || inner_ref(element)
        }
        _ => false,
    }
}

fn types_in(body: &[Stmt], found: &mut Vec<Type>) {
    for stmt in body {
        match stmt {
            Stmt::Let(_, _, of, value) => {
                found.push(of.clone());
                exprs_in(value, found);
            }
            Stmt::Set(_, place, value) => {
                exprs_in(place, found);
                exprs_in(value, found);
            }
            Stmt::Do(_, value) | Stmt::Return(_, Some(value)) => exprs_in(value, found),
            Stmt::If(_, condition, yes, no) => {
                exprs_in(condition, found);
                types_in(yes, found);
                types_in(no, found);
            }
            Stmt::While(_, condition, body) => {
                exprs_in(condition, found);
                types_in(body, found);
            }
            Stmt::For(_, _, from, to, body) => {
                exprs_in(from, found);
                exprs_in(to, found);
                types_in(body, found);
            }
            Stmt::Loop(_, before, condition, after, body) => {
                types_in(before, found);
                if let Some(condition) = condition {
                    exprs_in(condition, found);
                }
                types_in(after, found);
                types_in(body, found);
            }
            Stmt::Each(_, _, of, over, body) => {
                found.push(of.clone());
                exprs_in(over, found);
                types_in(body, found);
            }
            Stmt::Return(..) | Stmt::Break(_) | Stmt::Continue(_) | Stmt::Stop(_) => {}
        }
    }
}

fn exprs_in(expr: &Expr, found: &mut Vec<Type>) {
    match expr {
        Expr::Null(of) | Expr::NewArray(of, _) | Expr::Stackalloc(of, _) | Expr::NewList(of, _) => {
            found.push(of.clone())
        }
        Expr::Filled(of, _) => found.push(Type::Scalar(*of)),
        Expr::Block(body, _, _) | Expr::Body(body, _) => types_in(body, found),
        _ => {}
    }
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
        | Expr::Length(of)
        | Expr::Addr(of)
        | Expr::As(_, of)
        | Expr::Lasting(of)
        | Expr::Ref(of) => exprs_in(of, found),
        Expr::Binary(_, _, left, right)
        | Expr::AndAlso(left, right)
        | Expr::OrElse(left, right)
        | Expr::Index(left, right) => {
            exprs_in(left, found);
            exprs_in(right, found);
        }
        Expr::If(_, condition, yes, no) => {
            exprs_in(condition, found);
            exprs_in(yes, found);
            exprs_in(no, found);
        }
        Expr::Block(_, Some(value), _) => exprs_in(value, found),
        Expr::Call(_, given) => {
            for arg in given {
                if let crate::fusion::tree::Arg::Value(value) = arg {
                    exprs_in(value, found);
                }
            }
        }
        Expr::New(_, set) => set.iter().for_each(|(_, value)| exprs_in(value, found)),
        Expr::Builtin(_, given) | Expr::Math(_, given) | Expr::Vector(_, _, given) => {
            given.iter().for_each(|value| exprs_in(value, found));
        }
        Expr::Engine(_, _, numbers, texts) => {
            numbers.iter().for_each(|(_, value)| exprs_in(value, found));
            texts.iter().for_each(|text| exprs_in(text, found));
        }
        _ => {}
    }
}

fn function(module: &Module, function: &Function) -> Result<(), String> {
    let fields = fields(module);
    let name = function.name.rsplit('.').next().unwrap_or(&function.name);
    for param in &function.params {
        match param {
            Param::Value(param, of) => {
                if matches!(of, Type::Ref(_)) || inner_ref(of) {
                    return Err(format!("`{name}` takes `{param}` as a `ref`, which only a local may be"));
                }
                if let Some(held) = of.arena(&fields).filter(|_| function.entry) {
                    return Err(format!("`{name}` is called from outside the step and takes `{param}`, a `{}`, which lives in the step's arena and is gone when the step ends", said(held)));
                }
            }
            Param::State(param, of) => {
                let kept = fields(of).ok_or_else(|| format!("no struct is called `{of}`"))?;
                // A list of numbers is made again as every way in begins and handed back by
                // value as it ends (`lists.rs`): its address is never read after its step.
                let listed = |kind: &Type| matches!(kind, Type::List(of) if matches!(**of, Type::Scalar(_)));
                if let Some((field, held)) = kept
                    .iter()
                    .filter(|(_, kind)| !listed(kind))
                    .find_map(|(field, kind)| kind.arena(&fields).map(|held| (field, held)))
                {
                    return Err(format!("`{field}` of `{}` is kept from one step to the next (`{param}`), and a `{}` lives in the step's arena, which is emptied when the step ends", said(&Type::Struct(of.clone())), said(held)));
                }
                // And a way in sets every such list before anything else of it runs.
                let lists: Vec<&String> =
                    kept.iter().filter(|(_, kind)| listed(kind)).map(|(field, _)| field).collect();
                let set = |at: usize, field: &String| matches!(function.body.get(at), Some(Stmt::Set(_, Expr::Kept(state, name), _)) if state == param && name == field);
                if function.entry && !lists.iter().enumerate().all(|(at, field)| set(at, field)) {
                    return Err(format!("`{name}` is called from outside the step and does not make every list of `{}` before anything else: an address of a step that ended would be read", said(&Type::Struct(of.clone()))));
                }
            }
            Param::Columns(..) => {}
        }
    }
    if let Some(of) = &function.returns {
        // A method may give back the address of a place it found (docs/fusion-native.md, "A
        // `ref` given back into an object's memory"): every address in the trees is of the
        // arena, the persistent heap, the static fields, the kept struct or a column, none of
        // which moves or goes while the step runs. A local's place is the function's own
        // locals, which have no address (the emitter takes a `ref` of no such place), so
        // what is given back outlives the call. Kept in a caller's local, it goes when the
        // step does: never from outside the step, nor held in a field or another `ref`.
        if inner_ref(of) || (matches!(of, Type::Ref(_)) && function.entry) {
            return Err(format!("`{name}` gives back a `ref`, which only a local may be"));
        }
        if let Some(held) = of.arena(&fields).filter(|_| function.entry) {
            return Err(format!("`{name}` is called from outside the step and gives back a `{}`, which lives in the step's arena and is gone when the step ends", said(held)));
        }
    }
    let mut found = Vec::new();
    types_in(&function.body, &mut found);
    if let Some(bad) = found.iter().find(|of| inner_ref(of)) {
        return Err(format!("`{name}` has a `{}`: a `ref` may only be a local's own", said(bad)));
    }
    Ok(())
}

/// Whether nothing the trees make in a step can outlive it; a sentence for the first
/// thing that could.
pub fn held(module: &Module) -> Result<(), String> {
    for one in &module.structs {
        if let Some((field, _)) =
            one.fields.iter().find(|(_, of)| matches!(of, Type::Ref(_)) || inner_ref(of))
        {
            return Err(format!(
                "`{field}` of `{}` is a `ref`, which only a local may be",
                said(&Type::Struct(one.name.clone()))
            ));
        }
    }
    module.functions.iter().try_for_each(|one| function(module, one))?;
    // And what a static field may come to hold is made where it lasts (`lasting.rs`).
    super::lasting::held(module)
}

#[cfg(test)]
mod tests {
    use super::held;
    use crate::fusion::{read::read, text::parse};

    fn trees(source: &str) -> crate::fusion::tree::Module {
        read(&parse(source).unwrap()).unwrap()
    }

    #[test]
    fn nothing_of_the_arena_crosses_a_way_in_or_out_or_is_kept() {
        for (source, sentence) in [
            ("(fn f entry (params) (returns i32[]))", "`f` is called from outside the step and gives back a `i32[]`, which lives in the step's arena and is gone when the step ends"),
            ("(fn f entry (params (value xs Cell[+])) (returns)) (struct Cell (A i32))", "`f` is called from outside the step and takes `xs`, a `List<Cell>`, which lives in the step's arena and is gone when the step ends"),
            ("(class Pond (W i32)) (struct Pair (P Pond) (N i32)) (fn f entry (params) (returns Pair))", "`f` is called from outside the step and gives back a `Pond`, which lives in the step's arena and is gone when the step ends"),
            ("(struct Game (Cells i32[])) (fn s entry (params (state g Game)) (returns))", "`Cells` of `Game` is kept from one step to the next (`g`), and a `i32[]` lives in the step's arena, which is emptied when the step ends"),
            ("(struct Bad (R i32&))", "`R` of `Bad` is a `ref`, which only a local may be"),
            ("(fn f (params (value r i32&)) (returns))", "`f` takes `r` as a `ref`, which only a local may be"),
            ("(fn f entry (params) (returns i32&))", "`f` gives back a `ref`, which only a local may be"),
            ("(fn f (params) (returns) (let 1 xs i32&[] (null i32&[])))", "`f` has a `ref i32[]`: a `ref` may only be a local's own"),
        ] {
            assert_eq!(held(&trees(source)).unwrap_err(), sentence, "{source}");
        }
        // Inside the step, anything goes: a method that is no way in may take and give them.
        held(&trees("(class Pond (W i32) (Cells i32[])) (fn f (params (value p Pond)) (returns Pond[+])) (fn g entry (params (value n i32)) (returns i32))")).unwrap();
        // And give back the address of a place it found (docs/fusion-native.md, "A `ref` given
        // back into an object's memory").
        held(&trees("(class Pond (W i32)) (fn at (params (value p Pond)) (returns i32&) (return 1 (ref (field (local p) W))))")).unwrap();
    }
}
