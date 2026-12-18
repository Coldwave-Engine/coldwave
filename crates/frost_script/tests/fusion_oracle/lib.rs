//! .NET's library (`lib.cs`): what a list, an array, a set, a dictionary keyed by a
//! `Thing` or a tuple, a string and `System.Math` do, each the engine's own C# compiled
//! with the script (`dotnet/lib/Fused*.cs`, `src/fusion/text/Text.cs`). Every method under
//! .NET and as Fusion's module in node gives the same number and stops on the line where
//! .NET throws: one method for each thing, then the same on what a seed draws, among them
//! lists of many equal keys sorted by a key with a tag beside it, where each tag lands
//! being .NET's sort's own. `lib.ir` is held to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn the_library_gives_what_dotnet_gives_on_what_a_seed_draws_and_stops_where_it_throws() {
    use super::{has_node, here, run, walk};
    use std::process::Command;
    let Some((out, walked)) = walk("lib-walk") else { return };
    let source = here().join("lib.cs").to_string_lossy().into_owned();
    let (finished, said) = walked(&source, &out.join("lib.ir"), &["--auto"]);
    let verdicts: Vec<&str> = said.lines().filter(|line| line.contains(".cs\t")).collect();
    assert!(
        finished && !verdicts.is_empty() && verdicts.iter().all(|line| line.contains("\tcompiled")),
        "{said}"
    );
    if std::fs::read_to_string(out.join("lib.ir")).unwrap() != include_str!("lib.ir") {
        panic!(
            "lib.ir is stale; inspect the walk's changes in {} before updating it",
            out.join("lib.ir").display()
        );
    }
    let sources = format!("{source}+{}", here().join("RunLib.cs").to_string_lossy());
    let (finished, dotnet) = walked(&sources, &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("lib_")).collect();
    assert_eq!(dotnet.len(), LIB_CALLS, "{dotnet:?}");
    let mut alone: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    alone.sort_unstable();
    alone.dedup();
    let module = crate::fusion::island(include_str!("lib.ir"), &alone).unwrap();
    if !has_node() {
        return;
    }
    let path = out.join("lib.wasm");
    std::fs::write(&path, module).unwrap();
    let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
    let node = run(Command::new("node").arg(here().join("heap.mjs")).arg(&path).args(calls));
    // The lines .NET throws on, as lib.cs marks them: `// stop: NAME`, by the call's name.
    let at = |text: &str| 1 + include_str!("lib.cs").lines().position(|line| line.ends_with(text)).unwrap();
    let mut stops = 0;
    for (theirs, ours) in dotnet.iter().zip(node.lines()) {
        match theirs.strip_suffix(" stop") {
            Some(stopped) => {
                let mark = LIB_STOPS
                    .iter()
                    .find(|(call, _)| *call == stopped)
                    .unwrap_or_else(|| panic!("{stopped}"))
                    .1;
                assert_eq!(ours, format!("{stopped} stop {}", at(&format!("// stop: {mark}"))), "{theirs}");
                stops += 1;
            }
            None => assert_eq!(ours, *theirs),
        }
    }
    assert_eq!((stops, node.lines().count()), (LIB_STOPS.len(), dotnet.len()), "{node}");
    std::fs::remove_dir_all(out).unwrap();
}

