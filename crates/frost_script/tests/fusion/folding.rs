use crate::{
    fold,
    tree::{Expr, Stmt},
    trees,
};

#[test]
fn straight_method_is_folded_with_unique_locals_and_unreached_is_dropped() {
    let mut module = trees(
        "(fn add (params (value x i32)) (returns i32) (return 2 (bin add i32 (local x) (i32 1))))
        (fn gone (params) (returns))
        (fn step entry (params) (returns i32) (return 7 (call add (i32 3))))",
    );
    fold::fold(&mut module, true);
    assert_eq!(module.functions.len(), 1);
    let expected = Expr::Block(
        vec![Stmt::Let(
            0,
            "x~1".into(),
            crate::tree::Type::Scalar(crate::tree::Scalar::I32),
            Expr::Const(crate::tree::Scalar::I32, 3),
        )],
        Some(Box::new(Expr::Binary(
            crate::tree::Binary::Add,
            crate::tree::Scalar::I32,
            Box::new(Expr::Local("x~1".into())),
            Box::new(Expr::Const(crate::tree::Scalar::I32, 1)),
        ))),
        Some(crate::tree::Type::Scalar(crate::tree::Scalar::I32)),
    );
    assert_eq!(module.functions[0].body, vec![Stmt::Return(7, Some(expected))]);
}

#[test]
fn recursive_calls_and_large_shared_branches_stay_calls() {
    let mut module = trees("(fn rec entry (params) (returns) (do 1 (call rec)))");
    let before = module.clone();
    fold::fold(&mut module, true);
    assert_eq!(module, before);
    // Large: more than twice `SMALL` (40), shared by two callers.
    let large = "(do 3 (i32 0))".repeat(84);
    let source = format!(
        "(fn big (params) (returns) (if 1 (bool 1) ({large}) ()))
        (fn a entry (params) (returns) (do 5 (call big)))
        (fn b entry (params) (returns) (do 6 (call big)))"
    );
    let mut module = trees(&source);
    let before = module.clone();
    fold::fold(&mut module, true);
    assert_eq!(module, before);
    // A small branched method becomes a body with its own return target.
    let mut module = trees(&source.replace(&large, "(return 2)"));
    fold::fold(&mut module, true);
    assert_eq!(module.functions.len(), 2);
    assert!(matches!(&module.functions[0].body[0], Stmt::Do(5, Expr::Body(_, None))));
    // Between `SMALL` and twice it: folded into two callers (a dictionary's `Find` from
    // `TryGetValue` and its indexer), and a call from three.
    let middle = source.replace(&large, &"(do 3 (i32 0))".repeat(42));
    let mut module = trees(&middle);
    fold::fold(&mut module, true);
    assert_eq!(module.functions.len(), 2, "big folded into a and b");
    let three = format!("{middle} (fn c entry (params) (returns) (do 7 (call big)))");
    let mut module = trees(&three);
    let before = module.clone();
    fold::fold(&mut module, true);
    assert_eq!(module, before);
    // A chain of them is measured as folded: `leaf` goes into `mid` twice, which makes it
    // more than twice `SMALL`, so `mid` stays a call of `top`'s two (measured before its
    // leaves went in, it was folded, and each link of a chain doubled the code: `lent`'s
    // text of two numbers, 2,814 bytes of module to 22,183).
    // Each is between `SMALL` and twice it, so neither folds before the round that has both.
    let some = "(do 3 (i32 0))".repeat(44);
    let chain = format!(
        "(fn leaf (params) (returns) (if 1 (bool 1) ({some}) ()))
        (fn mid (params) (returns) (if 2 (bool 1) ({some} (do 3 (call leaf)) (do 4 (call leaf))) ()))
        (fn top entry (params) (returns) (do 5 (call mid)) (do 6 (call mid)))"
    );
    let mut module = trees(&chain);
    fold::fold(&mut module, true);
    let names: Vec<&str> = module.functions.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["mid", "top"], "leaf folded into mid, mid a call");
}

#[test]
fn keeping_calls_still_drops_dead_functions() {
    let mut module=trees("(fn dead (params) (returns)) (fn f (params) (returns)) (fn step entry (params) (returns) (do 1 (call f)))");
    fold::fold(&mut module, false);
    assert_eq!(module.functions.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["f", "step"]);
}

/// Each script of a game is folded alone and at once with the others: what it becomes is what
/// it is in a game of itself, but for a method of the engine's that one of them calls once.
#[test]
fn a_script_is_folded_the_same_whoever_is_beside_it() {
    let large = "(do 3 (i32 0))".repeat(84);
    let of = |s: &str| {
        format!(
            "(fn {s}.big (params) (returns) (if 1 (bool 1) ({large}) ()))
            (fn {s}.step entry (params) (returns) (do 5 (call {s}.big)) (do 6 (call frost.shared)))"
        )
    };
    let shared = format!("(fn frost.shared (params) (returns) (if 1 (bool 1) ({large}) ()))");
    let folded = |source: String| {
        let mut module = trees(&source);
        fold::fold(&mut module, true);
        module.functions
    };
    let names = |functions: &[crate::tree::Function]| -> Vec<String> {
        functions.iter().map(|f| f.name.clone()).collect()
    };
    // Alone the shared one has one caller, and goes into it as the script's own does.
    assert_eq!(names(&folded(format!("{} {shared}", of("s0")))), ["s0.step"]);
    // With another caller of it, it is a call from both; each one's own is folded as before.
    let all = folded(format!("{} {} {} {shared}", of("s0"), of("s1"), of("s2")));
    assert_eq!(names(&all), ["s0.step", "s1.step", "s2.step", "frost.shared"]);
    let two = folded(format!("{} {} {shared}", of("s0"), of("s2")));
    assert_eq!((&all[0], &all[2], &all[3]), (&two[0], &two[1], &two[2]));
    // A method that calls another script's is no game's: all is one, folded one after another.
    let across = format!("{} {} {shared}", of("s0"), of("s1")).replace("(call s1.big)", "(call s0.big)");
    assert_eq!(names(&folded(across)), ["s0.big", "s0.step", "s1.step", "frost.shared"]);
}
