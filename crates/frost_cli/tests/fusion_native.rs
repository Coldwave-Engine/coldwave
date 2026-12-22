//! Fusion native through the command an author types (docs/fusion-native.md): a game whose
//! every C# script Fusion compiles whole is, asked for (by default once it is),
//! machine code made from Fusion's module and plays its recorded run to the checksum .NET gives the same C#; a game that is
//! not whole is .NET's as before, and the export says why; `[csharp] fusion = "dotnet"`
//! asks for .NET; and when the machine cannot make that code the export says so in one
//! line and .NET compiles the game as before. Built and run only with the `dotnet` feature, on a machine with the .NET SDK:
//! `cargo test -p frost_cli --features dotnet --test fusion_native`. The first half also
//! needs wasm2c 1.0.42 (`FROST_WASM2C`, or on the path) and a C compiler, and says so
//! and passes without them.
#![cfg(feature = "dotnet")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

// The inspector's tests, in a file of their own to keep this one under 1000 lines.
#[path = "fusion_native/inspector.rs"]
mod inspector;

/// One export at a time: every one writes its C in the same folder of the cache.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn frost(args: &[&str], env: &[(&str, &str)]) -> Output {
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache");
    let mut command = Command::new(env!("CARGO_BIN_EXE_frost"));
    command.args(args).env("FROST_CACHE", cache).envs(env.iter().copied());
    command.output().expect("the frost binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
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

/// An exported game's run as [`run_of`] gives it, on 1, 2, 4 and 8 threads for its compiled
/// loops' chunks of rows (`FROST_SCRIPT_THREADS`): the same checksum on each, or it fails.
fn run_on_threads(game: &Path, steps: u32) -> (String, String) {
    let runs: Vec<(String, String)> = ["1", "2", "4", "8"]
        .iter()
        .map(|threads| {
            let args = ["run", "--headless", "--steps", &steps.to_string(), game.to_str().unwrap()];
            let output = frost(&args, &[("FROST_SCRIPT_THREADS", threads)]);
            let said = text(&output.stdout);
            assert!(output.status.success(), "{said}{}", text(&output.stderr));
            let sum = said.lines().find_map(|line| line.strip_prefix("run checksum: ")).unwrap_or_default();
            (sum.to_owned(), text(&output.stderr))
        })
        .collect();
    for (threads, (sum, _)) in ["2", "4", "8"].iter().zip(&runs[1..]) {
        assert_eq!(sum, &runs[0].0, "{}: on {threads} threads against one", game.display());
    }
    runs.into_iter().next().unwrap()
}

/// The game exported to the desktop into a folder of the build's, and what the export said.
fn exported(game: &str, name: &str, env: &[(&str, &str)]) -> (PathBuf, String) {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("frost_test_fusion_native_{name}"));
    let _ = fs::remove_dir_all(&out);
    let source = if Path::new(game).is_absolute() { PathBuf::from(game) } else { root().join(game) };
    let exported = frost(
        // Its files loose, for `frost` to play the exported folder; the player plays a sealed
        // pack the same way (`frost_cli`'s `tests/csharp_aot.rs` and `tests/shipped.rs`).
        &[
            "export",
            "desktop",
            source.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
            "--recording",
            "--files",
            "loose",
        ],
        env,
    );
    let said = text(&exported.stderr);
    assert!(exported.status.success(), "{said}{}", text(&exported.stdout));
    (out, said)
}

/// A copy of the game's folder, in a folder of the build's, whose project says `[csharp]
/// fusion = "WHICH"`. Its project file.
fn asking(game: &str, name: &str, which: &str) -> PathBuf {
    let from = root().join(game);
    let to = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("frost_test_fusion_native_asks_{name}"));
    let _ = fs::remove_dir_all(&to);
    let mut folders = vec![(from.parent().unwrap().to_path_buf(), to.clone())];
    while let Some((from, to)) = folders.pop() {
        fs::create_dir_all(&to).unwrap();
        for entry in fs::read_dir(&from).unwrap() {
            let path = entry.unwrap().path();
            let into = to.join(path.file_name().unwrap());
            if path.is_dir() {
                folders.push((path, into));
            } else {
                fs::copy(&path, &into).unwrap();
            }
        }
    }
    let project = to.join("game.toml");
    let text = fs::read_to_string(&project).unwrap();
    fs::write(&project, format!("{text}\n[csharp]\nfusion = \"{which}\"\n")).unwrap();
    project
}

/// Whether this machine can make Fusion's machine code, saying what is missing when not.
fn machine() -> bool {
    match frost_script::fusion_machine::Machine::find(frost_script::fusion_machine::Target::Desktop, None) {
        Ok(_) => true,
        Err(why) => {
            eprintln!("skipped Fusion native's exports: {why}");
            false
        }
    }
}

