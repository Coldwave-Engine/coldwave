//! The scene reader changes nothing a load makes or says. Thousands of scene texts, made
//! by a seeded generator from every form the reader takes and the edges of each (numbers
//! at the limits of each type, hex, negative zero, floats that round apart, long and
//! non-ASCII strings, empty tables, odd spacing, CRLF, keys at the edges of the sort) and
//! from forms it leaves to the parser and faults, are loaded with the reader and with the
//! general parser alone (`frost_scene::parser_only`), and the two outcomes must be the
//! same: every thing with its name, line, maker and parts, every field's value and who
//! wrote it, the checksum; or the same fault, said the same.
//!
//! The switch is one for the whole process, so this file has one test and nothing else.
//! It also holds the reader to the `toml` crate it shadows: run it after any upgrade of
//! `toml` or `toml_parser`.

use std::fmt::Write;

use frost_core::{Schema, Value, World, Writer, WriterKind};
use frost_scene::{load, parser_only, Reading};

/// A small deterministic generator (xorshift64*): no crate for it.
struct Draw(u64);

impl Draw {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn one<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[self.below(of.len())]
    }

    fn chance(&mut self, in_100: usize) -> bool {
        self.below(100) < in_100
    }
}

fn world(taken: bool) -> World {
    let mut world = World::new();
    world.track(true);
    world.writing(Writer { kind: WriterKind::Scene, a: 7, b: 0 });
    let transform = Schema::new("Transform")
        .field("x", Value::F32(0.0))
        .field("y", Value::F32(0.0))
        .field("qx", Value::F32(0.0))
        .field("qy", Value::F32(0.0))
        .field("qz", Value::F32(0.0))
        .field("qw", Value::F32(1.0));
    world.declare(transform).unwrap();
    // A preset, `look`, which sorts after the fields it gives and is written before them.
    let sprite = Schema::new("Sprite")
        .field("image", Value::Str(String::new()))
        .field("layer", Value::I32(0))
        .field("look", Value::Str(String::new()))
        .presets("look", DIM, &["dim"]);
    let sprite = world.declare(sprite).unwrap();
    world.name_values(sprite, "layer", &[("back".to_owned(), 0), ("actors".to_owned(), 3)]);
    let wide = Schema::new("Wide")
        .field("n", Value::U32(0))
        .field("d", Value::F64(0.0))
        .field("b", Value::Bool(false))
        .field("i", Value::I32(0));
    world.declare(wide).unwrap();
    // Keys at the edges of the sort: punctuation, digits, upper and lower case.
    let mut keys = Schema::new("Keys");
    for key in KEYS {
        keys = keys.field(key, Value::I32(0));
    }
    world.declare(keys).unwrap();
    // A part of more fields than the reader sorts (64): the parser reads it.
    let mut many = Schema::new("Many");
    for at in 0..70 {
        many = many.field(format!("f{at:02}"), Value::I32(0));
    }
    world.declare(many).unwrap();
    world.declare(Schema::new("Empty")).unwrap();
    world.declare(Schema::new("a-B_9")).unwrap();
    // A thing an included scene made: its name is taken.
    if taken {
        let taken = world.spawn();
        world.name(taken, "taken").unwrap();
    }
    world
}

const DIM: frost_core::Presets =
    &[("dim", &[("image", frost_core::Given::Text("dim.png")), ("layer", frost_core::Given::Whole(3))])];
const KEYS: [&str; 9] = ["-", "_", "0", "9", "A", "Z", "a", "z", "a-"];
const PARTS: [&str; 6] = ["Transform", "Sprite", "Wide", "Keys", "Empty", "a-B_9"];

/// How odd a value may be: a form the reader reads (`Read`), a form TOML takes and the
/// reader leaves to the parser (`Left`), or anything, faults among them (`Any`).
#[derive(Clone, Copy, PartialEq)]
enum Odd {
    Read,
    Left,
    Any,
}

/// The range a whole number is drawn in: of an `i32`, a `u32` or an `i64` field.
#[derive(Clone, Copy)]
enum Range {
    I32,
    U32,
    I64,
}

