use crate::{emit, fixtures::FIXTURES, oracle, trees};
use std::path::{Path, PathBuf};
use std::process::Command;

// The script's own generics and `Dictionary`, against .NET (`generic.cs`).
#[path = "generic.rs"]
mod generic;
// More of the language, and texts made while a method runs, against .NET (`more.cs`).
#[path = "more.rs"]
mod more;
// .NET's library as the engine's own C#, against .NET on what a seed draws (`lib.cs`).
#[path = "lib.rs"]
mod lib;
// Every kind of operation the compiler has, compiled, refused, never met or open (`kinds.txt`).
#[cfg(feature = "dotnet")]
#[path = "kinds.rs"]
mod kinds;
// The collector of the persistent heap, against .NET (`collect.cs`).
#[path = "collect.rs"]
mod collect;
// What a step throws and catches, and what it lifts out of a method (`flow.cs`, `lift.cs`).
#[path = "flow.rs"]
mod flow;
#[path = "reach.rs"]
mod reach;
// A data file's table and its loaders, against .NET (`table.cs`).
#[path = "table.rs"]
mod table;
// What a second outside reading found (`sound2.cs`).
#[path = "sound2.rs"]
mod sound2;
// The edges of what the optimiser proves, against .NET (`sure.cs`).
#[path = "sure.rs"]
mod sure;
// Random loops over arrays, lists and small objects, against .NET (`loops.rs`).
#[cfg(feature = "dotnet")]
#[path = "loops.rs"]
mod loops;
// A bundle of two parts handed by `ref`, against .NET (`bundle.cs`).
#[path = "bundle.rs"]
mod bundle;
// What a loop four rows at a time takes beyond `wide.cs`, and rows it looks up (`lanes.cs`, `looked.cs`).
mod lanes;
mod looked;
// .NET's own vectors written by hand, against .NET (`simd.cs`).
#[path = "simd.rs"]
mod simd;
// Coroutines and jobs (`async Job`), pass by pass, against .NET (`coroutines.cs`, `jobs.cs`).
#[path = "coroutines.rs"]
mod coroutines;
mod jobs;
// `Stack<T>`, a list used from its end, against .NET (`stacks.cs`).
#[path = "stacks.rs"]
mod stacks;
// `StringBuilder`, a list of characters, against .NET (`builders.cs`).
#[path = "builders.rs"]
mod builders;
// musl's maths in C#, against the `libm` crate and .NET (`musl.cs`).
#[path = "musl.rs"]
mod musl;
// Arrays and lists four rows at a time, against .NET (`rows.cs`).
#[path = "rows.rs"]
mod rows;
// A text's start and end by culture, against .NET on both its routes (`starts.cs`).
#[path = "starts.rs"]
mod starts;
// The engine's `Parallel` against .NET on 1, 2, 4 and 8 threads (`parallel.cs`).
#[path = "parallel.rs"]
mod parallel;
// A `ref` to a place a method chose or was handed, against .NET (`refs.cs`).
#[path = "refs.rs"]
mod refs;
// A whole game of two scripts through its door in node (`door.mjs`).
#[path = "door.rs"]
mod door;
// What Fusion's code costs, for a person (`speed.cs`).
#[path = "speed.rs"]
mod speed;

fn folder(name: &str) -> PathBuf {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost-fusion-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    path
}
fn here() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fusion_oracle")
}
fn run(command: &mut Command) -> String {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{command:?}\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}
fn has_node() -> bool {
    if Command::new("node").arg("--version").output().is_ok_and(|out| out.status.success()) {
        return true;
    }
    eprintln!("skipped Fusion's node comparisons: node is not on PATH");
    false
}
fn write(out: &Path, name: &str, source: &str, vectors: bool, folding: bool) -> PathBuf {
    let emitted = emit(source, vectors, Some(folding)).unwrap();
    let path = out.join(format!("{name}.wasm"));
    std::fs::write(&path, emitted.bytes).unwrap();
    let takes = emitted
        .entries
        .iter()
        .map(|(name, takes)| format!("{name}: {}\n", takes.join(", ")))
        .collect::<String>();
    std::fs::write(path.with_extension("wasm.takes"), takes).unwrap();
    path
}
fn differ(a: &Path, b: &Path) -> String {
    run(Command::new("node").arg(here().join("differ.mjs")).arg(a).arg(b))
}

fn compared_source(name: &str, source: &str) -> String {
    // The early sim trees mark only Step; exercise Move as an entry too, as the
    // prototype's measured modules did. Their original text/hash stays intact.
    if matches!(name, "sim" | "sim2") {
        crate::fixtures::sim_entries(source)
    } else {
        source.to_owned()
    }
}

const HASHES:&str="all_ints: 922f13dda0590024 (65 runs stop)\nall_floats: 172b6073520cb020 (0 runs stop)\nall_structs: cffdc93ff0551564 (0 runs stop)\nall_stops: a34d0a872656e3b0 (402 runs stop)\n";

/// What `Plan.Check` of `rules.cs` gives over its seeds, under .NET and compiled by Fusion.
/// How many calls `RunStatics.cs` makes, and the line of `statics.cs` .NET throws on.
#[cfg(feature = "dotnet")]
const STATICS_CALLS: usize = 62;
#[cfg(feature = "dotnet")]
const STATICS_STOP: u32 = 74;
const RULES: &str = "rules: 2a936bc5, first da6ebb5f 12939859\n";