/// On a Mac with Rosetta: the C this export was made from, compiled with the export's
/// flags for x86_64, is handed every call the player made in the run above (taped:
/// `FROST_FUSION_TAPE`) and must leave every byte this processor's code left. The same
/// tape through this processor's own library is the check of the check.
fn another_processor(out: &Path, said: &str, steps: u32) {
    let rosetta = (std::env::consts::OS, std::env::consts::ARCH) == ("macos", "aarch64")
        && Command::new("arch")
            .args(["-x86_64", "/usr/bin/true"])
            .output()
            .is_ok_and(|out| out.status.success());
    if !rosetta {
        return eprintln!("Fusion's machine code was not held to x86_64: this is not a Mac with Rosetta");
    }
    let kept =
        said.split("The C it was made from is kept in ").nth(1).unwrap().lines().next().unwrap().trim();
    let held = out.join("held");
    fs::create_dir_all(&held).unwrap();
    let tape = held.join("tape.bin");
    let game = out.join("game/game.toml");
    let taped = frost(
        &["run", "--headless", "--steps", &steps.to_string(), game.to_str().unwrap()],
        &[("FROST_FUSION_TAPE", tape.to_str().unwrap())],
    );
    assert!(taped.status.success(), "{}", text(&taped.stderr));
    let replay = root().join("crates/frost_script/tests/fusion_oracle/replay.c");
    for processor in ["arm64", "x86_64"] {
        let library = held.join(format!("fusion-{processor}.dylib"));
        let program = held.join(format!("replay-{processor}"));
        let mut compile = Command::new("cc");
        compile.args(["-arch", processor, "-dynamiclib"]).args(frost_script::fusion_machine::FLAGS);
        // A module whose loops are cut into chunks: the door is told, and the replay runs
        // them on four threads.
        let cuts = fs::read_to_string(Path::new(kept).join("game.h")).unwrap().contains("w2c_env_chunks");
        compile.args(cuts.then_some(frost_script::fusion_machine::CUTS));
        compile.args(["-I.", "game.c", "door.c", "-o"]).arg(&library).current_dir(kept);
        let built = compile.output().unwrap();
        assert!(built.status.success(), "{}", text(&built.stderr));
        let built =
            Command::new("cc").args(["-arch", processor, "-o"]).arg(&program).arg(&replay).output().unwrap();
        assert!(built.status.success(), "{}", text(&built.stderr));
        // Where each call's loan is, the tape says (`fusion_room.rs`, `TAPED`).
        let played = Command::new(&program).arg(&library).arg(&tape).args(["0", "4"]).output().unwrap();
        let told = text(&played.stdout) + &text(&played.stderr);
        assert!(played.status.success() && told.contains(": 0 calls differ"), "{processor}: {told}");
        assert!(!told.contains("(0 steps)"), "{told}");
        eprintln!("{}: machine code for {processor}: {}", game.display(), told.trim());
    }
    fs::remove_dir_all(held).unwrap();
}

/// A module with static fields whose heap grows (`frost_remote`'s `tests/fusion/grows`, 12.7 MiB
/// in static lists by step 120): the statics area's room grows as the run goes, so where the
/// player lends a call moves from call to call. The tape says where each was (`TAPED` in
/// `frost_script`'s `fusion_room.rs`), and its replay holds every call there, on this
/// processor and on x86_64. One place for every call, as `scripts/scoreboard`'s kernels and
/// these tests computed it until 16 Dec 2026, could not: it was past the area before its room
/// came, and every call of the two kernels with static fields was then read in the wrong place.
/// Forty steps, in which the loan moves twice (from 20 MB to 33 to 60): a tape keeps the
/// memory whole twice a call, and that of all 120 steps was 48 GB of disk, 7.6 for these.
#[test]
fn a_heap_that_grows_replays_from_where_each_call_was_lent() {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !machine() {
        return;
    }
    let game = root().join("crates/frost_remote/tests/fusion/grows/game.toml");
    let (out, said) = exported(game.to_str().unwrap(), "grows_taped", &[("FROST_FUSION_NATIVE", "1")]);
    let tape = out.join("lent.bin");
    let taped = frost(
        &["run", "--headless", "--steps", "40", out.join("game/game.toml").to_str().unwrap()],
        &[("FROST_FUSION_TAPE", tape.to_str().unwrap())],
    );
    assert!(taped.status.success(), "{}", text(&taped.stderr));
    // Each call: "TAP2", where its loan is, the memory's size, the memory before and after.
    let bytes = fs::read(&tape).unwrap();
    let (mut at, mut lent) = (0, Vec::new());
    while at < bytes.len() {
        assert_eq!(&bytes[at..at + 4], b"TAP2", "a call of the tape does not begin with its mark");
        lent.push(u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()));
        at += 16 + 2 * u64::from_le_bytes(bytes[at + 8..at + 16].try_into().unwrap()) as usize;
    }
    lent.dedup();
    assert!(lent.len() > 1, "the loan never moved: the room did not grow in this run ({lent:?})");
    fs::remove_file(&tape).unwrap();
    another_processor(&out, &said, 40);
}

/// Two games exported at once with one cache, as a maker exporting two games, or beside
/// `frost dev`, does: each says where the C it was made from is kept, that folder is its
/// own (its library is the one shipped) and its tape replays through a library compiled
/// from that C. One folder of the cache was every export's, and the one named held the C of
/// whichever export wrote last (40 calls of generics differed, replayed from heap's).
#[test]
fn two_exports_at_once_each_keep_their_own_c() {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !machine() {
        return;
    }
    let games = [
        ("fixtures/csharp/generics/game.toml", "generics", 120),
        ("fixtures/csharp/heap/game.toml", "heap", 120),
    ];
    let asked = &ask();
    let done: Vec<(PathBuf, String)> = std::thread::scope(|threads| {
        let running: Vec<_> = games
            .iter()
            .map(|&(game, name, _)| threads.spawn(move || exported(game, &format!("{name}_at_once"), asked)))
            .collect();
        running.into_iter().map(|one| one.join().unwrap()).collect()
    });
    let (library, _) = libraries();
    for ((out, said), &(_, name, steps)) in done.iter().zip(&games) {
        let kept =
            said.split("The C it was made from is kept in ").nth(1).unwrap().lines().next().unwrap().trim();
        let made = fs::read(Path::new(kept).join("made")).unwrap();
        assert!(
            made == fs::read(out.join("game").join(&library)).unwrap(),
            "{name}: {kept} is not its own C"
        );
        let description = fs::read_to_string(out.join("game").join(format!("{name}.cs"))).unwrap();
        let arena = description.lines().any(|line| line.starts_with("arena "));
        another_processor(out, said, if arena { steps / 3 } else { steps });
    }
    let kept: Vec<&str> = done
        .iter()
        .map(|(_, said)| said.split("The C it was made from is kept in ").nth(1).unwrap().trim())
        .collect();
    assert_ne!(kept[0], kept[1], "each export its own folder");
}

/// Whether an export takes a game Fusion compiles whole to Fusion's code with nothing asked,
/// as `frost check` says of the fixture (the export's `BY_DEFAULT`): these tests ask
/// for it while it is not the default, and ask nothing once it is.
fn by_default() -> bool {
    let game = root().join("fixtures/csharp/fusion/game.toml");
    text(&frost(&["check", game.to_str().unwrap()], &[]).stdout).contains("main.cs: Fusion's: ")
}

