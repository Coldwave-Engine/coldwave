//! A game of many C# scripts through Fusion native (docs/fusion-native.md, "Many
//! scripts"): one Fusion module holds them all, and the export is its machine code. A
//! module held at most 63 scripts until 15 Dec 2026 (its count was written as one byte), and
//! a game of more went to .NET with one line said. Built and run only with the `dotnet`
//! feature, on a machine with the .NET SDK, wasm2c 1.0.42 and a C compiler:
//! `cargo test -p frost_cli --features dotnet --test fusion_many`.
#![cfg(feature = "dotnet")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn frost(args: &[&str], env: &[(&str, &str)]) -> Output {
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache");
    let mut command = Command::new(env!("CARGO_BIN_EXE_frost"));
    command.args(args).env("FROST_CACHE", cache).envs(env.iter().copied());
    command.output().expect("the frost binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A game of `many` scripts, each with a kept struct, a static field, a step and two texts
/// (one its own, one every script has), in a folder of the build's: its project file. Each
/// script's texts are in a data segment of its own (`fusion/emit/heap.rs`, `Data`), so at
/// 128 scripts and more the segment a copy names is two bytes of its number.
fn game(many: usize) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("frost_test_fusion_many_{many}"));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("scripts")).unwrap();
    let mut names = Vec::new();
    for at in 0..many {
        let name = format!("scripts/s{at:04}.cs");
        let script = format!(
            "using Coldwave;\n\n[State]\npublic struct Kept{at}\n{{\n    public int Steps;\n    public int Sum;\n}}\n\n\
             public static class S{at}\n{{\n    static int seen;\n\n    public static void Step(float dt, ref Kept{at} kept)\n    {{\n        \
             kept.Steps++;\n        string own = \"said by {at}\";\n        \
             seen = (seen * 31 + {at} + kept.Steps + own[own.Length - 1] + \"every script\".Length) % 100003;\n        kept.Sum = seen;\n    }}\n}}\n"
        );
        fs::write(folder.join(&name), script).unwrap();
        names.push(format!("\"{name}\""));
    }
    fs::write(folder.join("scene.toml"), "[mark]\nTransform = { x = 160, y = 90 }\n").unwrap();
    let project = folder.join("game.toml");
    let scripts = names.join(", ");
    let toml =
        format!("scene = \"scene.toml\"\nscripts = [{scripts}]\nseed = 5\n\n[input]\nactions = [\"none\"]\n");
    fs::write(&project, toml).unwrap();
    project
}

/// A run's checksum as `frost run` prints it, with what it said on its standard error.
fn run_of(game: &Path, steps: u32) -> (String, String) {
    let output = frost(&["run", "--headless", "--steps", &steps.to_string(), game.to_str().unwrap()], &[]);
    let said = text(&output.stdout);
    assert!(output.status.success(), "{said}{}", text(&output.stderr));
    let sum =
        said.lines().find_map(|line| line.strip_prefix("run checksum: ")).unwrap_or_default().to_owned();
    (sum, text(&output.stderr))
}

/// Games of 64, 65, 127, 128, 129 and 300 scripts (the edges of a number of one and of two
/// bytes, and a big game's): each is Fusion's machine code when exported, and its run in the
/// export comes to the checksum .NET gives the same C#.
#[test]
fn a_game_of_more_than_63_scripts_is_fusion_s_machine_code_and_plays_to_dotnet_s_checksum() {
    if let Err(why) =
        frost_script::fusion_machine::Machine::find(frost_script::fusion_machine::Target::Desktop, None)
    {
        return eprintln!("skipped Fusion native's exports: {why}");
    }
    for many in [64, 65, 127, 128, 129, 300] {
        let project = game(many);
        let (dotnet, _) = run_of(&project, 30);
        let out = project.parent().unwrap().with_extension("exported");
        let exported = frost(
            &[
                "export",
                "desktop",
                project.to_str().unwrap(),
                "--out",
                out.to_str().unwrap(),
                "--files",
                "loose",
            ],
            &[("FROST_FUSION_NATIVE", "1")],
        );
        let said = text(&exported.stderr);
        assert!(exported.status.success(), "{many} scripts: {said}");
        assert!(said.contains("to machine code in csharp/fusion."), "{many} scripts: {said}");
        // No C# is in the export: each script is its description, the module's.
        let description = fs::read_to_string(out.join("game/scripts/s0000.cs")).unwrap();
        assert!(description.starts_with("compiled "), "{many} scripts: {description}");
        let (fusion, told) = run_of(&out.join("game/game.toml"), 30);
        assert_eq!(fusion, dotnet, "{many} scripts: {told}");
        fs::remove_dir_all(project.parent().unwrap()).unwrap();
        fs::remove_dir_all(&out).unwrap();
    }
}

