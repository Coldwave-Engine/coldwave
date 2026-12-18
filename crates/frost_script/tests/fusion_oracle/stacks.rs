//! `Stack<T>` (`stacks.cs`; docs/fusion-native.md, "The library"): every method under .NET
//! and as Fusion's module in node gives the same number, and stops on the line .NET throws
//! on, which .NET's side says itself (`RunStacks.cs`), with every pass, with none and with
//! each left out. `stacks.ir` is held to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn a_stack_gives_what_dotnet_gives_and_stops_where_it_throws() {
    use super::{has_node, here, run, walk};
    use crate::fusion::game::{island_with, Collecting};
    use crate::fusion::passes::Passes;
    use std::process::Command;
    let Some((out, walked)) = walk("stacks-walk") else { return };
    let (finished, said) = walked("stacks.cs", &out.join("stacks.ir"), &["--auto"]);
    let verdicts: Vec<&str> = said.lines().filter(|line| line.starts_with("stacks.cs\t")).collect();
    assert!(finished && verdicts.iter().all(|line| line.contains("\tcompiled")), "{said}");
    assert_eq!(
        std::fs::read_to_string(out.join("stacks.ir")).unwrap(),
        include_str!("stacks.ir"),
        "stacks.ir is stale; inspect the walk's changes before updating it"
    );
    let (finished, dotnet) = walked("stacks.cs+RunStacks.cs", &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("stacks_")).collect();
    let stops = dotnet.iter().filter(|line| line.contains(" stop ")).count();
    assert_eq!((dotnet.len(), stops), STACKS, "{dotnet:?}");
    // Every stop is on a line `stacks.cs` marks as one: .NET threw where it was meant to.
    let source: Vec<&str> = include_str!("stacks.cs").lines().collect();
    for line in dotnet.iter().filter_map(|line| line.split_once(" stop ")) {
        let at: usize = line.1.parse().unwrap();
        assert!(source[at - 1].contains("// stop: "), "{line:?}");
    }
    let mut alone: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    alone.dedup();
    if !has_node() {
        return;
    }
    for (label, passes) in Passes::each() {
        let module = island_with(include_str!("stacks.ir"), &alone, Collecting::Half, passes).unwrap();
        let path = out.join(format!("{label}.wasm"));
        std::fs::write(&path, module).unwrap();
        let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
        // With a statics area: a static field holds a stack from call to call.
        let node = run(Command::new("node").arg(here().join("statics.mjs")).arg(&path).args(calls));
        let node: Vec<&str> = node.lines().collect();
        assert_eq!(node, dotnet, "with the passes `{label}`");
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// How many calls `RunStacks.cs` makes, and in how many .NET throws.
#[cfg(feature = "dotnet")]
const STACKS: (usize, usize) = (105, 21);