/// What an export of a game Fusion compiles whole is given to be Fusion's: nothing when that
/// is the default.
fn ask() -> Vec<(&'static str, &'static str)> {
    if by_default() {
        Vec::new()
    } else {
        vec![("FROST_FUSION_NATIVE", "1")]
    }
}

/// The game's library as Fusion made it, and as .NET makes it, from the game's folder.
fn libraries() -> (String, String) {
    let kind = std::env::consts::DLL_EXTENSION;
    (format!("csharp/fusion.{kind}"), format!("csharp/scripts.{kind}"))
}

/// Every game in C# of the engine's that Fusion compiles whole, its name here, its scripts
/// and the steps of its recorded run: each is exported as Fusion's machine code ([`ask`])
/// and plays that run to .NET's checksum. `every_game_in_csharp_is_fusion_s_when_whole_and_
/// dotnet_s_otherwise` holds this list to what `frost check` says of every C# project.
const WHOLE: &[(&str, &str, &str, u32)] = &[
    ("fixtures/csharp/fusion/game.toml", "fusion", "main.cs, sway.cs", 60),
    ("demos/bunnymark-fusion/game.toml", "bunnies", "motion.cs", 360),
    // Its step makes arrays, a list, a span, objects and a `Random` from the arena.
    ("fixtures/csharp/heap/game.toml", "heap", "heap.cs", 120),
    // `string.Compare`'s and `CompareTo`'s very numbers of 24 texts each with each.
    ("fixtures/csharp/compare/game.toml", "compare", "compare.cs", 48),
    // Its step calls through classes above and an interface (`Fusion.Virtual.cs`).
    ("fixtures/csharp/shapes/game.toml", "shapes", "shapes.cs", 120),
    // Its step makes generics of its own, one copy for each type, and dictionaries.
    ("fixtures/csharp/generics/game.toml", "generics", "generics.cs", 120),
    // Its steps ask the engine: find, get, set, spawn, send, random, input, a sound.
    ("fixtures/csharp/calls/fusion.toml", "calls", "spawn.cs, tally.cs", 180),
    // Changes written down and refused when handed over, some caught (`calls/pending.rs`).
    ("fixtures/csharp/written/game.toml", "written", "written.cs", 120),
    // What a script does as a scene starts: its `OnScene`, the step's way in's shape.
    ("fixtures/csharp/scenes/game.toml", "scenes", "scenes.cs", 120),
    // Not-a-numbers made every way, their bits read by the engine's rule: also as x86-64.
    ("fixtures/csharp/nans/game.toml", "nans", "nans.cs", 60),
    // Two scripts that make and let go of what static fields hold.
    ("fixtures/csharp/churn/game.toml", "churn", "churn.cs, tide.cs", 1200),
    // Static fields kept with the world.
    ("fixtures/csharp/statics/game.toml", "statics", "statics.cs", 600),
    // Coroutines kept with the world, each a state machine.
    ("fixtures/csharp/coroutines/game.toml", "coroutines", "routines.cs", 600),
    // Jobs (`async Job`) kept with the world, each a state machine as a coroutine is.
    ("fixtures/csharp/jobs/game.toml", "jobs", "jobs.cs", 600),
    // Jobs given owners, each stopped once its owner is despawned (asks the engine).
    ("fixtures/csharp/jobs/owned.toml", "jobs", "owned.cs", 120),
    // Two scripts' coroutines and jobs interleaved, and a library's coroutine in each.
    ("fixtures/csharp/interleave/game.toml", "interleave", "ants.cs, bees.cs", 600),
    // Tables read from data files, kept in static fields.
    ("fixtures/csharp/tables/game.toml", "tables", "loads.cs", 240),
    // Marked for a compile's symbols (`#if`).
    ("fixtures/csharp/defines/game.toml", "defines", "main.cs", 120),
    // Since 9 Dec 2026 games with no class marked, which Fusion compiles whole all the same:
    // what a reset and a seek find of their static fields; the columns lent; truths kept;
    // Vigil, the arena template in C#; a page's game; the boids.
    ("fixtures/csharp/again/game.toml", "again", "main.cs", 70),
    ("fixtures/csharp/lent/game.toml", "lent", "main.cs", 120),
    ("fixtures/csharp/truths/game.toml", "truths", "main.cs", 120),
    ("fixtures/csharp/vigil/game.toml", "vigil", "main.cs", 3732),
    ("fixtures/csharp/web/game.toml", "web", "main.cs", 600),
    ("demos/boids/csharp.toml", "boids", "main.cs", 360),
    // The sprites' reference scene, moved by C# a column at a time beside its Luau.
    ("demos/sprites/csharp.toml", "sprites", "motion.cs", 120),
    // Loops on threads with the engine's `Parallel`, written by Fusion as the loops they are.
    ("fixtures/csharp/parallel/game.toml", "parallel", "main.cs", 120),
    // A screen (UI 2) beside the script, run by the engine: the player has no Luau.
    ("fixtures/csharp/screens/game.toml", "screens", "main.cs", 120),
];

/// Whether the engine's answers to a game's calls are not on its tape: a tape replayed
/// through another processor's library proves only a step that asks the engine nothing.
const ASKS_NOTHING: &[&str] = &["fusion", "bunnies", "heap", "compare", "shapes", "generics", "nans"];