/// A whole number at the edges of its range, or drawn in it.
fn whole(draw: &mut Draw, range: Range, odd: Odd) -> String {
    let left = ["1_000", "0o17", "0b101", "0x_ff", "+1_0"];
    let wrong = [
        "0X1F",
        "01",
        "-0x1",
        "0x",
        "1__0",
        "+-1",
        "1979-05-27",
        "2147483648",
        "-2147483649",
        "4294967296",
        "-1",
        "9223372036854775808",
        "0xffffffffffffffff",
        "1x",
        "+",
        "-",
    ];
    match odd {
        Odd::Left => return draw.one(&left).to_owned(),
        Odd::Any => return draw.one(&wrong).to_owned(),
        Odd::Read => {}
    }
    let edges: &[&str] = match range {
        Range::I32 => {
            &["0", "-0", "+0", "1", "-1", "+7", "2147483647", "-2147483648", "0x7fffffff", "0x0", "0xaBc"]
        }
        Range::U32 => &["0", "+0", "1", "4294967295", "0xFFFFFFFF", "0x00ff", "0x80000000", "2147483648"],
        Range::I64 => &[
            "0",
            "-0",
            "16777216",
            "16777217",
            "-16777217",
            "9223372036854775807",
            "-9223372036854775808",
            "0x7FFFFFFFFFFFFFFF",
            "0x100000000",
            "4294967297",
            "33554431",
        ],
    };
    if draw.chance(50) {
        return draw.one(edges).to_owned();
    }
    let (most, signed) = match range {
        Range::I32 => (i32::MAX as u64, true),
        Range::U32 => (u32::MAX as u64, false),
        Range::I64 => (i64::MAX as u64, true),
    };
    let number = draw.next() % (most >> draw.below(63)).max(1);
    match (signed && draw.chance(30), draw.below(10)) {
        (_, 0) => format!("0x{number:x}"),
        (_, 1) => format!("0x{number:X}"),
        (true, _) => format!("-{number}"),
        (false, 2) => format!("+{number}"),
        _ => number.to_string(),
    }
}

/// A float: values that round apart in `f32` and `f64`, the limits, signs, exponents.
fn float(draw: &mut Draw, odd: Odd) -> String {
    let left = ["1_000.5", "inf", "-inf", "+inf", "nan", "-nan", "+nan", "1e1_0"];
    let wrong = [
        "1.",
        ".5",
        "1e",
        "1.e5",
        "00.5",
        "1.5.3",
        "1e5e5",
        "1979-05-27T07:32:00",
        "-.5",
        "1e+",
        "Inf",
        "0.5x",
    ];
    let edges = [
        "0.0",
        "-0.0",
        "+0.0",
        "0e0",
        "-0e0",
        "1e5",
        "1E5",
        "1e-5",
        "1e+05",
        "1.5",
        "-2.25",
        "0.1",
        "0.2",
        "0.30000000000000004",
        "3.4028235e38",
        "3.4028236e38",
        "3.402823567e38",
        "1e39",
        "-1e39",
        "1.4e-45",
        "7e-46",
        "7.1e-46",
        "1e-50",
        "4.9e-324",
        "2.4e-324",
        "1e400",
        "1.7976931348623157e308",
        "16777217.0",
        "16777216.5",
        "0.000000059604645",
        "123456789.123456789",
        "9007199254740993.0",
        "1.00000005960464477539",
        "0.1e-0",
        "5E-0001",
    ];
    match odd {
        Odd::Left => return draw.one(&left).to_owned(),
        Odd::Any => return draw.one(&wrong).to_owned(),
        Odd::Read if draw.chance(40) => return draw.one(&edges).to_owned(),
        Odd::Read => {}
    }
    let mut text =
        format!("{}{}", draw.one(&["", "-", "+"]), draw.next() % 10_u64.pow(draw.below(12) as u32));
    let exponent = draw.chance(40);
    if !exponent || draw.chance(70) {
        let digits = 1 + draw.below(20);
        let fraction: String = (0..digits).map(|_| char::from(b'0' + draw.below(10) as u8)).collect();
        write!(text, ".{fraction}").unwrap();
    }
    if exponent {
        write!(text, "{}{}{}", draw.one(&["e", "E"]), draw.one(&["", "-", "+"]), draw.below(60)).unwrap();
    }
    text
}

