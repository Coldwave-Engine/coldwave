//! Arrays that are always as long as one local (docs/fusion-native.md, "Checks proved
//! away": sized arrays).
//!
//! A table that grows keeps its arrays beside their length: `size = ..; buckets = new
//! int[size]; entries = new Entry[size];`, the first time and at every growth, often inside
//! the loop that fills it. What `sure.rs` knows of a local it lets go of where a loop writes
//! it, so inside that loop every bucket and every entry was compared with a length read
//! from memory, and checked again by the C. This finds, over a whole method, each array
//! local that is **none, or as long as the local `n` says, wherever a statement begins**:
//!
//! 1. every time the array's local is named or written, anywhere in the method (in a
//!    folded method's statements too), it is given `new T[n]`, the same local `n` each
//!    time, or none;
//! 2. every time `n` is named or written, the statements right after it, in the same
//!    block and with nothing between, give each such array `new T[n]` or none again. In
//!    between, nothing reads an array: the statements are those writes alone;
//! 3. neither is a parameter, a loop's counter, a `foreach`'s element or a `try`'s name,
//!    `n` is a whole number, and the method has no `try` (a `new` that threw inside one
//!    would leave the statements of 2. half done).
//!
//! A local is written by these statements alone (`sure.rs`: a `ref` is never to a local),
//! so by 1. an array that is not none was made `new T[n]` with the value `n` had then, and
//! by 2. `n` has not changed since without the array being made again. `sure.rs` then
//! keeps "as long as `n`" for it through every loop and every write, and in machine code's
//! module "its last byte was read" too, since every `new T[n]` of 1. is followed by that
//! read. Whether the array is none is still asked where it is used.
use crate::fusion::fold::{self, Rewrite};
use crate::fusion::tree::{Builtin, Expr, Function, Param, Scalar, Stmt, Type};

/// What a local is given where it is named or written.
#[derive(PartialEq)]
enum Given<'t> {
    /// `new T[n]`, `n` a local.
    New(&'t str),
    None,
    Other,
}

fn given(value: &Expr) -> Given<'_> {
    match value {
        Expr::NewArray(_, length) => match &**length {
            Expr::Local(n) => Given::New(n),
            _ => Given::Other,
        },
        Expr::Null(_) => Given::None,
        _ => Given::Other,
    }
}

/// The local a statement names or writes, and what it gives it.
fn write(stmt: &Stmt) -> Option<(&str, Given<'_>)> {
    match stmt {
        Stmt::Let(_, name, _, value) | Stmt::Set(_, Expr::Local(name), value) => Some((name, given(value))),
        _ => None,
    }
}

/// Every list of statements of a method: its own, those of its statements, and those
/// inside its expressions (folded methods), with whether there is a `try` and the names
/// one binds.
#[derive(Default)]
struct Lists {
    all: Vec<Vec<Stmt>>,
    tries: bool,
}

impl Lists {
    fn under(&mut self, body: &[Stmt]) {
        self.all.push(body.to_vec());
        for stmt in body {
            match stmt {
                Stmt::If(_, _, yes, no) => {
                    self.under(yes);
                    self.under(no);
                }
                Stmt::While(_, _, body) | Stmt::For(_, _, _, _, body) | Stmt::Each(_, _, _, _, body) => {
                    self.under(body);
                }
                Stmt::Loop(_, before, _, after, body) => {
                    self.under(before);
                    self.under(after);
                    self.under(body);
                }
                _ => {}
            }
        }
    }
}

impl Rewrite for Lists {
    fn after(&mut self, expr: Expr) -> Expr {
        match &expr {
            Expr::Block(body, ..) | Expr::Body(body, _) => self.under(body),
            Expr::Builtin(Builtin::Try | Builtin::Rethrow | Builtin::Leave, _) => self.tries = true,
            _ => {}
        }
        expr
    }
}