#[test]
fn every_game_fusion_has_whole_exported_to_the_desktop_is_machine_code_and_plays_to_dotnet_s_checksum() {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !machine() {
        return;
    }
    let (native_library, _) = libraries();
    let native_library = native_library.as_str();
    // Every game's run is recorded in its project, and is what .NET makes of it. Each is
    // whole and asks for the machine code as `ask` says; the bunnies' project says
    // `fusion = "native"`.
    for &(game, name, scripts, steps) in WHOLE {
        let (dotnet, told) = run_of(&root().join(game), steps);
        assert!(!told.contains("Fusion's machine code"), "{told}");
        let project = fs::read_to_string(root().join(game)).unwrap();
        assert!(
            project.contains(&format!("checksum = \"{dotnet}\"")),
            "{game}: the kept run is .NET's: {dotnet}"
        );
        let (out, said) = if name != "bunnies" {
            exported(game, name, &ask())
        } else {
            exported(asking(game, name, "native").to_str().unwrap(), name, &[])
        };
        assert!(
            said.contains(&format!("Fusion compiled {scripts} to machine code in {native_library}")),
            "{said}"
        );
        assert!(
            said.contains("no .NET is in this game (`[csharp] fusion = \"dotnet\"` exports it with .NET)"),
            "{said}"
        );
        assert!(said.contains("The C it was made from is kept in "), "{said}");
        assert!(said.contains("fusion-native"), "the player is the one with the door: {said}");
        // The one library, and it is Fusion's; no .NET runtime is beside it.
        let libraries: Vec<String> = fs::read_dir(out.join("game/csharp"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(libraries, [native_library.trim_start_matches("csharp/")], "{said}");
        // In place of each script, its description: no C# is in the exported game.
        for script in scripts.split(", ") {
            let description = fs::read_to_string(out.join("game").join(script)).unwrap();
            assert!(description.starts_with("compiled "), "{script}: {description}");
        }
        // What is in the library that is not the game's is named with its licence.
        let licences = fs::read_to_string(out.join("licences.txt")).unwrap();
        for library in ["wasm2c 1.0.42 (WABT)", "simde 0.8.2", "licence: Apache-2.0"] {
            assert!(licences.contains(library), "{library} is not in licences.txt");
        }
        assert!(!licences.contains(".NET's runtime"), "no .NET is shipped with this game");
        // The exported game, played on its recording: every step's world is .NET's.
        let (native, told) = run_on_threads(&out.join("game/game.toml"), steps);
        for script in scripts.split(", ") {
            assert!(told.contains(&format!("{script} ran as Fusion's machine code")), "{told}");
        }
        assert_eq!(native, dotnet, "{game}: Fusion's machine code against .NET, the same run");
        if name == "fusion" {
            let tested = frost(&["test", out.join("game/game.toml").to_str().unwrap()], &[]);
            let said = text(&tested.stdout) + &text(&tested.stderr);
            assert!(
                tested.status.success() && said.contains("ok: 60 steps to run checksum 91112d07b43d36d8"),
                "{said}"
            );
        }
        // A step with the arena hands over 4 MiB more each call: a third of the run is taped.
        let arena = fs::read_to_string(out.join("game").join(scripts.split(", ").next().unwrap()))
            .unwrap()
            .lines()
            .any(|line| line.starts_with("arena "));
        // A tape does not keep what the engine answered, so a game that asks is not held
        // to another processor by one (docs/fusion-native.md, "Not done").
        if ASKS_NOTHING.contains(&name) {
            another_processor(&out, &said, if arena { steps / 3 } else { steps });
        }
        // The player itself, with nothing of .NET nor a compiler on its path or in its
        // environment: it opens the game's library and draws a step.
        let program = fs::read_dir(&out)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.is_file() && path.extension().is_none_or(|kind| kind == "exe"))
            .expect("the exported player");
        let picture = out.join("picture.png");
        let played = Command::new(&program)
            .args(["--picture-at", "30", "--out", picture.to_str().unwrap()])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &out)
            .output()
            .unwrap();
        let drew = text(&played.stderr) + &text(&played.stdout);
        if drew.contains("E0201") {
            eprintln!("skipped the player's picture: no graphics adapter");
        } else {
            assert!(played.status.success() && picture.is_file(), "{drew}");
        }
        // The library gone: the game says what it lacks, and does not crash.
        fs::remove_file(out.join("game").join(native_library)).unwrap();
        let lost =
            frost(&["run", "--headless", "--steps", "2", out.join("game/game.toml").to_str().unwrap()], &[]);
        let said = text(&lost.stderr) + &text(&lost.stdout);
        assert!(!lost.status.success() && lost.status.code().is_some(), "an error, not a crash: {said}");
        assert!(
            said.contains("the game has no `csharp/fusion.") && said.contains("export it again"),
            "{said}"
        );
    }
}

