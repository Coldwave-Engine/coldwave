use crate::fusion::{read, text};

#[test]
fn text_round_trips_and_brackets_name_their_line() {
    let source = "(one (two 3))\n(four)";
    let parsed = text::parse(source).unwrap();
    let printed = parsed.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n");
    assert_eq!(printed, source);
    assert_eq!(
        text::parse("; before\n(one ; after\n(two").unwrap_err(),
        "line 3: the text ends inside a list"
    );
    assert_eq!(text::parse("; comment\n)").unwrap_err(), "line 2: a `)` closes nothing");
    assert_eq!(text::parse("(x; comment\n y)").unwrap()[0].to_string(), "(x y)");
}

#[test]
fn malformed_forms_have_distinct_sentences_and_lines() {
    let cases = [
        ("word", "a list was expected, and `word` is here"),
        ("()", "an empty list where a form was expected"),
        ("(())", "a word was expected, and a list is here: ()"),
        ("(other)", "this is neither a struct nor a function: (other)"),
        ("(struct S (x))", "a struct's field is a name and a type: (x)"),
        ("(step go (x))", "what a step is lent is a parameter and a part: (x)"),
        ("(fn)", "a function has a name"),
        ("(fn go)", "`go` has no parameters or no return"),
        ("(fn go (other) (returns))", "a function's parameters start with `params`"),
        ("(fn go (params (other)) (returns))", "this is not a parameter: (other)"),
        (
            "(fn go (params (columns b (X))) (returns))",
            "a column is a name, a type and perhaps `mut` or `own`: (X)",
        ),
        ("(fn go (params (columns b (X nope))) (returns))", "`nope` is not a number's type"),
        ("(fn go (params) (wrong))", "`go`: what it returns is missing"),
        ("(fn go (params) (returns) (return))", "a statement starts with its line: (return)"),
        ("(fn go (params) (returns) (return x))", "`x` is not a number"),
        ("(fn go (params) (returns) (wrong 1))", "this is not a statement: (wrong 1)"),
        ("(fn go (params) (returns) (do 1 (nope)))", "this is not an expression: (nope)"),
        ("(fn go (params) (returns) (do 1 (f32 nope)))", "`nope` is not a constant of this type"),
        ("(fn go (params) (returns) (do 1 (i32 0xzz)))", "`0xzz` is not a constant of this type"),
        ("(fn go (params) (returns) (do 1 (new S (x))))", "a field of `new` is a name and a value: (x)"),
        ("(fn go (params) (returns) (do 1 (bin nope f32 (f32 0) (f32 0))))", "`nope` is not an operator"),
        (
            "(fn go (params) (returns) (loop 1 () ((bool 1) (bool 0)) ()))",
            "a loop has one condition or none: ((bool 1) (bool 0))",
        ),
        (
            "(fn go (params) (returns)) (fn go (params) (returns))",
            "two functions are named `go`; this is a fault of the engine's",
        ),
    ];
    for (source, sentence) in cases {
        let text = format!("; before\n{source}");
        let forms = text::parse(&text).unwrap();
        assert_eq!(read::read(&forms).err().unwrap(), format!("line 2: {sentence}"), "{source}");
    }
    let forms = text::parse("(fn f (params) (returns)\n (do 9\n (bad)))").unwrap();
    assert_eq!(read::read(&forms).err().unwrap(), "line 3: this is not an expression: (bad)");
}

/// A call of the engine that gives text back (`engine.text`) names the local `char[]`
/// its answer is written into: anything else there is refused by the reader, and a local
/// of another type by the emitter. A module with none is the bytes it was (`modules.txt`).
#[test]
fn a_call_that_gives_text_back_is_written_into_a_local_array_of_chars() {
    let island = |body: &str| {
        crate::fusion::island(
            &format!("(fn go (params) (returns i32) {body} (return 2 (conv f64 i32 (out 13))))"),
            &["go"],
        )
    };
    island(
        "(let 1 back char[] (newarray char (i32 8))) (do 1 (engine.text 3 0 () ((text 0041)) (local back)))",
    )
    .unwrap();
    let wrong = island("(do 1 (engine.text 3 0 () () (i32 0)))").unwrap_err();
    assert!(wrong.contains("what `engine.text` writes its answer into is a local"), "{wrong}");
    let wrong =
        island("(let 1 back i32[] (newarray i32 (i32 8))) (do 1 (engine.text 3 0 () () (local back)))")
            .unwrap_err();
    assert!(wrong.contains("what an `engine.text` call writes its answer into is not a `char[]`"), "{wrong}");
}
