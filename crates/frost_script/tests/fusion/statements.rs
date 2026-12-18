use crate::{code, emit};

fn statement(body: &str) -> Vec<u8> {
    code(&format!("(fn go entry (params) (returns) {body})"), false)
}

#[test]
fn statements_and_loop_exit_depths() {
    for (body, expected) in [
        ("(let 1 x i32 (i32 7)) (set 2 (local x) (i32 8))", vec![0x41, 7, 0x21, 0, 0x41, 8, 0x21, 0]),
        ("(do 1 (i32 7))", vec![0x41, 7, 0x1a]),
        ("(return 1)", vec![0x0f]),
        ("(if 1 (bool 1) ((return 2)) ((return 3)))", vec![0x41, 1, 0x04, 0x40, 0x0f, 0x05, 0x0f, 0x0b]),
        (
            "(while 1 (bool 1) (if 2 (bool 1) ((continue 3)) ()) (break 4))",
            vec![
                2, 0x40, 3, 0x40, 0x41, 1, 0x45, 0x0d, 1, 0x41, 1, 4, 0x40, 0x0c, 1, 0x0b, 0x0c, 1, 0x0c, 0,
                0x0b, 0x0b,
            ],
        ),
        (
            "(for 1 i (i32 0) (i32 2) (continue 2) (break 3))",
            vec![
                0x41, 0, 0x21, 0, 0x41, 2, 0x21, 1, 2, 0x40, 3, 0x40, 0x20, 0, 0x20, 1, 0x4e, 0x0d, 1, 2,
                0x40, 0x0c, 0, 0x0c, 2, 0x0b, 0x20, 0, 0x41, 1, 0x6a, 0x21, 0, 0x0c, 0, 0x0b, 0x0b,
            ],
        ),
        (
            "(loop 1 () ((bool 1)) ((do 2 (i32 7))) (continue 3) (break 4))",
            vec![
                2, 0x40, 3, 0x40, 0x41, 1, 0x45, 0x0d, 1, 2, 0x40, 0x0c, 0, 0x0c, 2, 0x0b, 0x41, 7, 0x1a,
                0x0c, 0, 0x0b, 0x0b,
            ],
        ),
    ] {
        assert_eq!(statement(body), expected, "{body}");
    }
    for (body, sentence) in [
        ("(break 1)", "a `break` outside a loop"),
        ("(continue 1)", "a `continue` outside a loop"),
        ("(set 1 (i32 0) (i32 1))", "this cannot be written to"),
    ] {
        let got = emit(&format!("(fn go entry (params) (returns) {body})"), false, None).err().unwrap();
        let line = 1;
        assert_eq!(got, format!("go, line {line}: {sentence}"));
    }
}

#[test]
fn places_read_and_write_locals_kept_structs_and_columns() {
    let source = "(struct Pair (A i32) (B f64))
        (struct Game (P Pair))
        (fn go entry (params (state game Game)) (returns)
            (let 1 p Pair (new Pair (A (i32 3)) (B (f64 0))))
            (set 2 (kept game P) (local p))
            (set 3 (field (local p) A) (field (kept game P) A)))";
    assert_eq!(
        code(source, false),
        [
            0x41, 3, 0x44, 0, 0, 0, 0, 0, 0, 0, 0, 0x21, 2, 0x21, 1, 0x20, 1, 0x20, 2, 0x21, 4, 0x21, 3,
            0x20, 0, 0x20, 3, 0x36, 2, 0, 0x20, 0, 0x20, 4, 0x39, 3, 8, 0x20, 0, 0x28, 2, 0, 0x21, 1
        ]
    );
    assert_eq!(
        code(
            "(fn go entry (params (columns p (X f32 mut))) (returns) (set 9 (at p X (i32 0)) (f32 0)))",
            false
        ),
        [
            0x41, 0, 0x22, 2, 0x20, 1, 0x4f, 4, 0x40, 0x41, 9, 0x24, 0, 0, 0x0b, 0x20, 0, 0x20, 2, 0x41, 2,
            0x74, 0x6a, 0x43, 0, 0, 0, 0, 0x38, 2, 0
        ]
    );
}