/// A mixed game (`fixtures/csharp/calls`: Fusion's, .NET's, Fusion's, each reading what the
/// one before wrote in the same step, the two of Fusion's asking the engine as they go),
/// asked for Fusion's machine code: the export gives both libraries, the marked scripts'
/// descriptions and the other's C#, a player that opens both, and the exported game plays
/// its recording to the checksum .NET alone comes to. Not asked, it is .NET's whole, as
/// before, and says which script Fusion does not compile whole.
#[test]
fn a_mixed_game_exported_to_the_desktop_has_both_libraries_and_plays_to_dotnet_s_checksum() {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !machine() {
        return;
    }
    let (native_library, ahead_library) = libraries();
    let (game, steps) = ("fixtures/csharp/calls/game.toml", 180);
    let (dotnet, told) = run_of(&root().join(game), steps);
    assert!(!told.contains("Fusion's machine code"), "{told}");
    let project = fs::read_to_string(root().join(game)).unwrap();
    assert!(project.contains(&format!("checksum = \"{dotnet}\"")), "the kept run is .NET's: {dotnet}");

    let (out, said) = exported(game, "mixed", &[("FROST_FUSION_NATIVE", "1")]);
    assert!(
        said.contains(&format!("Fusion compiled spawn.cs, tally.cs to machine code in {native_library}")),
        "{said}"
    );
    assert!(said.contains("judge.cs stays .NET's, compiled ahead of time beside it"), "{said}");
    assert!(said.contains(&format!("compiled judge.cs ahead of time into {ahead_library}")), "{said}");
    assert!(said.contains("csharp,fusion-native"), "the player opens both libraries: {said}");
    let mut libraries: Vec<String> = fs::read_dir(out.join("game/csharp"))
        .unwrap()
        .map(|entry| format!("csharp/{}", entry.unwrap().file_name().to_string_lossy()))
        .collect();
    libraries.sort();
    assert_eq!(libraries, [native_library.clone(), ahead_library.clone()], "{said}");
    for (script, starts) in
        [("spawn.cs", "compiled 0\n"), ("judge.cs", "// .NET's"), ("tally.cs", "compiled 1\n")]
    {
        let exported = fs::read_to_string(out.join("game").join(script)).unwrap();
        assert!(exported.starts_with(starts), "{script}: {exported}");
    }
    // Both kinds of library are in the game, and each is named with its licence.
    let licences = fs::read_to_string(out.join("licences.txt")).unwrap();
    for library in ["wasm2c 1.0.42 (WABT)", "simde 0.8.2", ".NET's runtime"] {
        assert!(licences.contains(library), "{library} is not in licences.txt");
    }
    // The exported game on its recording: each script as its kind, in the project's
    // order, and every step's world what .NET alone makes of it.
    let (mixed, told) = run_of(&out.join("game/game.toml"), steps);
    for script in ["spawn.cs", "tally.cs"] {
        assert!(told.contains(&format!("{script} ran as Fusion's machine code")), "{told}");
    }
    assert!(told.contains("judge.cs ran compiled ahead of time"), "{told}");
    assert_eq!(mixed, dotnet, "Fusion's machine code beside .NET's, against .NET alone: the same run");
    let tested = frost(&["test", out.join("game/game.toml").to_str().unwrap()], &[]);
    let tested_said = text(&tested.stdout) + &text(&tested.stderr);
    assert!(
        tested.status.success()
            && tested_said.contains(&format!("ok: {steps} steps to run checksum {dotnet}")),
        "{tested_said}"
    );
    // Not held to x86_64 by a tape: a tape does not keep what the engine answered, and
    // these steps ask it (docs/fusion-native.md, "Not done").
    // The player itself, with nothing of .NET nor a compiler on its path: it opens both
    // libraries and draws a step.
    let program = fs::read_dir(&out)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.is_file() && path.extension().is_none_or(|kind| kind == "exe"))
        .expect("the exported player");
    let picture = out.join("picture.png");
    let played = Command::new(&program)
        .args(["--picture-at", "30", "--out", picture.to_str().unwrap()])
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", &out)
        .output()
        .unwrap();
    let drew = text(&played.stderr) + &text(&played.stdout);
    if drew.contains("E0201") {
        eprintln!("skipped the player's picture: no graphics adapter");
    } else {
        assert!(played.status.success() && picture.is_file(), "{drew}");
    }

    // Not asked: .NET's whole, one library, and one line that says why, said again last.
    let (out, said) = exported(game, "mixed_dotnet", &[]);
    let told: Vec<&str> = said.lines().filter(|line| line.contains("Fusion")).collect();
    assert_eq!(told.len(), 2, "one line, and the last: {said}");
    assert!(
        told[1].starts_with("Fusion did not compile this game's C# (it does not compile all of it"),
        "{said}"
    );
    assert!(
        told[0].starts_with(".NET compiles this game's C#: Fusion does not compile all of it (judge.cs: ")
            && !told[0].contains("spawn.cs:")
            && !told[0].contains("tally.cs:"),
        "{said}"
    );
    assert!(
        said.contains(&format!("compiled spawn.cs, judge.cs, tally.cs ahead of time into {ahead_library}")),
        "{said}"
    );
    assert!(!out.join("game").join(&native_library).exists());
    let (ahead, told) = run_of(&out.join("game/game.toml"), steps);
    assert!(!told.contains("Fusion's machine code"), "{told}");
    assert_eq!(ahead, dotnet, ".NET ahead of time against .NET's runtime, the same run");
}

#[test]
fn an_export_that_cannot_make_fusion_s_machine_code_says_why_in_one_line_and_is_dotnet_s_as_before() {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let nowhere = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-wasm2c-here");
    let (native_library, dotnet_library) = libraries();
    for (name, env, why, game, scripts, steps) in [
        // A machine with no wasm2c: the download without it, or a checkout that built none.
        (
            "none",
            ("FROST_WASM2C", nowhere.to_str().unwrap()),
            "there is no wasm2c 1.0.42 here",
            "fixtures/csharp/fusion/game.toml",
            "main.cs, sway.cs",
            60,
        ),
        // A person who asks for .NET.
        (
            "asked",
            ("FROST_FUSION_NATIVE", "0"),
            "FROST_FUSION_NATIVE=0 asks for .NET",
            "demos/bunnymark-fusion/game.toml",
            "motion.cs",
            360,
        ),
    ] {
        // Asked for, so that the line says why it could not be.
        let asked = if name == "none" { ("FROST_FUSION_NATIVE", "1") } else { env };
        let (out, said) = exported(game, name, &[asked, env]);
        let line = "Fusion compiles all of this game's C#, and .NET compiles it this time: ";
        let told: Vec<&str> = said.lines().filter(|line| line.contains("Fusion")).collect();
        assert!(told[0].starts_with(line) && told[0].contains(why), "{said}");
        // Said again last when Fusion was to have it, not when .NET was asked for.
        let again = usize::from(name != "asked");
        assert_eq!(told.len(), 1 + again, "{said}");
        assert!(
            again == 0
                || told[1].starts_with("Fusion did not compile this game's C# (") && told[1].contains(why)
        );
        assert!(said.contains(&format!("compiled {scripts} ahead of time into {dotnet_library}")), "{said}");
        assert!(
            out.join("game").join(&dotnet_library).is_file()
                && !out.join("game").join(&native_library).exists(),
            "{said}"
        );
        // The C# itself is in the game, as .NET's exports have it.
        let first = scripts.split(", ").next().unwrap();
        assert!(fs::read_to_string(out.join("game").join(first)).unwrap().contains("[FusionCompile]"));
        // Compiled ahead of time by .NET, it is the run .NET's runtime makes of the C#:
        // the third way to the same worlds.
        let (sum, told) = run_of(&out.join("game/game.toml"), steps);
        assert!(told.contains(&format!("{first} ran compiled ahead of time")), "{told}");
        let (dotnet, _) = run_of(&root().join(game), steps);
        assert_eq!(sum, dotnet, "{name}: .NET ahead of time against .NET's runtime");
        if name == "none" {
            assert_eq!(sum, "91112d07b43d36d8", "the fixture's kept run");
        }
    }
}

