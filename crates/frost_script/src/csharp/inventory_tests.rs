//! Every static field of the engine's library, found by reflection in what `frost` compiles
//! (the unit, `csharp/compiled.rs`, and a script against it), held to one of three groups, so that a static added later is placed on purpose: each
//! script's own through the current-script switch (`lib/ScriptOwn.cs`), the script's own
//! already (the code the generator writes into each script), or one for the game safely.

use std::fs;
use std::process::Command;

use super::{compile, defined, settings, slashed, start};

/// Each script's own, traded with the live fields as a script is entered (`ScriptOwn.Trade`):
/// the coroutines, the jobs, whether a frame ran, and the renamed names said once.
const SWITCHED: &[&str] = &[
    "Coldwave.Awaits.asked",
    "Coldwave.Awaits.counts",
    "Coldwave.Awaits.dueAts",
    "Coldwave.Awaits.dueIds",
    "Coldwave.Awaits.dueSlots",
    "Coldwave.Awaits.firsts",
    "Coldwave.Awaits.frames",
    "Coldwave.Awaits.free",
    "Coldwave.Awaits.ids",
    "Coldwave.Awaits.laterIds",
    "Coldwave.Awaits.laterSeconds",
    "Coldwave.Awaits.laterSlots",
    "Coldwave.Awaits.linkIds",
    "Coldwave.Awaits.linkNexts",
    "Coldwave.Awaits.linkSlots",
    "Coldwave.Awaits.linksFree",
    "Coldwave.Awaits.made",
    "Coldwave.Awaits.now",
    "Coldwave.Awaits.onId",
    "Coldwave.Awaits.onSlot",
    "Coldwave.Awaits.owners",
    "Coldwave.Awaits.ownedIds",
    "Coldwave.Awaits.ownedSlots",
    "Coldwave.Awaits.readyIds",
    "Coldwave.Awaits.readySlots",
    "Coldwave.Calls.said",
    "Coldwave.Coroutine.free",
    "Coldwave.Coroutine.later",
    "Coldwave.Coroutine.made",
    "Coldwave.Coroutine.numbers",
    "Coldwave.Coroutine.order",
    "Coldwave.Coroutine.passes",
    "Coldwave.Coroutine.ranks",
    "Coldwave.Coroutine.running",
    "Coldwave.Coroutine.settled",
    "Coldwave.Coroutine.waits",
    "Coldwave.Kept.Dyn.bodies",
    "Coldwave.Kept.Dyn.classes",
    "Coldwave.Kept.Dyn.fields",
    "Coldwave.Kept.Dyn.kinds",
    "Coldwave.Kept.Dyn.lists",
    "Coldwave.Kept.Dyn.plans",
    "Coldwave.Kept.Dyn.shapes",
    "Coldwave.Kept.versions",
    "Coldwave.Resumes.Since",
];

/// The script's own already: what the generator writes into each script compiled against the
/// unit (its entries, the switch's `own`, its call sites' handles, what keeps its static fields).
const OWN: &[&str] = &["Coldwave.Entry.", "Coldwave.Generated.Handles.", "Coldwave.KeptStatics."];

/// One for the game, safely: the write buffer (emptied by `Writes.Begin` at every entry;
/// `running` is set at every entry; the names and places of the one world), the engine's
/// routines (one table), the switch's own `now` and its other traders, the views of the
/// engine's tables, and the kept walk's caches by type (shapes, getters, plans, list versions).
const GAME: &[&str] = &[
    "Coldwave.EngineRoutines.",
    "Coldwave.Kept.",
    "Coldwave.ScriptOwn.Others",
    "Coldwave.ScriptOwn.now",
    "Coldwave.Table.tables",
    "Coldwave.Writes.",
];