#[test]
fn division_checks_are_exact_and_line_zero_keeps_the_callers_line() {
    for (ty, op, byte) in
        [("i32", "div", 0x6d), ("i32", "rem", 0x6f), ("u32", "div", 0x6e), ("u32", "rem", 0x70)]
    {
        let source=format!("(fn f entry (params (value a {ty}) (value b {ty})) (returns {ty}) (do 31 ({ty} 0)) (return 0 (bin {op} {ty} (local a) (local b))))");
        let mut expected = vec![0x41, 0, 0x1a, 0x20, 0, 0x21, 2, 0x20, 1, 0x21, 3];
        if ty == "i32" {
            expected.extend([
                0x20, 3, 0x41, 1, 0x6a, 0x41, 1, 0x4d, 4, 0x40, 0x20, 3, 0x45, 0x20, 2, 0x41, 0x80, 0x80,
                0x80, 0x80, 0x78, 0x46, 0x72, 4, 0x40, 0x41, 31, 0x24, 0, 0, 0x0b, 0x0b,
            ]);
        } else {
            expected.extend([0x20, 3, 0x45, 4, 0x40, 0x41, 31, 0x24, 0, 0, 0x0b]);
        }
        expected.extend([0x20, 2, 0x20, 3, byte, 0x0f, 0]);
        assert_eq!(code(&source, false), expected);
    }
}

/// A `ref` into a column may point at a row the loop writes, so what is read through one is
/// not the same for every row, where a number read before the loop is.
#[test]
fn a_loop_that_reads_through_a_ref_into_a_column_is_not_widened() {
    for (first, widened) in
        [("(let 1 a f32 (at p X (i32 0)))", 1), ("(let 1 a f32& (ref (at p X (i32 0))))", 0)]
    {
        let source = format!("(fn go entry (params (columns p (X f32 mut))) (returns) {first} (for 2 i (i32 0) (rows p) (set 3 (at p X (local i)) (bin add f32 (local a) (f32 1)))))");
        assert_eq!(emit(&source, true, None).unwrap().widened, widened, "{first}");
    }
}

#[test]
fn loops_only_widen_when_rows_are_independent() {
    let plain = "(set 3 (at p X (local i)) (bin add f32 (at p X (local i)) (f32 1)))";
    for (body,widened) in [
        (plain.to_owned(),1),
        // An `if` is no branch: its arm's write is picked row by row.
        (format!("(if 2 (bool 1) ({plain}) ())"),1),
        (format!("(if 2 (bool 1) ((stop 2)) ()) {plain}"),0),
        ("(set 3 (at p X (local i)) (call f (at p X (local i))))".to_owned(),0),
        ("(set 3 (at p X (local i)) (conv i32 f32 (bin div i32 (i32 1) (conv f32 i32 (at p X (local i))))))".to_owned(),0),
        ("(set 3 (at p X (local i)) (at p X (i32 0)))".to_owned(),0),
        (format!("(set 2 (kept s N) (i32 1)) {plain}"),0),
        // A sum of whole numbers is kept side by side; any other value carried on is not.
        (format!("(set 2 (local sum) (bin add i32 (local sum) (i32 1))) {plain}"),1),
        (format!("(set 2 (local sum) (bin mul i32 (local sum) (i32 3))) {plain}"),0),
        ("(set 2 (local sum) (bin add i32 (local sum) (i32 1))) (set 3 (at p X (local i)) (conv i32 f32 (local sum)))".to_owned(),0),
    ] {
        let source=format!("(struct S (N i32)) (fn go entry (params (state s S) (columns p (X f32 mut))) (returns) (let 1 sum i32 (i32 0)) (for 2 i (i32 0) (rows p) {body})) (fn f (params (value a f32)) (returns f32) (return 1 (local a)))");
        assert_eq!(emit(&source,true,None).unwrap().widened,widened,"{body}");
    }
}