/// A game Fusion has whole, exported to the desktop the way an author does (its files sealed
/// in `game/game.pack`, the default): the pack holds each script's description in place of
/// its C#, and the player plays it as Fusion's machine code to .NET's world. Every other test
/// here exports `--files loose`; a description written beside the pack, with the C# in it,
/// played as E0309 (the player looked for .NET), and no test saw it.
#[test]
fn a_game_fusion_has_whole_exported_sealed_plays_its_machine_code_from_the_pack() {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !machine() {
        return;
    }
    let game = root().join("fixtures/csharp/fusion/game.toml");
    let run = frost(&["run", "--headless", "--steps", "30", game.to_str().unwrap()], &[]);
    let said = text(&run.stdout);
    let world =
        said.lines().find_map(|line| line.strip_prefix("world checksum: ")).expect("a world checksum");
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_fusion_native_sealed");
    let _ = fs::remove_dir_all(&out);
    let exported =
        frost(&["export", "desktop", game.to_str().unwrap(), "--out", out.to_str().unwrap()], &ask());
    let told = text(&exported.stderr);
    assert!(exported.status.success() && told.contains("to machine code in csharp/fusion."), "{told}");
    assert!(out.join("game/game.pack").is_file() && !out.join("game/main.cs").exists(), "{told}");
    let pack = frost_remote::Pack::open(&out.join("game/game.pack")).unwrap();
    for script in ["main.cs", "sway.cs"] {
        let description = String::from_utf8(pack.read(script).unwrap()).unwrap();
        assert!(description.starts_with("compiled "), "{script} in the pack: {description}");
    }
    let program = fs::read_dir(&out)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.is_file() && path.extension().is_none_or(|kind| kind == "exe"))
        .expect("the exported player");
    let picture = out.join("picture.png");
    let played = Command::new(&program)
        .args(["--picture-at", "30", "--out", picture.to_str().unwrap()])
        .output()
        .unwrap();
    let said = text(&played.stderr) + &text(&played.stdout);
    if said.contains("E0201") {
        return eprintln!("skipped the sealed player's run: no graphics adapter");
    }
    assert!(played.status.success(), "{said}");
    assert!(said.contains(&format!("step 30 checksum {world}")), "the player against .NET: {said}");
    fs::remove_dir_all(&out).unwrap();
}

/// The one way to choose .NET for a game Fusion compiles whole: `[csharp] fusion =
/// "dotnet"`, which `frost check` and the export both say; and `FROST_FUSION_NATIVE=0` is
/// .NET over a project that asks for Fusion.
#[test]
fn a_game_fusion_compiles_whole_is_dotnet_s_when_its_project_says_so_and_check_says_which() {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (native_library, dotnet_library) = libraries();
    let game = "fixtures/csharp/fusion/game.toml";
    let checked = frost(&["check", root().join(game).to_str().unwrap()], &[]);
    let said = text(&checked.stdout);
    for script in ["main.cs", "sway.cs"] {
        let way = if by_default() {
            "Fusion's: Fusion compiles all of it\n"
        } else {
            "whole: Fusion compiles all of it, so it could ship Fusion's code"
        };
        assert!(said.contains(&format!("{script}: {way}")), "{said}");
    }
    // The same, as data for a tool: each script's way, whether Fusion compiles all of it, and the line.
    let checked = frost(&["check", "--json", root().join(game).to_str().unwrap()], &[]);
    let json: serde_json::Value = serde_json::from_str(text(&checked.stdout).trim()).unwrap();
    let routes = json["routes"].as_array().expect("routes");
    assert_eq!(routes.len(), 2, "{json}");
    for route in routes {
        let way = if by_default() { "fusion" } else { "whole" };
        assert_eq!(
            (route["way"].as_str(), route["whole"].as_bool(), route["why"].is_null()),
            (Some(way), Some(true), true)
        );
        let line = format!("{}: {}", route["script"].as_str().unwrap(), route["said"].as_str().unwrap());
        assert!(said.contains(&line), "{line} in {said}");
    }
    let project = asking(game, "dotnet", "dotnet");
    let checked = frost(&["check", project.to_str().unwrap()], &[]);
    let said = text(&checked.stdout);
    assert!(
        said.contains("main.cs: .NET's: Fusion compiles all of it, and `[csharp] fusion = \"dotnet\"` in the project asks for .NET"),
        "{said}"
    );
    let checked = frost(&["check", "--json", project.to_str().unwrap()], &[]);
    let json: serde_json::Value = serde_json::from_str(text(&checked.stdout).trim()).unwrap();
    assert_eq!(json["routes"][0]["way"], "dotnet", "{json}");
    let (out, said) = exported(project.to_str().unwrap(), "dotnet", &[]);
    let told: Vec<&str> = said.lines().filter(|line| line.contains("Fusion")).collect();
    assert_eq!(told.len(), 1, "one line: {said}");
    assert_eq!(
        told[0],
        "Fusion compiles all of this game's C#, and .NET compiles it this time: `[csharp] fusion = \"dotnet\"` in the project asks for .NET",
        "{said}"
    );
    assert!(
        said.contains(&format!("compiled main.cs, sway.cs ahead of time into {dotnet_library}")),
        "{said}"
    );
    assert!(!out.join("game").join(&native_library).exists(), "{said}");
    let (sum, told) = run_of(&out.join("game/game.toml"), 60);
    assert!(told.contains("main.cs ran compiled ahead of time"), "{told}");
    assert_eq!(sum, "91112d07b43d36d8", "the fixture's kept run");
    // `FROST_FUSION_NATIVE=0` is .NET over a project that asks for the machine code.
    let project = asking(game, "over", "native");
    let (out, said) = exported(project.to_str().unwrap(), "over", &[("FROST_FUSION_NATIVE", "0")]);
    assert!(said.contains(".NET compiles it this time: FROST_FUSION_NATIVE=0 asks for .NET"), "{said}");
    assert!(out.join("game").join(&dotnet_library).is_file(), "{said}");
}