/// Lists every static field of the compiled script's `Coldwave` types by reflection, a line
/// each as `Namespace.Type.field`, without running any of the script's code.
const LISTER: &str = r#"
using System;
using System.Linq;
using System.Reflection;
using System.Runtime.Loader;
var context = new AssemblyLoadContext("listed", isCollectible: true);
context.Resolving += (from, name) => from.LoadFromAssemblyPath(System.IO.Path.Combine(System.IO.Path.GetDirectoryName(args[0])!, name.Name + ".dll"));
var loaded = context.LoadFromAssemblyPath(args[0]);
const BindingFlags all = BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.DeclaredOnly;
foreach (var line in loaded.GetTypes().Where(t => t.Namespace?.StartsWith("Coldwave") == true)
    .SelectMany(t => t.GetFields(all).Where(f => !f.IsLiteral).Select(f => (t.FullName ?? "").Replace('+', '.') + "." + f.Name))
    .Where(name => !name.Contains('<')).OrderBy(name => name, StringComparer.Ordinal))
    Console.WriteLine(line);
// And the fields a script's own holds of each class it trades (`Coroutine.Held`), as `held` lines.
foreach (var held in loaded.GetTypes().Where(t => t.Name == "Held" && t.DeclaringType?.Namespace == "Coldwave"))
    foreach (var field in held.GetFields(BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public))
        Console.WriteLine("held " + held.DeclaringType!.FullName + "." + field.Name);
"#;

/// A script that has a coroutine, a job and a static field the world keeps, so that what
/// keeps them is written into it too.
const SCRIPT: &str = "using System.Collections;\nusing Coldwave;\n[FusionCompile] public static class Main\n{\n    static int count;\n    public static void Step(float dt, TransformColumns transform) { count++; Coroutine.Start(Wander()); Roam(); }\n    static IEnumerator Wander() { yield return null; }\n    static async Job Roam() { await Wait.Steps(1); }\n}\n";

