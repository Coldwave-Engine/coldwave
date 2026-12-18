//! .NET's own vectors written by hand (`simd.cs`; docs/fusion-native.md, "Vectors written by
//! hand"): `Vector128<float>`, `<int>` and `<uint>` and `Vector4`, each operation one vector
//! instruction. Each entry's module, folded and with nothing folded, leaves what .NET leaves
//! of the same C# (`RunSimd.cs`) on `hashall.mjs`'s numbers, every word of both columns and
//! of what is kept, and stops where .NET throws. `simd.ir` is held to the walk byte for byte; as one of the fixtures it
//! is also held as machine code for this processor and x86-64 (`harness.rs`).

/// What .NET leaves of `simd.cs`, an entry a line.
#[cfg(feature = "dotnet")]
const SIMD: &str = "simd_floats: 1cf81b9d11004c2a (0 runs stop)
simd_ints: 87b4fff0417ab079 (0 runs stop)
simd_masks: 87cae56cd532cb5f (0 runs stop)
simd_fours: cfdb25c41272eda7 (0 runs stop)
simd_spans: 97f0c7eb76ea9312 (420 runs stop)
simd_sums: 9a5e9707fad78b18 (0 runs stop)
";

#[cfg(feature = "dotnet")]
#[test]
fn vectors_written_by_hand_leave_what_dotnet_leaves() {
    use super::{folder, has_node, here, run, walk, write};
    use std::process::Command;
    let Some((out, walked)) = walk("simd-walk") else { return };
    let (finished, said) = walked("simd.cs", &out.join("simd.ir"), &[]);
    assert!(finished, "{said}");
    assert_eq!(
        std::fs::read_to_string(out.join("simd.ir")).unwrap(),
        include_str!("simd.ir"),
        "simd.ir is stale; inspect the walk's changes before updating it"
    );
    let (finished, dotnet) = walked("simd.cs+RunSimd.cs", &out.join("run.ir"), &["--run"]);
    assert!(finished, "{dotnet}");
    assert_eq!(dotnet, SIMD, "the kept .NET hashes of `simd.cs` are stale");
    if !has_node() {
        return;
    }
    let entries: Vec<&str> = SIMD.lines().map(|line| line.split(':').next().unwrap()).collect();
    let modules = folder("simd");
    for (label, folding) in [("folded", true), ("calls", false)] {
        let module = write(&modules, label, include_str!("simd.ir"), true, folding);
        let node = run(Command::new("node").arg(here().join("hashall.mjs")).arg(&module).args(&entries));
        assert_eq!(node, SIMD, "folded: {folding}");
    }
    std::fs::remove_dir_all(modules).unwrap();
    std::fs::remove_dir_all(out).unwrap();
}

/// Four elements of an array or a span of the step's arena read and written (`simdheap.cs`):
/// each call under .NET and as the module in node gives the same number, or stops on the
/// line where .NET throws. `simdheap.ir` is held to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn vectors_of_arrays_and_spans_give_what_dotnet_gives_and_stop_where_it_throws() {
    use super::{has_node, here, run, walk};
    use std::process::Command;
    let Some((out, walked)) = walk("simdheap-walk") else { return };
    let (finished, said) = walked("simdheap.cs", &out.join("simdheap.ir"), &[]);
    assert!(finished, "{said}");
    assert_eq!(
        std::fs::read_to_string(out.join("simdheap.ir")).unwrap(),
        include_str!("simdheap.ir"),
        "simdheap.ir is stale; inspect the walk's changes before updating it"
    );
    let (finished, dotnet) = walked("simdheap.cs+RunSimdHeap.cs", &out.join("run.ir"), &["--run"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("simdheap_")).collect();
    assert_eq!(dotnet.len(), 15, "{dotnet:?}");
    let alone: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    let module = crate::fusion::island(include_str!("simdheap.ir"), &alone).unwrap();
    if !has_node() {
        return;
    }
    let path = out.join("simdheap.wasm");
    std::fs::write(&path, module).unwrap();
    let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
    let node = run(Command::new("node").arg(here().join("heap.mjs")).arg(&path).args(calls));
    for (theirs, ours) in dotnet.iter().zip(node.lines()) {
        match theirs.strip_suffix(" stop") {
            // The lines .NET throws on, as `simdheap.cs` has them.
            Some(call) => {
                assert_eq!(ours, format!("{call} stop {}", if call.contains("pastspan") { 50 } else { 44 }))
            }
            None => assert_eq!(ours, *theirs),
        }
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// The sum in four lanes the C# page and the Fusion guide show a game maker is the benchmark
/// game's `sums.cs`, which `frost fusion inspect` compiles, and `Simd.Sums` in `simd.cs`,
/// held to .NET above: the pages' lines are those, so their example cannot drift from what
/// is held.
#[test]
fn the_sum_the_pages_show_is_the_one_held_to_dotnet() {
    fn lines(text: &str) -> Vec<&str> {
        text.lines().map(str::trim).filter(|line| !line.is_empty()).collect()
    }
    // The first C# of a page's section.
    fn shown<'a>(page: &'a str, heading: &str) -> &'a str {
        let section = page.split(heading).nth(1).unwrap();
        section.split("```csharp\n").nth(1).unwrap().split("```").next().unwrap()
    }
    let bench = include_str!("../../../../benches/fusion/sums.cs");
    let body = lines(&bench[bench.find("var sum").unwrap()..bench.find("summed.Total").unwrap()]);
    assert!(lines(include_str!("simd.cs")).windows(body.len()).any(|held| held == body), "simd.cs's `Sums`");
    assert_eq!(lines(shown(include_str!("../../../../docs/csharp.md"), "### Vectors (SIMD)")), body);
    let guide = include_str!("../../../../docs/guide/guides/fusion.md");
    assert_eq!(shown(guide, "## Vectors (SIMD)"), &bench[bench.find("using ").unwrap()..]);
}
