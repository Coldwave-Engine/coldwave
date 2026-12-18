//! Reads typed trees, with a sentence for every malformed form.
use super::text::S;
use super::tree::*;
pub fn scalar(word: &str) -> Result<Scalar, String> {
    Ok(match word {
        "i32" => Scalar::I32,
        "u32" => Scalar::U32,
        "f32" => Scalar::F32,
        "f64" => Scalar::F64,
        "bool" => Scalar::Bool,
        "i64" => Scalar::I64,
        "u64" => Scalar::U64,
        "char" => Scalar::Char,
        "f32x4" => Scalar::F32x4,
        "i32x4" => Scalar::I32x4,
        "u32x4" => Scalar::U32x4,
        "f64x2" => Scalar::F64x2,
        "i64x2" => Scalar::I64x2,
        other => return Err(format!("`{other}` is not a number's type")),
    })
}

/// A type: a name, or one with `[]` (an array), `[:]` (a span), `[+]` (a list) or `&` (a `ref`) after it.
fn kind(word: &str) -> Type {
    for (end, made) in [
        ("[]", Type::Array as fn(Box<Type>) -> Type),
        ("[:]", Type::Span),
        ("[+]", Type::List),
        ("&", Type::Ref),
    ] {
        if let Some(of) = word.strip_suffix(end).filter(|of| !of.is_empty()) {
            return made(Box::new(kind(of)));
        }
    }
    if word == "str" {
        return Type::Str;
    }
    scalar(word).map_or_else(|_| Type::Struct(word.to_owned()), Type::Scalar)
}

pub(super) fn number<T: std::str::FromStr>(s: &S) -> Result<T, String> {
    let word = s.word()?;
    word.parse().map_err(|_| format!("`{word}` is not a number"))
}

/// A constant: `0x` and its bits, or the number written out.
fn bits(of: Scalar, s: &S) -> Result<u64, String> {
    let word = s.word()?;
    let bad = || format!("`{word}` is not a constant of this type");
    if let Some(hex) = word.strip_prefix("0x") {
        return u64::from_str_radix(hex, 16).map_err(|_| bad());
    }
    Ok(match of {
        Scalar::I32 => u64::from(word.parse::<i32>().map_err(|_| bad())? as u32),
        Scalar::U32 => u64::from(word.parse::<u32>().map_err(|_| bad())?),
        Scalar::F32 => u64::from(word.parse::<f32>().map_err(|_| bad())?.to_bits()),
        Scalar::F64 => word.parse::<f64>().map_err(|_| bad())?.to_bits(),
        Scalar::Bool => u64::from(word.parse::<u8>().map_err(|_| bad())? != 0),
        Scalar::I64 => word.parse::<i64>().map_err(|_| bad())? as u64,
        Scalar::U64 => word.parse::<u64>().map_err(|_| bad())?,
        Scalar::Char => u64::from(word.parse::<u16>().map_err(|_| bad())?),
        vectors!() if of.width() == 2 => return bits(of.lane().unwrap_or(of), s),
        vectors!() => return Err(format!("a vector is no constant (`vec splat` makes one): {word}")),
    })
}

fn expr(s: &S) -> Result<Expr, String> {
    expr_form(s).map_err(|error| s.error(error))
}