#[test]
fn every_static_of_the_engine_s_library_is_one_script_s_through_the_switch_its_own_or_the_game_s() {
    let Ok(started) = super::super::RUNTIME.get_or_init(start).as_ref() else {
        println!("SKIPPED every_static_of_the_engine_s_library_is_one_script_s_through_the_switch_its_own_or_the_game_s: no .NET SDK");
        return;
    };
    let folder = frost_platform::test_folder().join(format!("frost-sdk-statics-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let unit = super::super::compiled::unit(started).unwrap();
    let copied = folder.join("Coldwave.Unit.dll");
    fs::copy(&unit.assembly, &copied).unwrap();
    let (script, out) = (folder.join("main.cs"), folder.join("script.dll"));
    fs::write(&script, SCRIPT).unwrap();
    fs::write(folder.join("schema.txt"), "Transform x:f32 y:f32\n").unwrap();
    let extra = [
        "-unsafe+".to_owned(),
        format!("-define:{};FROST_JIT;FROST_USES_UNIT", defined(started.major)),
        "-features:InterceptorsNamespaces=Coldwave.Generated".to_owned(),
        format!("-analyzer:{}", slashed(&started.generator)),
        format!("-additionalfile:{}", slashed(&folder.join("schema.txt"))),
        format!("-r:{}", slashed(&copied)),
    ];
    let printed = compile(&started.dotnet, &started.compiler, &started.references, &out, &script, &extra);
    assert!(printed.is_ok(), "the script compiles against the unit: {printed:?}");
    let (lister, program) = (folder.join("lister.cs"), folder.join("lister.dll"));
    fs::write(&lister, LISTER).unwrap();
    fs::write(folder.join("lister.runtimeconfig.json"), settings(started.major, "")).unwrap();
    let made = compile(
        &started.dotnet,
        &started.compiler,
        &started.references,
        &program,
        &lister,
        &["-target:exe".to_owned()],
    );
    assert!(made.is_ok(), "the lister compiles: {made:?}");
    let list = |assembly: &std::path::Path| {
        let listed = Command::new(&started.dotnet).arg(&program).arg(assembly).output().unwrap();
        assert!(listed.status.success(), "{}", String::from_utf8_lossy(&listed.stderr));
        String::from_utf8(listed.stdout).unwrap()
    };
    let in_group = |name: &str, group: &[&str]| {
        group.iter().any(|one| name == *one || (one.ends_with('.') && name.starts_with(one)))
    };
    // The unit: every static is one script's through the switch, or the game's.
    let listed = list(&copied);
    let (held, statics): (Vec<&str>, Vec<&str>) = listed.lines().partition(|line| line.starts_with("held "));
    assert!(statics.len() > SWITCHED.len() + GAME.len(), "the unit's static fields were listed: {statics:?}");
    let unplaced: Vec<&&str> =
        statics.iter().filter(|name| !SWITCHED.contains(name) && !in_group(name, GAME)).collect();
    assert!(unplaced.is_empty(), "static fields of the engine's library in no group: {unplaced:?}");
    // Every field the switch names is one of the library's: none left behind by a rename.
    let missing: Vec<&&str> = SWITCHED.iter().filter(|name| !statics.contains(name)).collect();
    assert!(missing.is_empty(), "named as traded and not found: {missing:?}");
    // And a script's own holds every field of a class it trades, and nothing else: a field
    // added to `Coroutine` or `Awaits` and not to its `Held` would be one for the game.
    let mut held: Vec<&str> = held.iter().map(|line| &line["held ".len()..]).collect();
    let mut traded: Vec<&str> = SWITCHED
        .iter()
        .copied()
        .filter(|name| name.starts_with("Coldwave.Coroutine.") || name.starts_with("Coldwave.Awaits."))
        .collect();
    held.sort_unstable();
    traded.sort_unstable();
    assert_eq!(held, traded, "the fields each `Held` trades");
    // A script against the unit: every static of the engine's names is the script's own code.
    let listed = list(&out);
    let foreign: Vec<&str> = listed.lines().filter(|name| !in_group(name, OWN)).collect();
    assert!(foreign.is_empty(), "a script against the unit has the engine's static fields: {foreign:?}");
    assert!(listed.lines().any(|name| name == "Coldwave.Entry.own"), "{listed}");
    fs::remove_dir_all(folder).unwrap();
}

/// One place tells the engine's code from the game's (`Owned.cs`): no other file of what the
/// compile checks with reads a symbol's declarations or a file's name for it.
#[test]
fn only_owned_tells_the_engine_s_code_from_the_game_s() {
    for (name, text) in super::BESIDE.iter().chain([("Generator.cs", super::GENERATOR)].iter()) {
        if *name == "Owned.cs" {
            continue;
        }
        for word in ["DeclaringSyntaxReferences", ".g.cs"] {
            assert!(!text.contains(word), "{name} has `{word}`: ask `Owned.cs`");
        }
    }
}

/// What a `[FusionCompile]` class may do with the engine's library is the same whether the
/// library is in the script or the unit it is compiled against: the two kinds a first
/// compile against the unit refused (a call of the engine's `World.Set`; a `Dictionary<int,
/// int>` static, which is the engine's `FusedDictionary` under Fusion) compile both ways.
#[test]
fn a_marked_class_may_call_the_engine_and_keep_a_dictionary_with_the_library_in_it_or_in_the_unit() {
    let Ok(started) = super::super::RUNTIME.get_or_init(start).as_ref() else {
        println!("SKIPPED a_marked_class_may_call_the_engine_and_keep_a_dictionary_with_the_library_in_it_or_in_the_unit: no .NET SDK");
        return;
    };
    let folder = frost_platform::test_folder().join(format!("frost-sdk-both-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let unit = super::super::compiled::unit(started).unwrap();
    let script = folder.join("main.cs");
    fs::write(&script, "using System.Collections.Generic;\nusing Coldwave;\n[FusionCompile] public static class Main\n{\n    static readonly Dictionary<int, int> seen = new Dictionary<int, int>();\n    public static void Step(float dt, TransformColumns transform)\n    {\n        seen[1] = seen.TryGetValue(1, out int was) ? was + 1 : 1;\n        World.Set(World.Find(\"board\"), \"Transform\", \"x\", seen[1]);\n    }\n}\n").unwrap();
    fs::write(folder.join("schema.txt"), "Transform x:f32 y:f32\n").unwrap();
    for (mode, against) in [("FROST_JIT", None), ("FROST_JIT;FROST_USES_UNIT", Some(&unit.assembly))] {
        let out = folder.join(if against.is_some() { "unit" } else { "whole" }).join("script.dll");
        fs::create_dir_all(out.parent().unwrap()).unwrap();
        let mut extra = vec![
            "-unsafe+".to_owned(),
            format!("-define:{};{mode}", defined(started.major)),
            "-features:InterceptorsNamespaces=Coldwave.Generated".to_owned(),
            format!("-analyzer:{}", slashed(&started.generator)),
            format!("-additionalfile:{}", slashed(&folder.join("schema.txt"))),
        ];
        extra.extend(against.map(|unit| format!("-r:{}", slashed(unit))));
        // With the warnings a compile hides: a check that threw (AD0001) would refuse nothing.
        extra.push("-warn:4".to_owned());
        let printed = compile(&started.dotnet, &started.compiler, &started.references, &out, &script, &extra);
        assert!(printed.as_ref().is_ok_and(|said| !said.contains("AD0001")), "{mode}: {printed:?}");
        // And what is not in Fusion is refused the same way: `Math.Min` of a `byte`.
        let bytes = folder.join("bytes.cs");
        fs::write(&bytes, "using Coldwave;\n[FusionCompile] public static class Main\n{\n    public static void Step(float dt, TransformColumns transform)\n    {\n        for (int i = 0; i < transform.X.Length; i++) transform.X[i] = System.Math.Min((byte)1, (byte)2) + Hash.Of(i);\n    }\n}\n").unwrap();
        let refused = compile(&started.dotnet, &started.compiler, &started.references, &out, &bytes, &extra)
            .unwrap_err();
        assert!(!refused.contains("AD0001") && refused.contains("bytes.cs(6,71): error CW100: calling `Math.Min` (`Maths.Min` is the engine's own, and the same everywhere)"), "{mode}: {refused}");
        // A game's own code named like the engine's is the game's own, whatever it names: a
        // library that declares a class in `Coldwave`, called from a marked class, is walked as
        // the game's (here in Fusion, so it compiles) ...
        let (library, user) = (folder.join("helper.cs"), folder.join("user.cs"));
        fs::write(&library, "namespace Coldwave { [FusionCompile] public static class Helper { public static int Twice(int x) => x * 2; } }\n").unwrap();
        fs::write(&user, "using Coldwave;\n[FusionCompile] public static class Main\n{\n    public static void Step(float dt, TransformColumns transform)\n    {\n        for (int i = 0; i < transform.X.Length; i++) transform.X[i] = Helper.Twice(i);\n    }\n}\n").unwrap();
        let mut with = extra.clone();
        with.push(slashed(&library));
        let compiled = compile(&started.dotnet, &started.compiler, &started.references, &out, &user, &with);
        assert!(compiled.as_ref().is_ok_and(|said| !said.contains("AD0001")), "{mode}: {compiled:?}");
        // ... and one that takes a name of the engine's library is refused, as with it in the script.
        fs::write(&user, "using Coldwave;\npublic static class Maths { }\npublic static class Main { public static void Step(float dt) { } }\n").unwrap();
        let refused = compile(&started.dotnet, &started.compiler, &started.references, &out, &user, &extra)
            .unwrap_err();
        assert!(
            refused.contains(
                "user.cs(2,21): error CW102: `Maths` is the name of the engine's own `Coldwave.Maths`"
            ),
            "{mode}: {refused}"
        );
    }
    fs::remove_dir_all(folder).unwrap();
}