#[test]
fn four_rows_leave_the_same_counter_for_the_remainder() {
    let source = "(fn go entry (params (columns p (X f32 mut))) (returns) (for 1 i (i32 1) (rows p) (set 2 (at p X (local i)) (f32 0))))";
    // Starts at row 1: the wide end is i + ((end - i) & -4), not end & -4.
    let expected = [
        0x41, 0x01, 0x21, 0x02, 0x20, 0x01, 0x21, 0x03, 0x43, 0x00, 0x00, 0x00, 0x00, 0xfd, 0x13, 0x21, 0x04,
        0x20, 0x02, 0x20, 0x03, 0x48, 0x04, 0x40, 0x20, 0x02, 0x20, 0x03, 0x20, 0x02, 0x6b, 0x41, 0x7c, 0x71,
        0x6a, 0x21, 0x05, 0x20, 0x02, 0x20, 0x05, 0x48, 0x04, 0x40, 0x20, 0x05, 0xad, 0x42, 0x02, 0x86, 0x21,
        0x07, 0x20, 0x00, 0xad, 0x20, 0x07, 0x7c, 0x21, 0x08, 0x20, 0x08, 0xa7, 0x41, 0x02, 0x6b, 0x20, 0x08,
        0x42, 0x20, 0x88, 0x50, 0x41, 0x01, 0x6b, 0x72, 0x2d, 0x00, 0x01, 0x1a, 0x0b, 0x20, 0x02, 0x20, 0x05,
        0x20, 0x02, 0x6b, 0x41, 0x70, 0x71, 0x6a, 0x21, 0x06, 0x02, 0x40, 0x03, 0x40, 0x20, 0x02, 0x20, 0x06,
        0x4e, 0x0d, 0x01, 0x20, 0x00, 0x20, 0x02, 0x41, 0x02, 0x74, 0x6a, 0x20, 0x04, 0xfd, 0x0b, 0x00, 0x00,
        0x20, 0x00, 0x20, 0x02, 0x41, 0x02, 0x74, 0x6a, 0x20, 0x04, 0xfd, 0x0b, 0x00, 0x10, 0x20, 0x00, 0x20,
        0x02, 0x41, 0x02, 0x74, 0x6a, 0x20, 0x04, 0xfd, 0x0b, 0x00, 0x20, 0x20, 0x00, 0x20, 0x02, 0x41, 0x02,
        0x74, 0x6a, 0x20, 0x04, 0xfd, 0x0b, 0x00, 0x30, 0x20, 0x02, 0x41, 0x10, 0x6a, 0x21, 0x02, 0x0c, 0x00,
        0x0b, 0x0b, 0x02, 0x40, 0x03, 0x40, 0x20, 0x02, 0x20, 0x05, 0x4e, 0x0d, 0x01, 0x20, 0x00, 0x20, 0x02,
        0x41, 0x02, 0x74, 0x6a, 0x20, 0x04, 0xfd, 0x0b, 0x00, 0x00, 0x20, 0x02, 0x41, 0x04, 0x6a, 0x21, 0x02,
        0x0c, 0x00, 0x0b, 0x0b, 0x0b, 0x02, 0x40, 0x03, 0x40, 0x20, 0x02, 0x20, 0x03, 0x4e, 0x0d, 0x01, 0x02,
        0x40, 0x20, 0x00, 0x20, 0x02, 0x41, 0x02, 0x74, 0x6a, 0x43, 0x00, 0x00, 0x00, 0x00, 0x38, 0x02, 0x00,
        0x0b, 0x20, 0x02, 0x41, 0x01, 0x6a, 0x21, 0x02, 0x0c, 0x00, 0x0b, 0x0b,
    ];
    assert_eq!(crate::code(source, true), expected);
}