#[test]
fn a_long_divided_by_zero_stops_on_its_line_and_so_does_the_one_division_it_cannot_hold() {
    let trees = "(fn div (params (value a i64) (value b i64)) (returns i64) (return 3 (bin div i64 (local a) (local b))))
        (fn rem (params (value a i64) (value b i64)) (returns i64) (return 4 (bin rem i64 (local a) (local b))))
        (fn udiv (params (value a u64) (value b u64)) (returns u64) (return 5 (bin div u64 (local a) (local b))))";
    let module = crate::fusion::island(trees, &["div", "rem", "udiv"]).unwrap();
    if !has_node() {
        return;
    }
    let out = folder("long");
    let path = out.join("long.wasm");
    std::fs::write(&path, module).unwrap();
    // The smallest by -1 is one more than a `long` holds: C# throws for `/` and for `%`.
    assert_eq!(
        run(Command::new("node").arg(here().join("long.mjs")).arg(&path)),
        "div -3, rem -1, div -9223372036854775808, rem 0, udiv 6148914691236517205, udiv 0, \
         div stops at 3, rem stops at 4, udiv stops at 5, div stops at 3, rem stops at 4\n"
    );
    std::fs::remove_dir_all(out).unwrap();
}

/// The one place Fusion reads a float's bits is its own remainder (`prelude.ir`), of two
/// floats and of two doubles, which `emit/held.rs` lets through on this: a not-a-number of
/// any sign and payload, on either side, gives a not-a-number and nothing else. Held
/// folded into its caller and not.
#[test]
fn the_remainder_answers_a_not_a_number_for_every_not_a_number_whatever_its_bits() {
    if !has_node() {
        return;
    }
    let trees = "(fn rem entry (params (value a u32) (value b u32)) (returns u32)
        (return 1 (bits f32 u32 (bin rem f32 (bits u32 f32 (local a)) (bits u32 f32 (local b))))))
        (fn rem64 entry (params (value a u64) (value b u64)) (returns u64)
        (return 2 (bits f64 u64 (bin rem f64 (bits u64 f64 (local a)) (bits u64 f64 (local b))))))";
    let out = folder("rem");
    for folding in [false, true] {
        let path = write(&out, "rem", trees, true, folding);
        assert_eq!(
            run(Command::new("node").arg(here().join("rem.mjs")).arg(&path)),
            "342 pairs of floats and 342 of doubles with a not-a-number: every answer a not-a-number\n",
            "folded: {folding}"
        );
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// A game's own trees never cast a number's bits: `game` refuses them, so that the cast in
/// the list of what Fusion writes (`emit/held.rs`) is the remainder's alone.
#[test]
fn a_game_s_trees_may_not_cast_a_number_s_bits() {
    let trees = "(struct Game (N u32))
        (fn step entry (params (value dt f32) (state g Game)) (returns)
          (set 7 (kept g N) (bits f32 u32 (local dt))))
        (step step)";
    let refused = crate::fusion::game("", &[("main.cs", trees)]).err().expect("refused");
    assert_eq!(
        refused,
        "main.cs: line 3: the trees cast a number's bits, which no game's code may; this is a fault of the engine's"
    );
    // Nor make a whole number of an address: only the trees the engine writes to keep the
    // static fields do (`fusion/kept.rs`), so the escape proof stands for every script.
    for form in ["(addr (local at))", "(as Pond (i32 8))", "(area 1)"] {
        let trees = format!(
            "(class Pond (W i32))
            (fn step entry (params (value dt f32)) (returns)
              (let 2 at Pond (newobject Pond))
              (do 3 {form}))
            (step step)"
        );
        let refused = crate::fusion::game("", &[("main.cs", &trees)]).err().expect("refused");
        assert!(refused.starts_with("main.cs: line 4: the trees cast a number's bits"), "{form}: {refused}");
    }
}

/// What a script's static fields hold is handed out by the module's door and put back
/// from the same numbers, whatever they hold: the door has the two steps for each script
/// that has any, and a script with none has neither (its description says no `saves`).
#[test]
fn a_module_with_static_fields_has_the_door_s_steps_that_keep_them() {
    let kept = "(struct Pt (X f32) (Y f32))
        (class Node (At Pt) (Next Node) (Tags str[]))
        (static Keeps.count i64)
        (static Keeps.first Node)
        (static Keeps.all Node[+])
        (fn keeps_init (params) (returns) (set 1 (static Keeps.count) (i64 5)))
        (init keeps_init)
        (fn keeps_step entry (params (value dt f32)) (returns)
          (set 9 (static Keeps.count) (bin add i64 (static Keeps.count) (i64 1))))
        (step keeps_step)";
    let plain = "(fn plain_step entry (params (value dt f32)) (returns)) (step plain_step)";
    let game = crate::fusion::game("", &[("keeps.cs", kept), ("plain.cs", plain)]).expect("compiles");
    assert!(game.descriptions[0].lines().any(|line| line == "saves"), "{}", game.descriptions[0]);
    assert!(!game.descriptions[1].lines().any(|line| line == "saves"), "{}", game.descriptions[1]);
    assert!(game.descriptions.iter().all(|one| one.contains("\nstatics ") && one.contains("\narena ")));
}

#[test]
fn rules_with_no_mark_compile_and_node_holds_them_to_dotnet() {
    let source = include_str!("rules.ir");
    let module = crate::fusion::island(source, &["plan_check"]).unwrap();
    // Every method of the script is in the trees: none was left out for what it has.
    for name in ["board_midx", "board_get_area", "board_spotat", "plan_stride", "plan_boats", "plan_ahead"] {
        assert!(source.contains(&format!("(fn {name} ")), "{name} is not compiled");
    }
    if !has_node() {
        return;
    }
    let out = folder("rules");
    let path = out.join("rules.wasm");
    std::fs::write(&path, module).unwrap();
    assert_eq!(run(Command::new("node").arg(here().join("rules.mjs")).arg(&path)), RULES);
    std::fs::remove_dir_all(out).unwrap();
}

#[test]
fn node_holds_four_rows_and_folding_to_plain_and_plain_to_dotnet() {
    if !has_node() {
        return;
    }
    let out = folder("differ");
    for (name, source) in FIXTURES {
        let source = compared_source(name, source);
        let source = source.as_str();
        let wide = write(&out, name, source, true, true);
        let plain = write(&out, &format!("{name}-plain"), source, false, true);
        let calls = write(&out, &format!("{name}-calls"), source, false, false);
        eprintln!("{}", differ(&wide, &plain));
        eprintln!("{}", differ(&plain, &calls));
        if name == "all" {
            assert_eq!(run(Command::new("node").arg(here().join("hashall.mjs")).arg(&plain)), HASHES);
        }
    }
    std::fs::remove_dir_all(out).unwrap();
}

#[test]
fn the_rust_compiler_is_an_independent_oracle() {
    if !has_node() {
        return;
    }
    let target = Command::new("rustc")
        .args(["--print", "target-libdir", "--target", "wasm32-unknown-unknown"])
        .output();
    let available = target.ok().filter(|out| out.status.success()).is_some_and(|out| {
        let path = String::from_utf8_lossy(&out.stdout);
        std::fs::read_dir(path.trim()).is_ok_and(|mut files| {
            files.any(|entry| {
                entry.is_ok_and(|entry| entry.file_name().to_string_lossy().starts_with("libcore-"))
            })
        })
    });
    if !available {
        eprintln!("skipped Fusion's independent oracle: rustc with wasm32-unknown-unknown is not installed");
        return;
    }
    let out = folder("oracle");
    // Not `lanes`: the printer has no rounding and no lesser or greater with no library,
    // and `lanes.cs` is held to .NET itself, every entry (`lanes.rs`); nor `simd`, whose
    // vectors the printer has not, held the same way (`simd.rs`); nor `turns`, musl's sine
    // and cosine, held to the `libm` crate (`musl.rs`).
    for (name, source) in
        FIXTURES.into_iter().filter(|(name, _)| !matches!(*name, "lanes" | "simd" | "turns"))
    {
        let source = compared_source(name, source);
        let source = source.as_str();
        let wide = write(&out, name, source, true, true);
        let printed = out.join(format!("{name}.rs"));
        std::fs::write(&printed, oracle::print(&trees(source)).unwrap()).unwrap();
        let module = out.join(format!("{name}-oracle.wasm"));
        run(Command::new("bash").arg(here().join("oracle.sh")).arg(&printed).arg(&module));
        eprintln!("{}", differ(&wide, &module));
    }
    std::fs::remove_dir_all(out).unwrap();
}

#[cfg(feature = "dotnet")]
#[test]
fn main_walks_trees_and_dotnet_hashes_are_not_stale() {
    if !Command::new("dotnet")
        .arg("--list-sdks")
        .output()
        .is_ok_and(|out| out.status.success() && !out.stdout.is_empty())
    {
        eprintln!("skipped Fusion's walk and runtime oracle: the .NET SDK is not on PATH");
        return;
    }
    let out = folder("walk");
    run(Command::new("bash").arg(here().join("walk.sh")).arg(&out));
    let compiler = std::fs::read_to_string(out.join("compiler.txt")).unwrap();
    for name in ["all", "step", "wide"] {
        let written = out.join(format!("{name}.ir"));
        run(Command::new("dotnet")
            .arg(out.join("Walk.dll"))
            .arg(compiler.trim())
            .arg(out.join("references.rsp"))
            .arg(out.join("Coldwave.Generator.dll"))
            .arg(here().join("schema.txt"))
            .arg(here().join(format!("{name}.cs")))
            .arg(&written));
        assert_eq!(
            std::fs::read_to_string(written).unwrap(),
            std::fs::read_to_string(here().join(format!("{name}.ir"))).unwrap(),
            "{name}.ir is stale; inspect the walk's changes before updating it"
        );
    }
    // The rules with no mark: every method tried, and what .NET makes of them.
    let walked = |sources: String, written: &Path, more: &[&str]| {
        run(Command::new("dotnet")
            .arg(out.join("Walk.dll"))
            .arg(compiler.trim())
            .arg(out.join("references.rsp"))
            .arg(out.join("Coldwave.Generator.dll"))
            .arg(here().join("schema.txt"))
            .arg(sources)
            .arg(written)
            .args(more))
    };
    let rules = here().join("rules.cs").to_string_lossy().into_owned();
    let verdicts = walked(rules.clone(), &out.join("rules.ir"), &["--auto"]);
    assert_eq!(
        std::fs::read_to_string(out.join("rules.ir")).unwrap(),
        include_str!("rules.ir"),
        "rules.ir is stale; inspect the walk's changes before updating it"
    );
    let ours: Vec<&str> = verdicts.lines().filter(|line| line.starts_with("rules.cs\t")).collect();
    assert_eq!(ours.len(), 19, "{verdicts}");
    assert!(ours.iter().all(|line| line.ends_with("\tcompiled alone")), "{verdicts}");
    let ran = walked(
        format!("{rules}+{}", here().join("RunRules.cs").to_string_lossy()),
        &out.join("ran.ir"),
        &["--run", "--auto"],
    );
    assert!(ran.ends_with(RULES), "the kept .NET line of the rules is stale: {ran}");
    // A struct's method that changes it gives its new value back beside what it returns.
    for (method, verdict) in [
        ("Tally.Bump", "compiled alone"),
        ("Tally.Twice", "compiled alone"),
        ("Tally.Both", "compiled alone"),
    ] {
        assert!(ran.contains(&format!("\t{method}\t{verdict}")), "{method}: {ran}");
    }
    let sources =
        format!("{}+{}", here().join("all.cs").to_string_lossy(), here().join("RunAll.cs").to_string_lossy());
    let hashes = run(Command::new("dotnet")
        .arg(out.join("Walk.dll"))
        .arg(compiler.trim())
        .arg(out.join("references.rsp"))
        .arg(out.join("Coldwave.Generator.dll"))
        .arg(here().join("schema.txt"))
        .arg(sources)
        .arg(out.join("run.ir"))
        .arg("--run"));
    assert_eq!(hashes, HASHES, "the kept .NET hashes are stale");
    std::fs::remove_dir_all(out).unwrap();
}

/// A run of the walk: the sources, the trees written, more words; whether it finished
/// well, and what it printed.
#[cfg(feature = "dotnet")]
trait Walked: Fn(&str, &Path, &[&str]) -> (bool, String) {}
#[cfg(feature = "dotnet")]
impl<T: Fn(&str, &Path, &[&str]) -> (bool, String)> Walked for T {}

/// The walk built from the repository's generator, in a folder of its own, and a way to
/// run it: the schema, the sources (`+` between them), the trees written, more words; what
/// it printed, and whether it finished well.
#[cfg(feature = "dotnet")]
fn walk(name: &str) -> Option<(PathBuf, impl Walked)> {
    if !Command::new("dotnet")
        .arg("--list-sdks")
        .output()
        .is_ok_and(|out| out.status.success() && !out.stdout.is_empty())
    {
        eprintln!("skipped {name}: the .NET SDK is not on PATH");
        return None;
    }
    let out = folder(name);
    run(Command::new("bash").arg(here().join("walk.sh")).arg(&out));
    let compiler = std::fs::read_to_string(out.join("compiler.txt")).unwrap();
    let at = out.clone();
    let walked = move |sources: &str, written: &Path, more: &[&str]| {
        let output = Command::new("dotnet")
            .arg(at.join("Walk.dll"))
            .arg(compiler.trim())
            .arg(at.join("references.rsp"))
            .arg(at.join("Coldwave.Generator.dll"))
            .arg(here().join("schema.txt"))
            .arg(sources)
            .arg(written)
            .args(more)
            // A source named from here is the same name on every machine: the walk writes
            // a file's name into a `World.Print`, and `calls.ir` holds it.
            .current_dir(here())
            .output()
            .unwrap();
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr),
        )
    };
    Some((out, Box::new(walked)))
}