/// Each array local of the method that is none or as long as a local wherever a
/// statement begins, with that local (above).
pub(super) fn family(function: &Function) -> Vec<(String, String)> {
    let mut lists = Lists::default();
    lists.under(&function.body);
    fold::block(&mut lists, &function.body);
    if lists.tries {
        return Vec::new();
    }
    // 3.: what is bound some other way than by a `let` or a write.
    let mut bound: Vec<&str> = function
        .params
        .iter()
        .map(|param| {
            let (Param::Value(name, _) | Param::State(name, _) | Param::Columns(name, _)) = param;
            name.as_str()
        })
        .collect();
    let stmts = || lists.all.iter().flatten();
    for stmt in stmts() {
        if let Stmt::For(_, name, ..) | Stmt::Each(_, name, ..) = stmt {
            bound.push(name);
        }
    }
    // 1.: each array given `new T[n]` of one `n`, or none, every time.
    let mut sized: Vec<(&str, &str)> = Vec::new();
    for (name, to) in stmts().filter_map(write) {
        let Given::New(n) = to else { continue };
        let whole = |stmt: &Stmt| match stmt {
            Stmt::Let(_, named, of, _) if named == n => *of == Type::Scalar(Scalar::I32),
            _ => true,
        };
        let every = stmts().filter_map(write).filter(|(other, _)| *other == name);
        if name != n
            && !bound.contains(&name)
            && !bound.contains(&n)
            && !sized.iter().any(|(array, _)| *array == name)
            && every.into_iter().all(|(_, to)| to == Given::New(n) || to == Given::None)
            && stmts().all(whole)
        {
            sized.push((name, n));
        }
    }
    // 2.: after each write of `n`, its arrays made again, one after another. An `n` with a
    // write that is not followed so sizes nothing; and an array's local is no one's `n`.
    let follows = |n: &str| {
        let arrays: Vec<&str> = sized.iter().filter(|(_, of)| *of == n).map(|(array, _)| *array).collect();
        lists.all.iter().all(|list| {
            list.iter().enumerate().all(|(at, stmt)| {
                if !matches!(write(stmt), Some((name, _)) if name == n) {
                    return true;
                }
                let mut left = arrays.clone();
                for (name, to) in list[at + 1..].iter().map_while(write) {
                    if !arrays.contains(&name) || !(to == Given::New(n) || to == Given::None) {
                        break;
                    }
                    left.retain(|array| *array != name);
                }
                left.is_empty()
            })
        })
    };
    let lengths: Vec<&str> = sized.iter().map(|(_, n)| *n).collect();
    let mut family: Vec<(String, String)> = sized
        .iter()
        .filter(|(array, n)| follows(n) && !lengths.contains(array))
        .map(|(array, n)| ((*array).to_owned(), (*n).to_owned()))
        .collect();
    family.sort();
    family
}

#[cfg(test)]
mod tests {
    use super::family;

    fn sized(body: &str) -> Vec<(String, String)> {
        let source = format!("(fn f entry (params (value m i32)) (returns i32) {body} (return 9 (i32 0)))");
        let module = crate::fusion::read::read(&crate::fusion::text::parse(&source).unwrap()).unwrap();
        family(&module.functions[0])
    }

    #[test]
    fn an_array_is_sized_by_a_local_only_where_every_write_of_either_keeps_them_together() {
        let pair = |a: &str, n: &str| (a.to_owned(), n.to_owned());
        let start = "(let 1 n i32 (i32 0)) (let 1 a i32[] (null i32[])) (let 1 b f32[] (null f32[]))";
        let grow = "(set 3 (local n) (bin add i32 (local n) (local m))) (set 3 (local a) (newarray i32 (local n))) (set 3 (local b) (newarray f32 (local n)))";
        // Made again together, in a loop too.
        assert_eq!(sized(&format!("{start} {grow}")), [pair("a", "n"), pair("b", "n")]);
        assert_eq!(
            sized(&format!(
                "{start} (for 2 i (i32 0) (local m) (if 2 (bin eq i32 (local i) (local n)) ({grow}) ()))"
            )),
            [pair("a", "n"), pair("b", "n")]
        );
        for (why, body) in [
            ("the length written alone", format!("{start} {grow} (set 4 (local n) (i32 2))")),
            ("one array not made again", format!("{start} {grow} (set 4 (local n) (local m)) (set 4 (local a) (newarray i32 (local n)))")),
            ("something between", format!("{start} (set 3 (local n) (local m)) (let 3 x i32 (i32 1)) (set 3 (local a) (newarray i32 (local n))) (set 3 (local b) (newarray f32 (local n)))")),
            ("an array made of another length", format!("{start} {grow} (set 4 (local a) (newarray i32 (local m)))")),
            ("a parameter for the length", "(let 1 a i32[] (newarray i32 (local m)))".to_owned()),
            ("a counter for the length", "(let 1 a i32[] (null i32[])) (for 2 n (i32 0) (local m) (set 2 (local a) (newarray i32 (local n))))".to_owned()),
            ("a try", format!("{start} (try 2 c {grow})")),
        ] {
            assert_eq!(sized(&body), [], "{why}");
        }
        // One array another gave up on does not take its neighbour with it, unless the
        // length's write leaves it behind.
        assert_eq!(
            sized(&format!("{start} (set 3 (local n) (local m)) (set 3 (local a) (newarray i32 (local n))) (set 3 (local b) (newarray f32 (local n))) (set 5 (local b) (local b))")),
            [pair("a", "n")]
        );
    }
}
