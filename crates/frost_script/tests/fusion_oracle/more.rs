//! More of the language (`more.cs`): text a method makes while it runs, handed to the
//! engine. Every method under .NET and as Fusion's module in node gives the same number and
//! hands the engine the same texts in the same calls on the same lines (.NET's library
//! asks a stand-in in `RunMore.cs`, the module one in `more.mjs`), and stops on the line
//! where .NET throws. `more.ir` is held to the walk byte for byte. One call's texts longer
//! together than its buffer stop the step with the buffer's own mark, where .NET goes on.
#[cfg(feature = "dotnet")]
#[test]
fn more_of_the_language_gives_what_dotnet_gives_and_hands_the_engine_the_same_texts() {
    use super::{has_node, here, run, walk};
    use std::process::Command;
    let Some((out, walked)) = walk("more-walk") else { return };
    let (finished, said) = walked("more.cs", &out.join("more.ir"), &["--auto"]);
    let verdicts: Vec<&str> = said.lines().filter(|line| line.starts_with("more.cs\t")).collect();
    assert!(
        finished && verdicts.len() == MORE.0 && verdicts.iter().all(|line| line.contains("\tcompiled")),
        "{said}"
    );
    assert_eq!(
        std::fs::read_to_string(out.join("more.ir")).unwrap(),
        include_str!("more.ir"),
        "more.ir is stale; inspect the walk's changes before updating it"
    );
    let (finished, dotnet) = walked("more.cs+RunMore.cs", &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("more_")).collect();
    assert_eq!(dotnet.len(), MORE.1, "{dotnet:?}");
    let mut alone: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    alone.dedup();
    let module = crate::fusion::island(include_str!("more.ir"), &alone).unwrap();
    if !has_node() {
        return;
    }
    let path = out.join("more.wasm");
    std::fs::write(&path, module).unwrap();
    // One character more than a call's buffer holds: .NET's library takes any length.
    let long = "more_long,385";
    // The same inside a `try` that catches `EngineError`, which does not take that stop.
    let tried = "more_longtried,385";
    let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap()).chain([long, tried]);
    let node = run(Command::new("node").arg(here().join("more.mjs")).arg(&path).args(calls));
    // The lines .NET throws on, as more.cs marks them: `// stop: NAME`, by the call's name.
    let at = |text: &str| 1 + include_str!("more.cs").lines().position(|line| line.contains(text)).unwrap();
    let mut stops = 0;
    for (theirs, ours) in dotnet.iter().zip(node.lines()) {
        match theirs.strip_suffix(" stop") {
            Some(stopped) => {
                let mark = MORE_STOPS.iter().find(|(call, _)| *call == stopped).unwrap().1;
                assert_eq!(ours, format!("{stopped} stop {}", at(&format!("// stop: {mark}"))), "{theirs}");
                stops += 1;
            }
            None => assert_eq!(ours, *theirs),
        }
    }
    assert_eq!((stops, node.lines().count()), (MORE_STOPS.len(), dotnet.len() + 2), "{node}");
    let full = |mark: &str| crate::fusion::ENGINE_FULL | at(mark) as u32;
    let last: Vec<&str> = node.lines().rev().take(2).collect();
    assert_eq!(last[1], format!("{long} stop {}", full("// long")));
    assert_eq!(last[0], format!("{tried} stop {}", full("// tried long")));
    std::fs::remove_dir_all(out).unwrap();
}

/// How many methods `more.cs` has and how many calls `RunMore.cs` makes; and each call
/// .NET throws in, with the mark of its line in `more.cs`.
#[cfg(feature = "dotnet")]
const MORE: (usize, usize) = (47, 145);
#[cfg(feature = "dotnet")]
const MORE_STOPS: [(&str, &str); 20] = [
    ("more_reached,11,0", "reached"),
    ("more_assigned,7", "assigned"),
    ("more_sought,6,0", "sought list"),
    ("more_sought,6,1", "sought list"),
    ("more_sought,6,2", "sought list"),
    ("more_sought,6,6", "sought list"),
    ("more_sought,7,0", "sought array"),
    ("more_sought,7,1", "sought array"),
    ("more_sought,7,2", "sought array"),
    ("more_sought,7,6", "sought array"),
    ("more_thrown,5", "thrown"),
    ("more_nulled,0", "found"),
    ("more_nulled,1", "set"),
    ("more_nulled,2", "printed"),
    ("more_nulled,3", "spawned"),
    ("more_nulled,5", "sent"),
    ("more_nulled,6", "heard"),
    ("more_tried,1", "tried here"),
    ("more_tried,2", "tried below"),
    ("more_put,9", "put"),
];
