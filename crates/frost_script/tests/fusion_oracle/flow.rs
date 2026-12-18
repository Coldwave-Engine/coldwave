//! `throw` with what it says, `try`, `catch`, `finally` and `using` (`flow.cs`,
//! docs/fusion-native.md, "Exceptions"): every method under .NET and as Fusion's module in
//! node gives the same number, and stops on .NET's line saying .NET's words.
use super::{has_node, here, run};
use std::process::Command;

/// A stop inside a `try`, in the method that has it or in one it calls however deep, goes
/// to the `try` with its kind; one nothing catches stops the step on its own line, with
/// what it says in the module's memory. Trees by hand, folded and not.
#[test]
fn a_try_takes_the_stops_of_what_it_calls_and_the_rest_stop_the_step_with_their_words() {
    let trees = "
(fn deep (params (value x i32)) (returns i32)
  (if 2 (bin lt i32 (local x) (i32 0)) ((throw 3 5 (text 0062 0061 0064))) ())
  (if 2 (bin eq i32 (local x) (i32 7)) ((throw 3 6)) ())
  (return 4 (bin div i32 (i32 100) (local x))))
(fn mid (params (value x i32)) (returns i32)
  (let 6 twice i32 (call deep (local x)))
  (while 6 (bin gt i32 (local twice) (i32 1000)) (set 6 (local twice) (call mid (local twice))))
  (return 6 (bin add i32 (local twice) (i32 1))))
(fn tried (params (value x i32)) (returns i32)
  (let 8 got i32 (i32 0))
  (try 9 c
    (set 10 (local got) (call mid (local x))))
  (if 11 (bin eq i32 (local c) (i32 5)) ((return 11 (i32 -5))) ())
  (if 12 (bin ne i32 (local c) (i32 0)) ((rethrow 12 c)) ())
  (return 13 (local got)))
(fn twice (params (value x i32)) (returns i32)
  (let 15 sum i32 (i32 0))
  (for 16 i (i32 0) (i32 3)
    (try 17 c
      (try 18 d
        (if 19 (bin eq i32 (local i) (i32 1)) ((throw 19 5 (text 0069 006e))) ())
        (set 20 (local sum) (bin add i32 (local sum) (bin div i32 (i32 10) (local x)))))
      (set 21 (local sum) (bin add i32 (local sum) (i32 100)))
      (if 22 (bin ne i32 (local d) (i32 0)) ((rethrow 22 d)) ()))
    (if 23 (bin eq i32 (local c) (i32 1)) ((rethrow 23 c)) ())
    (set 24 (local sum) (bin add i32 (local sum) (bin mul i32 (local c) (i32 1000)))))
  (return 25 (local sum)))
(fn bare (params (value x i32)) (returns i32)
  (return 27 (call mid (local x))))
";
    let calls = [
        ("tried,4", "= 26"),
        ("tried,-1", "= -5"),
        ("tried,0", "stop 4"),
        ("tried,7", "stop 3"),
        ("twice,5", "= 5304"),
        ("twice,0", "stop 20"),
        ("bare,4", "= 26"),
        ("bare,-1", "stop 3 bad"),
        ("bare,0", "stop 4"),
    ];
    let names = ["tried", "twice", "bare"];
    let island = crate::fusion::island(trees, &names).unwrap();
    // With nothing folded, what `tried` calls is the copies that give their stop back.
    let plain = crate::emit(&format!("{trees}{}", names.map(|name| format!("(fn x.{name} entry (params (value x i32)) (returns i32) (return 0 (call {name} (local x))))")).join("")), false, Some(false)).unwrap().bytes;
    if !has_node() {
        return;
    }
    let out = super::folder("flow-trees");
    for (name, module, prefix) in [("island", island, ""), ("plain", plain, "x.")] {
        let path = out.join(format!("{name}.wasm"));
        std::fs::write(&path, module).unwrap();
        let node = run(Command::new("node")
            .arg(here().join("flow.mjs"))
            .arg(&path)
            .args(calls.iter().map(|(call, _)| format!("{prefix}{call}"))));
        let wanted: String = calls.iter().map(|(call, gives)| format!("{prefix}{call} {gives}\n")).collect();
        assert_eq!(node, wanted, "{name}");
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// The .NET side's lines of one class's calls, and Fusion's module of `trees` run in node
/// on the same calls: every call gives the same number; where .NET throws, Fusion stops on
/// the line the .NET host would name, and where the stop says something it is the host's
/// words. How many stops there were, and how many of them said something.
#[cfg(feature = "dotnet")]
pub(super) fn held_to_dotnet(
    dotnet: &str,
    class: &str,
    trees: &str,
    out: &std::path::Path,
) -> Option<(usize, usize)> {
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with(class)).collect();
    let mut alone: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    alone.sort_unstable();
    alone.dedup();
    let module = crate::fusion::island(trees, &alone).unwrap();
    if !has_node() {
        return None;
    }
    let path = out.join("module.wasm");
    std::fs::write(&path, module).unwrap();
    let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
    let node = run(Command::new("node").arg(here().join("flow.mjs")).arg(&path).args(calls));
    assert_eq!(node.lines().count(), dotnet.len(), "{node}");
    let (mut stops, mut said) = (0, 0);
    for (theirs, ours) in dotnet.iter().zip(node.lines()) {
        let stopped = ours.split(' ').nth(1) == Some("stop");
        stops += usize::from(stopped);
        // A stop with nothing said is one of .NET's own exceptions: its line is held.
        if stopped && ours.split(' ').count() == 3 {
            assert!(theirs.starts_with(&format!("{ours} ")), "{theirs}\n{ours}");
        } else {
            said += usize::from(stopped);
            assert_eq!(ours, *theirs);
        }
    }
    Some((stops, said))
}

/// `flow.cs` against .NET, call by call: what each method gives, the line each stop names
/// and what it says, and what the class keeps after a stop (a `finally` runs before the
/// step stops). `flow.ir` is held to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn what_a_step_throws_catches_and_lets_go_of_is_what_dotnet_gives_line_and_words() {
    let Some((out, walked)) = super::walk("flow-walk") else { return };
    let source = here().join("flow.cs").to_string_lossy().into_owned();
    let (finished, said) = walked(&source, &out.join("flow.ir"), &[]);
    assert!(finished, "{said}");
    assert_eq!(
        std::fs::read_to_string(out.join("flow.ir")).unwrap(),
        include_str!("flow.ir"),
        "flow.ir is stale; inspect the walk's changes before updating it"
    );
    let sources = format!("{source}+{}", here().join("RunFlow.cs").to_string_lossy());
    let (finished, dotnet) = walked(&sources, &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    assert_eq!(dotnet.lines().filter(|line| line.starts_with("flow_")).count(), 120, "{dotnet}");
    // 34 stops; the 12 that say nothing are .NET's own: an `ArgumentNullException` made of a
    // name or of a `lock` on none, divisions by zero and indexes past the end.
    if let Some(counted) = held_to_dotnet(&dotnet, "flow_", include_str!("flow.ir"), &out) {
        assert_eq!(counted, (34, 22));
    }
    // The engine refusing a call is caught as `EngineError` is, where the call is and from a
    // method below; not caught, it stops the step on the line that asked. No .NET here:
    // node's stand-in for the engine refuses, and what .NET does with a refusal is its
    // library's `throw new EngineError` (`dotnet/lib/Calls.cs`).
    let asking =
        crate::fusion::island(include_str!("flow.ir"), &["flow_asked", "flow_unasked", "flow_trail"])
            .unwrap();
    let path = out.join("asking.wasm");
    std::fs::write(&path, asking).unwrap();
    let calls =
        ["flow_asked,1", "flow_trail", "flow_asked,0", "flow_trail", "flow_unasked,1", "flow_unasked,0"];
    let node = run(Command::new("node").arg(here().join("flow.mjs")).arg(&path).args(calls));
    let asked =
        1 + include_str!("flow.cs").lines().position(|line| line.contains("static int Found")).unwrap();
    assert_eq!(
        node,
        format!("flow_asked,1 = 10\nflow_trail = 2\nflow_asked,0 = -1\nflow_trail = 12\nflow_unasked,1 = 7\nflow_unasked,0 stop {asked}\n")
    );
    std::fs::remove_dir_all(out).unwrap();
}

/// `lift.cs` against .NET, call by call: functions inside methods, what they read and write
/// of the method around them, and delegates of lambdas, methods and functions inside, kept
/// in names, lists, arrays and an object, given back by a method and called after it;
/// a call of none stops on .NET's line. `lift.ir` is held to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn functions_inside_methods_and_delegates_give_what_dotnet_gives() {
    let Some((out, walked)) = super::walk("lift-walk") else { return };
    let source = here().join("lift.cs").to_string_lossy().into_owned();
    let (finished, said) = walked(&source, &out.join("lift.ir"), &[]);
    assert!(finished, "{said}");
    assert_eq!(
        std::fs::read_to_string(out.join("lift.ir")).unwrap(),
        include_str!("lift.ir"),
        "lift.ir is stale; inspect the walk's changes before updating it"
    );
    // No indirect call: a delegate's call is its type's chooser, and the module has no table.
    assert!(include_str!("lift.ir").contains("(fn invoke.Func<i32,i32> "));
    let sources = format!("{source}+{}", here().join("RunLift.cs").to_string_lossy());
    let (finished, dotnet) = walked(&sources, &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    assert_eq!(dotnet.lines().filter(|line| line.starts_with("lift_")).count(), 70, "{dotnet}");
    // Eight stops. Four are .NET's own and say nothing: a call of no delegate, after what
    // it was given was worked out, a division by zero inside a lambda, after its `finally`,
    // no delegate handed to the library, and a division by zero in a method a sort compares
    // by. Four say what .NET's sort says of what comparing threw, on the sort's line.
    if let Some(counted) = held_to_dotnet(&dotnet, "lift_", include_str!("lift.ir"), &out) {
        assert_eq!(counted, (8, 4));
    }
    std::fs::remove_dir_all(out).unwrap();
}
