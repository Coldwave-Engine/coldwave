//! Arrays and lists four rows at a time (`rows.cs`; docs/fusion-native.md, "Four rows at
//! a time"): every method under .NET and as Fusion's module in node gives the same number,
//! and stops on the line .NET throws on, which .NET's side says itself (`RunRows.cs`).
//! The module is made with every pass, with none, and with each left out, `wide` among
//! them, so each loop is held four rows at a time and one. And each loop goes the way
//! `rows.cs` says on its line: `// four`, or `// one: ` and what is in the way.
//! `rows.ir` is held to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn arrays_and_lists_four_rows_at_a_time_give_what_dotnet_gives_and_stop_on_its_lines() {
    use super::{has_node, here, run, walk};
    use crate::fusion::game::{island_emitted, Collecting};
    use crate::fusion::passes::Passes;
    use std::process::Command;
    let Some((out, walked)) = walk("rows-walk") else { return };
    let (finished, said) = walked("rows.cs", &out.join("rows.ir"), &["--auto"]);
    let verdicts: Vec<&str> = said.lines().filter(|line| line.starts_with("rows.cs\t")).collect();
    assert!(finished && verdicts.iter().all(|line| line.contains("\tcompiled")), "{said}");
    assert_eq!(
        std::fs::read_to_string(out.join("rows.ir")).unwrap(),
        include_str!("rows.ir"),
        "rows.ir is stale; inspect the walk's changes before updating it"
    );
    let (finished, dotnet) = walked("rows.cs+RunRows.cs", &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("rows_")).collect();
    let stops = dotnet.iter().filter(|line| line.contains(" stop ")).count();
    assert_eq!((dotnet.len(), stops), ROWS, "{dotnet:?}");
    // Every stop is on a line `rows.cs` marks as one: .NET threw where it was meant to.
    let source: Vec<&str> = include_str!("rows.cs").lines().collect();
    for line in dotnet.iter().filter_map(|line| line.split_once(" stop ")) {
        let at: usize = line.1.parse().unwrap();
        assert!(source[at - 1].contains("// stop: "), "{line:?}");
    }
    let mut alone: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    alone.dedup();
    // Each loop goes as its line says, wherever it was folded into.
    let emitted = island_emitted(include_str!("rows.ir"), &alone, Collecting::Half, Passes::ALL).unwrap();
    let mut marked = 0;
    for (at, line) in source.iter().enumerate() {
        let Some((_, says)) = line.split_once(") // ").filter(|_| line.contains("for (int i")) else {
            continue;
        };
        let found: Vec<_> = emitted.loops.iter().filter(|(_, line, _)| *line as usize == at + 1).collect();
        assert!(!found.is_empty(), "no loop is said of line {}: {line}", at + 1);
        for (function, _, why) in found {
            match (says.strip_prefix("one: "), why) {
                (None, None) => assert_eq!(says, "four"),
                (Some(wanted), Some(why)) => assert!(why.contains(wanted), "{function}: {why}"),
                (_, why) => {
                    panic!("line {} in {function}: `{says}` is written, the emitter says {why:?}", at + 1)
                }
            }
        }
        marked += 1;
    }
    assert_eq!(marked, 13, "the loops `rows.cs` marks");
    if !has_node() {
        return;
    }
    for (label, passes) in Passes::each() {
        let module = island_emitted(include_str!("rows.ir"), &alone, Collecting::Half, passes).unwrap();
        assert!(passes.wide || module.widened == 0, "with the passes `{label}`");
        let path = out.join(format!("{label}.wasm"));
        std::fs::write(&path, module.bytes).unwrap();
        let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
        // With a statics area: the module has a static field's array.
        let node = run(Command::new("node").arg(here().join("statics.mjs")).arg(&path).args(calls));
        let node: Vec<&str> = node.lines().collect();
        assert_eq!(node, dotnet, "with the passes `{label}`");
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// How many calls `RunRows.cs` makes, and in how many .NET throws.
#[cfg(feature = "dotnet")]
const ROWS: (usize, usize) = (260, 93);
