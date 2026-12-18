//! A bundle of parts handed by `ref`, against .NET (`bundle.cs`).
/// A bundle (`bundle.cs`): a `ref struct` of two parts' columns and two numbers, made in the
/// step and handed by `ref` to helpers that hand it on, write through a `ref` into a
/// column and call the bundle's own method. After each of eight steps over six worlds,
/// Fusion's module in node leaves what .NET leaves in every column and in what is kept,
/// and stops on the line where .NET throws: four rows at a time, one at a time, and with no
/// method folded into its caller. `bundle.ir` is held to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn a_bundle_handed_by_ref_leaves_what_dotnet_leaves_after_every_step() {
    use super::{has_node, here, run, walk, write};
    use crate::emit;
    use std::process::Command;
    let Some((out, _)) = walk("bundle") else { return };
    let compiler = std::fs::read_to_string(out.join("compiler.txt")).unwrap();
    // Two parts, so a schema of its own: the other fixtures' trees name every part of theirs.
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
    let source = here().join("bundle.cs").to_string_lossy().into_owned();
    walked(source.clone(), "bundle.ir", &[]);
    assert_eq!(
        std::fs::read_to_string(out.join("bundle.ir")).unwrap(),
        include_str!("bundle.ir"),
        "bundle.ir is stale; inspect the walk's changes before updating it"
    );
    let dotnet =
        walked(format!("{source}+{}", here().join("RunBundle.cs").to_string_lossy()), "run.ir", &["--run"]);
    assert_eq!(dotnet.lines().count(), 48, "{dotnet}");
    // The line .NET throws on: the `ref` to a row the part has not.
    let line = 1 + include_str!("bundle.cs").lines().position(|line| line.contains("ref int layer")).unwrap();
    let dotnet = dotnet.replace(" stop\n", &format!(" stop {line}\n"));
    assert_eq!(dotnet.matches(" stop ").count(), 16, "{dotnet}");
    if !has_node() {
        return;
    }
    for (vectors, folding) in [(true, true), (false, true), (false, false)] {
        let module = write(&out, "bundle", include_str!("bundle.ir"), vectors, folding);
        let node = run(Command::new("node").arg(here().join("bundle.mjs")).arg(&module));
        assert_eq!(node, dotnet, "four rows at a time: {vectors}, folded: {folding}");
    }
    // `Twice`'s two, by one name; and `Total`'s sum, added in the rows' order.
    let emitted = emit(include_str!("bundle.ir"), true, Some(false)).unwrap();
    let wide: Vec<(&str, u32)> = (emitted.loops.iter())
        .filter(|(_, _, why)| why.is_none())
        .map(|(function, line, _)| (function.as_str(), *line))
        .collect();
    assert_eq!(wide, [("tick_total", 18), ("bundle_twice", 59), ("bundle_twice", 60)]);
    std::fs::remove_dir_all(out).unwrap();
}
