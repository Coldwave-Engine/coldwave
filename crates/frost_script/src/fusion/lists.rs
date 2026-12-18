//! The lists a script keeps between steps (`[State]`, a `List<>` of numbers or truths),
//! on their way into a step Fusion compiled and back.
//!
//! Under .NET a kept list is never the same list twice: the host's generated code makes
//! it again before every step from what the world keeps (`Calls.Doubles` and its kin ask
//! the engine twelve numbers at a time, `KeptList`) and hands it back whole when the step
//! has returned (`Writes.Kept`). Fusion does the same, in trees: each way in of a script
//! whose kept struct has lists (its `Step`, its `OnScene`) is given a function of its own
//! here, `NAME#kept`, which the door calls in its place. It makes every list in the step's
//! arena from the engine's answers, calls the method, and hands every list back.
//!
//! ```text
//! (fn s0.Game.Step#kept entry (params ...the method's own...) (returns)
//!   (set 0 (kept g Tape) (call s0.#in.f64 (i32 PLACE)))       each list, in the struct's order
//!   (do 0 (call s0.Game.Step ...))
//!   (do 0 (call s0.#out.f64 (i32 PLACE) (kept g Tape))))
//! ```
//!
//! `PLACE` is the field's place among the kept numbers, as .NET's generator counts them.
//! So the address a list field holds is written before anything of the script runs on
//! every way in (`escape.rs` holds that), and is never read after the step it was made in:
//! the kept struct holds an address of the arena only while the arena is alive. A list a
//! static field may come to hold is made in the persistent heap as any other is, since
//! the `new` is in these trees (`lasting.rs`). A step that stops hands nothing back, so the
//! world keeps the lists it had, as under .NET.
//!
//! What crosses is `KeptList` (80) both ways (`csharp/calls/kept.rs`): asked with the
//! place in number 12 and where to start in number 13, it answers twelve numbers and, in
//! number 12, how long the list is; with number 13 below zero (-1 less where to start) it
//! takes the eleven numbers before number 11, which says how many of them count, and the
//! list ends where the last such call ends.

use super::emit::door::{kept_fields, Kept};
use super::tree::{Arg, Expr, Function, Module, Param, Scalar, Stmt};
use super::{read, text};

/// How many numbers one call answers (`Calls.Chunk`), and how many one call hands back.
const ASKED: u32 = 12;
const HANDED: u32 = 11;

/// The two functions for lists of `scalar`, as trees.
fn helpers(prefix: &str, scalar: Scalar) -> String {
    let of = format!("{scalar:?}").to_lowercase();
    // An element as a `double`, and a `double` of the answer as an element, as .NET's
    // library makes each (`Writes.Kept`, `Calls.Bools` and its kin).
    let given = match scalar {
        Scalar::Bool => "(if f64 X (f64 1) (f64 0))".to_owned(),
        Scalar::F64 => "X".to_owned(),
        _ => format!("(conv {of} f64 X)"),
    };
    let taken = |at: u32| match scalar {
        Scalar::Bool => format!("(bin ne f64 (out {at}) (f64 0))"),
        Scalar::F64 => format!("(out {at})"),
        _ => format!("(conv f64 {of} (out {at}))"),
    };
    let place = "(conv i32 f64 (local place))";
    let mut adds = String::new();
    for at in 0..ASKED {
        adds += &format!(
            "    (if 0 (bin lt i32 (bin add i32 (local from) (i32 {at})) (local n)) ((do 0 (list.add (local list) {}))) ())\n",
            taken(at)
        );
    }
    let mut numbers = String::new();
    for at in 0..HANDED {
        let item = given.replace('X', &format!("(index (local x) (bin add i32 (local from) (i32 {at})))"));
        numbers += &format!(
            "({at} (if f64 (bin lt i32 (bin add i32 (local from) (i32 {at})) (local n)) {item} (f64 0))) "
        );
    }
    format!(
        "(fn {prefix}#in.{of} (params (value place i32)) (returns {of}[+])
  (do 0 (engine 80 0 ((12 {place}) (13 (f64 0))) ()))
  (let 0 n i32 (conv f64 i32 (out 12)))
  (let 0 list {of}[+] (newlist {of} (local n)))
  (for 0 chunk (i32 0) (bin div i32 (bin add i32 (local n) (i32 {last})) (i32 {ASKED}))
    (let 0 from i32 (bin mul i32 (local chunk) (i32 {ASKED})))
    (if 0 (bin gt i32 (local chunk) (i32 0)) ((do 0 (engine 80 0 ((12 {place}) (13 (conv i32 f64 (local from)))) ()))) ())
{adds}  )
  (return 0 (local list))
)
(fn {prefix}#out.{of} (params (value place i32) (value x {of}[+])) (returns)
  (let 0 n i32 (if i32 (isnull (local x)) (i32 0) (length (local x))))
  (if 0 (bin eq i32 (local n) (i32 0)) ((do 0 (engine 80 0 ((12 {place}) (13 (f64 0xbff0000000000000))) ()))) ())
  (for 0 chunk (i32 0) (bin div i32 (bin add i32 (local n) (i32 {most})) (i32 {HANDED}))
    (let 0 from i32 (bin mul i32 (local chunk) (i32 {HANDED})))
    (do 0 (engine 80 0 ({numbers}(11 (conv i32 f64 (bin min i32 (i32 {HANDED}) (bin sub i32 (local n) (local from))))) (12 {place}) (13 (bin sub f64 (f64 0xbff0000000000000) (conv i32 f64 (local from))))) ()))
  )
)
",
        last = ASKED - 1,
        most = HANDED - 1,
    )
}

