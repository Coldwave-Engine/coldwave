//! A data file's table (`table.cs`, docs/fusion-native.md, "Data tables"): `Data.Get`, what
//! a `Table` answers, a loader that fills static fields from the rows of a file and throws
//! a `DataError` where a row is wrong, and a sorted set of strings. Every method under .NET
//! and as Fusion's module in node gives the same number and hands the engine the same
//! calls (.NET's library asks a stand-in in `RunTable.cs`, the module the same one in
//! `table.mjs`, both reading `tables.txt`), and stops on the line where .NET throws, with
//! the .NET host's words where the stop says something.
#[cfg(feature = "dotnet")]
use super::{has_node, here, run};
#[cfg(feature = "dotnet")]
use std::process::Command;

/// `table.cs` against .NET, call by call: what each method gives, each call of the engine,
/// the line each stop names and what a `DataError` says, and what the class keeps after a
/// load, a load that stopped part way and one whose `DataError` was caught. `table.ir` is
/// held to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn a_data_file_s_table_and_its_loaders_give_what_dotnet_gives_line_and_words() {
    let Some((out, walked)) = super::walk("table-walk") else { return };
    let (finished, said) = walked("table.cs", &out.join("table.ir"), &[]);
    assert!(finished, "{said}");
    assert_eq!(
        std::fs::read_to_string(out.join("table.ir")).unwrap(),
        include_str!("table.ir"),
        "table.ir is stale; inspect the walk's changes before updating it"
    );
    let (finished, dotnet) = walked("table.cs+RunTable.cs", &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("loads_")).collect();
    assert_eq!(dotnet.len(), TABLE.0, "{dotnet:?}");
    let mut alone: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    alone.sort_unstable();
    alone.dedup();
    let module = crate::fusion::island(include_str!("table.ir"), &alone).unwrap();
    if !has_node() {
        return;
    }
    let path = out.join("table.wasm");
    std::fs::write(&path, module).unwrap();
    let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
    let node = run(Command::new("node")
        .arg(here().join("table.mjs"))
        .arg(&path)
        .arg(here().join("tables.txt"))
        .args(calls));
    assert_eq!(node.lines().count(), dotnet.len(), "{node}");
    // The lines .NET throws on are the ones `table.cs` marks: `// stop: NAME`.
    let marked: Vec<usize> = include_str!("table.cs")
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains("// stop: "))
        .map(|(at, _)| at + 1)
        .collect();
    let (mut stops, mut said) = (0, 0);
    for (theirs, ours) in dotnet.iter().zip(node.lines()) {
        let mut words = ours.splitn(4, ' ');
        let stopped = words.nth(1) == Some("stop");
        if !stopped {
            assert_eq!(ours, *theirs);
            continue;
        }
        stops += 1;
        let line: usize = words.next().unwrap().parse().unwrap();
        assert!(marked.contains(&line), "{ours}");
        // A stop with nothing said is one of .NET's own exceptions, or the engine's
        // refusal, whose words the host has from the engine: its line is held.
        match words.next() {
            Some(_) => {
                said += 1;
                assert_eq!(ours, *theirs);
                assert!(ours.contains(" DataError: data/"), "{ours}");
            }
            None => assert!(theirs.starts_with(&format!("{ours} ")), "{theirs}\n{ours}"),
        }
    }
    assert_eq!((stops, said), (TABLE.1, TABLE.2), "{node}");
    // A file longer than the first room was asked for twice, by both; a short one once.
    let long = dotnet.iter().find(|line| line.starts_with("loads_paths,0 ")).unwrap();
    assert_eq!(long.matches("| 50:0 \"data/guards.toml\"").count(), 2, "{long}");
    let short = dotnet.iter().find(|line| line.starts_with("loads_paths,2 ")).unwrap();
    assert_eq!(short.matches("| 50:0 \"data/small.toml\"").count(), 1, "{short}");
    std::fs::remove_dir_all(out).unwrap();
}

/// How many calls `RunTable.cs` makes, how many of them stop, and how many of those say
/// something (each a `DataError`).
#[cfg(feature = "dotnet")]
const TABLE: (usize, usize, usize) = (119, 24, 5);