/// A string: plain, non-ASCII, tabs, long; strings TOML takes that the reader leaves; and
/// strings TOML refuses.
fn string(draw: &mut Draw, odd: Odd) -> String {
    let left = [
        "\"\"\"many\"\"\"",
        "'literal'",
        "\"esc\\\"aped\"",
        "\"new\\nline\"",
        "\"\\u00e9\"",
        "''",
        "\"\"\"\"\"\"",
        "\"\"\"\na\"\"\"",
    ];
    let wrong = ["\"ctl\u{1}\"", "\"del\u{7f}\"", "\"open", "\"cr\rx\"", "\"\"\"\"", "\"bad\\q\"", "'open"];
    let plain = [
        "",
        "hero.png",
        "a b",
        "tab\there",
        "é",
        "日本語",
        "😀 ok",
        "[c]",
        "x = 1",
        "#not",
        "{",
        "}",
        ",",
        "'",
        "~\u{80}\u{ff}",
        "\u{10ffff}",
        "\u{a0}",
        "a  ",
        " a",
    ];
    match odd {
        Odd::Left => draw.one(&left).to_owned(),
        Odd::Any => draw.one(&wrong).to_owned(),
        Odd::Read if draw.chance(5) => format!("\"{}\"", "long ".repeat(1 + draw.below(400))),
        Odd::Read => format!("\"{}\"", draw.one(&plain)),
    }
}

/// A value for a field: mostly what the reader reads, of the field's type.
fn value(draw: &mut Draw, part: &str, field: &str, odd: bool) -> String {
    let how = match draw.below(100) {
        0..=2 => Odd::Left,
        3..=5 if odd => Odd::Any,
        6 if odd => Odd::Left, // and of another type, below
        _ => Odd::Read,
    };
    if odd && draw.chance(2) {
        // Of another type: refused by the load.
        let other = [
            whole(draw, Range::I64, Odd::Read),
            float(draw, Odd::Read),
            string(draw, Odd::Read),
            "true".into(),
            "[1, 2]".into(),
            "{ x = 1 }".into(),
        ];
        return other[draw.below(6)].clone();
    }
    match (part, field) {
        ("Transform", "turn") => {
            let mut axes: Vec<String> = Vec::new();
            for axis in ["x", "y", "z", "w", "x"] {
                let chance = if axis == "w" || (axis == "x" && !axes.is_empty() && axes[0].starts_with('x')) {
                    if odd {
                        10
                    } else {
                        0
                    }
                } else {
                    50
                };
                if draw.chance(chance) {
                    let number =
                        if draw.chance(40) { whole(draw, Range::I64, how) } else { float(draw, how) };
                    axes.push(format!("{axis}{}={}{number}", gap(draw), gap(draw)));
                }
            }
            format!("{{{}{}{}}}", gap(draw), axes.join(", "), gap(draw))
        }
        ("Transform", _) | ("Wide", "d") => {
            if draw.chance(30) {
                whole(draw, Range::I64, how)
            } else {
                float(draw, how)
            }
        }
        ("Sprite", "layer") if draw.chance(30) => if odd {
            draw.one(&["\"back\"", "\"actors\"", "\"nope\""])
        } else {
            draw.one(&["\"back\"", "\"actors\""])
        }
        .to_owned(),
        ("Sprite", "image") => string(draw, how),
        ("Sprite", "look") => {
            draw.one(if odd { &["\"dim\"", "\"\"", "\"nope\""] } else { &["\"dim\"", "\"\""] }).to_owned()
        }
        ("Wide", "b") => if how == Odd::Any {
            draw.one(&["True", "tru", "false2", "1"])
        } else {
            draw.one(&["true", "false"])
        }
        .to_owned(),
        ("Wide", "n") => whole(draw, Range::U32, how),
        _ => whole(draw, Range::I32, how),
    }
}

fn fields_of(part: &str) -> &'static [&'static str] {
    match part {
        "Transform" => &["x", "y", "turn", "qw"],
        "Sprite" => &["image", "layer", "look"],
        "Wide" => &["n", "d", "b", "i"],
        "Keys" => &KEYS,
        _ => &[],
    }
}

/// Spaces where TOML allows them: none, a space, several, a tab.
fn gap(draw: &mut Draw) -> &'static str {
    draw.one(&["", " ", " ", " ", "  ", "\t"])
}

