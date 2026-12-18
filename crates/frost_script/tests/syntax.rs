//! The scanner's lexer held to Luau itself: every script the engine has lexes with
//! nothing it cannot read, and its strings are the ones Luau's compiler keeps.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use frost_script::syntax::{lexed, uses, Named};

/// Every Luau script of the repository's games: fixtures, stress games, templates.
fn scripts() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = Vec::new();
    let mut folders = vec![root.join("fixtures"), root.join("stress")];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() && !name.starts_with('.') {
                folders.push(path);
            } else if name.ends_with(".luau") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The strings Luau's compiler keeps for a script: its bytecode's string table, which
/// holds every constant string and every name it looks up (globals, fields, methods).
fn compiled_strings(source: &str) -> BTreeSet<String> {
    let bytecode =
        mlua::prelude::LuaCompiler::new().compile(source).expect("a script of the engine's compiles");
    let mut at = 0;
    let mut byte = || {
        at += 1;
        bytecode[at - 1]
    };
    let version = byte();
    assert!(version > 0, "an error came back in place of bytecode");
    if version >= 4 {
        byte();
    }
    let varint = |next: &mut dyn FnMut() -> u8| {
        let (mut value, mut shift) = (0usize, 0);
        loop {
            let part = next();
            value |= usize::from(part & 0x7f) << shift;
            if part & 0x80 == 0 {
                return value;
            }
            shift += 7;
        }
    };
    let count = varint(&mut byte);
    let mut strings = BTreeSet::new();
    for _ in 0..count {
        let length = varint(&mut byte);
        let text: Vec<u8> = (0..length).map(|_| byte()).collect();
        strings.insert(String::from_utf8_lossy(&text).into_owned());
    }
    strings
}

#[test]
fn every_script_of_the_engine_lexes_to_the_strings_luau_keeps() {
    let scripts = scripts();
    assert!(scripts.len() >= 30, "found {} scripts", scripts.len());
    let mut literals_seen = 0;
    for script in scripts {
        let source = fs::read_to_string(&script).unwrap();
        let (literals, names, problems) = lexed(&source);
        assert_eq!(problems, [] as [String; 0], "{}", script.display());
        let compiled = compiled_strings(&source);
        let (literals, names): (BTreeSet<String>, BTreeSet<String>) =
            (literals.into_iter().collect(), names.into_iter().collect());
        // Every literal the lexer read is a string Luau keeps...
        let missing: Vec<&String> = literals.iter().filter(|literal| !compiled.contains(*literal)).collect();
        assert_eq!(missing, [] as [&String; 0], "literals Luau does not keep, in {}", script.display());
        // ...and every string Luau keeps is a literal or a name the lexer read. One more: a
        // string written between backticks with values in it is a call of `string.format`,
        // so Luau keeps the name `format` for a script that has one (comments apart).
        let interpolates =
            source.lines().any(|line| line.split("--").next().unwrap_or_default().contains('`'));
        let unread: Vec<&String> = compiled
            .iter()
            .filter(|string| !literals.contains(*string) && !names.contains(*string))
            .filter(|string| !(interpolates && string.as_str() == "format"))
            .collect();
        assert_eq!(unread, [] as [&String; 0], "strings the lexer did not read, in {}", script.display());
        literals_seen += literals.len();
    }
    assert!(literals_seen > 300, "{literals_seen} literals in all");
}

fn named(source: &str) -> Vec<(Named, String)> {
    uses(source).into_iter().map(|one| (one.named, one.name)).collect()
}

#[test]
fn a_call_in_a_string_or_a_comment_of_any_kind_is_not_one() {
    let source = r#"--!strict
--!native
-- get(e, "InLine", "x")
--[[ get(e, "InBlock", "x") ]]
--[==[ a block comment with ]] and ]=] inside: get(e, "InLevels", "x") ]==]
local a = [[ get(e, "InLong", "x") ]]
local b = [=[ ]] get(e, "InLevel", "x") ]=]
local c = "get(e, \"InQuotes\", \"x\")"
local d = get(e, "Real", "x")
"#;
    assert_eq!(named(source), [(Named::Part, "Real".to_owned()), (Named::Field, "x".to_owned())]);
    let (literals, _, problems) = lexed(source);
    assert_eq!(problems, [] as [String; 0]);
    assert!(
        literals.contains(&r#"get(e, "InQuotes", "x")"#.to_owned()),
        "an escaped quote is read: {literals:?}"
    );
    assert!(literals.contains(&" ]] get(e, \"InLevel\", \"x\") ".to_owned()), "{literals:?}");
}

#[test]
fn the_code_inside_an_interpolated_string_is_code_and_its_text_is_not() {
    let source = "local s = `{get(e, \"Body\", \"vx\")} of get(e, \"Text\", \"x\") and {find(\"hero\")} \\{`\nset(e, \"After\", \"y\", 1)\n";
    assert_eq!(
        named(source),
        [
            (Named::Part, "Body".to_owned()),
            (Named::Field, "vx".to_owned()),
            (Named::Thing, "hero".to_owned()),
            (Named::Part, "After".to_owned()),
            (Named::Field, "y".to_owned()),
        ]
    );
    let (literals, _, problems) = lexed(source);
    assert_eq!(problems, [] as [String; 0]);
    // Its constant, as Luau compiles it: `%*` for each expression.
    assert!(literals.iter().any(|literal| literal.starts_with("%* of get(e")), "{literals:?}");
    let compiled = compiled_strings(source);
    let format = literals.iter().find(|literal| literal.contains("%*")).unwrap();
    assert!(compiled.contains(format), "{format:?} in {compiled:?}");
}

/// The clip a script tells a thing to play, where its name is written out: by `set`, and
/// in a table given to `spawn`. A name that comes through a variable is not found.
#[test]
fn a_clip_set_or_spawned_with_its_name_written_out_is_a_use_of_the_clip() {
    let source = "local which = \"jump\"\nset(hero, \"Clip\", \"name\", \"run\")\nset(hero, \"Clip\", \"name\", which)\nset(hero, \"Clip\", \"time\", 0)\nset(hero, \"Tag\", \"name\", \"run\")\nspawn({ name = \"foe\", Clip = { name = \"idle\", speed = 2 }, Tag = { name = \"x\" } })\n";
    let clips: Vec<(String, u32, u32, &str)> = frost_script::syntax::uses(source)
        .into_iter()
        .filter(|one| one.named == frost_script::syntax::Named::Clip)
        .map(|one| (one.name, one.line, one.column, one.how))
        .collect();
    assert_eq!(clips, [("run".to_owned(), 2, 28, "set"), ("idle".to_owned(), 6, 40, "spawn")]);
}
