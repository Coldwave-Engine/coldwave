//! A second outside reading (`sound2.cs`; docs/fusion-native.md, "Held to what C#
//! says, again"): what a method had written when it threw, a place found before its value,
//! a string's `Equals` on none, and what a list asks of its items.

/// Every method of `sound2.cs` under .NET and as Fusion's module in node gives the same
/// number, and stops on the line where .NET throws. `sound2.ir` is held to the walk byte for
/// byte.
#[cfg(feature = "dotnet")]
#[test]
fn what_a_second_reading_found_is_what_dotnet_gives() {
    use super::{has_node, here, run, walk};
    use std::process::Command;
    let Some((out, walked)) = walk("sound2-walk") else { return };
    let (finished, said) = walked("sound2.cs", &out.join("sound2.ir"), &["--auto"]);
    let verdicts: Vec<&str> = said.lines().filter(|line| line.starts_with("sound2.cs\t")).collect();
    assert!(
        finished && verdicts.len() == SOUND2.0 && verdicts.iter().all(|line| line.contains("\tcompiled")),
        "{said}"
    );
    assert_eq!(
        std::fs::read_to_string(out.join("sound2.ir")).unwrap(),
        include_str!("sound2.ir"),
        "sound2.ir is stale; inspect the walk's changes before updating it"
    );
    let (finished, dotnet) = walked("sound2.cs+RunSound2.cs", &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("held_")).collect();
    assert_eq!(dotnet.len(), SOUND2.1, "{dotnet:?}");
    let mut alone: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    alone.dedup();
    let module = crate::fusion::island(include_str!("sound2.ir"), &alone).unwrap();
    if !has_node() {
        return;
    }
    let path = out.join("sound2.wasm");
    std::fs::write(&path, module).unwrap();
    let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
    let node = run(Command::new("node").arg(here().join("flow.mjs")).arg(&path).args(calls));
    // The lines .NET throws on, as sound2.cs marks them: `// stop: NAME`.
    let at =
        |text: &str| 1 + include_str!("sound2.cs").lines().position(|line| line.ends_with(text)).unwrap();
    let mut stops = 0;
    for (theirs, ours) in dotnet.iter().zip(node.lines()) {
        match theirs.strip_suffix(" stop") {
            Some(stopped) => {
                let mark = SOUND2_STOPS
                    .iter()
                    .find(|(call, _)| *call == stopped)
                    .unwrap_or_else(|| panic!("{stopped}"))
                    .1;
                // What one of the script's own says follows its line (`flow.mjs`).
                let line = format!("{stopped} stop {}", at(&format!("// stop: {mark}")));
                assert!(ours == line || ours.starts_with(&format!("{line} Oops: ")), "{theirs}: {ours}");
                stops += 1;
            }
            None => assert_eq!(ours, *theirs),
        }
    }
    assert_eq!((stops, node.lines().count()), (SOUND2_STOPS.len(), dotnet.len()), "{node}");
    std::fs::remove_dir_all(out).unwrap();
}

/// How many methods `sound2.cs` has and how many calls `RunSound2.cs` makes; and each call
/// .NET throws in, with the mark of its line in `sound2.cs`.
#[cfg(feature = "dotnet")]
const SOUND2: (usize, usize) = (49, 157);
#[cfg(feature = "dotnet")]
const SOUND2_STOPS: [(&str, &str); 11] = [
    ("held_loose,0", "set"),
    ("held_loose,1", "set"),
    ("held_loose,2", "set"),
    ("held_loose,9", "set"),
    ("held_past,2", "index"),
    ("held_past,9", "index"),
    ("held_apart,11", "apart"),
    ("held_equal,0", "equal 0"),
    ("held_equal,1", "equal 1"),
    ("held_equal,2", "equal 2"),
    ("held_gone,2", "gone"),
];