/// A scene's text. With `odd`, faults are mixed in, rarely enough that some texts load.
fn scene(draw: &mut Draw, odd: bool) -> String {
    let newline = if draw.chance(15) { "\r\n" } else { "\n" };
    let mut text = String::new();
    if draw.chance(10) {
        write!(text, "# a scene{newline}include = []{newline}").unwrap();
    }
    if draw.chance(5) {
        write!(text, "inline = {{ Transform = {{ x = 1 }} }}{newline}").unwrap();
    }
    let count = 1 + draw.below(12);
    let mut names: Vec<String> = (0..count).map(|at| format!("t{at:03}")).collect();
    if draw.chance(20) {
        names.reverse();
    }
    for name in names {
        let name = if odd && draw.chance(2) {
            draw.one(&["taken", "t000", "\"q r\"", "a.b", "inline"]).to_owned()
        } else {
            name
        };
        write!(text, "{}[{}{name}{}]{}", draw.one(&["", "", " "]), gap(draw), gap(draw), gap(draw)).unwrap();
        if draw.chance(10) {
            text.push_str(draw.one(&["# a note", "#", "# é", "# tab\tok", "# ]"]));
        }
        text.push_str(newline);
        let mut parts: Vec<&str> = PARTS.iter().copied().filter(|_| draw.chance(45)).collect();
        if odd && draw.chance(3) && !parts.is_empty() {
            parts.push(parts[0]);
        }
        if odd && draw.chance(2) {
            parts.push("Nope");
        }
        if draw.chance(30) {
            let at = draw.below(parts.len() + 1);
            parts.insert(at.min(parts.len()), PARTS[draw.below(PARTS.len())]);
            parts.dedup();
        }
        let mut seen = Vec::new();
        for part in parts {
            if !odd && seen.contains(&part) {
                continue;
            }
            seen.push(part);
            if draw.chance(8) {
                text.push_str(draw.one(&["", "# between", "  ", "\t# indented"]));
                text.push_str(newline);
            }
            let mut fields: Vec<&str> = fields_of(part).iter().copied().filter(|_| draw.chance(50)).collect();
            if draw.chance(20) {
                fields.reverse();
            }
            if odd && draw.chance(2) && !fields.is_empty() {
                fields.push(fields[0]);
            }
            if odd && draw.chance(2) {
                fields.push("nope");
            }
            let written: Vec<String> = fields
                .into_iter()
                .map(|field| format!("{field}{}={}{}", gap(draw), gap(draw), value(draw, part, field, odd)))
                .collect();
            let comma = format!("{},{}", gap(draw), gap(draw));
            let space = draw.one(&["", " ", " ", "\t"]);
            let inner = written.join(&comma);
            write!(
                text,
                "{}{part}{}={}{{{space}{inner}{space}}}{}",
                gap(draw),
                gap(draw),
                gap(draw),
                gap(draw)
            )
            .unwrap();
            if draw.chance(8) {
                text.push_str("# after");
            }
            text.push_str(newline);
        }
        // Forms TOML takes that the reader leaves to the parser, and faults.
        if draw.chance(if odd { 6 } else { 3 }) {
            let taken = [
                "[t000.Sprite]\nimage = \"x\"\n",
                "Empty = {\n}\n",
                "Wide = { n = 1,\n d = 2 }\n",
                "Wide = { n = 1, }\n",
                "\"Empty\" = {}\n",
                "Empty = {} # \u{1}\n",
            ];
            let refused = [
                "Wide = { n = 1 2 }\n",
                "Wide = { n = 1 }\rx\n",
                "Transform.x = 3\n",
                "Wide = { n = 1 } x\n",
                "Wide = \n",
                "= 1\n",
                "Wide = { n = 1\n",
                "[x\n",
            ];
            text.push_str(if odd && draw.chance(50) { draw.one(&refused) } else { draw.one(&taken) });
        }
        if draw.chance(10) {
            text.push_str(newline);
        }
    }
    text
}