/// The must-refuse corpus: one C# file for each thing Fusion must refuse, its first line
/// the refusal expected, word for word. Each is refused, with that line among what is said.
#[cfg(feature = "dotnet")]
#[test]
fn every_file_of_the_must_refuse_corpus_is_refused_with_its_reason() {
    let Some((out, walked)) = walk("refuse") else { return };
    let mut files: Vec<PathBuf> = std::fs::read_dir(here().join("refuse"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "cs"))
        .collect();
    files.sort();
    assert!(files.len() >= 25, "{files:?}");
    // The kind of operation each file is refused at, for the audit of kinds.
    let mut refused = Vec::new();
    for (file, walk) in files.iter().zip(kinds::each(&walked, &files, &out)) {
        let source = std::fs::read_to_string(file).unwrap();
        let reason = source.lines().next().unwrap().strip_prefix("// Fusion refuses: ").unwrap();
        let name = file.file_name().unwrap().to_string_lossy();
        let (finished, said) = walk;
        assert!(!finished, "{name} was not refused: {said}");
        assert!(said.lines().any(|line| line == format!("{name} {reason}")), "{name}: {said}");
        refused.extend(said.lines().filter(|line| line.starts_with("refused ")).map(str::to_owned));
    }
    kinds::audit(&walked, &out, &refused);
    std::fs::remove_dir_all(out).unwrap();
}

