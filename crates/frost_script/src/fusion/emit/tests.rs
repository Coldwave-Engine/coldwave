//! The emitter's own tests, beside it.
use super::*;
#[test]
fn an_entry_lists_each_number_and_own_length_in_order() {
    let source="(fn step entry (params (value dt f32) (state s Game) (columns p (X f32 mut) (RowOfSlot i32 own))) (returns)) (struct Game (N i32))";
    let module = crate::fusion::read::read(&crate::fusion::text::parse(source).unwrap()).unwrap();
    let got = emit(
        &module,
        &Options {
            vectors: true,
            exports: HashMap::new(),
            door: None,
            passes: crate::fusion::passes::Passes::ALL,
        },
    )
    .unwrap();
    assert_eq!(
        got.entries,
        vec![(
            "step".to_owned(),
            vec![
                "value f32",
                "state",
                "column p x f32",
                "column p rowofslot i32",
                "length p rowofslot",
                "rows p"
            ]
            .into_iter()
            .map(str::to_owned)
            .collect()
        )]
    );
}

/// A site's number is made from what it says: the same for the same call and texts
/// whatever was numbered before, and so the same in any script. Two calls that say
/// different things may share one (the host holds each call's bytes to what it kept), but
/// two `World.Set`s never do: the module writes a set down with its number's field key.
#[test]
fn a_site_s_number_is_what_it_says_and_two_sets_never_share_one() {
    let said = |op: u32, text: &str| {
        let mut said = op.to_le_bytes().to_vec();
        said.extend_from_slice(&(text.encode_utf16().count() as u32).to_le_bytes());
        said.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        said
    };
    let mut alone = heap::Data::default();
    let find = alone.site(said(5, "board"));
    let mut after = heap::Data::default();
    for at in 0..40 {
        after.site(said(5, &format!("other{at}")));
    }
    assert_eq!(after.site(said(5, "board")), find, "the same number whatever came before");
    assert!((1..heap::SITES).contains(&find));
    // Two texts whose numbers are one (found by trying): calls share it, sets do not.
    let mut seen = std::collections::HashMap::new();
    let (a, b) = (0..)
        .map(|at| format!("t{at}"))
        .find_map(|text| {
            let number = heap::Data::default().site(said(5, &text));
            seen.insert(number, text.clone()).map(|other| (other, text))
        })
        .unwrap();
    let mut calls = heap::Data::default();
    assert_eq!(calls.site(said(5, &a)), calls.site(said(5, &b)));
    let mut sets = heap::Data::default();
    let (first, second) = (sets.site(said(4, &a)), sets.site(said(4, &b)));
    let alone = heap::Data::default().site(said(4, &a));
    assert_eq!(first, alone, "the first set has the number its texts make");
    assert_ne!(first, second, "the second set takes the next free number");
    assert_eq!(sets.site(said(4, &b)), second, "and keeps it");
}

/// A `World.Set` with its names written in the code is written down by the module's setter
/// for a number and for a text the step made, and asked of the engine for a text written in
/// the code: two calls of the setter, which comes after the module's own function and the
/// engine's two imports.
#[test]
fn numbers_and_made_texts_are_written_down_and_written_texts_asked() {
    let one = "(f64 0x3ff0000000000000)";
    let numbers = format!("((0 {one}) (1 {one}) (2 KIND) (3 {one}) (13 {one}))");
    let set = |kind: &str, text: &str| {
        let numbers = numbers.replace("KIND", kind);
        format!("(do 1 (engine 4 1 {numbers} ((text 0054) (text 0074) {text})))")
    };
    let source = format!(
        "(fn hud (params (value said str)) (returns) {} {} {})",
        set("(f64 0x0000000000000000)", "(text)"),
        set("(f64 0x4000000000000000)", "(local said)"),
        set("(f64 0x4000000000000000)", "(text 0041)"),
    );
    let module = crate::fusion::read::read(&crate::fusion::text::parse(&source).unwrap()).unwrap();
    let options = Options {
        vectors: true,
        exports: HashMap::from([("hud".to_owned(), "hud".to_owned())]),
        door: None,
        passes: crate::fusion::passes::Passes::ALL,
    };
    let got = emit(&module, &options).unwrap();
    let setter = [0x10, 1 + super::engine::IMPORTS as u8];
    let calls = got.bytes.windows(2).filter(|two| *two == setter).count();
    assert_eq!(calls, 2, "the setter is called for the number and the made text");
}
