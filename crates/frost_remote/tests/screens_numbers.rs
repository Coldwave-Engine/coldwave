//! Numbers and text (the guide's "Numbers and text") as JavaScript makes them, which is
//! what a screen written in TSX promises: `String(n)`, `n.toFixed(d)`, `Math.round(n)`,
//! `Number(s)`, `parseFloat(s)` and `parseInt(s, radix?)`, each shown by a screen run by the
//! engine, held to what node answered for the same input (`screens_numbers/table.tsv`, made
//! by `screens_numbers/make.mjs`, which says how: hand-picked cases and a fixed random
//! sequence). Where the engine's documented rule is not JavaScript's (a
//! text that is no number reads as 0, never NaN) the row is the rule, counted apart. Run by
//! hand in a release build:
//!
//! ```text
//! cargo test --release -p frost_remote --test screens_numbers -- --ignored --nocapture
//! ```

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{fixtures, send};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// One row of the table: what is asked, of what, and what JavaScript answered.
struct Row {
    kind: String,
    input: String,
    arg: String,
    js: String,
}

fn table() -> Vec<Row> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/screens_numbers/table.tsv");
    let text = fs::read_to_string(path).expect("the table");
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| {
            let cells: Vec<&str> = line.split('\t').collect();
            assert_eq!(cells.len(), 4, "{line}");
            Row { kind: cells[0].into(), input: cells[1].into(), arg: cells[2].into(), js: cells[3].into() }
        })
        .collect()
}

/// A double written as a literal TypeScript reads to the same bits.
fn literal(n: f64) -> String {
    format!("{n:e}")
}

fn game(folder: &str, spans: &str, konsts: &str) -> PathBuf {
    let from = fixtures().join("../ui2");
    let to = Path::new(env!("CARGO_TARGET_TMPDIR")).join(folder);
    let _ = fs::remove_dir_all(&to);
    for dir in ["", "ui", "fonts"] {
        fs::create_dir_all(to.join(dir)).unwrap();
        for entry in fs::read_dir(from.join(dir)).unwrap().flatten() {
            if entry.path().is_file() {
                fs::copy(entry.path(), to.join(dir).join(entry.file_name())).unwrap();
            }
        }
    }
    let menu = fs::read_to_string(to.join("ui/menu.tsx")).unwrap();
    let anchor = "        <h1 className=\"font-title text-accent\">Ice Run</h1>\n";
    assert!(menu.contains(anchor));
    let first = menu.find("export default").unwrap();
    let menu = format!("{}{konsts}\n{}", &menu[..first], &menu[first..])
        .replace(anchor, &format!("{anchor}{spans}"));
    fs::write(to.join("ui/menu.tsx"), menu).unwrap();
    let project =
        fs::read_to_string(to.join("game.toml")).unwrap().replace("recording = \"walk.toml\"\n", "");
    fs::write(to.join("game.toml"), project).unwrap();
    to.join("game.toml")
}

fn texts(game: &Path, count: usize) -> Vec<String> {
    let mut server = Server::new(Session::load(game).unwrap(), Dialect::Protocol, Trust::Trusted);
    let step = json!({"jsonrpc": "2.0", "id": 1, "method": "game.step", "params": {"steps": 2}});
    let reply = send(&mut server, &step.to_string());
    assert!(reply["error"].is_null(), "{reply}");
    (0..count)
        .map(|i| {
            let get = json!({"jsonrpc": "2.0", "id": 1, "method": "world.get", "params": {"entity": format!("menu-n{i}")}});
            let reply: Value = send(&mut server, &get.to_string());
            reply["result"]["components"]["Text"]["text"].as_str().unwrap_or("?").to_owned()
        })
        .collect()
}

/// The TSX that shows a row, its number or text the `at`th of the round's lists.
fn expr(row: &Row, at: usize) -> String {
    let negative = row.input.starts_with('-');
    let n = if negative { format!("(-N[{at}])") } else { format!("N[{at}]") };
    match (row.kind.as_str(), row.arg.as_str()) {
        ("string", _) => format!("String({n})"),
        ("fixed", d) => format!("{n}.toFixed({d})"),
        ("round", _) => format!("String(Math.round({n}))"),
        ("number", _) => format!("String(Number(W[{at}]))"),
        ("float", _) => format!("String(parseFloat(W[{at}]))"),
        ("int", "-") => format!("String(parseInt(W[{at}]))"),
        ("int", r) => format!("String(parseInt(W[{at}], {r}))"),
        (other, _) => panic!("no kind {other}"),
    }
}