/// The units of C an export of `project` compiled, by the folders it added to the kept
/// objects of `cache` (`frost_script`'s `csharp/machine.rs`: a unit's object is kept by
/// its content).
fn compiled(project: &Path, cache: &Path) -> usize {
    let objects = cache.join("frost-csharp/fusion-native/objects");
    let count = || fs::read_dir(&objects).map_or(0, |folder| folder.count());
    let before = count();
    let out = project.parent().unwrap().with_extension("exported");
    let _ = fs::remove_dir_all(&out);
    let cache = cache.to_str().unwrap();
    let args =
        ["export", "desktop", project.to_str().unwrap(), "--out", out.to_str().unwrap(), "--files", "loose"];
    let exported = frost(&args, &[("FROST_FUSION_NATIVE", "1"), ("FROST_CACHE", cache)]);
    let said = text(&exported.stderr);
    assert!(exported.status.success() && said.contains("to machine code in csharp/fusion."), "{said}");
    fs::remove_dir_all(&out).unwrap();
    count() - before
}

/// A line added to one script compiles that script's unit of C again, and at most the
/// unit that starts the module (it calls each script's static start), however many
/// scripts the game has, also when the line asks the engine with a text written in it: a
/// call's site is numbered by what it says (`fusion/emit/heap.rs`, `Data::site`), not in
/// order over the whole module, where one call more in the first script moved the numbers
/// in every later script's C (50 of 58 units compiled again).
#[test]
fn an_engine_call_added_to_one_script_compiles_that_script_s_unit_alone() {
    if let Err(why) =
        frost_script::fusion_machine::Machine::find(frost_script::fusion_machine::Target::Desktop, None)
    {
        return eprintln!("skipped Fusion native's exports: {why}");
    }
    let many = 8;
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_fusion_sites");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("scripts")).unwrap();
    let script = |at: usize, more: &str| {
        format!(
            "using Coldwave;\n\n[State]\npublic struct Kept{at}\n{{\n    public int Steps;\n    public int Seen;\n}}\n\n\
             public static class S{at}\n{{\n    public static void Step(float dt, ref Kept{at} kept)\n    {{\n        \
             kept.Steps++;\n        if (World.Has(World.Find(\"board{at}\"), \"Transform\")) kept.Seen++;\n{more}    }}\n}}\n"
        )
    };
    let mut names = Vec::new();
    for at in 0..many {
        let name = format!("scripts/s{at:04}.cs");
        fs::write(folder.join(&name), script(at, "")).unwrap();
        names.push(format!("\"{name}\""));
    }
    fs::write(folder.join("scene.toml"), "[board3]\nTransform = { x = 160, y = 90 }\n").unwrap();
    let project = folder.join("game.toml");
    let toml = format!("scene = \"scene.toml\"\nscripts = [{}]\nseed = 5\n", names.join(", "));
    fs::write(&project, toml).unwrap();
    let cache = folder.with_extension("cache");
    let _ = fs::remove_dir_all(&cache);
    let first = compiled(&project, &cache);
    assert!(first > many, "every script's unit and the module's own: {first}");
    assert_eq!(compiled(&project, &cache), 0, "nothing changed, nothing compiled");
    let added = "        if (World.Has(World.Find(\"added\"), \"Rect\")) kept.Seen += 2;\n";
    fs::write(folder.join("scripts/s0000.cs"), script(0, added)).unwrap();
    let again = compiled(&project, &cache);
    assert!((1..=2).contains(&again), "{again} of {first} units compiled again");
    fs::remove_dir_all(&folder).unwrap();
    fs::remove_dir_all(&cache).unwrap();
}