/// A set of strings (`sets.cs`): `HashSet<string>` as the engine's own `FusedStrings`,
/// call by call against .NET. What is added, found and removed, a string that is null as
/// an item, the order a `foreach` goes over the items after slots were freed and taken
/// again, and the same on what 40 seeds draw; a capacity below zero, a set that is none
/// and an item added under a `foreach` stop on .NET's lines. `sets.ir` is held to the walk.
#[cfg(feature = "dotnet")]
#[test]
fn a_set_of_strings_is_gone_over_in_dotnet_s_order_and_holds_one_that_is_null() {
    use super::{here, walk};
    let Some((out, walked)) = walk("sets-walk") else { return };
    let source = here().join("sets.cs").to_string_lossy().into_owned();
    let (finished, said) = walked(&source, &out.join("sets.ir"), &[]);
    assert!(finished, "{said}");
    assert_eq!(
        std::fs::read_to_string(out.join("sets.ir")).unwrap(),
        include_str!("sets.ir"),
        "sets.ir is stale; inspect the walk's changes before updating it"
    );
    let sources = format!("{source}+{}", here().join("RunSets.cs").to_string_lossy());
    let (finished, dotnet) = walked(&sources, &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    assert_eq!(dotnet.lines().filter(|line| line.starts_with("sets_")).count(), 63, "{dotnet}");
    // Three stops, each one of .NET's own, which say nothing.
    if let Some(counted) = super::flow::held_to_dotnet(&dotnet, "sets_", include_str!("sets.ir"), &out) {
        assert_eq!(counted, (3, 0));
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// Three small things a game's loaders asked for (`small.cs`), call by call against .NET:
/// `LastIndexOf` of a `char`, `FindLastIndex` of a list (which asks from the end, as often
/// as .NET asks), and a list made of a list or of an array, which is another list of the
/// same items; and a `foreach` over two lists joined by `Concat`. A string, a list and an
/// array that are null stop on .NET's lines.
/// `small.ir` is held to the walk.
#[cfg(feature = "dotnet")]
#[test]
fn the_last_place_of_a_char_the_last_item_found_and_a_list_made_of_another_are_dotnet_s() {
    use super::{here, walk};
    let Some((out, walked)) = walk("small-walk") else { return };
    let source = here().join("small.cs").to_string_lossy().into_owned();
    let (finished, said) = walked(&source, &out.join("small.ir"), &[]);
    assert!(finished, "{said}");
    assert_eq!(
        std::fs::read_to_string(out.join("small.ir")).unwrap(),
        include_str!("small.ir"),
        "small.ir is stale; inspect the walk's changes before updating it"
    );
    let sources = format!("{source}+{}", here().join("RunSmall.cs").to_string_lossy());
    let (finished, dotnet) = walked(&sources, &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    assert_eq!(dotnet.lines().filter(|line| line.starts_with("small_")).count(), 47, "{dotnet}");
    // Ten stops, each one of .NET's own, which say nothing.
    if let Some(counted) = super::flow::held_to_dotnet(&dotnet, "small_", include_str!("small.ir"), &out) {
        assert_eq!(counted, (10, 0));
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// How many calls `RunLib.cs` makes; and each call .NET throws in, with the mark of its
/// line in `lib.cs`.
#[cfg(feature = "dotnet")]
const LIB_CALLS: usize = 429;
#[cfg(feature = "dotnet")]
const LIB_STOPS: [(&str, &str); 37] = [
    ("lib_stops,0", "insert past"),
    ("lib_stops,1", "insert before"),
    ("lib_stops,3", "range past"),
    ("lib_stops,4", "range before"),
    ("lib_stops,5", "sort none"),
    ("lib_stops,6", "reverse none"),
    ("lib_stops,7", "add none"),
    ("lib_stops,8", "array of none"),
    ("lib_stops,9", "sort nothing"),
    ("lib_stops,10", "reverse nothing"),
    ("lib_stops,11", "fill nothing"),
    ("lib_stops,12", "fill past"),
    ("lib_stops,13", "sort past"),
    ("lib_stops,14", "clamp"),
    ("lib_stops,15", "clamp real"),
    ("lib_stops,16", "sign"),
    ("lib_stops,17", "sign single"),
    ("lib_stops,18", "set size"),
    ("lib_stops,19", "find in none"),
    ("lib_stops,20", "remove from none"),
    ("lib_stops,21", "sort none by"),
    ("lib_stops,23", "search none"),
    ("lib_changing,0", "sorted under"),
    ("lib_changing,1", "reversed under"),
    ("lib_changing,3", "removed under"),
    ("lib_changing,5", "emptied under"),
    ("lib_changing,6", "inserted under"),
    ("lib_changing,7", "sorted by under"),
    ("lib_changing,9", "added under"),
    ("lib_changing,11", "one sorted under"),
    ("lib_wordless,0", "trim none"),
    ("lib_wordless,1", "upper none"),
    ("lib_wordless,2", "split none"),
    ("lib_wordless,3", "replace nothing"),
    ("lib_wordless,4", "replace none"),
    ("lib_wordless,5", "replace in none"),
    ("lib_wordless,6", "join nothing"),
];

/// Every code point's two cases under the invariant culture, and whether `Trim` takes it
/// for white space: Fusion's tables (`src/fusion/text/Text.cs`) against the .NET this runs
/// on, all 65,536 code units and every pair of surrogates. With invariant globalization,
/// as `walk.sh` starts it, .NET takes its cases from its own table, so only another .NET
/// may know letters the tables do not; the gate holds four alphabets (`RunLib.cs`) and
/// this one, which is slow, is run by hand, `cargo test -p frost_script --features dotnet --test fusion --
/// --ignored casing`, and when it fails `Casing.cs` prints the tables anew.
#[cfg(feature = "dotnet")]
#[test]
#[ignore = "by hand: it holds Fusion's casing to this .NET's own table, every code point"]
fn casing_is_dotnet_s_for_every_code_point() {
    use super::{has_node, here, run, walk};
    use std::process::Command;
    let Some((out, _)) = walk("lib-casing") else { return };
    let calls: Vec<String> = (0..128)
        .map(|at| format!("lib_cases,{},{}", at * 512, at * 512 + 512))
        .chain((0xD800..0xDC00).map(|high| format!("lib_pairs,{high}")))
        .collect();
    let sources = format!("{}+{}", here().join("lib.cs").display(), here().join("RunLib.cs").display());
    let ran = Command::new("dotnet")
        .arg(out.join("Walk.dll"))
        .arg(std::fs::read_to_string(out.join("compiler.txt")).unwrap().trim())
        .arg(out.join("references.rsp"))
        .arg(out.join("Coldwave.Generator.dll"))
        .arg(here().join("schema.txt"))
        .arg(&sources)
        .arg(out.join("run.ir"))
        .args(["--run", "--auto"])
        .env("FROST_LIB_CALLS", calls.join(" "))
        .output()
        .unwrap();
    let dotnet = String::from_utf8_lossy(&ran.stdout).into_owned();
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("lib_")).collect();
    assert_eq!(dotnet.len(), calls.len(), "{}", String::from_utf8_lossy(&ran.stderr));
    if !has_node() {
        return;
    }
    let module = crate::fusion::island(include_str!("lib.ir"), &["lib_cases", "lib_pairs"]).unwrap();
    let path = out.join("casing.wasm");
    std::fs::write(&path, module).unwrap();
    let node = run(Command::new("node").arg(here().join("heap.mjs")).arg(&path).args(&calls));
    for (ours, theirs) in node.lines().zip(&dotnet) {
        assert_eq!(ours, *theirs, "the tables of Text.cs are not this .NET's: Casing.cs prints them anew");
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// A game whose step sorts has .NET's sort in its module, and says so for the list of what
/// an exported game is made with; one that does not, does not.
#[test]
fn a_game_that_sorts_carries_dotnet_s_sort_and_says_so() {
    let step = "(fn step entry (params (value dt f32) (columns b (X f32 mut))) (returns) (set 9 (at b X (i32 0)) (conv i32 f32 (call lib_stops (i32 2))))) (step step (b Body))";
    let sorting = format!("{}{step}", include_str!("lib.ir"));
    let game = crate::fusion::game("Body X:f32", &[("a.cs", &sorting)]).unwrap();
    assert!(game.sorts && game.descriptions[0].contains("arena"), "{}", game.descriptions[0]);
    let plain = "(fn step entry (params (value dt f32) (columns b (X f32 mut))) (returns) (set 2 (at b X (i32 0)) (local dt))) (step step (b Body))";
    assert!(!crate::fusion::game("Body X:f32", &[("a.cs", plain)]).unwrap().sorts);
}
