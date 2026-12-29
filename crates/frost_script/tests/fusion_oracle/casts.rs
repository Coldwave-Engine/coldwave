//! What no game's trees may do, a number's bits as another number, and the names that are not it.

/// A game's own trees never cast a number's bits: `game` refuses them, so that the cast in
/// the list of what Fusion writes (`emit/held.rs`) is the remainder's alone.
#[test]
fn a_game_s_trees_may_not_cast_a_number_s_bits() {
    let trees = "(struct Game (N u32))
        (fn step entry (params (value dt f32) (state g Game)) (returns)
          (set 7 (kept g N) (bits f32 u32 (local dt))))
        (step step)";
    let refused = crate::fusion::game("", &[("main.cs", trees)]).err().expect("refused");
    assert_eq!(
        refused,
        "main.cs: line 7: the trees cast a number's bits, which no game's code may; this is a fault of the engine's"
    );
    // Nor make a whole number of an address: only the trees the engine writes to keep the
    // static fields do (`fusion/kept.rs`), so the escape proof stands for every script.
    for form in ["(addr (local at))", "(as Pond (i32 8))", "(area 1)"] {
        let trees = format!(
            "(class Pond (W i32))
            (fn step entry (params (value dt f32)) (returns)
              (let 2 at Pond (newobject Pond))
              (do 3 {form}))
            (step step)"
        );
        let refused = crate::fusion::game("", &[("main.cs", &trees)]).err().expect("refused");
        assert!(refused.starts_with("main.cs: line 3: the trees cast a number's bits"), "{form}: {refused}");
    }
}

/// A name in a script's trees is no operation, though a field's begins its list as one does:
/// each word `game` refuses as an operation, as a parameter, a local and a field.
#[test]
fn a_name_that_is_an_operation_s_word_is_a_name() {
    for word in ["bits", "addr", "as", "area"] {
        let trees = format!(
            "(struct Game (N i32))
            (struct Spot ({word} i32) (Y i32))
            (fn made (params (value {word} i32)) (returns i32) (return 2 (local {word})))
            (fn step entry (params (value dt f32) (state g Game)) (returns)
              (let 3 {word} Spot (new Spot ({word} (i32 4)) (Y (i32 5))))
              (set 4 (kept g N) (call made (field (local {word}) {word}))))
            (step step)"
        );
        crate::fusion::game("", &[("main.cs", &trees)]).map(drop).unwrap_or_else(|e| panic!("{word}: {e}"));
    }
}