/// What a load makes of a text: each thing with its line, slot, name, maker, parts and
/// every field's value and writers, the checksum; or the fault, said in full.
fn outcome(text: &str, reader: bool, taken: bool) -> (String, Reading) {
    parser_only(!reader);
    let mut world = world(taken);
    let result = load(&mut world, text);
    parser_only(false);
    let loaded = match result {
        Ok(loaded) => loaded,
        Err(error) => {
            return (format!("{error:?}\n{error}\nliving {}", world.living().count()), Reading::default())
        }
    };
    let mut said = format!("{:?}\nchecksum {}\n", loaded.things, world.checksum());
    let living: Vec<_> = world.living().collect();
    for entity in living {
        writeln!(said, "{entity:?} {:?} {:?}", world.name_of(entity), world.maker(entity)).unwrap();
        for component in world.components() {
            if !world.has(entity, component) {
                continue;
            }
            let schema = world.schema(component);
            for field in schema.fields() {
                let value = world.get(entity, component, &field.name).unwrap();
                let by = world.blame(entity, component, &field.name).unwrap();
                writeln!(said, "  {}.{} = {value:?} {by:?}", schema.name(), field.name).unwrap();
            }
        }
    }
    (said, loaded.read)
}

#[test]
fn the_scene_reader_reads_what_the_parser_reads() {
    what_the_reader_takes_and_leaves();
    let seed =
        std::env::var("FROST_READER_SEED").ok().and_then(|seed| seed.parse().ok()).unwrap_or(0x5eed_u64);
    let mut draw = Draw(seed);
    let (mut clean, mut faulty) = (Reading::default(), Reading::default());
    let (mut loaded, mut refused) = (0, 0);
    for case in 0..6000 {
        let odd = case % 2 == 1;
        let at = draw.0;
        let text = scene(&mut draw, odd);
        let taken = case % 4 < 2;
        let (read, how) = outcome(&text, true, taken);
        let (parsed, _) = outcome(&text, false, taken);
        assert!(
            read == parsed,
            "seed {seed} (case {case}, draw at {at}): the reader and the parser differ on\n{text}\n--- reader:\n{read}\n--- parser:\n{parsed}"
        );
        if read.starts_with('[') {
            loaded += 1;
        } else {
            refused += 1;
        }
        if odd {
            faulty += how;
        } else {
            clean += how;
        }
    }
    println!("seed {seed}: 6000 texts, {loaded} loaded and {refused} refused alike; reading of the plain half {clean:?}, of the odd half {faulty:?}");
    // Both outcomes are common, and the reader reads most runs of the plain half: what it
    // leaves are the runs with an edge it is not sure of.
    assert!(loaded > 300 && refused > 300, "{loaded} loaded, {refused} refused");
    assert!(clean.read > clean.parsed, "{clean:?}");
}

/// Which forms the reader reads itself, and which it leaves to the parser.
fn what_the_reader_takes_and_leaves() {
    let reading = |text: &str| load(&mut world(true), text).map(|loaded| loaded.read);
    let read = Reading { read: 1, ..Reading::default() };
    let parsed = Reading { parsed: 1, ..Reading::default() };
    for text in [
        "[a]\nTransform = { x = 1, y = -2.5e3 }\n",
        "[ a ] # note\r\n\r\nSprite = {image=\"é\t日\",layer=\"actors\"}  # after\r\n",
        "[a]\nEmpty = {}\nWide = { n = 0xFFFFFFFF, d = -0.0, b = true, i = -2147483648 }\n",
        "[a]\nTransform = { turn = { y = 90, x = 0.5 } }\n",
        "[a]\nKeys = { z = 1, a- = 2, - = 3, _ = 4, 0 = 5, Z = 6 }\n",
    ] {
        assert_eq!(reading(text).unwrap(), read, "{text:?}");
    }
    // The most keys of a table the reader takes, and one more, from the last to the first.
    for (keys, how) in [(64, read), (65, parsed)] {
        let fields: Vec<String> = (0..keys).rev().map(|at| format!("f{at:02} = {at}")).collect();
        let text = format!("[a]\nMany = {{ {} }}\n", fields.join(", "));
        assert_eq!(reading(&text).unwrap(), how, "{keys} keys");
        assert_eq!(outcome(&text, true, true).0, outcome(&text, false, true).0, "{keys} keys");
    }
    for text in [
        "[a]\nWide = { n = 1_000 }\n",
        "[a]\nWide = { d = inf }\n",
        "[a]\nWide = { n = 1, }\n",
        "[a]\nSprite = { image = 'x' }\n",
        "[a]\nSprite = { image = \"\\u00e9\" }\n",
        "[a]\nWide = { n = 1,\n d = 2 }\n",
        "[a]\n[a.Wide]\nn = 1\n",
        "[a]\nTransform.x = 1\n",
    ] {
        assert_eq!(reading(text).unwrap(), parsed, "{text:?}");
    }
}
