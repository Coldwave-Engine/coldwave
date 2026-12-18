use crate::{code, emit};

fn expression(params: &str, returns: &str, expr: &str) -> Vec<u8> {
    code(&format!("(fn f entry (params {params}) (returns {returns}) (return 12 {expr}))"), false)
}

#[test]
fn every_scalar_binary_opcode() {
    let integers = [
        ("add", 0x6a),
        ("sub", 0x6b),
        ("mul", 0x6c),
        ("and", 0x71),
        ("or", 0x72),
        ("xor", 0x73),
        ("shl", 0x74),
        ("shru", 0x76),
        ("eq", 0x46),
        ("ne", 0x47),
    ];
    for ty in ["i32", "u32"] {
        let mut cases = integers.to_vec();
        cases.extend(if ty == "i32" {
            [("shr", 0x75), ("lt", 0x48), ("gt", 0x4a), ("le", 0x4c), ("ge", 0x4e)]
        } else {
            [("shr", 0x76), ("lt", 0x49), ("gt", 0x4b), ("le", 0x4d), ("ge", 0x4f)]
        });
        for (op, byte) in cases {
            let got = expression(
                &format!("(value a {ty}) (value b {ty})"),
                ty,
                &format!("(bin {op} {ty} (local a) (local b))"),
            );
            assert_eq!(got, [0x20, 0, 0x20, 1, byte, 0x0f, 0], "{ty} {op}");
        }
    }
    for (ty, cases) in [
        (
            "f32",
            [
                ("eq", 0x5b),
                ("ne", 0x5c),
                ("lt", 0x5d),
                ("gt", 0x5e),
                ("le", 0x5f),
                ("ge", 0x60),
                ("add", 0x92),
                ("sub", 0x93),
                ("mul", 0x94),
                ("div", 0x95),
            ],
        ),
        (
            "f64",
            [
                ("eq", 0x61),
                ("ne", 0x62),
                ("lt", 0x63),
                ("gt", 0x64),
                ("le", 0x65),
                ("ge", 0x66),
                ("add", 0xa0),
                ("sub", 0xa1),
                ("mul", 0xa2),
                ("div", 0xa3),
            ],
        ),
    ] {
        for (op, byte) in cases {
            let result = if ["eq", "ne", "lt", "gt", "le", "ge"].contains(&op) { "bool" } else { ty };
            assert_eq!(
                expression(
                    &format!("(value a {ty}) (value b {ty})"),
                    result,
                    &format!("(bin {op} {ty} (local a) (local b))")
                ),
                [0x20, 0, 0x20, 1, byte, 0x0f, 0],
                "{ty} {op}"
            );
        }
    }
    for (op, byte) in [("and", 0x71), ("or", 0x72), ("xor", 0x73), ("eq", 0x46), ("ne", 0x47)] {
        assert_eq!(
            expression(
                "(value a bool) (value b bool)",
                "bool",
                &format!("(bin {op} bool (local a) (local b))")
            ),
            [0x20, 0, 0x20, 1, byte, 0x0f, 0]
        );
    }
}

#[test]
fn constants_unary_operations_and_conversions() {
    for (ty, value, mut expected) in [
        ("i32", "-1", vec![0x41, 0x7f]),
        ("u32", "4294967295", vec![0x41, 0x7f]),
        ("bool", "1", vec![0x41, 1]),
        ("f32", "0x80000000", vec![0x43, 0, 0, 0, 0x80]),
        ("f64", "0x8000000000000000", vec![0x44, 0, 0, 0, 0, 0, 0, 0, 0x80]),
    ] {
        expected.extend([0x0f, 0]);
        assert_eq!(expression("", ty, &format!("({ty} {value})")), expected);
    }
    for (ty, op, mut expected) in [
        ("i32", "neg", vec![0x41, 0, 0x20, 0, 0x6b]),
        ("u32", "neg", vec![0x41, 0, 0x20, 0, 0x6b]),
        ("i32", "bitnot", vec![0x20, 0, 0x41, 0x7f, 0x73]),
        ("bool", "not", vec![0x20, 0, 0x45]),
        ("f32", "neg", vec![0x20, 0, 0x8c]),
        ("f32", "abs", vec![0x20, 0, 0x8b]),
        ("f32", "sqrt", vec![0x20, 0, 0x91]),
        ("f64", "neg", vec![0x20, 0, 0x9a]),
        ("f64", "abs", vec![0x20, 0, 0x99]),
        ("f64", "sqrt", vec![0x20, 0, 0x9f]),
    ] {
        expected.extend([0x0f, 0]);
        assert_eq!(expression(&format!("(value a {ty})"), ty, &format!("({op} {ty} (local a))")), expected);
    }
    for (from, to, opcode) in [
        ("i32", "u32", vec![]),
        ("u32", "i32", vec![]),
        ("i32", "i32", vec![]),
        ("u32", "u32", vec![]),
        ("f32", "f32", vec![]),
        ("f64", "f64", vec![]),
        ("bool", "bool", vec![]),
        ("i32", "f32", vec![0xb2]),
        ("u32", "f32", vec![0xb3]),
        ("i32", "f64", vec![0xb7]),
        ("u32", "f64", vec![0xb8]),
        ("f32", "f64", vec![0xbb]),
        ("f64", "f32", vec![0xb6]),
        ("f32", "i32", vec![0xfc, 0]),
        ("f32", "u32", vec![0xfc, 1]),
        ("f64", "i32", vec![0xfc, 2]),
        ("f64", "u32", vec![0xfc, 3]),
    ] {
        let mut expected = vec![0x20, 0];
        expected.extend(opcode);
        expected.extend([0x0f, 0]);
        assert_eq!(
            expression(&format!("(value a {from})"), to, &format!("(conv {from} {to} (local a))")),
            expected
        );
    }
    for (from, to, opcode) in [("f32", "u32", vec![0xbc]), ("u32", "f32", vec![0xbe]), ("i32", "u32", vec![])]
    {
        let mut expected = vec![0x20, 0];
        expected.extend(opcode);
        expected.extend([0x0f, 0]);
        assert_eq!(
            expression(&format!("(value a {from})"), to, &format!("(bits {from} {to} (local a))")),
            expected
        );
    }
}