/// Every C# project of the engine's (`fixtures/csharp`, `demos`): `frost check` says of each
/// script which way an export takes it and why. Those Fusion compiles whole are exactly
/// [`WHOLE`], each exported as machine code above to the checksum .NET records; every other
/// is .NET's, as before, with the first method Fusion did not compile named.
#[test]
fn every_game_in_csharp_is_fusion_s_when_whole_and_dotnet_s_otherwise() {
    let mut projects: Vec<PathBuf> = Vec::new();
    for folder in ["fixtures/csharp", "demos"] {
        for entry in fs::read_dir(root().join(folder)).unwrap() {
            let game = entry.unwrap().path();
            for project in fs::read_dir(&game).into_iter().flatten() {
                let project = project.unwrap().path();
                let text = fs::read_to_string(&project).unwrap_or_default();
                if project.extension().is_some_and(|kind| kind == "toml")
                    && text.lines().any(|line| line.starts_with("scripts = ") && line.contains(".cs\""))
                {
                    projects.push(project);
                }
            }
        }
    }
    projects.sort();
    let mut whole = Vec::new();
    for project in &projects {
        let checked = frost(&["check", project.to_str().unwrap()], &[]);
        let said = text(&checked.stdout);
        let lines: Vec<&str> = said
            .lines()
            .filter(|line| {
                [".cs: Fusion's: ", ".cs: .NET's: ", ".cs: whole: "].iter().any(|way| line.contains(way))
            })
            .collect();
        assert!(!lines.is_empty(), "{}: no script's way: {said}", project.display());
        let from = project.strip_prefix(root()).unwrap().to_string_lossy().replace('\\', "/");
        if lines.iter().all(|line| line.contains("Fusion compiles all of it") && !line.contains("other C#")) {
            whole.push(from);
        } else {
            assert!(
                lines.iter().any(|line| line.contains(": .NET's: Fusion does not compile all of it: ")
                    && line.contains(" methods compile; `")),
                "{from}: {said}"
            );
        }
    }
    let mut held: Vec<String> = WHOLE.iter().map(|(game, ..)| game.to_string()).collect();
    held.sort();
    whole.sort();
    assert_eq!(whole, held, "the games Fusion compiles whole, against those exported above");
}

/// The game `FROST_CSHARP_GAME` names (a port kept outside the engine; `FROST_CSHARP_STEPS`,
/// or its `replay`'s step), which Fusion compiles whole: exported to the desktop ([`ask`])
/// it is Fusion's machine code and plays its recording to .NET's run, the `replay`'s; and
/// with .NET asked for (`FROST_FUSION_NATIVE=0`) it is .NET's, to the same run.
#[test]
fn an_outside_game_fusion_compiles_whole_exported_to_the_desktop_plays_to_its_replay_both_ways() {
    let test = "an_outside_game_fusion_compiles_whole_exported_to_the_desktop_plays_to_its_replay_both_ways";
    let Ok(game) = std::env::var("FROST_CSHARP_GAME") else {
        return eprintln!("SKIPPED {test}: FROST_CSHARP_GAME names no game");
    };
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !machine() {
        return;
    }
    let project = fs::read_to_string(&game).unwrap();
    let replay = project.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("replay = { steps = ")?;
        let (steps, rest) = rest.split_once(',')?;
        Some((steps.trim().parse::<u32>().ok()?, rest.split('"').nth(1)?.to_owned()))
    });
    let steps = std::env::var("FROST_CSHARP_STEPS").ok().and_then(|steps| steps.parse().ok());
    let steps =
        steps.or(replay.as_ref().map(|(steps, _)| *steps)).expect("FROST_CSHARP_STEPS, or a `replay`");
    let (dotnet, _) = run_of(Path::new(&game), steps);
    if let Some((_, checksum)) = replay.as_ref().filter(|(held, _)| *held == steps) {
        assert_eq!(&dotnet, checksum, "{game}: .NET's run is its replay's");
    }
    let (native_library, dotnet_library) = libraries();
    let (out, said) = exported(&game, "outside", &ask());
    assert!(said.contains(&format!("to machine code in {native_library}")), "{said}");
    assert!(said.contains("no .NET is in this game"), "{said}");
    let (native, told) = run_on_threads(&out.join("game/game.toml"), steps);
    assert!(told.contains("ran as Fusion's machine code"), "{told}");
    assert_eq!(native, dotnet, "{game}: Fusion's machine code against .NET, the same run");
    let (out, said) = exported(&game, "outside_dotnet", &[("FROST_FUSION_NATIVE", "0")]);
    assert!(said.contains(&format!("ahead of time into {dotnet_library}")), "{said}");
    let (ahead, told) = run_of(&out.join("game/game.toml"), steps);
    assert!(told.contains("ran compiled ahead of time"), "{told}");
    assert_eq!(ahead, dotnet, "{game}: .NET ahead of time against .NET's runtime, the same run");
}