/// Gives each way in of the script whose kept struct has lists its `#kept` function, and
/// names that as the way in. `prefix` is the script's own (`s0.`).
pub fn wrap(module: &mut Module, prefix: &str) -> Result<(), String> {
    let mut made: Vec<Scalar> = Vec::new();
    let mut more = Vec::new();
    let ways: Vec<String> =
        module.steps.iter().map(|step| step.function.clone()).chain(module.scenes.iter().cloned()).collect();
    let mut renamed = Vec::new();
    for way in &ways {
        let Some(function) = module.functions.iter().find(|function| function.name == *way) else { continue };
        let Some((state, of)) = function.params.iter().find_map(|param| match param {
            Param::State(state, of) => Some((state, of)),
            _ => None,
        }) else {
            continue;
        };
        let lists: Vec<(u32, String, Scalar)> = kept_fields(module, of)?
            .into_iter()
            .enumerate()
            .filter_map(|(place, (name, kept))| match kept {
                Kept::List(scalar) => Some((place as u32, name, scalar)),
                _ => None,
            })
            .collect();
        if lists.is_empty() {
            continue;
        }
        let field = |name: &str| Expr::Kept(state.clone(), name.to_owned());
        let place = |place: u32| Arg::Value(Expr::Const(Scalar::I32, u64::from(place)));
        let word = |scalar: Scalar| format!("{scalar:?}").to_lowercase();
        let mut body = Vec::new();
        for (at, name, scalar) in &lists {
            if !made.contains(scalar) {
                made.push(*scalar);
            }
            let asked = Expr::Call(format!("{prefix}#in.{}", word(*scalar)), vec![place(*at)]);
            body.push(Stmt::Set(0, field(name), asked));
        }
        let given = function.params.iter().map(|param| match param {
            Param::Value(name, _) => Arg::Value(Expr::Local(name.clone())),
            Param::State(name, _) => Arg::State(name.clone()),
            Param::Columns(name, _) => Arg::Columns(name.clone()),
        });
        body.push(Stmt::Do(0, Expr::Call(function.name.clone(), given.collect())));
        for (at, name, scalar) in &lists {
            let handed = vec![place(*at), Arg::Value(field(name))];
            body.push(Stmt::Do(0, Expr::Call(format!("{prefix}#out.{}", word(*scalar)), handed)));
        }
        let name = format!("{way}#kept");
        more.push(Function {
            name: name.clone(),
            entry: true,
            params: function.params.clone(),
            returns: None,
            body,
        });
        renamed.push((way.clone(), name));
    }
    for (was, now) in renamed {
        let ways = module.steps.iter_mut().map(|step| &mut step.function).chain(module.scenes.iter_mut());
        ways.filter(|way| **way == was).for_each(|way| way.clone_from(&now));
    }
    for scalar in made {
        let text = helpers(prefix, scalar);
        let mut helpers = text::parse(&text).and_then(|forms| read::read(&forms)).map_err(|error| {
            format!("the trees that keep the lists of `{prefix}`: {error}; this is a fault of the engine's")
        })?;
        more.append(&mut helpers.functions);
    }
    module.functions.append(&mut more);
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::fusion::game::game;

    /// A script that keeps a list of each kind, a struct of numbers and a `uint`.
    const KEEPS: &str = "(struct Pair (A f32) (B f64))
(struct Game (N i32) (Seed u32) (P Pair) (On bool[+]) (Ints i32[+]) (Uints u32[+]) (Floats f32[+]) (Tape f64[+]))
(fn step (params (value dt f32) (state g Game)) (returns)
  (do 1 (list.add (kept g Tape) (conv f32 f64 (local dt))))
  (do 2 (list.add (kept g On) (bin gt i32 (length (kept g Ints)) (i32 2))))
  (do 3 (list.add (kept g Ints) (kept g N)))
  (do 4 (list.add (kept g Uints) (kept g Seed)))
  (do 5 (list.add (kept g Floats) (field (kept g P) A)))
)
(step step)
";

    #[test]
    fn a_way_in_makes_every_kept_list_and_hands_it_back_and_the_description_names_each() {
        let made = game("", &[("keeps.cs", KEEPS)]).map_err(|error| panic!("{error}")).unwrap();
        let keeps = made.descriptions[0].lines().find(|line| line.starts_with("keeps ")).unwrap();
        assert_eq!(
            keeps,
            "keeps N:i32 Seed:u32 P.A:f32 P.B:f64 On:list_bool Ints:list_i32 Uints:list_u32 Floats:list_f32 Tape:list_f64"
        );
        // A list of anything else is still refused, by the door's sentence.
        let texts = KEEPS
            .replace("(Tape f64[+])", "(Tape str[+])")
            .replace("(conv f32 f64 (local dt))", "(null str)");
        assert!(game("", &[("keeps.cs", &texts)])
            .err()
            .unwrap()
            .contains("`Tape` of `s0.Game` is something else"));
    }
}
