//! Jobs (`jobs.cs`; `lib/Job.cs`, `Fusion.Coroutines.cs`, `fusion/resume.rs`): every scenario,
//! pass by pass, gives under .NET (its own async methods under the engine's `Awaits`) and as
//! Fusion's module in node the same hash of what the jobs wrote, and stops on the line
//! .NET throws on, with every pass, with none and with each left out. `jobs.ir` is held
//! to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn a_job_gives_what_dotnet_gives_pass_by_pass() {
    use super::{has_node, here, run, walk};
    use crate::fusion::game::{island_with, Collecting};
    use crate::fusion::passes::Passes;
    use std::process::Command;
    let Some((out, walked)) = walk("jobs-walk") else { return };
    let (finished, said) = walked("jobs.cs", &out.join("jobs.ir"), &["--auto"]);
    let verdicts: Vec<&str> = said.lines().filter(|line| line.starts_with("jobs.cs\t")).collect();
    assert!(
        finished && !verdicts.is_empty() && verdicts.iter().all(|line| line.contains("\tcompiled")),
        "{said}"
    );
    assert_eq!(
        std::fs::read_to_string(out.join("jobs.ir")).unwrap(),
        include_str!("jobs.ir"),
        "jobs.ir is stale; inspect the walk's changes before updating it"
    );
    let (finished, dotnet) = walked("jobs.cs+RunJobs.cs", &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("jobs_")).collect();
    let stops = dotnet.iter().filter(|line| line.contains(" stop ")).count();
    assert_eq!((dotnet.len(), stops), (100, 8), "{dotnet:?}");
    let source: Vec<&str> = include_str!("jobs.cs").lines().collect();
    for line in dotnet.iter().filter_map(|line| line.split_once(" stop ")) {
        let at: usize = line.1.parse().unwrap();
        assert!(source[at - 1].contains("// stop: "), "{line:?}");
    }
    if !has_node() {
        return;
    }
    for (label, passes) in Passes::each() {
        let module = island_with(include_str!("jobs.ir"), &["jobs_run"], Collecting::Half, passes).unwrap();
        let path = out.join(format!("{label}.wasm"));
        std::fs::write(&path, module).unwrap();
        let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
        let node = run(Command::new("node").arg(here().join("statics.mjs")).arg(&path).args(calls));
        let node: Vec<&str> = node.lines().collect();
        assert_eq!(node, dotnet, "with the passes `{label}`");
    }
    std::fs::remove_dir_all(out).unwrap();
}
