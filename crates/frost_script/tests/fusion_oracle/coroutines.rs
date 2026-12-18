//! Coroutines (`coroutines.cs`; `Fusion.Coroutines.cs`, `fusion/resume.rs`): every scenario,
//! pass by pass, gives under .NET (its own iterators under the engine's `Coroutine`) and as
//! Fusion's module in node the same hash of what the coroutines wrote, and stops on the line
//! .NET throws on, with every pass, with none and with each left out. `coroutines.ir` is held
//! to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn a_coroutine_gives_what_dotnet_gives_pass_by_pass() {
    use super::{has_node, here, run, walk};
    use crate::fusion::game::{island_with, Collecting};
    use crate::fusion::passes::Passes;
    use std::process::Command;
    let Some((out, walked)) = walk("coroutines-walk") else { return };
    let (finished, said) = walked("coroutines.cs", &out.join("coroutines.ir"), &["--auto"]);
    let verdicts: Vec<&str> = said.lines().filter(|line| line.starts_with("coroutines.cs\t")).collect();
    assert!(
        finished && !verdicts.is_empty() && verdicts.iter().all(|line| line.contains("\tcompiled")),
        "{said}"
    );
    assert_eq!(
        std::fs::read_to_string(out.join("coroutines.ir")).unwrap(),
        include_str!("coroutines.ir"),
        "coroutines.ir is stale; inspect the walk's changes before updating it"
    );
    let (finished, dotnet) =
        walked("coroutines.cs+RunCoroutines.cs", &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("routines_")).collect();
    let stops = dotnet.iter().filter(|line| line.contains(" stop ")).count();
    assert_eq!((dotnet.len(), stops), (101, 8), "{dotnet:?}");
    // Every wait ended when asked across the count of passes beginning again: every pass, 7,
    // 1000 and a tenth of a second (6) over 4,194,400 passes.
    let woke = 4_194_400 - 1 + (4_194_400 - 1) / 7 + (4_194_400 - 1) / 1000 + (4_194_400 - 1) / 6;
    assert!(dotnet.contains(&format!("routines_wrapped,4194400 = {woke}").as_str()), "{dotnet:?}");
    let source: Vec<&str> = include_str!("coroutines.cs").lines().collect();
    for line in dotnet.iter().filter_map(|line| line.split_once(" stop ")) {
        let at: usize = line.1.parse().unwrap();
        assert!(source[at - 1].contains("// stop: "), "{line:?}");
    }
    if !has_node() {
        return;
    }
    for (label, passes) in Passes::each() {
        let module = island_with(
            include_str!("coroutines.ir"),
            &["routines_run", "routines_wrapped"],
            Collecting::Half,
            passes,
        )
        .unwrap();
        let path = out.join(format!("{label}.wasm"));
        std::fs::write(&path, module).unwrap();
        let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
        let node = run(Command::new("node").arg(here().join("statics.mjs")).arg(&path).args(calls));
        let node: Vec<&str> = node.lines().collect();
        assert_eq!(node, dotnet, "with the passes `{label}`");
    }
    std::fs::remove_dir_all(out).unwrap();
}
