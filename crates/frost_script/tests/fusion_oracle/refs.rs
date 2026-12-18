//! `ref` beyond a local (`refs.cs`, docs/fusion-native.md, "A `ref` to a place"): a method
//! that gives back a `ref` to a row of a column it chooses, a row of a column and a static
//! field handed by `ref`, and a virtual method handed the bundle, against .NET.
#![cfg(feature = "dotnet")]
use super::{has_node, here, run, walk, write};
use std::process::Command;

/// `refs.cs` under .NET and as Fusion's module in node, six sizes of two parts, eight steps
/// each, a turn a step: after every step one hash of every column and of what is kept is
/// .NET's, and a step stops on .NET's line: where a `ref` is taken to a row a part has not
/// (in the method that chooses it, whether or not the `ref` is ever used, and before the
/// value written there is worked out), where such a row is handed by `ref`, and where a
/// method divides by zero after it wrote through its `ref`, which the column then holds.
/// With four rows at a time, folded and not. `refs.ir` is held to the walk byte for byte.
#[test]
fn a_ref_to_a_place_a_method_chose_or_was_handed_leaves_what_dotnet_leaves_after_every_step() {
    let Some((out, _)) = walk("refs") else { return };
    let compiler = std::fs::read_to_string(out.join("compiler.txt")).unwrap();
    let walked = |sources: String, written: &str, more: &[&str]| {
        run(Command::new("dotnet")
            .arg(out.join("Walk.dll"))
            .arg(compiler.trim())
            .arg(out.join("references.rsp"))
            .arg(out.join("Coldwave.Generator.dll"))
            .arg(here().join("bundle-schema.txt"))
            .arg(sources)
            .arg(out.join(written))
            .args(more))
    };
    let source = here().join("refs.cs").to_string_lossy().into_owned();
    walked(source.clone(), "refs.ir", &[]);
    assert_eq!(
        std::fs::read_to_string(out.join("refs.ir")).unwrap(),
        include_str!("refs.ir"),
        "refs.ir is stale; inspect the walk's changes before updating it"
    );
    let dotnet =
        walked(format!("{source}+{}", here().join("RunRefs.cs").to_string_lossy()), "run.ir", &["--run"]);
    assert_eq!(dotnet.lines().count(), 48, "{dotnet}");
    // The lines .NET throws on, as refs.cs has them: in the method that chooses a place for
    // the two turns that take a `ref` to a row the other part has not, where a row is
    // handed, and in the method that divides.
    let at = |text: &str| 1 + include_str!("refs.cs").lines().position(|line| line.contains(text)).unwrap();
    let stops = |line: usize| dotnet.matches(&format!(" stop {line}\n")).count();
    assert_eq!(
        (stops(at("return ref f.Rect.W")), stops(at("// stop: handed")), stops(at("// stop: halved"))),
        (6, 3, 2),
        "{dotnet}"
    );
    if !has_node() {
        return;
    }
    for (vectors, folding) in [(true, true), (false, true), (false, false)] {
        let module = write(&out, "bundle", include_str!("refs.ir"), vectors, folding);
        let node = run(Command::new("node").arg(here().join("refs.mjs")).arg(&module));
        assert_eq!(node, dotnet, "four rows at a time: {vectors}, folded: {folding}");
    }
    std::fs::remove_dir_all(out).unwrap();
}
