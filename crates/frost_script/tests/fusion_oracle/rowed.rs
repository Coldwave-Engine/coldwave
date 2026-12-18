//! A counted loop's columns, read from the oracle's C (`csharp/covered.rs` with `held`):
//! what its body reaches of a column at a row inside the part's rows (the counter, or a
//! row compared with the rows just before) is marked covered, and the loop reads each such
//! column's last byte once before it (`emit/stops.rs`, `cover_rows`; `emit/sure.rs`, "a
//! column's rows"). In the held C every marked access is held to the furthest byte a
//! checked one reached, and one beyond it ends the program. What no counted loop covers
//! keeps wasm2c's check: a `while` loop, an access before the loop, a column of truths.
//!
//! `cargo test -p frost_script --features dotnet --test fusion rowed`

/// The held C of a module of these trees made for machine code, and how many of its
/// accesses are marked (each held by a `__builtin_trap` before it) and how many are not
/// (each a checked access of wasm2c's), in every function.
#[cfg(feature = "dotnet")]
fn held(name: &str, source: &str) -> Option<(usize, usize)> {
    use frost_script::fusion_machine::{Machine, Target};
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine.holding(),
        Err(why) => {
            eprintln!("skipped the covered columns' C: {why}");
            return None;
        }
    };
    let module = crate::emit_for(source, false, Some(true), true).unwrap();
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost-rowed-{name}-{}", std::process::id()));
    machine.c_of(&module.bytes, &folder).unwrap();
    let c = std::fs::read_to_string(folder.join("game.c")).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    let marked = c.matches("> frost_high) __builtin_trap();").count();
    let checked = c.lines().filter(|line| line.contains("_default32(") && !line.contains("static")).count();
    Some((marked, checked))
}

/// The columns' trees: `X` written, `Vx` read, `On` truths, of one part.
#[cfg(feature = "dotnet")]
fn step(body: &str) -> String {
    format!(
        "(fn moved entry (params (value dt f32) (columns body (X f32 mut) (Vx f32) (On bool mut))) (returns)\n{body})\n(step moved (body Body))"
    )
}

#[cfg(feature = "dotnet")]
#[test]
fn a_counted_loop_s_columns_are_covered_and_what_no_counted_loop_covers_is_checked() {
    // By the counter, and at a row the step compared itself: every float access of the body
    // is marked, held by the one read of each column's last byte before the loop.
    let counted = step(
        "  (for 9 i (i32 0) (rows body)
    (set 9 (at body X (local i)) (bin add f32 (at body X (local i)) (at body Vx (local i))))
    (let 10 j i32 (bin sub i32 (rows body) (bin add i32 (local i) (i32 1))))
    (set 11 (at body X (local j)) (bin add f32 (at body X (local j)) (at body Vx (local j))))
    (set 12 (at body On (local i)) (bool 1)))",
    );
    let Some((marked, _)) = held("counted", &counted) else { return };
    // Six marked: three on each of the two lines. The truths' store is checked.
    assert_eq!(marked, 6, "{counted}");
    // Not by a `while` loop, nor before any loop: every access checked, none marked.
    let looped = step(
        "  (let 8 i i32 (i32 0))
  (set 8 (at body X (i32 0)) (at body Vx (i32 0)))
  (while 9 (bin lt i32 (local i) (rows body))
    (set 9 (at body X (local i)) (bin add f32 (at body X (local i)) (at body Vx (local i))))
    (set 10 (local i) (bin add i32 (local i) (i32 1))))",
    );
    let (marked, unmarked) = held("looped", &looped).unwrap();
    assert_eq!(marked, 0, "{looped}");
    assert!(unmarked >= 5, "{looped}: {unmarked} checked");
}

/// Arrays made `new T[n]` (`emit/sure.rs`, "below" and "an array's whole"): read in a `while`
/// loop at an index the step compares with `n`, every element access is marked, held by the
/// one read of each array's last byte right after it is made. What leaves either fact keeps
/// wasm2c's checks: a length that is no local or number, and `n` written after the arrays.
#[cfg(feature = "dotnet")]
#[test]
fn arrays_made_n_long_are_covered_at_an_index_compared_with_n_and_nothing_else_is() {
    let made = |length: &str, after: &str| {
        format!(
            "(fn f entry (params (value n i32) (value j i32)) (returns f64)
  (let 1 xs f64[] (newarray f64 {length}))
  (let 2 ys f64[] (newarray f64 {length}))
  {after}
  (let 3 t f64 (f64 0))
  (let 4 k i32 (local j))
  (while 5 (bin lt i32 (local k) (i32 0))
    (set 6 (local t) (bin add f64 (local t) (bin add f64 (index (local xs) (local k)) (index (local ys) (local k)))))
    (set 7 (local k) (bin add i32 (local k) (i32 1))))
  (return 8 (local t)))"
        )
    };
    // Both reads of a turn: `k` compared with `n` once at `xs[k]`, then inside both.
    let Some((marked, _)) = held("made", &made("(local n)", "")) else { return };
    assert_eq!(marked, 2, "{}", made("(local n)", ""));
    for (length, after) in
        [("(bin add i32 (local n) (i32 1))", ""), ("(local n)", "(set 2 (local n) (i32 5))")]
    {
        let source = made(length, after);
        let (marked, unmarked) = held("unmade", &source).unwrap();
        assert_eq!(marked, 0, "{source}");
        assert!(unmarked >= 2, "{source}: {unmarked} checked");
    }
}
