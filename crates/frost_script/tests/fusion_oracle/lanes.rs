//! What a loop four rows at a time takes beyond `wide.cs` (`lanes.cs`; docs/fusion-native.md,
//! "Four rows at a time"): `if`s, methods folded in with several `return`s, the lesser and
//! the greater, rounding, sums, the counter as a number, a loop inside a loop, any start
//! and end. Each entry's module four rows at a time, one at a time and with nothing folded
//! leaves what .NET leaves of the same C# (`RunLanes.cs`) on `hashall.mjs`'s numbers, every
//! word of both columns and of what is kept, and stops where .NET throws. `lanes.ir` is
//! held to the walk byte for byte; as one of the fixtures it is also held as machine code
//! for this processor and x86-64 (`harness.rs`).

/// What .NET leaves of `lanes.cs`, an entry a line.
#[cfg(feature = "dotnet")]
const LANES: &str = "lanes_masks: 26b253f353670a08 (0 runs stop)
lanes_rounds: e929307a9215a87d (0 runs stop)
lanes_returns: 63ed8fae6433adf5 (0 runs stop)
lanes_sums: ced716a0db98082b (0 runs stop)
lanes_near: 620f9ed85dafd9a9 (0 runs stop)
lanes_counts: 97e20a49163149ac (0 runs stop)
lanes_some: 0d601a8465cd4a99 (276 runs stop)
";

#[cfg(feature = "dotnet")]
#[test]
fn loops_of_ifs_sums_and_folded_methods_leave_what_dotnet_leaves_four_rows_at_a_time_and_one() {
    use super::{folder, has_node, here, run, walk, write};
    use crate::emit;
    use std::process::Command;
    let Some((out, walked)) = walk("lanes-walk") else { return };
    let (finished, said) = walked("lanes.cs", &out.join("lanes.ir"), &[]);
    assert!(finished, "{said}");
    assert_eq!(
        std::fs::read_to_string(out.join("lanes.ir")).unwrap(),
        include_str!("lanes.ir"),
        "lanes.ir is stale; inspect the walk's changes before updating it"
    );
    let (finished, dotnet) = walked("lanes.cs+RunLanes.cs", &out.join("run.ir"), &["--run"]);
    assert!(finished, "{dotnet}");
    assert_eq!(dotnet, LANES, "the kept .NET hashes of `lanes.cs` are stale");
    // Every loop of it goes four rows at a time but the one with a loop inside it.
    let emitted = emit(include_str!("lanes.ir"), true, Some(true)).unwrap();
    let one: Vec<(&str, u32, &str)> = (emitted.loops.iter())
        .filter_map(|(function, line, why)| Some((function.as_str(), *line, why.as_deref()?)))
        .collect();
    assert_eq!(one, [("lanes_near", 137, "a loop inside it")]);
    assert_eq!((emitted.loops.len(), emitted.widened), (9, 8));
    if !has_node() {
        return;
    }
    let entries: Vec<&str> = LANES.lines().map(|line| line.split(':').next().unwrap()).collect();
    let modules = folder("lanes");
    for (label, vectors, folding) in [("wide", true, true), ("plain", false, true), ("calls", false, false)] {
        let module = write(&modules, label, include_str!("lanes.ir"), vectors, folding);
        let node = run(Command::new("node").arg(here().join("hashall.mjs")).arg(&module).args(&entries));
        assert_eq!(node, LANES, "four rows at a time: {vectors}, folded: {folding}");
    }
    std::fs::remove_dir_all(modules).unwrap();
    std::fs::remove_dir_all(out).unwrap();
}