#[test]
fn picks_and_short_circuit_expressions() {
    assert_eq!(
        expression("(value a bool)", "i32", "(if i32 (local a) (i32 3) (i32 4))"),
        [0x41, 3, 0x41, 4, 0x20, 0, 0x1b, 0x0f, 0]
    );
    for (op, byte) in [("andalso", 0x71), ("orelse", 0x72)] {
        assert_eq!(
            expression("(value a bool) (value b bool)", "bool", &format!("({op} (local a) (local b))")),
            [0x20, 0, 0x20, 1, byte, 0x0f, 0]
        );
    }
    // A column access may trap, so it must remain behind the branch.
    let column = "(at p X (i32 0))";
    let got =
        expression("(value a bool) (columns p (X bool))", "bool", &format!("(andalso (local a) {column})"));
    assert_eq!(
        got,
        [
            0x20, 0, 0x04, 0x7f, 0x41, 0, 0x22, 3, 0x20, 2, 0x4f, 0x04, 0x40, 0x41, 12, 0x24, 0, 0, 0x0b,
            0x20, 1, 0x20, 3, 0x6a, 0x2d, 0, 0, 0x05, 0x41, 0, 0x0b, 0x0f, 0
        ]
    );
}

#[test]
fn a_call_passes_its_value_and_returns_the_result() {
    assert_eq!(
        code(
            "(fn go entry (params (value x i32)) (returns i32) (return 1 (call f (local x))))
             (fn f (params (value x i32)) (returns i32) (return 2 (local x)))",
            false,
        ),
        // Calls evaluate arguments into temporaries before handing any columns on:
        // get parameter 0, set/get temporary 1, call function 1, return.
        [0x20, 0, 0x21, 1, 0x20, 1, 0x10, 1, 0x0f, 0]
    );
}

#[test]
fn expression_refusals_name_the_method_and_statement() {
    for (expr, sentence) in [
        ("(local absent)", "nothing is called `absent` here"),
        ("(field (i32 1) x)", "`x` is asked of what is not a struct"),
        ("(kept absent x)", "`absent` is not what the script keeps"),
        ("(rows absent)", "`absent` is not a part's columns"),
        ("(call absent)", "no function is called `absent`"),
        ("(new Absent)", "no struct is called `Absent`"),
        ("(conv bool f32 (bool 1))", "a Bool cannot become a F32"),
        ("(bits f64 i32 (f64 0))", "the bits of a F64 are not a I32"),
        ("(sqrt i32 (i32 0))", "Sqrt of a I32 is not a thing"),
        ("(bin and f32 (f32 1) (f32 2))", "And on a F32 is not a thing"),
        ("(len p X)", "`X` of `p` is as long as its rows"),
        ("(at p Y (i32 0))", "`p` was not given its column `Y`"),
        ("(new S)", "`new S` leaves `x` out"),
        ("(field (new S (x (i32 1))) y)", "`S` has no field `y`"),
        ("(call f)", "`f` takes 1 things and is given 0"),
        ("(call f (ref x))", "`f` is given the wrong kind of thing"),
        ("(call f (call nothing))", "`f` is given nothing"),
    ] {
        let source=format!("(struct S (x i32)) (fn go entry (params (columns p (X f32))) (returns) (do 17 {expr})) (fn f (params (value a i32)) (returns)) (fn nothing (params) (returns))");
        assert_eq!(emit(&source, false, None).err().unwrap(), format!("go, line 17: {sentence}"));
    }
}