/// `toUpperCase` and `toLowerCase` map past ASCII as JavaScript does (the root locale, as
/// node answered): one letter to two, a dotless and a dotted i, and a sigma at a word's end.
#[test]
fn case_is_what_javascript_makes_it() {
    let cases = [
        ("stra\u{df}e", "toUpperCase", "STRASSE"),
        ("\u{131}", "toUpperCase", "I"),
        ("\u{fb01}", "toUpperCase", "FI"),
        ("\u{149}", "toUpperCase", "\u{2bc}N"),
        ("\u{130}", "toLowerCase", "i\u{307}"),
        ("\u{39f}\u{394}\u{39f}\u{3a3}", "toLowerCase", "\u{3bf}\u{3b4}\u{3bf}\u{3c2}"),
        ("\u{3a3}", "toLowerCase", "\u{3c3}"),
        ("\u{391}\u{3a3} \u{392}\u{3a3}", "toLowerCase", "\u{3b1}\u{3c2} \u{3b2}\u{3c2}"),
    ];
    // From a `const` list, so the call is the engine's as the game runs.
    let words: Vec<String> = cases.iter().map(|(word, ..)| format!("\"{word}\"")).collect();
    let konsts = format!("const W = [{}];\n", words.join(", "));
    let spans: String = cases
        .iter()
        .enumerate()
        .map(|(i, (_, how, _))| {
            format!("        <span id=\"n{i}\" className=\"text-paper\">{{W[{i}].{how}()}}</span>\n")
        })
        .collect();
    let shown = texts(&game("ui2speed_case", &spans, &konsts), cases.len());
    for ((word, how, js), engine) in cases.iter().zip(&shown) {
        assert_eq!(engine, js, "{word:?}.{how}()");
    }
}

#[test]
#[ignore = "a property test, run by hand in a release build"]
fn numbers_and_text_are_what_javascript_makes_them() {
    let rows = table();
    let (mut asked, mut rule, mut differ) = (0, 0, Vec::new());
    for (round, rows) in rows.chunks(480).enumerate() {
        // The values come from `const` lists, so no call is worked out before the game runs;
        // a negative number is made by a minus (a top `const` is written with literals).
        let numbers: Vec<String> = rows
            .iter()
            .map(|row| match row.kind.as_str() {
                "string" | "fixed" | "round" => {
                    let n: f64 = row.input.parse().expect("a number");
                    literal(n.abs())
                }
                _ => "0".into(),
            })
            .collect();
        let words: Vec<String> = rows
            .iter()
            .map(|row| match row.kind.as_str() {
                "number" | "float" | "int" => format!("\"{}\"", row.input),
                _ => "\"\"".into(),
            })
            .collect();
        let konsts = format!("const N = [{}];\nconst W = [{}];\n", numbers.join(", "), words.join(", "));
        let exprs: Vec<String> = rows.iter().enumerate().map(|(at, row)| expr(row, at)).collect();
        let spans: String = exprs
            .iter()
            .enumerate()
            .map(|(i, e)| format!("        <span id=\"n{i}\" className=\"text-paper\">{{{e}}}</span>\n"))
            .collect();
        let path = game(&format!("ui2speed_numbers_{round}"), &spans, &konsts);
        let shown = texts(&path, exprs.len());
        assert!(shown.iter().all(|t| t != "?"), "every span shows a text");
        for ((row, e), engine) in rows.iter().zip(&exprs).zip(&shown) {
            asked += 1;
            if *engine == row.js {
                continue;
            }
            // The documented rule: a text that reads as no number is 0, never NaN.
            if row.js == "NaN" && engine == "0" && matches!(row.kind.as_str(), "number" | "float" | "int") {
                rule += 1;
                continue;
            }
            differ.push(format!("{e} of {:?}: JavaScript {:?}, engine {engine:?}", row.input, row.js));
        }
    }
    println!("{asked} conversions: {rule} by the rule that no number is 0, {} differ", differ.len());
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}
