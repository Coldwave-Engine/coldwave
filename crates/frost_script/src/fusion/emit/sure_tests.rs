//! `sure.rs`'s tests: checks counted in modules made with and without a proof.
use super::*;
use crate::fusion::passes::Passes;

/// The checks of a module of these trees, with these passes: of an index written and
/// proved, of none written and proved.
fn checks(source: &str, passes: Passes) -> [u32; 4] {
    let module = crate::fusion::read::read(&crate::fusion::text::parse(source).unwrap()).unwrap();
    // By the name a test outside the emitter counts by (`tests/fusion_oracle/speed.rs`).
    use crate::fusion::emit::CHECKS as counted;
    counted.with(|checks| checks.set([0; 5]));
    emit(&module, &Options { vectors: true, exports: HashMap::new(), door: None, passes }).unwrap();
    let all = counted.with(std::cell::Cell::get);
    [all[0], all[1], all[2], all[3]]
}

#[test]
fn a_loop_s_own_bound_proves_its_index_and_a_write_of_the_array_or_the_bound_does_not() {
    let looped = |before: &str, bound: &str, body: &str| {
        format!(
            "(fn f entry (params (value n i32) (value m i32)) (returns i32)
(let 1 a i32[] (newarray i32 (local n)))
(let 2 t i32 (i32 0))
{before}
(for 3 i (i32 0) {bound}
  (set 3 (local t) (bin add i32 (local t) (index (local a) (local i))))
  {body})
(return 4 (local t)))"
        )
    };
    // By its own length, and by the local it was made with: no check of the index, and
    // none of the array against none, which was just made.
    for bound in ["(length (local a))", "(local n)"] {
        assert_eq!(checks(&looped("", bound, ""), Passes::ALL)[..3], [0, 1, 0], "{bound}");
        assert_eq!(checks(&looped("", bound, ""), Passes::NONE)[..2], [1, 0], "{bound}");
    }
    // Not by another local, nor once the local it was made with is written, before
    // the loop or in it, nor once the array's own local is.
    for (before, bound, body) in [
        ("", "(local m)", ""),
        ("(set 2 (local n) (local m))", "(local n)", ""),
        ("", "(length (local a))", "(set 3 (local a) (newarray i32 (i32 1)))"),
        ("(while 2 (bin lt i32 (local t) (i32 0))", "(local n)", ") (set 3 (local n) (local m))"),
    ] {
        let source = looped(before, bound, body);
        assert_eq!(checks(&source, Passes::ALL)[..2], [1, 0], "{source}");
    }
}

#[test]
fn where_j_is_not_i_was_false_j_is_i_and_below_n_as_i_is() {
    // `a[j]` compared with n in the arm; past `if (j != i)` with no `else`, j is i (a
    // counter below n) on the other path: the second `a[j]` is not compared again.
    let source = |condition: &str| {
        format!(
            "(fn f entry (params (value n i32) (value j i32) (value m i32)) (returns i32)
(let 1 a i32[] (newarray i32 (local n)))
(let 2 t i32 (i32 0))
(for 3 i (i32 0) (local n)
  (if 4 {condition} ((set 4 (local t) (index (local a) (local j)))) ())
  (set 5 (local t) (bin add i32 (local t) (index (local a) (local j)))))
(return 6 (local t)))"
        )
    };
    let proved = source("(bin ne i32 (local j) (local i))");
    assert_eq!(checks(&proved, Passes::ALL)[..2], [1, 1], "{proved}");
    // Not for `==`, nor for a local that is not known below n.
    for condition in ["(bin eq i32 (local j) (local i))", "(bin ne i32 (local j) (local m))"] {
        let source = source(condition);
        assert_eq!(checks(&source, Passes::ALL)[..2], [2, 0], "{source}");
    }
}