fn expr_form(s: &S) -> Result<Expr, String> {
    let (head, rest) = s.form()?;
    let boxed = |s: &S| expr(s).map(Box::new);
    Ok(match (head, rest) {
        // A string as its code units, each four hex digits: `(text 0048 0069)`.
        ("text", units) => Expr::Text(
            units
                .iter()
                .map(|unit| {
                    let word = unit.word()?;
                    u16::from_str_radix(word, 16).map_err(|_| format!("`{word}` is not a code unit"))
                })
                .collect::<Result<_, _>>()?,
        ),
        // A call of the engine: `(engine OP LINE ((AT number) ...) ((text ...) ...))`.
        // A call that gives text back: as `engine`, and the `char[]` local it writes into (`emit/engine.rs`).
        ("engine.text", [op, line, numbers, texts, back]) => {
            let plain = S::List(
                vec![
                    S::Word("engine".to_owned(), 0),
                    op.clone(),
                    line.clone(),
                    numbers.clone(),
                    texts.clone(),
                ],
                0,
            );
            match (expr(&plain)?, expr(back)?) {
                (Expr::Engine(op, line, given, mut said), into @ Expr::Local(_)) if op < ENGINE_BACK => {
                    said.push(into);
                    Expr::Engine(op | ENGINE_BACK, line, given, said)
                }
                _ => return Err(format!("what `engine.text` writes its answer into is a local: {s}")),
            }
        }
        ("engine", [op, line, numbers, texts]) => {
            let whole = |s: &S| -> Result<u32, String> {
                let word = s.word()?;
                word.parse().map_err(|_| format!("`{word}` is not a whole number"))
            };
            let mut given = Vec::new();
            for number in numbers.list()? {
                match number.list()? {
                    [at, value] if whole(at)? < ENGINE_ROOM - 2 => given.push((whole(at)?, expr(value)?)),
                    _ => {
                        return Err(format!(
                            "a number of `engine` is a place below {} and a value: {number}",
                            ENGINE_ROOM - 2
                        ))
                    }
                }
            }
            let mut said = Vec::new();
            let mut units = 0;
            for text in texts.list()? {
                match expr(text)? {
                    Expr::Text(written) => {
                        units += written.len();
                        said.push(Expr::Text(written));
                    }
                    made @ Expr::Local(_) => said.push(made),
                    _ => return Err(format!("a text of `engine` is written out, or a local: {text}")),
                }
            }
            if said.len() > ENGINE_TEXTS as usize || units > ENGINE_UNITS as usize {
                return Err(format!("one call hands the engine at most {ENGINE_TEXTS} texts of {ENGINE_UNITS} code units together: {s}"));
            }
            Expr::Engine(whole(op)?, whole(line)?, given, said)
        }
        ("out", [at]) => {
            let word = at.word()?;
            match word.parse::<u32>() {
                Ok(at) if at < ENGINE_ROOM => Expr::Out(at),
                _ => return Err(format!("`{word}` is not a number of the engine's answer")),
            }
        }
        ("math", [which, given @ ..]) if (1..=2).contains(&given.len()) => {
            let word = which.word()?;
            match word.parse::<u32>() {
                Ok(which) if which < 16 => {
                    Expr::Math(which, given.iter().map(expr).collect::<Result<_, _>>()?)
                }
                _ => return Err(format!("`{word}` is not one of the engine's maths")),
            }
        }
        ("i32" | "u32" | "f32" | "f64" | "bool" | "i64" | "u64" | "char" | "f64x2" | "i64x2", [value]) => {
            Expr::Const(scalar(head)?, bits(scalar(head)?, value)?)
        }
        ("local", [name]) => Expr::Local(name.word()?.to_owned()),
        ("field", [of, name]) => Expr::Field(boxed(of)?, name.word()?.to_owned()),
        ("static", [name]) => Expr::Static(name.word()?.to_owned()),
        ("lasting", [made]) => Expr::Lasting(boxed(made)?),
        ("kept", [state, name]) => Expr::Kept(state.word()?.to_owned(), name.word()?.to_owned()),
        ("at", [part, field, index]) => {
            Expr::At(part.word()?.to_owned(), field.word()?.to_owned(), boxed(index)?)
        }
        ("rows", [part]) => Expr::Rows(part.word()?.to_owned()),
        ("len", [part, field]) => Expr::Len(part.word()?.to_owned(), field.word()?.to_owned()),
        ("call", [name, given @ ..]) => {
            let mut args = Vec::new();
            for one in given {
                args.push(match one.form()? {
                    ("ref", [state]) => Arg::State(state.word()?.to_owned()),
                    ("cols", [part]) => Arg::Columns(part.word()?.to_owned()),
                    _ => Arg::Value(expr(one)?),
                });
            }
            Expr::Call(name.word()?.to_owned(), args)
        }
        ("new", [name, fields @ ..]) => {
            let mut set = Vec::new();
            for field in fields {
                match field.list()? {
                    [name, value] => set.push((name.word()?.to_owned(), expr(value)?)),
                    _ => return Err(format!("a field of `new` is a name and a value: {field}")),
                }
            }
            Expr::New(name.word()?.to_owned(), set)
        }
        ("conv", [from, to, of]) => Expr::Conv(scalar(from.word()?)?, scalar(to.word()?)?, boxed(of)?),
        ("bits", [from, to, of]) => Expr::Bits(scalar(from.word()?)?, scalar(to.word()?)?, boxed(of)?),
        (
            "neg" | "not" | "bitnot" | "abs" | "sqrt" | "floor" | "ceil" | "trunc" | "nearest",
            [of_type, of],
        ) => {
            let op = match head {
                "neg" => Unary::Neg,
                "not" => Unary::Not,
                "bitnot" => Unary::BitNot,
                "abs" => Unary::Abs,
                "floor" => Unary::Floor,
                "ceil" => Unary::Ceil,
                "trunc" => Unary::Trunc,
                "nearest" => Unary::Nearest,
                _ => Unary::Sqrt,
            };
            Expr::Unary(op, scalar(of_type.word()?)?, boxed(of)?)
        }
        ("bin", [op, of_type, left, right]) => {
            let op = match op.word()? {
                "add" => Binary::Add,
                "sub" => Binary::Sub,
                "mul" => Binary::Mul,
                "div" => Binary::Div,
                "rem" => Binary::Rem,
                "and" => Binary::And,
                "or" => Binary::Or,
                "xor" => Binary::Xor,
                "shl" => Binary::Shl,
                "shr" => Binary::Shr,
                "shru" => Binary::ShrU,
                "lt" => Binary::Lt,
                "le" => Binary::Le,
                "gt" => Binary::Gt,
                "ge" => Binary::Ge,
                "eq" => Binary::Eq,
                "ne" => Binary::Ne,
                "min" => Binary::Min,
                "max" => Binary::Max,
                other => return Err(format!("`{other}` is not an operator")),
            };
            Expr::Binary(op, scalar(of_type.word()?)?, boxed(left)?, boxed(right)?)
        }
        ("andalso", [left, right]) => Expr::AndAlso(boxed(left)?, boxed(right)?),
        ("orelse", [left, right]) => Expr::OrElse(boxed(left)?, boxed(right)?),
        ("if", [of_type, condition, yes, no]) => {
            Expr::If(kind(of_type.word()?), boxed(condition)?, boxed(yes)?, boxed(no)?)
        }
        // Statements, then perhaps a value of the type said: `(seq f64 (...) value)`, `(seq () (...))`.
        ("seq", [of, first, value @ ..]) => {
            let of = match of {
                S::List(none, _) if none.is_empty() => None,
                of => Some(kind(of.word()?)),
            };
            let value = match value {
                [] => None,
                [value] => Some(boxed(value)?),
                _ => return Err(format!("a `seq` has one value or none: {s}")),
            };
            Expr::Block(block(first.list()?)?, value, of)
        }
        ("null", [of]) => Expr::Null(kind(of.word()?)),
        ("isnull", [of]) => Expr::IsNull(boxed(of)?),
        // Two objects of the script's classes are one object: one address. Only the truth
        // comes of it, never the address (`Fusion.Heap.cs`, `Compared`).
        ("same", [left, right]) => Expr::Binary(Binary::Eq, Scalar::I32, boxed(left)?, boxed(right)?),
        ("nonnull", [of]) => Expr::NotNull(boxed(of)?),
        ("newarray", [of, length]) => Expr::NewArray(kind(of.word()?), boxed(length)?),
        ("stackalloc", [of, length]) => Expr::Stackalloc(kind(of.word()?), boxed(length)?),
        ("newlist", [of, capacity]) => Expr::NewList(kind(of.word()?), boxed(capacity)?),
        ("newobject", [name]) => Expr::NewObject(name.word()?.to_owned()),
        ("index", [of, at]) => Expr::Index(boxed(of)?, boxed(at)?),
        ("length", [of]) => Expr::Length(boxed(of)?),
        ("ref", [of]) => Expr::Ref(boxed(of)?),
        ("addr", [of]) => Expr::Addr(boxed(of)?),
        ("as", [of, address]) => Expr::As(kind(of.word()?), boxed(address)?),
        ("area", [which]) => Expr::Area(which.word()? == "1"),
        (
            "span" | "slice" | "list.add" | "list.addall" | "list.clear" | "list.removeat" | "array.copy"
            | "array.clear" | "fromchars",
            given,
        ) => {
            let (what, count) = match head {
                "span" => (Builtin::Span, 1..=1),
                "slice" => (Builtin::Slice, 2..=3),
                "fromchars" => (Builtin::FromChars, 3..=3),
                "list.add" => (Builtin::ListAdd, 2..=2),
                "list.addall" => (Builtin::ListAddAll, 2..=2),
                "list.clear" => (Builtin::ListClear, 1..=1),
                "list.removeat" => (Builtin::ListRemoveAt, 2..=2),
                "array.copy" => (Builtin::ArrayCopy, 5..=5),
                _ => (Builtin::ArrayClear, 3..=3),
            };
            if !count.contains(&given.len()) {
                return Err(format!("`{head}` is given {} things: {s}", given.len()));
            }
            Expr::Builtin(what, given.iter().map(expr).collect::<Result<_, _>>()?)
        }
        ("vec", [op, of, given @ ..]) => {
            let (op, of) = (op.word()?, scalar(of.word()?)?);
            let lane = |at: &str| at.parse::<u8>().ok().filter(|at| *at < 4);
            let (what, count) = match op.split_once('.') {
                Some((which, at)) => match (which, lane(at)) {
                    ("get", Some(at)) => (Vector::Get(at), 1),
                    ("with", Some(at)) => (Vector::With(at), 2),
                    _ => return Err(format!("`{op}` is not a lane of four")),
                },
                None => match op {
                    "splat" => (Vector::Splat, 1),
                    "make" => (Vector::Make, usize::from(of.width())),
                    "select" => (Vector::Select, 3),
                    "andnot" => (Vector::AndNot, 2),
                    "all" => (Vector::All, 1),
                    "sum" => (Vector::Sum, 1),
                    "shl" => (Vector::Shl, 2),
                    "shr" => (Vector::Shr, 2),
                    "shru" => (Vector::ShrU, 2),
                    "load" => (Vector::Load, 1),
                    "store" => (Vector::Store, 2),
                    other => return Err(format!("`{other}` is not an operation of vectors")),
                },
            };
            if of.lane().is_none() || given.len() != count {
                return Err(format!("`vec {op}` is of a vector and given {count} things: {s}"));
            }
            Expr::Vector(what, of, given.iter().map(expr).collect::<Result<_, _>>()?)
        }
        _ => return Err(format!("this is not an expression: {s}")),
    })
}