#[test]
fn a_counter_its_loop_writes_or_names_again_is_compared_with_the_rows_not_trusted() {
    let looped = |body: &str| {
        format!("(fn go entry (params (columns p (X f32 mut))) (returns) (for 1 i (i32 0) (rows p) {body} (set 3 (at p X (local i)) (f32 0))))")
    };
    // Trusted: no compare, no stop.
    let trusted = code(&looped(""), false);
    assert!(!trusted.contains(&0x4f) && !trusted.windows(2).any(|b| b == [0x24, 0]), "{trusted:02x?}");
    for body in [
        "(set 2 (local i) (i32 5))",
        "(let 2 i i32 (i32 5))",
        "(for 2 i (i32 0) (i32 9))",
        "(if 2 (bool 1) ((set 2 (local i) (i32 5))) ())",
        // A `foreach` that names its element as the counter, or writes the counter.
        "(each 2 i i32 (newarray i32 (i32 3)))",
        "(each 2 x i32 (newarray i32 (i32 3)) (set 2 (local i) (local x)))",
        // `i++` as a value inside an index of an array: a write in a folded block.
        "(do 2 (index (newarray i32 (i32 3)) (seq i32 ((let 2 old i32 (local i)) (set 2 (local i) (bin add i32 (local old) (i32 1)))) (local old))))",
        // What a builtin is given, and the length asked of, may hold such a write too.
        "(let 2 n i32 (length (seq i32[] ((set 2 (local i) (i32 1))) (newarray i32 (i32 2)))))",
    ] {
        let checked = code(&looped(body), false);
        assert!(checked.contains(&0x4f), "{body}: {checked:02x?}");
        assert!(checked.windows(4).any(|b| b == [0x41, 3, 0x24, 0]), "{body}: the stop names line 3");
    }
}

/// A loop over a part's rows that each row does on its own is cut into chunks of rows the
/// door may run on threads: the module brings in `env.chunks` and gives out `frost_chunk`.
/// So is one that adds up a whole number. One that adds up a float, or in a page's module,
/// is as it was, and brings in nothing.
#[test]
fn a_loop_whose_rows_are_their_own_is_cut_into_chunks_and_one_that_adds_up_a_float_is_not() {
    let has = |bytes: &[u8], name: &[u8]| bytes.windows(name.len()).any(|at| at == name);
    let moves = "(fn step entry (params (value dt f32) (columns b (X f32 mut) (Vx f32))) (returns) \
        (for 2 i (i32 0) (rows b) (set 3 (at b X (local i)) (bin add f32 (at b X (local i)) (bin mul f32 (at b Vx (local i)) (local dt))))))";
    let sums = "(fn step entry (params (value dt f32) (columns b (X f32 mut) (Vx f32))) (returns) \
        (let 2 total f32 (f32 0)) \
        (for 3 i (i32 0) (rows b) (set 4 (local total) (bin add f32 (local total) (at b Vx (local i))))) \
        (set 5 (at b X (i32 0)) (local total)))";
    let counts = "(fn step entry (params (value dt f32) (columns b (X i32 mut) (Vx i32))) (returns) \
        (let 2 total i32 (i32 0)) \
        (for 3 i (i32 0) (rows b) (set 4 (local total) (bin add i32 (local total) (at b Vx (local i))))) \
        (set 5 (at b X (i32 0)) (local total)))";
    let cut = crate::emit_for(moves, true, Some(true), true).unwrap();
    assert_eq!(cut.cut.len(), 1);
    assert!(has(&cut.bytes, b"\x06chunks") && has(&cut.bytes, b"\x0bfrost_chunk"));
    // A whole-number sum wraps: its rows are cut too, each worker adding its own part.
    assert_eq!(crate::emit_for(counts, true, Some(true), true).unwrap().cut.len(), 1);
    for (source, machine) in [(sums, true), (moves, false)] {
        let whole = crate::emit_for(source, true, Some(true), machine).unwrap();
        assert!(whole.cut.is_empty(), "{source}");
        assert!(!has(&whole.bytes, b"frost_chunk"), "{source}");
    }
    // Nor one inside another loop, which would hand its rows over at every turn.
    let inner = "(fn step entry (params (value dt f32) (columns b (X f32 mut) (Vx f32))) (returns) \
        (for 2 j (i32 0) (i32 3) (for 3 i (i32 0) (rows b) (set 4 (at b X (local i)) (bin add f32 (at b X (local i)) (at b Vx (local i)))))))";
    let kept = crate::emit_for(inner, true, Some(true), true).unwrap();
    assert!(kept.widened > 0 && kept.cut.is_empty(), "the inner loop goes four rows at a time, uncut");
    // Without vectors there is no four-row loop to cut.
    assert_eq!(crate::emit_for(moves, false, Some(true), true).unwrap().cut.len(), 0);
}
