//! Queries (`linq.cs`; `Fusion.Linq.cs`): every operator gives under .NET and as Fusion's
//! module in node the same number, asks what it is given as often and in the same order,
//! and stops on the line .NET throws on, with every pass and with none. `linq.ir` is held
//! to the walk byte for byte. What is no loop where it is written is refused with a
//! sentence that says so.
#[cfg(feature = "dotnet")]
#[test]
fn a_query_gives_what_dotnet_gives_and_asks_as_often_in_the_same_order() {
    held("linq", &[], (10916, 41));
}

/// Every call `Run*.cs` makes of the fixture `name`, .NET's answer or stop against the module's
/// in node, with every pass and with none; the kept trees against the walk's, asked with
/// `flags`. `counts` are the calls and the stops among them.
#[cfg(feature = "dotnet")]
pub(super) fn held(name: &str, flags: &[&str], counts: (usize, usize)) {
    use super::{has_node, here, run, walk};
    use crate::fusion::game::{island_with, Collecting};
    use crate::fusion::passes::Passes;
    use std::process::Command;
    let Some((out, walked)) = walk(&format!("{name}-walk")) else { return };
    let (finished, said) = walked(&format!("{name}.cs"), &out.join("walked.ir"), flags);
    assert!(finished, "{said}");
    let kept = std::fs::read_to_string(here().join(format!("{name}.ir"))).unwrap();
    assert!(
        std::fs::read_to_string(out.join("walked.ir")).unwrap() == kept,
        "{name}.ir is stale; inspect the walk's changes before updating it"
    );
    let (finished, dotnet) = walked(
        &format!("{name}.cs+Run{}{}.cs", name[..1].to_uppercase(), &name[1..]),
        &out.join("run.ir"),
        &["--run", "--auto"],
    );
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with(&format!("{name}_"))).collect();
    let stops = dotnet.iter().filter(|line| line.contains(" stop ")).count();
    assert_eq!((dotnet.len(), stops), counts);
    let mut entries: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    entries.sort_unstable();
    entries.dedup();
    if !has_node() {
        return;
    }
    for (label, passes) in [("all", Passes::ALL), ("none", Passes::NONE)] {
        let module = island_with(&kept, &entries, Collecting::Half, passes).unwrap();
        let path = out.join(format!("{label}.wasm"));
        std::fs::write(&path, module).unwrap();
        // In parts: a system takes only so long a command line.
        for part in dotnet.chunks(2000) {
            let calls = part.iter().map(|line| line.split(' ').next().unwrap());
            let node = run(Command::new("node").arg(here().join("flow.mjs")).arg(&path).args(calls));
            assert_eq!(node.lines().count(), part.len(), "{node}");
            for (theirs, ours) in part.iter().zip(node.lines()) {
                // A stop of .NET's own says nothing here; its line is held.
                let held =
                    theirs == &ours || ours.contains(" stop ") && theirs.starts_with(&format!("{ours} "));
                assert!(held, "with the passes `{label}`: .NET {theirs}, Fusion {ours}");
            }
        }
    }
    std::fs::remove_dir_all(out).unwrap();
}
