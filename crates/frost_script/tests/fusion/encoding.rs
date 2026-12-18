use crate::fusion::wasm::{self, I32};

#[test]
fn number_encodings_at_the_edges() {
    for (number, expected) in [
        (0, vec![0]),
        (127, vec![127]),
        (128, vec![128, 1]),
        (u64::MAX, vec![255, 255, 255, 255, 255, 255, 255, 255, 255, 1]),
    ] {
        let mut got = Vec::new();
        wasm::uleb(&mut got, number);
        assert_eq!(got, expected);
    }
    for (number, expected) in [
        (0, vec![0]),
        (127, vec![255, 0]),
        (128, vec![128, 1]),
        (-1, vec![127]),
        (-64, vec![64]),
        (-65, vec![191, 127]),
        (i64::MIN, vec![128, 128, 128, 128, 128, 128, 128, 128, 128, 127]),
        (i64::MAX, vec![255, 255, 255, 255, 255, 255, 255, 255, 255, 0]),
    ] {
        let mut got = Vec::new();
        wasm::sleb(&mut got, number);
        assert_eq!(got, expected);
    }
}

#[test]
fn a_one_function_module_written_by_hand() {
    let module = wasm::module(
        &[wasm::Function {
            params: vec![],
            results: vec![I32],
            locals: vec![],
            code: vec![0x41, 42],
            export: Some("f".into()),
        }],
        false,
        false,
        false,
        None,
        &[],
        false,
    );
    let expected = [
        0, 97, 115, 109, 1, 0, 0, 0, // magic and version
        1, 5, 1, 96, 0, 1, 127, // one type () -> i32; stopped shares it
        2, 15, 1, 3, 101, 110, 118, 6, 109, 101, 109, 111, 114, 121, 2, 0, 1, // env.memory, min 1
        3, 3, 2, 0, 0, // both functions have type 0
        6, 6, 1, 127, 1, 65, 0, 11, // mutable i32 global = 0
        7, 21, 2, 1, 102, 0, 0, 13, 102, 114, 111, 115, 116, 95, 115, 116, 111, 112, 112, 101, 100, 0, 1, 10,
        11, 2, 4, 0, 65, 42, 11, 4, 0, 35, 0, 11,
    ];
    assert_eq!(module, expected);
}

/// A module that asks the engine brings in `engine.call` and `engine.math` after the
/// memory, as functions 0 and 1, and says so; one that asks nothing brings in the memory
/// alone, as before there were calls.
#[test]
fn a_module_that_asks_the_engine_brings_in_its_two_functions_and_no_other_does() {
    let quiet = "(struct Game (N i32)) (fn step entry (params (state g Game)) (returns) (set 1 (kept g N) (i32 1))) (step step)";
    let asks = "(struct Game (N i32)) (fn step entry (params (state g Game)) (returns) \
        (do 2 (engine 25 0 () ((text 006a))))\
        (set 3 (kept g N) (conv f64 i32 (math 14 (out 0) (f64 2.0))))) (step step)";
    let quiet = crate::fusion::game("", &[("quiet.cs", quiet)]).unwrap();
    assert!(!quiet.engine);
    assert_eq!(quiet.bytes.windows(6).filter(|window| *window == b"engine").count(), 0);
    let asks = crate::fusion::game("", &[("asks.cs", asks)]).unwrap();
    assert!(asks.engine);
    // The import section: three things, the memory first.
    let section = asks.bytes.windows(13).position(|window| window == b"\x03\x03env\x06memory\x02").unwrap();
    assert_eq!(asks.bytes[section - 2], 2, "the section before is the types'");
    let brought = &asks.bytes[section + 15..];
    assert!(brought.starts_with(b"\x06engine\x04call\x00"), "{brought:?}");
    assert!(brought[14..].starts_with(b"\x06engine\x04math\x00"), "{brought:?}");
    // `Tuning.Get("j")`: the call is function 0, the power function 1.
    assert!(asks.bytes.windows(2).any(|window| window == [0x10, 0x00]));
    assert!(asks.bytes.windows(2).any(|window| window == [0x10, 0x01]));
    // A text of an `engine` form is written out, and its numbers have places below 14.
    for wrong in [
        "(engine 25 0 () ((local name)))",
        "(engine 25 0 ((14 (f64 1.0))) ())",
        "(out 16)",
        "(math 16 (f64 1.0))",
    ] {
        let source = format!("(fn step entry (params) (returns) (do 2 {wrong})) (step step)");
        assert!(crate::fusion::game("", &[("wrong.cs", &source)]).is_err(), "{wrong}");
    }
}

#[test]
fn a_module_with_data_has_its_passive_segments_counted_before_its_code_and_written_after() {
    let function =
        || wasm::Function { params: vec![], results: vec![], locals: vec![], code: vec![], export: None };
    let module = wasm::module(&[function()], false, false, false, None, &[vec![7, 8]], false);
    // The data count (section 12) of one segment, right before the code (section 10).
    let count = module.windows(3).position(|bytes| bytes == [12, 1, 1]).unwrap();
    assert_eq!(module[count + 3], 10);
    // The data (section 11) last: one passive segment (0x01) of two bytes.
    assert!(module.ends_with(&[11, 5, 1, 0x01, 2, 7, 8]));
    // One for each script and one before them, an empty one too, the count a whole
    // number of any size: 129 segments are two bytes of it.
    let mut segments = vec![Vec::new(); 129];
    segments[128] = vec![9];
    let module = wasm::module(&[function()], false, false, false, None, &segments, false);
    assert!(module.windows(4).any(|bytes| bytes == [12, 2, 0x81, 0x01]));
    assert!(module.ends_with(&[0x01, 0, 0x01, 1, 9]));
    // A module with none, or with none in any, has neither, as before there was data.
    let plain = wasm::module(&[function()], false, false, false, None, &[], false);
    assert!(!plain.windows(3).any(|bytes| bytes == [12, 1, 1]));
    assert_eq!(
        wasm::module(&[function()], false, false, false, None, &[Vec::new(), Vec::new()], false),
        plain
    );
}