fn block(items: &[S]) -> Result<Vec<Stmt>, String> {
    items.iter().map(stmt).collect()
}

fn stmt(s: &S) -> Result<Stmt, String> {
    stmt_form(s).map_err(|error| s.error(error))
}

fn stmt_form(s: &S) -> Result<Stmt, String> {
    let (head, rest) = s.form()?;
    let [line, rest @ ..] = rest else { return Err(format!("a statement starts with its line: {s}")) };
    let line: u32 = number(line)?;
    Ok(match (head, rest) {
        ("let", [name, of, value]) => {
            Stmt::Let(line, name.word()?.to_owned(), kind(of.word()?), expr(value)?)
        }
        ("set", [place, value]) => Stmt::Set(line, expr(place)?, expr(value)?),
        ("do", [call]) => Stmt::Do(line, expr(call)?),
        ("if", [condition, yes, no]) => {
            Stmt::If(line, expr(condition)?, block(yes.list()?)?, block(no.list()?)?)
        }
        ("while", [condition, body @ ..]) => Stmt::While(line, expr(condition)?, block(body)?),
        ("for", [counter, from, to, body @ ..]) => {
            Stmt::For(line, counter.word()?.to_owned(), expr(from)?, expr(to)?, block(body)?)
        }
        ("loop", [before, condition, after, body @ ..]) => {
            let condition = match condition.list()? {
                [] => None,
                [one] => Some(expr(one)?),
                _ => return Err(format!("a loop has one condition or none: {condition}")),
            };
            Stmt::Loop(line, block(before.list()?)?, condition, block(after.list()?)?, block(body)?)
        }
        ("return", []) => Stmt::Return(line, None),
        ("return", [value]) => Stmt::Return(line, Some(expr(value)?)),
        ("break", []) => Stmt::Break(line),
        ("continue", []) => Stmt::Continue(line),
        ("stop", []) => Stmt::Stop(line),
        // What a `try` catches (`emit/caught.rs`): each is a statement of one builtin.
        ("try", [name, body @ ..]) => {
            let body = Expr::Block(block(body)?, None, None);
            Stmt::Do(line, Expr::Builtin(Builtin::Try, vec![Expr::Local(name.word()?.to_owned()), body]))
        }
        ("throw", [kind, said @ ..]) if said.len() <= 1 => {
            let kind: u32 = number(kind)?;
            if kind < CHECKED {
                return Err(format!("a `throw` is of a kind from {CHECKED} up: {s}"));
            }
            let mut given = vec![Expr::Const(Scalar::I32, u64::from(kind))];
            given.extend(said.iter().map(expr).collect::<Result<Vec<_>, _>>()?);
            Stmt::Do(line, Expr::Builtin(Builtin::Throw, given))
        }
        ("rethrow" | "leave", [name]) => {
            let what = if head == "leave" { Builtin::Leave } else { Builtin::Rethrow };
            Stmt::Do(line, Expr::Builtin(what, vec![Expr::Local(name.word()?.to_owned())]))
        }
        ("each", [name, of, over, body @ ..]) => {
            Stmt::Each(line, name.word()?.to_owned(), kind(of.word()?), expr(over)?, block(body)?)
        }
        _ => return Err(format!("this is not a statement: {s}")),
    })
}

