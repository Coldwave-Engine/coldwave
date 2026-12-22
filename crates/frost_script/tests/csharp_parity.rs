//! The table that says what a C# script calls for each of Luau's calls (`parity.tsv`: a
//! Luau call, a tab, its C# form or the reason it has none; every call's reference entry
//! prints its row, and `frost reference csharp.calls` the whole table), held to both sides: Luau's calls as a running script finds them, and C#'s as the
//! engine's library for C# (`dotnet/lib/`) declares them. Needs no .NET: it reads text.

use std::collections::BTreeSet;

use frost_core::{Data, DataKey, InputFrame, InputMap, World};
use frost_script::ScriptHost;

const TABLE: &str = include_str!("../parity.tsv");

/// Luau's own globals, which are no call of the engine's.
const LUAUS: [&str; 24] = [
    "_G",
    "_VERSION",
    "assert",
    "error",
    "getfenv",
    "getmetatable",
    "ipairs",
    "newproxy",
    "next",
    "pairs",
    "pcall",
    "rawequal",
    "rawget",
    "rawlen",
    "rawset",
    "select",
    "setfenv",
    "setmetatable",
    "tonumber",
    "tostring",
    "type",
    "typeof",
    "unpack",
    "xpcall",
];
/// Luau's own libraries, of which only what the engine added to them is its.
const LIBRARIES: [&str; 9] =
    ["bit32", "buffer", "coroutine", "math", "string", "table", "utf8", "vector", "_G"];
/// What the engine adds to those, or puts in place of Luau's own.
const ADDED: [&str; 3] = ["bit32.mul", "math.random", "math.roundeven"];
/// What a script defines, which the engine calls or keeps.
const DEFINED: [&str; 4] = ["step", "state", "on_scene", "on_restore"];

/// Every call of the engine's a Luau script can make, as a running script lists them.
fn luau() -> BTreeSet<String> {
    let lister = r#"
function step(dt)
    local names = {}
    for name, value in pairs(_G) do
        if type(value) == "table" and getmetatable(value) == nil then
            for member in pairs(value) do table.insert(names, name .. "." .. tostring(member)) end
        else
            table.insert(names, name)
        end
    end
    state.names = table.concat(names, " ")
end
"#;
    let mut world = World::new();
    let mut host = ScriptHost::new();
    host.load("lister.luau", lister).unwrap();
    host.keep(&mut world).unwrap();
    let map = InputMap::new();
    host.step(&mut world, &InputFrame::new(1, &map), &map, 0.5).unwrap();
    let Some(Data::Table(kept)) = world.state("lister.luau") else { panic!("nothing listed") };
    let Some((_, Data::Text(names))) = kept.iter().find(|(key, _)| *key == DataKey::Text("names".to_owned()))
    else {
        panic!("{kept:?}")
    };
    let mut calls: BTreeSet<String> = names
        .split(' ')
        .filter(|name| !LUAUS.contains(name) && name.split('.').count() <= 2)
        .filter(|name| match name.split_once('.') {
            Some((library, _)) => !LIBRARIES.contains(&library) || ADDED.contains(name),
            None => !LIBRARIES.contains(name),
        })
        .map(str::to_owned)
        .collect();
    calls.extend(DEFINED.iter().map(|name| (*name).to_owned()));
    calls
}

/// The table's rows: Luau's call, and what the C# column names of the library (`World.Find`).
fn rows() -> Vec<(String, Vec<String>)> {
    TABLE
        .lines()
        .map(|line| {
            let (luau, csharp) = line.split_once('\t').unwrap_or_else(|| panic!("no tab in {line:?}"));
            assert!(!csharp.trim().is_empty(), "{luau} has no C# form and no reason");
            let named = csharp.split('`').skip(1).step_by(2).filter(|word| library(word)).map(str::to_owned);
            (luau.to_owned(), named.collect())
        })
        .collect()
}

/// The classes of the script API in `dotnet/lib/`.
const CLASSES: [(&str, &str); 18] = [
    ("World", include_str!("../dotnet/lib/World.cs")),
    ("Screen", include_str!("../dotnet/lib/World.cs")),
    ("Input", include_str!("../dotnet/lib/Input.cs")),
    ("Events", include_str!("../dotnet/lib/Events.cs")),
    ("Sound", include_str!("../dotnet/lib/Sound.cs")),
    ("Haptic", include_str!("../dotnet/lib/Sound.cs")),
    ("Net", include_str!("../dotnet/lib/Net.cs")),
    ("Music", include_str!("../dotnet/lib/Music.cs")),
    ("Scene", include_str!("../dotnet/lib/Scene.cs")),
    ("Frame", include_str!("../dotnet/lib/Frame.cs")),
    ("Tuning", include_str!("../dotnet/lib/Tuning.cs")),
    ("Quat", include_str!("../dotnet/lib/Quat.cs")),
    ("Ui", include_str!("../dotnet/lib/Ui.cs")),
    ("Physics", include_str!("../dotnet/lib/Physics.cs")),
    ("Save", include_str!("../dotnet/lib/Save.cs")),
    ("Data", include_str!("../dotnet/lib/Data.cs")),
    ("Nav", include_str!("../dotnet/lib/Nav.cs")),
    ("Mesh", include_str!("../dotnet/lib/Mesh.cs")),
];

fn library(word: &str) -> bool {
    word.split_once('.').is_some_and(|(class, member)| {
        CLASSES.iter().any(|(name, _)| *name == class) && member.chars().all(char::is_alphanumeric)
    })
}

/// Every public method of the script API's classes, as `Class.Method`.
fn csharp() -> BTreeSet<String> {
    let mut methods = BTreeSet::new();
    for (class, text) in CLASSES {
        let body = text.split(&format!("public static unsafe class {class}\n")).nth(1).expect(class);
        let body = body.split("\n    }\n").next().unwrap();
        for line in body.lines().map(str::trim).filter(|line| line.starts_with("public static ")) {
            // The first name with a `(` after it: a tuple the method gives has a `(` before
            // it with a space before that, and a name of its own after it.
            let words =
                line.split(|c: char| !(c.is_alphanumeric() || c == '(')).filter(|word| !word.is_empty());
            let name =
                words.filter_map(|word| word.split_once('(')).find(|(name, _)| !name.is_empty()).unwrap().0;
            methods.insert(format!("{class}.{name}"));
        }
    }
    methods
}

#[test]
fn every_call_luau_has_is_a_row_and_every_call_csharp_has_is_named() {
    let rows = rows();
    let listed: BTreeSet<String> = rows.iter().map(|(luau, _)| luau.clone()).collect();
    let luau = luau();
    assert_eq!(listed.len(), rows.len(), "a row twice");
    let missing: Vec<&String> = luau.difference(&listed).collect();
    let stale: Vec<&String> = listed.difference(&luau).collect();
    assert!(missing.is_empty(), "Luau has calls parity.tsv has no row for: {missing:?}");
    assert!(stale.is_empty(), "parity.tsv has rows for calls Luau has not: {stale:?}");

    let named: BTreeSet<String> = rows.iter().flat_map(|(_, csharp)| csharp.iter().cloned()).collect();
    let csharp = csharp();
    let unnamed: Vec<&String> = csharp.difference(&named).collect();
    let unknown: Vec<&String> = named.difference(&csharp).collect();
    assert!(unnamed.is_empty(), "C# has calls no row of parity.tsv names: {unnamed:?}");
    assert!(unknown.is_empty(), "parity.tsv names C# calls the library has not: {unknown:?}");
}
