//! The script's own generics, one copy for each list of types used, and `Dictionary` of
//! `int`, `long` and `string` keys (`generic.cs`): every method under .NET and as Fusion's
//! module in node gives the same number, and stops on the line where .NET throws.
//! `generic.ir` is held to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn generics_and_dictionaries_give_what_dotnet_gives_and_stop_where_it_throws() {
    use super::{has_node, here, run, walk};
    use std::process::Command;
    let Some((out, walked)) = walk("generic-walk") else { return };
    let source = here().join("generic.cs").to_string_lossy().into_owned();
    let (finished, said) = walked(&source, &out.join("generic.ir"), &["--auto"]);
    assert!(
        finished
            && said
                .lines()
                .filter(|line| line.starts_with("generic.cs\t")
                    || line.starts_with("Coldwave.FusedDictionary.g.cs\t"))
                .all(|line| line.contains("\tcompiled")),
        "{said}"
    );
    assert_eq!(
        std::fs::read_to_string(out.join("generic.ir")).unwrap(),
        include_str!("generic.ir"),
        "generic.ir is stale; inspect the walk's changes before updating it"
    );
    let sources = format!("{source}+{}", here().join("RunGeneric.cs").to_string_lossy());
    let (finished, dotnet) = walked(&sources, &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("gen_")).collect();
    assert_eq!(dotnet.len(), 55, "{dotnet:?}");
    let alone: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    let module = crate::fusion::island(include_str!("generic.ir"), &alone).unwrap();
    if !has_node() {
        return;
    }
    let path = out.join("generic.wasm");
    std::fs::write(&path, module).unwrap();
    let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
    let node = run(Command::new("node").arg(here().join("heap.mjs")).arg(&path).args(calls));
    // The lines .NET throws on, as generic.cs has them: inside a generic's own method, a
    // missing key, a key added twice, a key added while a `foreach` goes over the
    // dictionary (on the `foreach`'s line), a null key, a capacity below zero.
    let lines = [
        ("emptied,4", 43),
        ("missing,2", 321),
        ("doubled,1", 328),
        ("grown,10", 335),
        ("nameless,0", 343),
        ("sized,2", 349),
    ];
    let mut stops = 0;
    for (theirs, ours) in dotnet.iter().zip(node.lines()) {
        match theirs.strip_suffix(" stop") {
            Some(call) => {
                let line = lines.iter().find(|(name, _)| format!("gen_{name}") == call).unwrap().1;
                assert_eq!(ours, format!("{call} stop {line}"), "{theirs}");
                stops += 1;
            }
            None => assert_eq!(ours, *theirs),
        }
    }
    assert_eq!((stops, node.lines().count()), (lines.len(), dotnet.len()), "{node}");
    std::fs::remove_dir_all(out).unwrap();
}