fn function(rest: &[S]) -> Result<Function, String> {
    let [name, rest @ ..] = rest else { return Err("a function has a name".to_owned()) };
    let (entry, rest) = match rest {
        [S::Word(word, _), rest @ ..] if word == "entry" => (true, rest),
        _ => (false, rest),
    };
    let [params, returns, body @ ..] = rest else {
        return Err(format!("`{name}` has no parameters or no return"));
    };
    let mut taken = Vec::new();
    let (head, parameters) = params.form()?;
    if head != "params" {
        return Err("a function's parameters start with `params`".to_owned());
    }
    for param in parameters {
        taken.push(match param.form()? {
            ("value", [name, of]) => Param::Value(name.word()?.to_owned(), kind(of.word()?)),
            ("state", [name, of]) => Param::State(name.word()?.to_owned(), of.word()?.to_owned()),
            ("columns", [name, fields @ ..]) => {
                let mut columns = Vec::new();
                for field in fields {
                    let (how, words) = match field.list()? {
                        [name, element] => ("", (name, element)),
                        [name, element, S::Word(how, _)] if how == "mut" || how == "own" => {
                            (how.as_str(), (name, element))
                        }
                        _ => {
                            return Err(format!(
                                "a column is a name, a type and perhaps `mut` or `own`: {field}"
                            ))
                        }
                    };
                    let (written, own) = (how == "mut", how == "own");
                    columns.push(Column {
                        name: words.0.word()?.to_owned(),
                        element: scalar(words.1.word()?)?,
                        written,
                        own,
                    });
                }
                Param::Columns(name.word()?.to_owned(), columns)
            }
            _ => return Err(format!("this is not a parameter: {param}")),
        });
    }
    let returns = match returns.form()? {
        ("returns", []) => None,
        ("returns", [of]) => Some(kind(of.word()?)),
        _ => return Err(format!("`{name}`: what it returns is missing")),
    };
    Ok(Function { name: name.word()?.to_owned(), entry, params: taken, returns, body: block(body)? })
}

