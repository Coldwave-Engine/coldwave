//! Text where C# names no rule (`starts.cs`, docs/fusion-native.md, "Text compared by
//! culture"): `StartsWith`, `EndsWith`, `IndexOf` and `LastIndexOf` of a string with no
//! `StringComparison`, `CompareTo`, `string.Compare`, `Sort()` of strings and a
//! `SortedSet<string>` with no comparer. C# says by a culture's rules; the engine's .NET
//! has no culture on any route (invariant globalization), so each is the code
//! units' own answer, which Fusion gives (`FusionText` in `src/fusion/text/Text.cs`).
#![cfg(feature = "dotnet")]
use super::{has_node, here, run, walk};
use std::process::Command;

/// `starts.cs` against .NET, call by call: 51 texts each against each, seven ways, as a
/// game writes them, and sorted as a list, an array and a sorted set. Every call gives
/// .NET's number, and a text that is null stops on .NET's line, after both were worked
/// out and after a `finally`; no other call stops. `starts.ir` is held to the walk byte
/// for byte.
#[test]
fn text_with_no_rule_named_is_compared_by_code_units_as_dotnet_compares_it() {
    let Some((out, walked)) = walk("starts-walk") else { return };
    let source = here().join("starts.cs").to_string_lossy().into_owned();
    let (finished, wrote) = walked(&source, &out.join("starts.ir"), &[]);
    assert!(finished, "{wrote}");
    assert_eq!(
        std::fs::read_to_string(out.join("starts.ir")).unwrap(),
        include_str!("starts.ir"),
        "starts.ir is stale; inspect the walk's changes before updating it"
    );
    let sources = format!("{source}+{}", here().join("RunStarts.cs").to_string_lossy());
    let (finished, dotnet) = walked(&sources, &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("starts_")).collect();
    assert_eq!(dotnet.len(), CALLS, "{dotnet:?}");
    let mut alone: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    alone.sort_unstable();
    alone.dedup();
    let module = crate::fusion::island(include_str!("starts.ir"), &alone).unwrap();
    if !has_node() {
        return;
    }
    let path = out.join("starts.wasm");
    std::fs::write(&path, module).unwrap();
    // In a few runs of node: a command takes only so many words.
    let mut node = String::new();
    for calls in dotnet.chunks(4000) {
        let calls = calls.iter().map(|line| line.split(' ').next().unwrap());
        node += &run(Command::new("node").arg(here().join("flow.mjs")).arg(&path).args(calls));
    }
    assert_eq!(node.lines().count(), dotnet.len(), "{node}");
    for (theirs, ours) in dotnet.iter().zip(node.lines()) {
        assert_eq!(ours, *theirs);
    }
    assert_eq!(dotnet.iter().filter(|line| line.contains(" stop ")).count(), NULLS, "{node}");
    // What a culture's rules would answer otherwise: a soft hyphen before `Pad` is a
    // character like any other, a capital is before a small letter, `e` and an accent are
    // not `é`.
    let line = |call: &str| dotnet.iter().find(|line| line.starts_with(call)).unwrap().to_string();
    assert_eq!(line("starts_began,13,0 "), "starts_began,13,0 = 0");
    assert_eq!(line("starts_found,33,35 "), "starts_found,33,35 = -1");
    assert_eq!(line("starts_last,34,3 "), "starts_last,34,3 = 4");
    assert_eq!(line("starts_compared,25,39 "), "starts_compared,25,39 = 31");
    assert_eq!(line("starts_before,37,38 "), "starts_before,37,38 = -132");
    std::fs::remove_dir_all(out).unwrap();
}

/// How many calls `RunStarts.cs` makes, and how many stop for a text that is null, under
/// .NET as in Fusion's module.
const CALLS: usize = 51 * 51 * 7 + 51 * 8 * 3 + 51 + 8 * 3 + 1;
const NULLS: usize = 5 * 101 + 51 + 1 + 3 + 2;

/// The proof (`StartsProof.cs`, compiled with the engine's own `Text.cs`): on 87 million
/// cases, three questions each, the engine's text answers as .NET does with no
/// `StringComparison` named, which is as it does with `StringComparison.Ordinal`, the
/// order's very number among them. The .NET is the oracle's, with invariant globalization
/// as the engine's has on every route.
#[test]
fn text_with_no_rule_named_is_dotnet_s_by_code_units_on_87_million_cases() {
    let Some((out, _)) = walk("starts-proof") else { return };
    let text = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/fusion/text/Text.cs");
    let sources = format!("{}+{}", text.display(), here().join("StartsProof.cs").display());
    let mut command = Command::new("dotnet");
    command
        .arg(out.join("Walk.dll"))
        .arg(std::fs::read_to_string(out.join("compiler.txt")).unwrap().trim())
        .arg(out.join("references.rsp"))
        .arg(out.join("Coldwave.Generator.dll"))
        .arg(here().join("schema.txt"))
        .arg(&sources)
        .arg(out.join("proof.ir"))
        .args(["--run", "--auto"])
        .env_remove("DOTNET_SYSTEM_GLOBALIZATION_INVARIANT");
    let printed = run(&mut command);
    let line =
        printed.lines().find(|line| line.starts_with("proof: ")).unwrap_or_else(|| panic!("{printed}"));
    let numbers: Vec<u64> = line.split(' ').filter_map(|word| word.parse().ok()).collect();
    // Cases, questions, wrong answers, named edges.
    assert_eq!(numbers, [87_482_170, 262_446_510, 0, 24], "{line}");
    std::fs::remove_dir_all(out).unwrap();
}
