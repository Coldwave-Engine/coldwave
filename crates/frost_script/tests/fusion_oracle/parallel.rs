//! The engine's `Parallel` (`parallel.cs`; `Fusion.Parallel.cs`, `lib/Parallel.cs`): every
//! scenario gives under .NET, on 1, 2, 4 and 8 threads, and as Fusion's module in node the
//! same hash of what the loop wrote, and stops on the line .NET throws on, with every pass,
//! with none and with each left out. `parallel.ir` is held to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn a_parallel_loop_gives_what_dotnet_gives_on_any_number_of_threads() {
    use super::{has_node, here, run, walk};
    use crate::fusion::game::{island_with, Collecting};
    use crate::fusion::passes::Passes;
    use std::process::Command;
    let Some((out, walked)) = walk("parallel-walk") else { return };
    let (finished, said) = walked("parallel.cs", &out.join("parallel.ir"), &["--auto"]);
    let verdicts: Vec<&str> = said.lines().filter(|line| line.starts_with("parallel.cs\t")).collect();
    assert!(
        finished && !verdicts.is_empty() && verdicts.iter().all(|line| line.contains("\tcompiled")),
        "{said}"
    );
    assert_eq!(
        std::fs::read_to_string(out.join("parallel.ir")).unwrap(),
        include_str!("parallel.ir"),
        "parallel.ir is stale; inspect the walk's changes before updating it"
    );
    let (finished, dotnet) = walked("parallel.cs+RunParallel.cs", &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("par_run")).collect();
    assert!(dotnet.iter().all(|line| !line.contains("differs")), "{dotnet:#?}");
    let stops = dotnet.iter().filter(|line| line.contains(" stop ")).count();
    // Scenario 5 divides by zero at row 10, so every size past 10 stops.
    assert_eq!((dotnet.len(), stops), (80, 6), "{dotnet:#?}");
    let source: Vec<&str> = include_str!("parallel.cs").lines().collect();
    for line in dotnet.iter().filter_map(|line| line.split_once(" stop ")) {
        let at: usize = line.1.parse().unwrap();
        assert!(source[at - 1].contains("// stop: "), "{line:?}");
    }
    if !has_node() {
        return;
    }
    for (label, passes) in Passes::each() {
        let module =
            island_with(include_str!("parallel.ir"), &["par_run"], Collecting::Half, passes).unwrap();
        let path = out.join(format!("{label}.wasm"));
        std::fs::write(&path, module).unwrap();
        let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
        let node = run(Command::new("node").arg(here().join("statics.mjs")).arg(&path).args(calls));
        let node: Vec<&str> = node.lines().collect();
        assert_eq!(node, dotnet, "with the passes `{label}`");
    }
    std::fs::remove_dir_all(out).unwrap();
}