/// What a step makes, from the step's arena (`heap.cs`): every method under .NET and as
/// Fusion's module in node gives the same number, and stops on the line where .NET throws.
/// `heap.ir` is held to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn the_arena_s_methods_give_what_dotnet_gives_and_stop_where_it_throws() {
    let Some((out, walked)) = walk("arena-walk") else { return };
    let source = here().join("heap.cs").to_string_lossy().into_owned();
    let (finished, said) = walked(&source, &out.join("heap.ir"), &["--auto"]);
    assert!(
        finished
            && said
                .lines()
                .filter(|line| line.starts_with("heap.cs\t"))
                .all(|line| line.contains("\tcompiled")),
        "{said}"
    );
    assert_eq!(
        std::fs::read_to_string(out.join("heap.ir")).unwrap(),
        include_str!("heap.ir"),
        "heap.ir is stale; inspect the walk's changes before updating it"
    );
    let sources = format!("{source}+{}", here().join("RunHeap.cs").to_string_lossy());
    let (finished, dotnet) = walked(&sources, &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("heap_")).collect();
    assert_eq!(dotnet.len(), 30, "{dotnet:?}");
    let alone: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    let module = crate::fusion::island(include_str!("heap.ir"), &alone).unwrap();
    if !has_node() {
        return;
    }
    let path = out.join("heap.wasm");
    std::fs::write(&path, module).unwrap();
    let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
    let node = run(Command::new("node").arg(here().join("heap.mjs")).arg(&path).args(calls));
    // The lines .NET throws on, as heap.cs has them.
    let lines = [
        ("outside,3", 158),
        ("outside,-1", 158),
        ("none,0", 164),
        ("changed,4", 170),
        ("negative,3", 176),
        ("nothing,5", 183),
        ("rewritten,3", 190),
    ];
    for (theirs, ours) in dotnet.iter().zip(node.lines()) {
        match theirs.strip_suffix(" stop") {
            Some(call) => {
                let line = lines.iter().find(|(name, _)| format!("heap_{name}") == call).unwrap().1;
                assert_eq!(ours, format!("{call} stop {line}"), "{theirs}");
            }
            None => assert_eq!(ours, *theirs),
        }
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// Static fields (`statics.cs`): what the classes keep goes on from call to call, each
/// method under .NET and as Fusion's module in node gives the same number, and a stop is on
/// the line where .NET throws. `statics.ir` is held to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn static_fields_keep_what_dotnet_keeps_from_call_to_call() {
    let Some((out, walked)) = walk("statics-walk") else { return };
    let source = here().join("statics.cs").to_string_lossy().into_owned();
    let (finished, said) = walked(&source, &out.join("statics.ir"), &[]);
    assert!(finished, "{said}");
    assert_eq!(
        std::fs::read_to_string(out.join("statics.ir")).unwrap(),
        include_str!("statics.ir"),
        "statics.ir is stale; inspect the walk's changes before updating it"
    );
    let sources = format!("{source}+{}", here().join("RunStatics.cs").to_string_lossy());
    let (finished, dotnet) = walked(&sources, &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet
        .lines()
        .filter(|line| {
            ["statics_", "base_", "shelf_", "order_", "kb_", "kc_", "sized_"]
                .iter()
                .any(|class| line.starts_with(class))
        })
        .collect();
    assert_eq!(dotnet.len(), STATICS_CALLS, "{dotnet:?}");
    let mut alone: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    alone.sort_unstable();
    alone.dedup();
    let module = crate::fusion::island(include_str!("statics.ir"), &alone).unwrap();
    if !has_node() {
        return;
    }
    let path = out.join("statics.wasm");
    std::fs::write(&path, module).unwrap();
    let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
    let node = run(Command::new("node").arg(here().join("statics.mjs")).arg(&path).args(calls));
    assert_eq!(node.lines().count(), dotnet.len(), "{node}");
    for (theirs, ours) in dotnet.iter().zip(node.lines()) {
        match theirs.strip_suffix(" stop") {
            // The one line .NET throws on, as statics.cs has it: a division by zero.
            Some(call) => assert_eq!(ours, format!("{call} stop {STATICS_STOP}"), "{theirs}"),
            None => assert_eq!(ours, *theirs),
        }
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// Classes above classes (`virt.cs`): abstract, virtual and override methods and
/// properties, interfaces, `base.`, constructors handing on, `is`, `as`, casts and type
/// patterns. Every method under .NET and as Fusion's module in node gives the same number,
/// and stops on the line where .NET throws. `virt.ir` is held to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn virtual_calls_interfaces_and_casts_give_what_dotnet_gives_and_stop_where_it_throws() {
    let Some((out, walked)) = walk("virt-walk") else { return };
    let source = here().join("virt.cs").to_string_lossy().into_owned();
    let (finished, said) = walked(&source, &out.join("virt.ir"), &["--auto"]);
    let verdicts: Vec<&str> = said.lines().filter(|line| line.starts_with("virt.cs\t")).collect();
    assert!(
        finished && verdicts.len() == 45 && verdicts.iter().all(|line| line.contains("\tcompiled")),
        "{said}"
    );
    assert_eq!(
        std::fs::read_to_string(out.join("virt.ir")).unwrap(),
        include_str!("virt.ir"),
        "virt.ir is stale; inspect the walk's changes before updating it"
    );
    let sources = format!("{source}+{}", here().join("RunVirt.cs").to_string_lossy());
    let (finished, dotnet) = walked(&sources, &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("virt_")).collect();
    assert_eq!(dotnet.len(), 38, "{dotnet:?}");
    let mut alone: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    alone.dedup();
    let module = crate::fusion::island(include_str!("virt.ir"), &alone).unwrap();
    if !has_node() {
        return;
    }
    let path = out.join("virt.wasm");
    std::fs::write(&path, module).unwrap();
    let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
    let node = run(Command::new("node").arg(here().join("heap.mjs")).arg(&path).args(calls));
    // The lines .NET throws on, as virt.cs has them: a cast that fails, and a call of null.
    let lines = [("cast,0", 174), ("cast,1", 174), ("nothing,5", 188)];
    let mut stops = 0;
    for (theirs, ours) in dotnet.iter().zip(node.lines()) {
        match theirs.strip_suffix(" stop") {
            Some(call) => {
                let line = lines.iter().find(|(name, _)| format!("virt_{name}") == call).unwrap().1;
                assert_eq!(ours, format!("{call} stop {line}"), "{theirs}");
                stops += 1;
            }
            None => assert_eq!(ours, *theirs),
        }
    }
    assert_eq!((stops, node.lines().count()), (lines.len(), dotnet.len()), "{node}");
    std::fs::remove_dir_all(out).unwrap();
}

/// Where C# says more than the trees once did (`sound.cs`): two types of one name, a call
/// through a constraint, `is` of a generic class, a `byte` that wraps, the order a call's
/// values are worked out in against its null check, its `ref`s and its `out`s, a `case`
/// beside `default`, a constant that is not a number, a constructor above with values of its
/// own, a loop whose end moves. Every method under .NET and as Fusion's module in node gives
/// the same number, and stops on the line where .NET throws. `sound.ir` is held to the walk
/// byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn what_csharp_says_of_names_order_and_bytes_is_what_dotnet_gives() {
    let Some((out, walked)) = walk("sound-walk") else { return };
    let source = here().join("sound.cs").to_string_lossy().into_owned();
    let (finished, said) = walked(&source, &out.join("sound.ir"), &["--auto"]);
    let verdicts: Vec<&str> = said.lines().filter(|line| line.starts_with("sound.cs\t")).collect();
    assert!(
        finished && verdicts.len() == 64 && verdicts.iter().all(|line| line.contains("\tcompiled")),
        "{said}"
    );
    assert_eq!(
        std::fs::read_to_string(out.join("sound.ir")).unwrap(),
        include_str!("sound.ir"),
        "sound.ir is stale; inspect the walk's changes before updating it"
    );
    let sources = format!("{source}+{}", here().join("RunSound.cs").to_string_lossy());
    let (finished, dotnet) = walked(&sources, &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("same_")).collect();
    assert_eq!(dotnet.len(), 85, "{dotnet:?}");
    let mut alone: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    alone.dedup();
    let module = crate::fusion::island(include_str!("sound.ir"), &alone).unwrap();
    if !has_node() {
        return;
    }
    let path = out.join("sound.wasm");
    std::fs::write(&path, module).unwrap();
    let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
    let node = run(Command::new("node").arg(here().join("heap.mjs")).arg(&path).args(calls));
    // The lines .NET throws on, as sound.cs has them: inside what a call of null was given
    // (worked out before the call finds the null), and a call of null given nothing that runs.
    let at = |text: &str| 1 + include_str!("sound.cs").lines().position(|line| line.contains(text)).unwrap();
    let (given, call) = (at("throw new InvalidOperationException"), at("default: return none!.Take(which)"));
    let mut stops = 0;
    for (theirs, ours) in dotnet.iter().zip(node.lines()) {
        match theirs.strip_suffix(" stop") {
            Some(stopped) => {
                let line = if stopped == "same_nulled,7" { call } else { given };
                assert_eq!(ours, format!("{stopped} stop {line}"), "{theirs}");
                stops += 1;
            }
            None => assert_eq!(ours, *theirs),
        }
    }
    assert_eq!((stops, node.lines().count()), (16, dotnet.len()), "{node}");
    std::fs::remove_dir_all(out).unwrap();
}

/// What a step asks of the engine (`calls.cs`): `calls.ir` is held to the walk byte for
/// byte, and its module, run in node with a stand-in for the engine that writes every call
/// down, asks what `calls.txt` keeps: each call's number, line, numbers and texts, in order,
/// four rows at a time, one at a time and with nothing folded; a call the stand-in refuses
/// stops the step on the line that asked. The module brings in `engine.call` and
/// `engine.math` and nothing else but the memory. (That the engine then answers as it
/// answers .NET is held where there is an engine: `frost_remote`'s `session/fusion.rs`.)
#[cfg(feature = "dotnet")]
#[test]
fn a_step_s_calls_of_the_engine_are_its_library_s_number_for_number() {
    let Some((out, walked)) = walk("calls") else { return };
    let (finished, said) = walked("calls.cs", &out.join("calls.ir"), &[]);
    assert!(finished, "{said}");
    assert_eq!(
        std::fs::read_to_string(out.join("calls.ir")).unwrap(),
        include_str!("calls.ir"),
        "calls.ir is stale; inspect the walk's changes before updating it"
    );
    let game =
        crate::fusion::game(include_str!("schema.txt"), &[("calls.cs", include_str!("calls.ir"))]).unwrap();
    assert!(game.engine, "a module that asks the engine says so");
    let brought = |name: &[u8]| game.bytes.windows(name.len()).filter(|window| *window == name).count();
    assert_eq!((brought(b"\x06engine\x04call"), brought(b"\x06engine\x04math")), (1, 1));
    let plain =
        crate::fusion::game(include_str!("schema.txt"), &[("step.cs", include_str!("step.ir"))]).unwrap();
    assert!(!plain.engine && !plain.bytes.windows(6).any(|window| window == b"engine"));
    if !has_node() {
        return;
    }
    for (vectors, folding) in [(true, true), (false, true), (false, false)] {
        let module = write(&out, "calls", include_str!("calls.ir"), vectors, folding);
        let node = run(Command::new("node").arg(here().join("calls.mjs")).arg(&module));
        assert_eq!(node, include_str!("calls.txt"), "four rows at a time: {vectors}, folded: {folding}");
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// The engine's text (`src/fusion/text/Text.cs`) as `text.ir` keeps it: from what the walk
/// wrote, only the forms of `Text.cs` (its methods, its class and its shapes), each named as
/// the engine's own.
#[cfg(feature = "dotnet")]
fn engine_text(walked: &str) -> String {
    let (mut forms, mut depth, mut start) = (Vec::new(), 0, 0);
    for (at, c) in walked.char_indices() {
        if c == '(' {
            if depth == 0 {
                start = at;
            }
            depth += 1;
        } else if c == ')' {
            depth -= 1;
            if depth == 0 {
                forms.push(&walked[start..=at]);
            }
        }
    }
    let ours = |form: &&str| {
        ["(fn big_", "(fn fusiontext_", "(class Big ", "(struct R.big_", "(struct R.fusiontext_"]
            .iter()
            .any(|start| form.starts_with(start))
    };
    // Renamed at the start of a word only: `big_` and `fusiontext_` before a name, `Big` alone.
    let mut out = String::new();
    for form in forms.iter().filter(|form| ours(form)) {
        let mut word_start = true;
        let mut rest = *form;
        while let Some(c) = rest.chars().next() {
            let renamed = [("fusiontext_", "frost.text."), ("big_", "frost.big.")]
                .iter()
                .find(|(from, _)| word_start && rest.starts_with(from))
                .copied()
                .or_else(|| {
                    (word_start
                        && rest.starts_with("Big")
                        && !rest[3..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
                    .then_some(("Big", "frost.Big"))
                });
            if let Some((from, to)) = renamed {
                out.push_str(to);
                rest = &rest[from.len()..];
                word_start = false;
                continue;
            }
            out.push(c);
            word_start = !(c.is_alphanumeric() || c == '_' || c == '.');
            rest = &rest[c.len_utf8()..];
        }
        out.push('\n');
    }
    format!(
        "{}{out}",
        include_str!("../../src/fusion/text/text.ir")
            .lines()
            .take(4)
            .map(|line| format!("{line}\n"))
            .collect::<String>()
    )
}

/// `text.ir` is what the walk makes of `Text.cs`, byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn the_engine_s_text_is_its_csharp_as_the_walk_compiles_it() {
    let Some((out, walked)) = walk("text-walk") else { return };
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/fusion/text/Text.cs");
    let (finished, said) = walked(source.to_str().unwrap(), &out.join("raw.ir"), &["--auto", "--engine"]);
    let ours: Vec<&str> = said.lines().filter(|line| line.starts_with("Text.cs\t")).collect();
    assert!(finished && ours.iter().all(|line| line.contains("\tcompiled")), "{said}");
    let made = engine_text(&std::fs::read_to_string(out.join("raw.ir")).unwrap());
    let kept = include_str!("../../src/fusion/text/text.ir");
    if made != kept {
        let path = out.join("text.ir");
        std::fs::write(&path, made).unwrap();
        panic!(
            "text.ir is stale; inspect the walk's changes in {} before putting it in its place",
            path.display()
        );
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// Text as .NET writes it (`text.cs`), on a grid: 200,000 doubles each written six ways
/// (`ToString()` of a double and of a float, `F2`, `F0`, `F3`, `0.00`, `0.0000`, `$"..."`
/// of three), 10,000 whole numbers each written ten ways, and 7,500 strings joined, cut,
/// searched and compared. Each call's hash of every character, Fusion's module in node
/// against .NET under the invariant culture, as the engine's host runs C#.
#[cfg(feature = "dotnet")]
#[test]
fn text_is_written_as_dotnet_writes_it_on_a_grid() {
    let Some((out, walked)) = walk("text-grid") else { return };
    let source = here().join("text.cs").to_string_lossy().into_owned();
    let (finished, said) = walked(&source, &out.join("grid.ir"), &["--auto"]);
    assert!(finished, "{said}");
    let mut calls = Vec::new();
    for seed in 1..=25 {
        calls.push(format!("grid_wholes,{seed},400"));
        calls.push(format!("grid_strings,{seed},300"));
        calls.extend((0..8).map(|kind| format!("grid_doubles,{seed},{kind},1000")));
    }
    let sources = format!("{source}+{}", here().join("RunText.cs").to_string_lossy());
    let ran = Command::new("dotnet")
        .arg(out.join("Walk.dll"))
        .arg(std::fs::read_to_string(out.join("compiler.txt")).unwrap().trim())
        .arg(out.join("references.rsp"))
        .arg(out.join("Coldwave.Generator.dll"))
        .arg(here().join("schema.txt"))
        .arg(&sources)
        .arg(out.join("run.ir"))
        .args(["--run", "--auto"])
        .env("FROST_TEXT_CALLS", calls.join(" "))
        .output()
        .unwrap();
    let dotnet = String::from_utf8_lossy(&ran.stdout).into_owned();
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("grid_")).collect();
    assert_eq!(dotnet.len(), calls.len(), "{}", String::from_utf8_lossy(&ran.stderr));
    if !has_node() {
        return;
    }
    let module = crate::fusion::island(
        &std::fs::read_to_string(out.join("grid.ir")).unwrap(),
        &["grid_doubles", "grid_wholes", "grid_strings"],
    )
    .unwrap();
    let path = out.join("grid.wasm");
    std::fs::write(&path, module).unwrap();
    let node = run(Command::new("node").arg(here().join("heap.mjs")).arg(&path).args(&calls));
    assert_eq!(node.lines().collect::<Vec<_>>(), dotnet);
    std::fs::remove_dir_all(out).unwrap();
}

#[test]
fn all_three_sims_hold_the_published_600_step_checksums() {
    if !has_node() {
        return;
    }
    let out = folder("sim-checksum");
    for (index, expected) in [
        (0, "a2f54e194594f966 (turns 106875)"),
        (1, "0dea6700ce9cfad5 (turns 107099)"),
        (5, "dea9f340e84da7bd (turns 296835)"),
    ] {
        let module = if index == 5 {
            emit(FIXTURES[index].1, true, Some(true)).unwrap()
        } else {
            crate::fixtures::measured_sim(FIXTURES[index].1)
        };
        let path = out.join(format!("{}.wasm", FIXTURES[index].0));
        std::fs::write(&path, module.bytes).unwrap();
        let result = run(Command::new("node")
            .arg(here().join("checksum.mjs"))
            .arg(path)
            .arg(if index == 5 { "sim_step" } else { "step" }));
        assert_eq!(result, format!("checksum after 600 steps: {expected}\n"));
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// The same-result gate of Fusion native (docs/fusion-native.md): every fixture's module,
/// made into machine code the way an export makes it (wasm2c, this machine's C compiler,
/// the export's own flags), leaves what node leaves from the same module, on every entry
/// and all 480 runs of each: every word of the columns and of what is kept, with a float
/// that is not a number read as the one not-a-number, which is the world's rule after a
/// step. On a Mac with Rosetta the same C is also compiled for x86_64 and held to the
/// same lines: the processor family whose not-a-number has the other sign.
#[cfg(feature = "dotnet")]
#[test]
fn machine_code_leaves_what_node_leaves_on_this_processor_and_under_rosetta() {
    use frost_script::fusion_machine::{Machine, Target, CUTS, FLAGS};
    if !has_node() {
        return;
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => return eprintln!("skipped Fusion's machine code against node: {why}"),
    };
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_owned());
    let mac = std::env::consts::OS == "macos";
    let rosetta = mac
        && std::env::consts::ARCH == "aarch64"
        && Command::new("arch")
            .args(["-x86_64", "/usr/bin/true"])
            .output()
            .is_ok_and(|out| out.status.success());
    let processors: &[&str] = match (mac, rosetta) {
        (true, true) => &["arm64", "x86_64"],
        (true, false) => &[if std::env::consts::ARCH == "aarch64" { "arm64" } else { "x86_64" }],
        (false, _) => &[""],
    };
    if mac && !rosetta {
        eprintln!("Fusion's machine code was not held to node on x86_64: Rosetta is not installed");
    }
    // The kept struct's float words: `Last` (word 6, only `all` has it) and `Travelled`.
    let (floats, doubles) = ("40", "4");
    let out = folder("native");
    let mut entries = 0;
    // Chunks of sixteen rows, so that the rows here (up to 4,099) cross many of them.
    crate::fusion::passes::TEST_CHUNK_ROWS.with(|rows| rows.set(16));
    for (name, source) in FIXTURES {
        let source = compared_source(name, source);
        for vectors in [true, false] {
            let module = write(&out, name, &source, vectors, true);
            let node =
                run(Command::new("node").arg(here().join("words.mjs")).arg(&module).args([floats, doubles]));
            // Machine code's module, as an export makes it.
            let emitted = crate::emit_for(&source, vectors, Some(true), true).unwrap();
            // Twice: the C an export compiles, and the oracle's of the same module, where
            // every check is kept and a marked load or store that ends beyond what a
            // checked one reached ends the run (`csharp/covered.rs`).
            for held in [false, true] {
                let c = out.join(format!("{name}-c{}", if held { "-held" } else { "" }));
                let machine = if held { machine.clone().holding() } else { machine.clone() };
                machine.c_of(&emitted.bytes, &c).unwrap();
                // What each entry is called with, from what it takes.
                let mut glue = format!(
                "#define NENT {}\nstatic const char* NAMES[] = {{{}}};\n\
                 static void call_entry(int e, w2c_game* m, float dt, u32 state, u32 x, u32 vx, u32 rows) {{\n  switch (e) {{\n",
                emitted.entries.len(),
                emitted.entries.iter().map(|(name, _)| format!("\"{name}\"")).collect::<Vec<_>>().join(", ")
            );
                for (at, (entry, takes)) in emitted.entries.iter().enumerate() {
                    let given: Vec<&str> = takes
                        .iter()
                        .map(|take| match take.split(' ').collect::<Vec<_>>()[..] {
                            ["value", ..] => "dt",
                            ["state"] => "state",
                            ["rows", ..] => "rows",
                            [_, _, "x", ..] => "x",
                            _ => "vx",
                        })
                        .collect();
                    // wasm2c writes a `.` of an export's name as `0x2E`.
                    glue += &format!(
                        "    case {at}: w2c_game_{}(m, {}); break;\n",
                        entry.replace('.', "0x2E"),
                        given.join(", ")
                    );
                }
                std::fs::write(c.join("entries.h"), glue + "  }\n}\n").unwrap();
                std::fs::copy(here().join("native.c"), c.join("native.c")).unwrap();
                for processor in processors {
                    let mut compile = Command::new(&cc);
                    if !processor.is_empty() {
                        compile.args(["-arch", processor]);
                    }
                    // The export's flags, to the letter: what is proved is what is shipped.
                    let cuts = std::fs::read_to_string(c.join("game.h")).unwrap().contains("w2c_env_chunks");
                    compile
                        .args(FLAGS)
                        .args(if cuts { [CUTS, "-pthread"].as_slice() } else { &[] })
                        .args(["-I.", "native.c", "game.c", "-lm", "-o", "native"])
                        .current_dir(&c);
                    run(&mut compile);
                    // A module cut into chunks: the same words on 1, 2, 4 and 8 threads.
                    for threads in if cuts { ["1", "2", "4", "8"].as_slice() } else { &["1"] } {
                        let native = run(Command::new(c.join("native")).args([floats, doubles, threads]));
                        assert_eq!(
                            native, node,
                            "{name} (four rows at a time: {vectors}, every mark held: {held}, {threads} threads) as machine code for `{processor}` against node"
                        );
                    }
                }
            }
            entries += emitted.entries.len();
        }
    }
    eprintln!(
        "{entries} entries of {} fixtures, 480 runs each, as machine code for {processors:?}: every word as node leaves it",
        FIXTURES.len()
    );
    std::fs::remove_dir_all(out).unwrap();
}
