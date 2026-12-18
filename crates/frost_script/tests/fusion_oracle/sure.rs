//! The edges of what the optimiser proves (`sure.cs`; docs/fusion-native.md, "The
//! optimiser"): every method under .NET and as Fusion's module in node gives the same
//! number, and stops on the line .NET throws on, which .NET's side says itself
//! (`RunSure.cs`). The module is made with every pass, with none, and with each left out:
//! all of them give the same lines. `sure.ir` is held to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn what_the_optimiser_proves_gives_what_dotnet_gives_and_stops_on_its_lines_with_each_pass_on_and_off() {
    use super::{has_node, here, run, walk};
    use crate::fusion::game::{island_with, Collecting};
    use crate::fusion::passes::Passes;
    use std::process::Command;
    let Some((out, walked)) = walk("sure-walk") else { return };
    let (finished, said) = walked("sure.cs", &out.join("sure.ir"), &["--auto"]);
    let verdicts: Vec<&str> = said.lines().filter(|line| line.starts_with("sure.cs\t")).collect();
    assert!(finished && verdicts.iter().all(|line| line.contains("\tcompiled")), "{said}");
    assert_eq!(
        std::fs::read_to_string(out.join("sure.ir")).unwrap(),
        include_str!("sure.ir"),
        "sure.ir is stale; inspect the walk's changes before updating it"
    );
    let (finished, dotnet) = walked("sure.cs+RunSure.cs", &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("sure_")).collect();
    let stops = dotnet.iter().filter(|line| line.contains(" stop ")).count();
    assert_eq!((dotnet.len(), stops), SURE, "{dotnet:?}");
    // Every stop is on a line `sure.cs` marks as one: .NET threw where it was meant to.
    let source: Vec<&str> = include_str!("sure.cs").lines().collect();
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
        let module = island_with(include_str!("sure.ir"), &alone, Collecting::Half, passes).unwrap();
        let path = out.join(format!("{label}.wasm"));
        std::fs::write(&path, module).unwrap();
        let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
        // With a statics area: the module has static fields (`once.rs`'s edges).
        let node = run(Command::new("node").arg(here().join("statics.mjs")).arg(&path).args(calls));
        let node: Vec<&str> = node.lines().collect();
        assert_eq!(node, dotnet, "with the passes `{label}`");
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// How many calls `RunSure.cs` makes, and in how many .NET throws.
#[cfg(feature = "dotnet")]
const SURE: (usize, usize) = (402, 150);

/// Trees the walk does not write, since it makes a loop whose body could change its bound
/// a loop that reads the bound at every turn: a counted loop up to a list's count whose
/// body empties the list, shortens it, or calls what shortens it, and one up to an
/// array's length whose body puts another array in the local. The emitter is held to
/// them all the same: it proves nothing it cannot see, whoever wrote the trees. Each stops
/// where the index is past the end, with every pass and with none.
#[test]
fn a_counted_loop_whose_body_shortens_its_list_or_changes_its_array_keeps_its_checks() {
    use super::{folder, has_node, here, run};
    use crate::fusion::game::{island_with, Collecting};
    use crate::fusion::passes::Passes;
    use std::process::Command;
    let list = |name: &str, body: &str| {
        format!(
            "(fn {name} (params (value n i32) (value at i32)) (returns i32)
  (let 1 xs i32[+] (newlist i32 (i32 0)))
  (for 2 i (i32 0) (local n) (do 2 (list.add (local xs) (bin add i32 (local i) (i32 1)))))
  (let 3 total i32 (i32 0))
  (for 4 i (i32 0) (length (local xs))
    (if 5 (bin eq i32 (local i) (local at)) ({body}) ())
    (set 6 (local total) (bin add i32 (local total) (index (local xs) (local i)))))
  (return 7 (local total)))\n"
        )
    };
    let trees = format!(
        "(fn cut (params (value xs i32[+]) (value deep i32)) (returns)
  (if 20 (bin gt i32 (local deep) (i32 0))
    ((do 21 (call cut (local xs) (bin sub i32 (local deep) (i32 1)))))
    ((do 22 (list.removeat (local xs) (i32 0))))))
{}{}{}{}(fn swapped (params (value n i32) (value at i32)) (returns i32)
  (let 1 a i32[] (newarray i32 (local n)))
  (let 3 total i32 (i32 0))
  (for 4 i (i32 0) (length (local a))
    (set 6 (local total) (bin add i32 (local total) (bin add i32 (index (local a) (local i)) (i32 1))))
    (if 5 (bin eq i32 (local i) (local at)) ((set 5 (local a) (newarray i32 (i32 1)))) ()))
  (return 7 (local total)))
(fn written (params (value n i32) (value at i32)) (returns i32)
  (let 1 xs i32[+] (newlist i32 (i32 0)))
  (for 2 i (i32 0) (local n) (do 2 (list.add (local xs) (bin add i32 (local i) (i32 1)))))
  (for 4 i (i32 0) (length (local xs))
    (if 5 (bin eq i32 (local i) (local at)) ((do 5 (list.clear (local xs)))) ())
    (set 6 (index (local xs) (local i)) (i32 9)))
  (return 7 (length (local xs))))\n",
        list("emptied", "(do 5 (list.clear (local xs)))"),
        list("shortened", "(do 5 (list.removeat (local xs) (i32 0)))"),
        list("called", "(do 5 (call cut (local xs) (i32 2)))"),
        list("added", "(do 5 (list.add (local xs) (i32 50)))"),
    );
    let calls = [
        ("emptied,4,9", "= 10"),
        ("emptied,4,1", "stop 6"),
        ("emptied,4,0", "stop 6"),
        ("shortened,4,9", "= 10"),
        ("shortened,4,3", "stop 6"),
        ("shortened,4,1", "stop 6"),
        ("called,4,3", "stop 6"),
        ("called,4,0", "stop 6"),
        ("added,4,1", "= 10"),
        ("swapped,4,9", "= 4"),
        ("swapped,4,1", "stop 6"),
        ("swapped,4,3", "= 4"),
        ("written,4,9", "= 4"),
        ("written,4,2", "stop 6"),
    ];
    let names = ["emptied", "shortened", "called", "added", "swapped", "written"];
    if !has_node() {
        return;
    }
    let out = folder("sure-trees");
    for (label, passes) in Passes::each() {
        let module = island_with(&trees, &names, Collecting::Half, passes).unwrap();
        let path = out.join(format!("{label}.wasm"));
        std::fs::write(&path, module).unwrap();
        let node = run(Command::new("node")
            .arg(here().join("heap.mjs"))
            .arg(&path)
            .args(calls.map(|(call, _)| call)));
        let wanted: Vec<String> = calls.iter().map(|(call, gives)| format!("{call} {gives}")).collect();
        assert_eq!(node.lines().collect::<Vec<_>>(), wanted, "with the passes `{label}`");
    }
    std::fs::remove_dir_all(out).unwrap();
}