/// Reads a module from the walk's text.
pub fn read(forms: &[S]) -> Result<Module, String> {
    let mut module = Module::empty();
    let mut named = std::collections::HashSet::new();
    for form in forms {
        (|| {
            match form.form()? {
                (head @ ("struct" | "class"), [name, fields @ ..]) => {
                    let mut list = Vec::new();
                    for field in fields {
                        match field.list()? {
                            [name, of] => list.push((name.word()?.to_owned(), kind(of.word()?))),
                            _ => return Err(format!("a struct's field is a name and a type: {field}")),
                        }
                    }
                    let object = head == "class";
                    module.structs.push(Struct { name: name.word()?.to_owned(), fields: list, object });
                }
                ("fn", rest) => {
                    let function = function(rest)?;
                    // Folding finds a function by its name: of two, one would run for both.
                    if !named.insert(function.name.clone()) {
                        return Err(format!(
                            "two functions are named `{}`; this is a fault of the engine's",
                            function.name
                        ));
                    }
                    module.functions.push(function);
                }
                ("static", [name, of]) => module.statics.push((name.word()?.to_owned(), kind(of.word()?))),
                ("static", [name, of, own]) if own.word()? == "own" => {
                    module.own.push(module.statics.len());
                    module.statics.push((name.word()?.to_owned(), kind(of.word()?)));
                }
                ("init", [name]) => module.inits.push(name.word()?.to_owned()),
                ("kind", [name, id]) => module.kinds.push((name.word()?.to_owned(), number(id)?)),
                ("step", [name, lent @ ..]) => {
                    let mut list = Vec::new();
                    for one in lent {
                        match one.list()? {
                            [param, part] => list.push((param.word()?.to_owned(), part.word()?.to_owned())),
                            _ => return Err(format!("what a step is lent is a parameter and a part: {one}")),
                        }
                    }
                    module.steps.push(Step { function: name.word()?.to_owned(), lent: list });
                }
                ("coroutine", _) => {}
                ("scene", [name]) => module.scenes.push(name.word()?.to_owned()),
                ("restore", [name]) => module.restores.push(name.word()?.to_owned()),
                ("writes", [part, fields @ ..]) => {
                    let fields = fields.iter().map(|field| field.word().map(str::to_owned));
                    let one = (part.word()?.to_owned(), fields.collect::<Result<_, _>>()?);
                    module.writes.get_or_insert_with(Vec::new).push(one);
                }
                _ => return Err(format!("this is neither a struct nor a function: {form}")),
            }
            Ok(())
        })()
        .map_err(|error| form.error(error))?;
    }
    super::resume::lower(&mut module, forms)?;
    Ok(module)
}