/// A game whose C# scripts are in a folder of the project's (`scripts/NAME.cs`) is Fusion's
/// machine code too (643cfe73: its descriptions were written without the folder, E0503), and
/// the module is the same bytes whatever folder the cache is in (bf6c4cd3: a print named the
/// walk's copy in the cache): two exports with two caches keep the same C, which wasm2c
/// writes from the module whole.
#[test]
fn a_game_with_its_scripts_in_a_folder_is_machine_code_and_the_same_whatever_the_cache() {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !machine() {
        return;
    }
    let project = asking("fixtures/csharp/fusion/game.toml", "folder", "native");
    let folder = project.parent().unwrap();
    fs::create_dir_all(folder.join("scripts")).unwrap();
    for script in ["main.cs", "sway.cs"] {
        fs::rename(folder.join(script), folder.join("scripts").join(script)).unwrap();
    }
    // A print, which names its file in the module: never made, so the run is as before.
    let main = folder.join("scripts/main.cs");
    let code = fs::read_to_string(&main).unwrap();
    let printing = code.replace(
        "        state.Steps++;",
        "        if (state.Steps < 0) World.Print(\"never\");\n        state.Steps++;",
    );
    assert_ne!(printing, code);
    fs::write(&main, printing).unwrap();
    let text = fs::read_to_string(&project).unwrap();
    let moved = text.replace("\"main.cs\", \"sway.cs\"", "\"scripts/main.cs\", \"scripts/sway.cs\"");
    assert_ne!(moved, text, "the project names its scripts in the folder");
    fs::write(&project, moved).unwrap();
    let (dotnet, _) = run_of(&project, 60);
    let (native_library, _) = libraries();
    let mut kept = Vec::new();
    for cache in ["one", "two"] {
        let cache =
            Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("frost_test_fusion_native_cache_{cache}"));
        let _ = fs::remove_dir_all(&cache);
        let (out, said) =
            exported(project.to_str().unwrap(), "folder", &[("FROST_CACHE", cache.to_str().unwrap())]);
        assert!(
            said.contains(&format!(
                "Fusion compiled scripts/main.cs, scripts/sway.cs to machine code in {native_library}"
            )),
            "{said}"
        );
        for script in ["main.cs", "sway.cs"] {
            let description = fs::read_to_string(out.join("game/scripts").join(script)).unwrap();
            assert!(description.starts_with("compiled "), "{script}: {description}");
        }
        let (played, _) = run_of(&out.join("game/game.toml"), 60);
        assert_eq!(played, dotnet, "the exported game plays to .NET's checksum");
        let at =
            said.split("The C it was made from is kept in ").nth(1).unwrap().lines().next().unwrap().trim();
        kept.push(fs::read(Path::new(at).join("game.c")).unwrap());
        fs::remove_dir_all(&cache).unwrap();
    }
    assert!(kept[0] == kept[1], "the module's C is the same bytes from either cache");
}

/// How many instructions more a kernel's step may take in an export's library, cut into
/// units, than in one unit of the same C. Measured on 15 Dec 2026: each kernel within
/// -0.17 % and +0.02 % with the export's flags (within +0.71 % compiled by hand without
/// them), and one library counted twice within 0.15 % (`replay.c`: the least of a call's
/// repeats, as the system counts them; the count of the whole process moved 5 %).
const UNITS_MARGIN: f64 = 0.015;

/// Each kernel's instructions a step, as `replay.c` says them (its script's number first).
fn counted(said: &str) -> Vec<(u32, u64)> {
    said.lines()
        .filter_map(|line| {
            let script = line.strip_prefix("script ")?.split(':').next()?.parse().ok()?;
            let count = line.split(", ").last()?.strip_suffix(" instructions a step")?.parse().ok()?;
            Some((script, count))
        })
        .collect()
}

/// The C an export cuts into units costs the code nothing: the benchmark game's kernels
/// (`benches/fusion`, each a script and so a unit of its own), exported, replay a tape of
/// their steps through the library shipped and through one of the same C compiled as one
/// unit, and no kernel's step retires more than [`UNITS_MARGIN`] more instructions in the
/// first. Counted where the system counts a process's instructions (macOS); said elsewhere.
#[test]
fn an_export_s_units_cost_no_kernel_of_the_benchmark_more_than_one_unit_does() {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !machine() {
        return;
    }
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_fusion_native_units");
    let _ = fs::remove_dir_all(&out);
    let game = root().join("benches/fusion/game.toml");
    let (exported, folder) = (out.join("export"), out.join("export").to_str().unwrap().to_owned());
    let said = frost(
        &["export", "desktop", game.to_str().unwrap(), "--out", &folder, "--files", "loose"],
        &[("FROST_FUSION_NATIVE", "1")],
    );
    let told = text(&said.stderr);
    assert!(said.status.success(), "{told}");
    let kept =
        told.split("The C it was made from is kept in ").nth(1).unwrap().lines().next().unwrap().trim();
    let tape = out.join("tape.bin");
    let taped = frost(
        &["run", "--headless", "--steps", "3", exported.join("game/game.toml").to_str().unwrap()],
        &[("FROST_FUSION_TAPE", tape.to_str().unwrap())],
    );
    assert!(taped.status.success(), "{}", text(&taped.stderr));
    let header = fs::read_to_string(Path::new(kept).join("game.h")).unwrap();
    assert!(
        !header.contains("w2c_engine_call"),
        "the benchmark's kernels ask the engine nothing, which a tape cannot answer"
    );
    let one = out.join("one.dylib");
    let built = Command::new("cc")
        .arg("-dynamiclib")
        .args(frost_script::fusion_machine::FLAGS)
        .args(header.contains("w2c_env_chunks").then_some(frost_script::fusion_machine::CUTS))
        .args(["-I.", "game.c", "door.c", "-o"])
        .arg(&one)
        .current_dir(kept)
        .output()
        .unwrap();
    assert!(built.status.success(), "{}", text(&built.stderr));
    let program = out.join("replay");
    let replay = root().join("crates/frost_script/tests/fusion_oracle/replay.c");
    let built = Command::new("cc").args(["-O2", "-o"]).arg(&program).arg(&replay).output().unwrap();
    assert!(built.status.success(), "{}", text(&built.stderr));
    let count = |library: &Path| {
        let played = Command::new(&program).arg(library).arg(&tape).args(["3", "1"]).output().unwrap();
        let told = text(&played.stdout) + &text(&played.stderr);
        assert!(played.status.success() && told.contains(": 0 calls differ"), "{told}");
        counted(&told)
    };
    let (alone, units) = (count(&one), count(&exported.join("game").join(libraries().0)));
    fs::remove_dir_all(&out).unwrap();
    assert!(alone.len() > 8 && alone.len() == units.len(), "{alone:?} {units:?}");
    if alone.iter().all(|(_, count)| *count == 0) {
        return eprintln!("the instructions of a step were not counted: this system does not say them");
    }
    for ((script, one), (_, cut)) in alone.iter().zip(&units) {
        let more = *cut as f64 / *one as f64 - 1.0;
        eprintln!(
            "script {script}: {one} instructions a step as one unit, {cut} in units ({:+.2} %)",
            more * 100.0
        );
        assert!(more <= UNITS_MARGIN, "script {script}: {cut} instructions a step in units, {one} as one");
    }
}
