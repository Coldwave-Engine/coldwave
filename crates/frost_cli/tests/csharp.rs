//! A game in C# from the outside. Built and run only with the `dotnet` feature, on a
//! machine that has the .NET SDK: `cargo test -p frost_cli --features dotnet --test csharp`.
#![cfg(feature = "dotnet")]

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

// A 3D sound heard the same in C# as in Luau, in a file of its own to keep this one under 1000 lines.
#[path = "csharp/kept.rs"]
mod kept;
#[path = "csharp/kit.rs"]
mod kit;
#[path = "csharp/libraries.rs"]
mod libraries;
#[path = "csharp/nav.rs"]
mod nav;
#[path = "csharp/outline.rs"]
mod outline;
#[path = "csharp/pilot.rs"]
mod pilot;
#[path = "csharp/reload.rs"]
mod reload;
#[path = "csharp/server.rs"]
mod server;
#[path = "csharp/sound3d.rs"]
mod sound3d;
#[path = "csharp/testing.rs"]
mod testing;
#[path = "csharp/threads.rs"]
mod threads;

fn frost(args: &[&str]) -> Output {
    // What the C# compiler writes stays in the build's own folder.
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache");
    Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(args)
        .env("FROST_CACHE", cache)
        .output()
        .expect("the frost binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn a_game_whose_only_state_is_a_struct_is_put_back_whole_and_a_static_is_found_out() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_restore_csharp");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    let project =
        "scene = \"s.toml\"\nscripts = [\"go.cs\"]\nreplay = { steps = 600, checksum = \"0000000000000000\" }\n";
    fs::write(&game, project).unwrap();
    fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();

    // The speed grows each step and is in the struct the script keeps, which is in the
    // world: put back to any checkpoint, the game goes on as it did. The replay's
    // checksum is not asked about: this is another question than `frost test` asks.
    let kept = "using Coldwave;\n\n[State]\npublic struct Game\n{\n    public int Speed;\n    public bool Odd;\n}\n\npublic static class Go\n{\n    public static void Step(float dt, ref Game game, TransformColumns transform)\n    {\n        game.Speed += 1;\n        game.Odd = !game.Odd;\n        transform.X[0] += game.Speed % 7 + (game.Odd ? 0.5f : 0f);\n    }\n}\n";
    fs::write(folder.join("go.cs"), kept).unwrap();
    let output = frost(&["test", "--restore", game.to_str().unwrap()]);
    let said = text(&output.stdout);
    assert!(output.status.success(), "{said}{}", text(&output.stderr));
    assert!(
        said.contains("game.toml: ok: 600 steps, put back at 3 checkpoints: each went on the same\n"),
        "{said}"
    );

    // The same speed in a static field is the script's own, as a `local` is a Luau
    // script's: a snapshot does not hold it, and the same test finds it.
    let own = kept
        .replace("ref Game game, ", "")
        .replace("game.Speed", "speed")
        .replace("game.Odd", "odd")
        .replace(
            "public static class Go\n{\n",
            "public static class Go\n{\n    static int speed;\n    static bool odd;\n",
        );
    fs::write(folder.join("go.cs"), own).unwrap();
    let output = frost(&["test", "--restore", game.to_str().unwrap()]);
    let said = text(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{said}{}", text(&output.stderr));
    assert!(
        said.contains("game.toml: FAILED: put back to step 0 and played again to step 256, the game first goes another way at step 1: its world checksum is "),
        "{said}"
    );
    // The advice is in C#'s words: the variable is a static field, and nothing is a `local`.
    assert!(
        said.contains("A snapshot does not hold what a script keeps in a static field: after a restore it still has the value from the future the game came back from. Move it into the script's `[State]` struct, which a snapshot holds, or, if it is a cache the script can build again, empty it in `OnRestore()`;"),
        "{said}"
    );
    assert!(!said.contains("`local`") && !said.contains("on_restore"), "{said}");
}

#[test]
fn script_state_says_which_of_a_scripts_kept_numbers_is_a_thing() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_kinds_csharp");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    fs::write(&game, "scene = \"s.toml\"\nscripts = [\"count.luau\", \"aim.cs\"]\n").unwrap();
    fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
    fs::write(folder.join("count.luau"), "state.steps = 0\nfunction step(dt)\n    state.steps += 1\nend\n")
        .unwrap();
    let aim = "using Coldwave;\n\n[State]\npublic struct Aim\n{\n    public Thing Target;\n    public Thing Nobody;\n    public int Seen;\n}\n\npublic static class Aiming\n{\n    public static void Step(float dt, ref Aim aim, TransformColumns transform)\n    {\n        aim.Target = transform.Thing(0);\n        aim.Seen += 1;\n    }\n}\n";
    fs::write(folder.join("aim.cs"), aim).unwrap();

    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache");
    let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["serve", game.to_str().unwrap()])
        .env("FROST_CACHE", cache)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the frost binary runs");
    let asked = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"game.step\",\"params\":{\"steps\":2}}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"script.state\"}\n{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"script.state\",\"params\":{\"name\":\"count.luau\"}}\n";
    child.stdin.take().unwrap().write_all(asked.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    let (said, errors) = (text(&output.stdout), text(&output.stderr));
    let answers: Vec<&str> = said.lines().collect();
    assert_eq!(answers.len(), 3, "{said}{errors}");
    // The one thing of the scene is the first the world made: slot 0, never used before,
    // which is the number 0 as Luau has it. No thing is -1. The kinds name the two fields
    // that are a thing and leave out the plain one, and say nothing of the Luau script.
    assert_eq!(
        answers[1],
        "{\"id\":2,\"jsonrpc\":\"2.0\",\"result\":{\"kinds\":{\"aim.cs\":{\"Nobody\":\"thing\",\"Target\":\"thing\"}},\"states\":{\"aim.cs\":{\"Nobody\":-1,\"Seen\":2,\"Target\":0},\"count.luau\":{\"steps\":2}},\"step\":2}}",
        "{errors}"
    );
    assert_eq!(
        answers[2],
        "{\"id\":3,\"jsonrpc\":\"2.0\",\"result\":{\"kinds\":{},\"states\":{\"count.luau\":{\"steps\":2}},\"step\":2}}",
        "{errors}"
    );
}

#[test]
fn games_started_together_on_an_empty_cache_each_run_their_own_script_of_one_name() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_together_csharp");
    let _ = fs::remove_dir_all(&folder);
    // A cache nothing was compiled into: each `frost` finds the engine's own C# missing too.
    let cache = folder.join("cache");
    let games: Vec<_> = (1..=4).map(|by| folder.join(format!("g{by}"))).collect();
    for (game, by) in games.iter().zip(1..) {
        fs::create_dir_all(game).unwrap();
        fs::write(game.join("game.toml"), "scene = \"s.toml\"\nscripts = [\"go.cs\"]\n").unwrap();
        fs::write(game.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
        let go = format!("using Coldwave;\n\npublic static class Go\n{{\n    public static void Step(float dt, TransformColumns transform)\n    {{\n        transform.X[0] += {by}f;\n    }}\n}}\n");
        fs::write(game.join("go.cs"), go).unwrap();
    }
    let start = |game: &Path| {
        Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["run", "--headless", "--steps", "30", game.join("game.toml").to_str().unwrap()])
            .env("FROST_CACHE", &cache)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the frost binary runs")
    };
    let world = |output: &Output| {
        let said = text(&output.stdout);
        assert!(output.status.success(), "{said}{}", text(&output.stderr));
        said.lines().find_map(|line| line.strip_prefix("world checksum: ")).expect(&said).to_owned()
    };
    let together: Vec<_> = games.iter().map(|game| start(game)).collect();
    let together: Vec<String> =
        together.into_iter().map(|child| world(&child.wait_with_output().unwrap())).collect();
    // Each alone afterwards, one after the other: the same world, and four different ones.
    let alone: Vec<String> =
        games.iter().map(|game| world(&start(game).wait_with_output().unwrap())).collect();
    assert_eq!(together, alone);
    let mut different = alone.clone();
    different.sort();
    different.dedup();
    assert_eq!(different.len(), 4, "{alone:?}");
}

#[test]
fn what_was_accepted_names_the_dotnet_it_ran_on_and_a_failing_replay_says_when_that_is_another() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_runtime_csharp");
    let _ = fs::remove_dir_all(&folder);
    // Two games in one folder, so one `frost` plays both: the C# one first, by its name.
    let (sharp, luau) = (folder.join("a_sharp"), folder.join("b_luau"));
    let scene = "[dot]\nTransform = { x = 1, y = 0 }\n";
    let project = |script: &str| {
        format!("scene = \"s.toml\"\nscripts = [\"{script}\"]\nreplay = {{ steps = 60, checksum = \"0000000000000000\" }}\n")
    };
    let go = "using Coldwave;\n\npublic static class Go\n{\n    public static void Step(float dt, TransformColumns transform)\n    {\n        transform.X[0] += 1f;\n    }\n}\n";
    for (game, script, source) in [
        (&sharp, "go.cs", go),
        (&luau, "go.luau", "function step(dt)\n    state.n = (state.n or 0) + 1\nend\n"),
    ] {
        fs::create_dir_all(game).unwrap();
        fs::write(game.join("game.toml"), project(script)).unwrap();
        fs::write(game.join("s.toml"), scene).unwrap();
        fs::write(game.join(script), source).unwrap();
    }
    let output = frost(&["test", "--write", folder.to_str().unwrap()]);
    assert!(output.status.success(), "{}{}", text(&output.stdout), text(&output.stderr));
    let manifest = |game: &Path| -> serde_json::Value {
        let file = game.join(".frost/accepted/game/manifest.json");
        serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
    };
    // The C# game's record names the .NET it ran on; the Luau game's does not, though the
    // same `frost` had started .NET by then.
    let accepted = manifest(&sharp);
    let major = accepted["dotnet"].as_str().expect("the record of a game with C# names its .NET").to_owned();
    assert!(major.parse::<u32>().is_ok_and(|major| major >= 10), "{major}");
    assert!(accepted["engine"].is_string());
    assert!(manifest(&luau).get("dotnet").is_none());

    // A change of the game on the .NET it was accepted on is told as before, with no word of .NET.
    let game = sharp.join("game.toml");
    fs::write(sharp.join("go.cs"), go.replace("+= 1f", "+= 2f")).unwrap();
    let output = frost(&["test", game.to_str().unwrap()]);
    let said = text(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{said}{}", text(&output.stderr));
    assert!(said.contains("game.toml: FAILED: ") && !said.contains(".NET"), "{said}");

    // The same failure with a record from another .NET says that first, and then all it said.
    let rest = said.split_once("game.toml: FAILED: ").unwrap().1.to_owned();
    let mut other = accepted.clone();
    other["dotnet"] = serde_json::json!("9");
    fs::write(
        sharp.join(".frost/accepted/game/manifest.json"),
        serde_json::to_string_pretty(&other).unwrap(),
    )
    .unwrap();
    let output = frost(&["test", game.to_str().unwrap()]);
    let said = text(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{said}{}", text(&output.stderr));
    let first = format!("game.toml: FAILED: it was accepted on .NET 9 and this is .NET {major}, which may give a C# script other numbers outside `[FusionCompile]`: play it on .NET 9 (`DOTNET_ROOT`) to tell that from a change of the game. Then: {rest}");
    assert!(said.contains(&first), "{said}");
    // `--json` has the two versions as a field of their own, for who must not read a
    // sentence; the Luau game beside it has none.
    let runs = |output: &Output| -> serde_json::Value {
        let line = text(&output.stdout);
        serde_json::from_str::<serde_json::Value>(line.trim()).unwrap_or_else(|_| panic!("not JSON: {line}"))
            ["runs"]
            .clone()
    };
    let both = runs(&frost(&["test", "--json", folder.to_str().unwrap()]));
    let other = serde_json::json!({"accepted": "9", "here": major});
    assert_eq!((&both[0]["passed"], &both[0]["dotnet"]), (&serde_json::json!(false), &other), "{both}");
    assert!(both[0]["said"].as_str().unwrap().starts_with("it was accepted on .NET 9"), "{both}");
    assert_eq!(
        (&both[1]["passed"], &both[1]["dotnet"]),
        (&serde_json::json!(true), &serde_json::Value::Null),
        "{both}"
    );

    // A replay that holds says nothing of it in its line, whatever the record names; the
    // field still names the two.
    fs::write(sharp.join("go.cs"), go).unwrap();
    let output = frost(&["test", game.to_str().unwrap()]);
    let said = text(&output.stdout);
    assert!(output.status.success() && !said.contains(".NET"), "{said}{}", text(&output.stderr));
    let held = runs(&frost(&["test", "--json", game.to_str().unwrap()]));
    assert_eq!((&held[0]["passed"], &held[0]["dotnet"]), (&serde_json::json!(true), &other), "{held}");
    // And `--write` names this .NET again, as it names this engine.
    let output = frost(&["test", "--write", game.to_str().unwrap()]);
    assert!(output.status.success(), "{}", text(&output.stdout));
    assert_eq!(manifest(&sharp)["dotnet"].as_str(), Some(major.as_str()));
    let same = runs(&frost(&["test", "--json", game.to_str().unwrap()]));
    assert_eq!(
        (&same[0]["passed"], &same[0]["dotnet"]),
        (&serde_json::json!(true), &serde_json::Value::Null),
        "{same}"
    );
}

/// The process group of a `frost` this file started under another environment, stopped when
/// the test is done with it, failed or not. The C# compiler's server that a `frost` starts
/// is shared by every program of this person's and outlives the `frost` by ten idle
/// minutes, in the environment it was started in; it stays in the group of whoever
/// started it (measured), so stopping the group stops it and nothing that was there before.
#[cfg(unix)]
struct Group(u32);

#[cfg(unix)]
impl Drop for Group {
    fn drop(&mut self) {
        // `kill -- -N` is the group N. Nobody left in it is no error worth a word.
        let _ = Command::new("kill").args(["--", &format!("-{}", self.0)]).output();
    }
}

/// `frost` under a German environment, which writes a half as `0,5`, in a group of its own
/// and with a compiler's server of this run's own name.
#[cfg(unix)]
fn german(args: &[&str]) -> (std::process::Child, Group) {
    use std::os::unix::process::CommandExt;
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache");
    let child = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(args)
        .env("FROST_CACHE", cache)
        .env("FROST_CSHARP_SERVER", format!("frost-test-german-{}", std::process::id()))
        .envs([("LC_ALL", "de_DE.UTF-8"), ("LANG", "de_DE.UTF-8"), ("LC_NUMERIC", "de_DE.UTF-8")])
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the frost binary runs");
    let group = Group(child.id());
    (child, group)
}

#[cfg(unix)]
#[test]
fn under_a_german_environment_luau_reads_numbers_as_before_and_the_compiler_answers_in_english() {
    // The same process runs Luau, which reads text into a number with the C library's
    // routine, and that follows the process's locale. A program starts in the plain one
    // whatever the machine is set to; the question is whether starting .NET changes it,
    // as a runtime that asked the environment for its locale would. It does not, and this
    // is the guard. What it guards, measured with the process made to ask after .NET
    // starts: `tonumber("0.5")` is nil, `tonumber("0,5")` is 0.5 and `string.format` writes
    // "0,50"; `tostring(0.5)` and the arithmetic stay right. And the strongest reason: a
    // script compiled after that is refused where it writes `0.5` (`E0301 read.luau line 5:
    // the script is not valid Luau: Malformed number`), so every game with a fraction in it
    // would stop loading. So: `frost` under a region that writes a decimal comma, a game with
    // one C# script, and a Luau script that is compiled again and stepped after .NET has
    // started.
    //
    // A compiler's server started here is a German one, and the person's shared one would
    // answer the next program of theirs in German for ten minutes (measured, before `frost`
    // named the compiler's language: this test made another run's error say `; erwartet`).
    // So this test owns its server: `FROST_CSHARP_SERVER` names one for this run alone, which
    // no other program finds and which answers no other (measured on .NET 11 and 10: a
    // compile under a plain environment that names a German server is answered in German,
    // one with another name in English). That is also why the second half below can fail
    // every time: no server started in English by someone else answers it. And each `frost`
    // here is in a group of its own that is stopped after it, the server with it.
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_locale_csharp");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    fs::write(&game, "scene = \"s.toml\"\nscripts = [\"read.luau\", \"go.cs\"]\n").unwrap();
    fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 0.5, y = 0 }\n").unwrap();
    let read = "function step(dt)\n    state.read = tonumber(\"0.5\") or -1\n    state.wide = tonumber(\"1e3\") or -1\n    state.comma = tonumber(\"0,5\") or -1\n    state.said = tostring(0.5)\n    state.shown = string.format(\"%.2f|%g\", 0.5, 0.25)\n    state.half = 0.5 + 0.25\nend\n";
    fs::write(folder.join("read.luau"), read).unwrap();
    let go = "using Coldwave;\n\npublic static class Go\n{\n    public static void Step(float dt, TransformColumns transform)\n    {\n        transform.Y[0] = float.Parse(\"0.25\");\n    }\n}\n";
    fs::write(folder.join("go.cs"), go).unwrap();

    let (mut child, _served) = german(&["serve", game.to_str().unwrap()]);
    // The game is loaded again from its files after .NET has started: the Luau compiler
    // reads the script's `0.5` and the engine the scene's.
    let asked = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"game.step\",\"params\":{\"steps\":2}}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"game.reset\"}\n{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"game.step\",\"params\":{\"steps\":2}}\n{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"script.state\"}\n{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"world.get\",\"params\":{\"entity\":\"dot\",\"component\":\"Transform\"}}\n";
    child.stdin.take().unwrap().write_all(asked.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    let (said, errors) = (text(&output.stdout), text(&output.stderr));
    let answers: Vec<&str> = said.lines().collect();
    assert_eq!(answers.len(), 5, "{said}{errors}");
    assert!(answers[1].contains("\"step\":0"), "the game loads again: {said}{errors}");
    // A point is read and a comma is not; a number is written with a point.
    assert_eq!(
        answers[3],
        "{\"id\":4,\"jsonrpc\":\"2.0\",\"result\":{\"kinds\":{},\"states\":{\"go.cs\":{},\"read.luau\":{\"comma\":-1,\"half\":0.75,\"read\":0.5,\"said\":\"0.5\",\"shown\":\"0.50|0.25\",\"wide\":1000}},\"step\":2}}",
        "{errors}"
    );
    assert!(answers[4].contains("\"x\":0.5,\"y\":0.25"), "{said}{errors}");

    // And the C# compiler answers that `frost` in English, as it does every other: its server
    // here was started in German, and left to itself says `; erwartet`.
    fs::write(folder.join("go.cs"), go.replace("float.Parse(\"0.25\");", "float.Parse(\"0.25\")")).unwrap();
    let (child, _ran) = german(&["run", "--headless", "--steps", "1", game.to_str().unwrap()]);
    let output = child.wait_with_output().unwrap();
    let said = format!("{}{}", text(&output.stdout), text(&output.stderr));
    assert!(said.contains("E0309 go.cs line 7: the script did not compile: CS1002: ; expected."), "{said}");
}

#[test]
fn checking_a_game_writes_the_project_a_language_server_is_started_on_and_says_where_it_is() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_editor_csharp");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("more")).unwrap();
    fs::create_dir_all(folder.join("lib")).unwrap();
    let game = folder.join("game.toml");
    fs::write(
        &game,
        "scene = \"s.toml\"\nscripts = [\"go.cs\", \"more/aim & fire.cs\"]\nlibraries = [\"lib/kit.cs\"]\n",
    )
    .unwrap();
    fs::write(folder.join("lib/kit.cs"), "public static class Kit { public static float One() => 1f; }\n")
        .unwrap();
    fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
    let go = "using Coldwave;\n\npublic static class Go\n{\n    public static void Step(float dt, TransformColumns transform)\n    {\n        transform.X[0] += 1f;\n    }\n}\n";
    fs::write(folder.join("go.cs"), go).unwrap();
    // The second script does not compile: the very case a person opens the editor for.
    fs::write(folder.join("more/aim & fire.cs"), go.replace("Go", "Aim").replace("+= 1f;", "+= 1f")).unwrap();

    let output = frost(&["check", "--json", game.to_str().unwrap()]);
    let said = text(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{said}{}", text(&output.stderr));
    let report: serde_json::Value = serde_json::from_str(said.trim()).expect(&said);
    assert_eq!(report["errors"], 1, "{said}");
    assert_eq!(report["problems"][0]["code"], "E0309", "{said}");
    // Where the server is started, and what the engine compiles with: fields, not a sentence.
    let csharp = &report["csharp"];
    let solution = Path::new(csharp["solution"].as_str().expect(&said));
    assert!(solution.is_file() && solution.ends_with("game.slnx"), "{said}");
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache");
    assert!(solution.starts_with(&cache), "in the cache, not in the game's folder: {said}");
    let dotnet = csharp["dotnet"].as_str().expect(&said);
    assert!(dotnet.parse::<u32>().is_ok_and(|major| major >= 10), "{said}");
    let compiler: Vec<&str> = csharp["compiler"].as_str().expect(&said).split('.').collect();
    assert!(compiler.len() == 3 && compiler.iter().all(|part| part.parse::<u32>().is_ok()), "{said}");
    assert_eq!(
        fs::read_to_string(solution).unwrap(),
        "<Solution>\n  <Project Path=\"script.csproj\" />\n</Solution>\n"
    );

    // The project names the game's own files where they are, the engine's generator, the
    // game's parts as the generator reads them, and the assemblies of the engine's .NET.
    let beside = solution.parent().unwrap();
    let project = fs::read_to_string(beside.join("script.csproj")).unwrap();
    let named = |file: &str| {
        let whole = folder.join(file).to_string_lossy().replace('\\', "/").replace('&', "&amp;");
        project.contains(&format!("<Compile Include=\"{whole}\" />"))
    };
    assert!(named("go.cs") && named("more/aim & fire.cs"), "{project}");
    // And the project's C# libraries, which every script is compiled with.
    assert!(named("lib/kit.cs"), "{project}");
    assert!(project.contains(&format!("<TargetFramework>net{dotnet}.0</TargetFramework>")), "{project}");
    assert!(project.contains("/Coldwave.Generator.dll\" />") && project.contains("/*.dll\" />"), "{project}");
    assert!(project.contains("/schema.txt\" />"), "{project}");
    let parts = fs::read_to_string(beside.join("schema.txt")).unwrap();
    assert!(parts.lines().any(|line| line == "Transform x:f32 y:f32"), "{parts}");
    assert!(
        !folder.join("script.csproj").exists() && !folder.join("obj").exists(),
        "nothing in the game's folder"
    );

    // The running game says the same, and a game with no C# says null.
    fs::write(folder.join("more/aim & fire.cs"), go.replace("Go", "Aim")).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["serve", game.to_str().unwrap()])
        .env("FROST_CACHE", &cache)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the frost binary runs");
    let asked = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"game.info\"}\n";
    child.stdin.take().unwrap().write_all(asked.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    let info: serde_json::Value = serde_json::from_str(text(&output.stdout).trim())
        .unwrap_or_else(|_| panic!("{}", text(&output.stderr)));
    // game.info adds how each script runs, which a check of the files does not know.
    let mut running = info["result"]["csharp"].clone();
    let scripts = running.as_object_mut().and_then(|fields| fields.remove("scripts"));
    assert_eq!(
        scripts,
        Some(serde_json::json!({"go.cs": "runtime", "more/aim & fire.cs": "runtime"})),
        "{info}"
    );
    assert_eq!(running, *csharp, "{info}");

    fs::write(&game, "scene = \"s.toml\"\n").unwrap();
    let output = frost(&["check", "--json", game.to_str().unwrap()]);
    let report: serde_json::Value = serde_json::from_str(text(&output.stdout).trim()).unwrap();
    assert!(output.status.success() && report["csharp"].is_null(), "{report}");
}

#[test]
fn a_csharp_script_swapped_over_the_protocol_keeps_the_game_and_one_that_does_not_compile_names_its_line_and_column(
) {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_reload_csharp");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    fs::write(&game, "scene = \"s.toml\"\nscripts = [\"walk.cs\"]\n").unwrap();
    fs::write(folder.join("s.toml"), "[hero]\nTransform = { x = 0, y = 0 }\n").unwrap();
    let walk = "using Coldwave;\n\n[State]\npublic struct Walk\n{\n    public int Steps;\n}\n\npublic static class Walker\n{\n    public static void Step(float dt, ref Walk walk)\n    {\n        walk.Steps += 1;\n        Thing hero = World.Find(\"hero\");\n        World.Set(hero, \"Transform\", \"x\", World.Get(hero, \"Transform\", \"x\") + 1);\n    }\n}\n";
    fs::write(folder.join("walk.cs"), walk).unwrap();
    let json = |text: &str| serde_json::to_string(text).unwrap();
    // The same walk, now also up, and making a thing each step.
    let up = walk.replace(
        "World.Get(hero, \"Transform\", \"x\") + 1);",
        "World.Get(hero, \"Transform\", \"x\") + 1);\n        World.Set(hero, \"Transform\", \"y\", walk.Steps);\n        World.Spawn(\"Transform\");",
    );
    let broken = up.replace("walk.Steps += 1;", "walk.Steps += Nothing;");
    let asked = [
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"game.step\",\"params\":{\"steps\":10}}".to_owned(),
        format!("{{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"script.reload\",\"params\":{{\"name\":\"walk.cs\",\"source\":{}}}}}", json(&up)),
        "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"game.step\",\"params\":{\"steps\":5}}".to_owned(),
        format!("{{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"script.reload\",\"params\":{{\"name\":\"walk.cs\",\"source\":{}}}}}", json(&broken)),
        "{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"game.step\",\"params\":{\"steps\":5}}".to_owned(),
        "{\"jsonrpc\":\"2.0\",\"id\":6,\"method\":\"script.state\"}".to_owned(),
        "{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"world.entities\"}".to_owned(),
    ];
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache");
    let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["serve", game.to_str().unwrap()])
        .env("FROST_CACHE", cache)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the frost binary runs");
    child.stdin.take().unwrap().write_all((asked.join("\n") + "\n").as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    let (said, errors) = (text(&output.stdout), text(&output.stderr));
    let answers: Vec<serde_json::Value> =
        said.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(answers.len(), 7, "{said}{errors}");
    assert_eq!(answers[1]["result"]["name"], "walk.cs", "{said}");
    let refused = &answers[3]["error"]["data"];
    assert_eq!(
        (refused["code"].as_str(), refused["line"].as_u64(), refused["column"].as_u64()),
        (Some("E0309"), Some(13), Some(23)),
        "{said}"
    );
    // Twenty steps: ten of the first code, ten of the second (the broken one never ran),
    // and the steps counted through both swaps.
    assert_eq!(answers[5]["result"]["states"]["walk.cs"]["Steps"], 20, "{said}");
    let things = answers[6]["result"]["entities"].as_array().map_or(0, Vec::len);
    assert_eq!(things, 11, "the hero and a thing for each of the ten steps of the second code: {said}");
}

#[test]
fn blame_names_the_csharp_line_that_wrote_a_value_and_the_step_that_wrote_a_column() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_blame_csharp");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    fs::write(&game, "scene = \"s.toml\"\nscripts = [\"walk.cs\"]\n").unwrap();
    fs::write(folder.join("s.toml"), "[hero]\nTransform = { x = 0, y = 0 }\n").unwrap();
    let walk = "using Coldwave;\n\npublic static class Walker\n{\n    public static void Step(float dt, TransformColumns transform)\n    {\n        Thing hero = World.Find(\"hero\");\n        World.Set(hero, \"Transform\", \"x\", World.Get(hero, \"Transform\", \"x\") + 1);\n        transform.Y[transform.Row(hero)] += 2;\n        World.Spawn(\"Transform\", name: \"made\");\n    }\n}\n";
    fs::write(folder.join("walk.cs"), walk).unwrap();
    let asked = [
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"blame.on\"}",
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"game.step\",\"params\":{\"steps\":1}}",
        "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"blame.value\",\"params\":{\"entity\":\"hero\",\"component\":\"Transform\",\"field\":\"x\"}}",
        "{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"blame.value\",\"params\":{\"entity\":\"hero\",\"component\":\"Transform\",\"field\":\"y\"}}",
        "{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"blame.entity\",\"params\":{\"entity\":\"made\"}}",
    ];
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache");
    let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["serve", game.to_str().unwrap()])
        .env("FROST_CACHE", cache)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the frost binary runs");
    child.stdin.take().unwrap().write_all((asked.join("\n") + "\n").as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    let (said, errors) = (text(&output.stdout), text(&output.stderr));
    let answers: Vec<serde_json::Value> =
        said.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(answers.len(), 5, "{said}{errors}");
    let x = &answers[2]["result"]["writer"];
    assert_eq!(
        (x["kind"].as_str(), x["file"].as_str(), x["line"].as_u64()),
        (Some("script"), Some("walk.cs"), Some(8)),
        "{said}"
    );
    assert_eq!(
        x["text"], "World.Set(hero, \"Transform\", \"x\", World.Get(hero, \"Transform\", \"x\") + 1);",
        "{said}"
    );
    // A span names no line: the write is the step's, at the line `Step` is declared on.
    let y = &answers[3]["result"]["writer"];
    assert_eq!(
        (y["kind"].as_str(), y["file"].as_str(), y["line"].as_u64(), y["new"].as_f64()),
        (Some("script"), Some("walk.cs"), Some(5), Some(2.0)),
        "{said}"
    );
    let made = &answers[4]["result"];
    assert_eq!(made["made"]["line"], 10, "{said}");
}

/// Held to Fusion (`FROST_CSHARP_WEB=0`), as every game in C# was before one that is not
/// marked went to the web with .NET's runtime beside the player (`web_csharp.rs`).
#[test]
fn an_unmarked_csharp_script_is_refused_with_the_fusion_web_route_and_the_old_mark_is_warned_of() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_export_csharp");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    fs::write(&game, "scene = \"s.toml\"\nscripts = [\"go.cs\"]\n").unwrap();
    fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
    let step = |mark: &str| {
        format!(
            "using Coldwave;\n{mark}\npublic static class Go {{ public static void Step(float dt) {{ }} }}\n"
        )
    };
    fs::write(folder.join("go.cs"), step("")).unwrap();
    let out = folder.join("web");
    let output = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["export", "web"])
        .arg(&game)
        .arg("--out")
        .arg(&out)
        .env("FROST_CSHARP_WEB", "0")
        .env("FROST_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache"))
        .output()
        .unwrap();
    let said = text(&output.stderr);
    assert!(!output.status.success(), "{said}");
    // Every method of it compiles, and none is a step the engine calls.
    assert!(said.contains("go.cs has no `Step` Fusion compiles"), "{said}");
    assert!(!out.exists(), "nothing was written");
    // `[Fifth]`, the old name, still loads, and `frost check` says so on its line; the new name is not warned of.
    for (mark, warned) in [("[Fifth]", true), ("[FusionCompile]", false)] {
        fs::write(folder.join("go.cs"), step(mark)).unwrap();
        let output = frost(&["check", game.to_str().unwrap()]);
        let said = text(&output.stdout);
        let line = "go.cs:2: warning: W0314 go.cs: line 2: `[Fifth]` is now `[FusionCompile]`; the old name works until the next release";
        assert!(
            output.status.success() && said.contains(line) == warned && said.contains("W0314") == warned,
            "{said}"
        );
    }
}

/// What `frost serve` answers for the world, but for the parts `without`, after each step
/// of a game's recording up to `steps`.
fn sums(game: &Path, without: &[&str], steps: u32) -> Vec<String> {
    let mut asked = String::new();
    for step in 1..=steps {
        asked.push_str(&format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{},\"method\":\"game.seek\",\"params\":{{\"step\":{step}}}}}\n",
            2 * step
        ));
        asked.push_str(&format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{},\"method\":\"world.checksum\",\"params\":{{\"without\":{}}}}}\n",
            2 * step + 1,
            serde_json::to_string(without).unwrap()
        ));
    }
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache");
    let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["serve", game.to_str().unwrap()])
        .env("FROST_CACHE", cache)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the frost binary runs");
    // Written beside the reading: the answers would fill the pipe before the asking ends.
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(asked.as_bytes()).unwrap());
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap();
    let answers = text(&output.stdout);
    let answers: Vec<serde_json::Value> =
        answers.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    let sums: Vec<String> = answers
        .iter()
        .filter(|answer| answer["id"].as_u64().is_some_and(|id| id % 2 == 1))
        .map(|answer| answer["result"]["checksum"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(sums.len(), steps as usize, "{}", text(&output.stderr));
    sums
}

#[test]
fn vigil_in_csharp_is_the_luau_vigil_to_the_bit_at_every_step_of_the_recorded_game() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    // The whole recording: the title, five waves and dawn.
    let steps = 3732;
    let luau = sums(&fixtures.join("arena/game.toml"), &["state"], steps);
    // What each keeps of the game differs in form: Luau's `state` lists, and C#'s [State]
    // struct and Mote component, which the Luau game has not.
    let csharp = sums(&fixtures.join("csharp/vigil/game.toml"), &["state", "Mote"], steps);
    let first = luau.iter().zip(&csharp).position(|(one, other)| one != other);
    assert_eq!(first, None, "the worlds part after step {}", first.unwrap_or(0) + 1);
    let distinct: std::collections::BTreeSet<&String> = luau.iter().collect();
    assert!(distinct.len() > 3000, "the game moves: {} worlds", distinct.len());
}

/// A game written twice, in Luau and in C#, each in a folder of its own beside the other.
fn twins(
    name: &str,
    project: &str,
    scene: &str,
    luau: &str,
    csharp: &str,
) -> (std::path::PathBuf, std::path::PathBuf) {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    let mut games = Vec::new();
    for (side, script, source) in [("luau", "main.luau", luau), ("csharp", "main.cs", csharp)] {
        let at = folder.join(side);
        fs::create_dir_all(&at).unwrap();
        fs::write(at.join("game.toml"), project.replace("SCRIPT", script)).unwrap();
        fs::write(at.join("scene.toml"), scene).unwrap();
        fs::write(at.join(script), source).unwrap();
        games.push(at.join("game.toml"));
    }
    (games[0].clone(), games[1].clone())
}

/// Holds two games to each other for `steps` steps of their recording, but for what each
/// script keeps, and says how many worlds they went through.
fn held(luau: &Path, csharp: &Path, steps: u32) -> usize {
    let (one, other) = (sums(luau, &["state"], steps), sums(csharp, &["state"], steps));
    let first = one.iter().zip(&other).position(|(one, other)| one != other);
    assert_eq!(first, None, "the worlds part after step {}", first.unwrap_or(0) + 1);
    one.iter().collect::<std::collections::BTreeSet<_>>().len()
}

const ASKED_2D: &str = "[floor]\nTransform = { x = 0, y = -20 }\nCollider = { w = 400, h = 20 }\n\n[hero]\nTransform = { x = -50, y = 10 }\nCollider = { shape = \"capsule\", w = 12, h = 24 }\nMover = {}\n\n[crate]\nTransform = { x = 20, y = 40 }\nCollider = { w = 16, h = 16 }\nBody = {}\n\n[ball]\nTransform = { x = 60, y = 80 }\nCollider = { w = 10, h = 10 }\nBody = {}\n\n[tally]\nTally = {}\n";

const LUAU_2D: &str = r#"
function step(dt)
    local tally, hero, crate, ball = find("tally"), find("hero"), find("crate"), find("ball")
    local n = get(tally, "Tally", "n") + 1
    set(tally, "Tally", "n", n)
    local hit = physics.linecast(-100, 100, -100, -100)
    set(tally, "Tally", "hit", if hit then hit.y else -1)
    set(tally, "Tally", "fraction", if hit then hit.fraction else -1)
    local cast = physics.cast(-150, 20, 10, 10, 300, 0, 0xffff, hero)
    set(tally, "Tally", "cast", if cast then cast.x else -1)
    set(tally, "Tally", "touching", #physics.overlap(0, 0, 200, 60))
    set(tally, "Tally", "ground", if physics.ground(hero) == find("floor") then 1 else 0)
    set(tally, "Tally", "mass", physics.mass(crate) or -1)
    if n % 30 == 0 then
        local pushed = if physics.impulse(crate, 40, 120, 25, 45) then 1 else 0
        set(tally, "Tally", "pushed", get(tally, "Tally", "pushed") + pushed)
    end
    physics.force(ball, 10, 300)
    if n == 100 then physics.pause(true) end
    if n == 130 then physics.pause(false) end
    set(tally, "Tally", "paused", if physics.paused() then 1 else 0)
    set(hero, "Mover", "vx", 20)
end
"#;

const CSHARP_2D: &str = r#"
using Coldwave;

public static class Asker
{
    public static void Step(float dt)
    {
        Thing tally = World.Find("tally"), hero = World.Find("hero"), crate = World.Find("crate"), ball = World.Find("ball");
        double n = World.Get(tally, "Tally", "n") + 1;
        World.Set(tally, "Tally", "n", n);
        Hit? hit = Physics.Linecast(-100, 100, -100, -100);
        World.Set(tally, "Tally", "hit", hit?.Y ?? -1);
        World.Set(tally, "Tally", "fraction", hit?.Fraction ?? -1);
        Hit? cast = Physics.Cast(-150, 20, 10, 10, 300, 0, 0xffff, hero);
        World.Set(tally, "Tally", "cast", cast?.X ?? -1);
        World.Set(tally, "Tally", "touching", Physics.Overlap(0, 0, 200, 60).Length);
        World.Set(tally, "Tally", "ground", Physics.Ground(hero).Is(World.Find("floor")) ? 1 : 0);
        World.Set(tally, "Tally", "mass", Physics.Mass(crate) ?? -1);
        if (n % 30 == 0)
        {
            int pushed = Physics.Impulse(crate, new Vec2(40, 120), new Vec2(25, 45)) ? 1 : 0;
            World.Set(tally, "Tally", "pushed", World.Get(tally, "Tally", "pushed") + pushed);
        }
        Physics.Force(ball, new Vec2(10, 300));
        if (n == 100) Physics.Pause(true);
        if (n == 130) Physics.Pause(false);
        World.Set(tally, "Tally", "paused", Physics.Paused() ? 1 : 0);
        World.Set(hero, "Mover", "vx", 20);
    }
}
"#;

const ASKED_3D: &str = "[floor]\nTransform = { x = 0, y = -0.5, z = 0 }\nCollider = { w = 20, h = 1, d = 20 }\n\n[crate]\nTransform = { x = 0, y = 2, z = 0 }\nCollider = { w = 1, h = 1, d = 1 }\nBody = {}\n\n[ball]\nTransform = { x = 3, y = 1, z = 1 }\nCollider = { shape = \"sphere\", w = 0.5, h = 0.5, d = 0.5 }\nBody = {}\n\n[tally]\nTally = {}\n";

const LUAU_3D: &str = r#"
function step(dt)
    local tally, crate, ball = find("tally"), find("crate"), find("ball")
    local n = get(tally, "Tally", "n") + 1
    set(tally, "Tally", "n", n)
    local hit = physics.linecast(0, 10, 0.2, 0, -10, 0.2)
    set(tally, "Tally", "hit", if hit then hit.y else -1)
    set(tally, "Tally", "fraction", if hit then hit.nz else -1)
    set(tally, "Tally", "mass", physics.mass(crate) or -1)
    if n % 40 == 0 then
        local pushed = if physics.impulse(crate, 1, 4, -1, 0.3, 2.4, 0.1) then 1 else 0
        set(tally, "Tally", "pushed", get(tally, "Tally", "pushed") + pushed)
    end
    physics.force(ball, -2, 12, 0.5)
end
"#;

const CSHARP_3D: &str = r#"
using Coldwave;

public static class Asker
{
    public static void Step(float dt)
    {
        Thing tally = World.Find("tally"), crate = World.Find("crate"), ball = World.Find("ball");
        double n = World.Get(tally, "Tally", "n") + 1;
        World.Set(tally, "Tally", "n", n);
        Hit? hit = Physics.Linecast(0, 10, 0.2, 0, -10, 0.2);
        World.Set(tally, "Tally", "hit", hit?.Y ?? -1);
        World.Set(tally, "Tally", "fraction", hit?.Nz ?? -1);
        World.Set(tally, "Tally", "mass", Physics.Mass(crate) ?? -1);
        if (n % 40 == 0)
        {
            int pushed = Physics.Impulse(crate, new Vec3(1, 4, -1), new Vec3(0.3, 2.4, 0.1)) ? 1 : 0;
            World.Set(tally, "Tally", "pushed", World.Get(tally, "Tally", "pushed") + pushed);
        }
        Physics.Force(ball, new Vec3(-2, 12, 0.5));
    }
}
"#;

#[test]
fn the_physics_asked_and_pushed_from_csharp_is_luaus_to_the_bit_in_2d_and_in_3d() {
    let tally = "[components]\nTally = { n = 0, hit = 0.0, fraction = 0.0, cast = 0.0, touching = 0, ground = 0, mass = 0.0, pushed = 0, paused = 0 }\n\n[physics]\n";
    let project = format!("scene = \"scene.toml\"\nscripts = [\"SCRIPT\"]\nreplay = {{ steps = 240, checksum = \"0000000000000000\" }}\n{tally}");
    let (luau, csharp) = twins("frost_test_physics_2d_csharp", &project, ASKED_2D, LUAU_2D, CSHARP_2D);
    assert!(held(&luau, &csharp, 240) > 200, "the 2D game moves");
    let project = format!("space = \"3d\"\n{project}");
    let (luau, csharp) = twins("frost_test_physics_3d_csharp", &project, ASKED_3D, LUAU_3D, CSHARP_3D);
    assert!(held(&luau, &csharp, 240) > 200, "the 3D game moves");
}

#[test]
fn the_vehicle_and_the_3d_questions_in_csharp_are_the_luau_fixtures_to_the_bit_at_every_step() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    for (game, steps) in [("wheels", 600), ("asked", 300), ("quarry", 480), ("track", 600)] {
        let luau = fixtures.join(game).join("game.toml");
        let csharp = fixtures.join("csharp").join(game).join("game.toml");
        assert!(held(&luau, &csharp, steps) > steps as usize / 2, "{game} moves");
    }
}

#[test]
fn a_game_in_csharp_takes_its_libraries_and_data_files_from_the_project() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_library_csharp");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("lib")).unwrap();
    let game = folder.join("game.toml");
    let project =
        "scene = \"s.toml\"\nscripts = [\"go.cs\"]\nlibraries = [\"lib/kit.cs\"]\ndata = [\"level.toml\"]\n";
    fs::write(&game, project).unwrap();
    fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
    fs::write(folder.join("level.toml"), "[[waves]]\ncount = 3\n\n[[waves]]\ncount = 4\n").unwrap();
    fs::write(
        folder.join("lib/kit.cs"),
        "public static class Kit\n{\n    public static double Twice(double x) => 2 * x;\n}\n",
    )
    .unwrap();
    let go = "using Coldwave;\n\n[State]\npublic struct Go\n{\n    public double Sum;\n}\n\npublic static class Goer\n{\n    public static void Step(float dt, ref Go go)\n    {\n        Table level = Data.Get(\"level.toml\");\n        go.Sum += Kit.Twice(level.Number(\"waves.2.count\")) + level.Count(\"waves\");\n    }\n}\n";
    fs::write(folder.join("go.cs"), go).unwrap();
    let output = frost(&["run", "--headless", "--steps", "3", "--state", game.to_str().unwrap()]);
    let said = text(&output.stdout) + &text(&output.stderr);
    assert!(output.status.success(), "{said}");
    assert!(said.contains("\"go.cs\":{\"Sum\":30}"), "three steps of 2 * 4 + 2: {said}");
}

/// Embers, the 3D template, in C# (fixtures/csharp/embers) is the Luau Embers to the bit at
/// every step of its recorded game, from the title to the last ember: a mover steered on
/// Jolt over a ground with two rises, sensors gathered, two movers that chase, the interface, motes let go
/// from the embers, and the camera each script circles on the title and the engine's `Follow` places in play.
/// Only what each script keeps differs.
#[test]
fn embers_in_csharp_is_the_luau_embers_to_the_bit_at_every_step_of_the_recorded_game() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let steps = 2653;
    let luau = sums(&fixtures.join("embers/game.toml"), &["state"], steps);
    let csharp = sums(&fixtures.join("csharp/embers/game.toml"), &["state"], steps);
    let first = luau.iter().zip(&csharp).position(|(one, other)| one != other);
    assert_eq!(first, None, "the worlds part after step {}", first.unwrap_or(0) + 1);
    let distinct: std::collections::BTreeSet<&String> = luau.iter().collect();
    assert!(distinct.len() > 2000, "the game moves: {} worlds", distinct.len());
}

/// A model's clip's events (the project's `[poses]`) are heard by a C# script as by a Luau
/// one: fixtures/figure's walker, moved and counted in C#, hears as many footfalls in 180
/// steps as walker.luau does.
#[test]
fn a_csharp_script_hears_a_pose_s_events_as_luau_does() {
    let figure = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/figure");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_pose_events_csharp");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("art")).unwrap();
    for file in ["scene.toml", "art/figure.gltf", "art/floor.gltf"] {
        fs::copy(figure.join(file), folder.join(file)).unwrap();
    }
    let project = fs::read_to_string(figure.join("game.toml")).unwrap().replace("walker.luau", "walker.cs");
    fs::write(folder.join("game.toml"), project).unwrap();
    let walker = "using Coldwave;\n\n[State]\npublic struct Walk\n{\n    public int Steps;\n    public int Footfalls;\n}\n\npublic static class Walker\n{\n    public static void Step(float dt, ref Walk walk)\n    {\n        Thing walker = World.Find(\"walker\");\n        walk.Steps += 1;\n        double speed = walk.Steps <= 60 ? 0 : walk.Steps <= 120 ? 1.4 : 4.5;\n        World.Set(walker, \"Transform\", \"x\", World.Get(walker, \"Transform\", \"x\") + speed * dt);\n        for (int at = 0; at < Events.Count(\"step\"); at++)\n        {\n            if (Events.At(\"step\", at).Thing.Equals(walker))\n            {\n                walk.Footfalls += 1;\n            }\n        }\n    }\n}\n";
    fs::write(folder.join("walker.cs"), walker).unwrap();
    let heard = |game: &Path| {
        let output = frost(&["run", "--headless", "--steps", "180", "--state", game.to_str().unwrap()]);
        let said = text(&output.stdout);
        assert!(output.status.success(), "{said}{}", text(&output.stderr));
        let state = said.lines().find_map(|line| line.strip_prefix("state: ")).unwrap_or_default().to_owned();
        let found = state
            .split("ootfalls\":")
            .nth(1)
            .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next());
        found.and_then(|count| count.parse::<u32>().ok()).unwrap_or_else(|| panic!("no footfalls in {state}"))
    };
    let luau = heard(&figure.join("game.toml"));
    assert!(luau > 0, "the walker walks and runs");
    assert_eq!(heard(&folder.join("game.toml")), luau);
}

#[test]
fn what_a_csharp_script_prints_and_where_its_library_fails_are_said_with_the_file_and_line_as_luaus() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_printed_csharp");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("lib")).unwrap();
    let game = folder.join("game.toml");
    let project = "scene = \"s.toml\"\nscripts = [\"go.cs\", \"say.luau\"]\nlibraries = [\"lib/kit.cs\"]\n";
    fs::write(&game, project).unwrap();
    fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
    fs::write(folder.join("say.luau"), "function step(dt)\n    print(\"from luau\")\nend\n").unwrap();
    let kit = "using Coldwave;\n\npublic static class Kit\n{\n    public static void Say() => World.Print(\"from the library\");\n}\n";
    fs::write(folder.join("lib/kit.cs"), kit).unwrap();
    let go = "using Coldwave;\n\npublic static class Goer\n{\n    public static void Step(float dt)\n    {\n        World.Print(\"from c#\");\n        Kit.Say();\n    }\n}\n";
    fs::write(folder.join("go.cs"), go).unwrap();
    let asked = [
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"game.step\",\"params\":{\"steps\":1}}",
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"log.since\"}",
        "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"game.info\"}",
    ];
    let served = |asked: &[&str]| {
        let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache");
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["serve", game.to_str().unwrap()])
            .env("FROST_CACHE", cache)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the frost binary runs");
        child.stdin.take().unwrap().write_all((asked.join("\n") + "\n").as_bytes()).unwrap();
        let output = child.wait_with_output().unwrap();
        let said = text(&output.stdout);
        let answers: Vec<serde_json::Value> =
            said.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        (answers, said + &text(&output.stderr))
    };
    let (answers, said) = served(&asked);
    assert_eq!(answers.len(), 3, "{said}");
    // Each line with the file and the line of the call that printed it, as Luau's print has.
    let lines: Vec<(String, u64, String)> = answers[1]["result"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| {
            (
                line["file"].as_str().unwrap_or("null").to_owned(),
                line["line"].as_u64().unwrap_or(0),
                line["text"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect();
    let expected =
        [("say.luau", 2, "from luau"), ("go.cs", 7, "from c#"), ("lib/kit.cs", 5, "from the library")];
    let expected: Vec<(String, u64, String)> =
        expected.iter().map(|(file, line, text)| ((*file).to_owned(), *line, (*text).to_owned())).collect();
    assert_eq!(lines, expected, "{said}");
    // Each C# script runs by the runtime here: compiled as the game loaded.
    assert_eq!(answers[2]["result"]["csharp"]["scripts"], serde_json::json!({"go.cs": "runtime"}), "{said}");

    // A library that does not compile is that library's error, at its own line, in the
    // error's data as in its words.
    fs::write(folder.join("lib/kit.cs"), kit.replace("World.Print", "World.Prnt")).unwrap();
    let output = frost(&["check", "--json", game.to_str().unwrap()]);
    let said = text(&output.stdout);
    let report: serde_json::Value = serde_json::from_str(said.trim()).expect(&said);
    let problem = &report["problems"][0];
    assert_eq!(
        (problem["code"].as_str(), problem["file"].as_str(), problem["line"].as_u64()),
        (Some("E0309"), Some("lib/kit.cs"), Some(5)),
        "{said}"
    );
}

/// C#'s `World.Emit` lets specks go as Luau's `emit` does: the sparks fixture's emits, made
/// by a C# script, make the Luau game's world at every step (its bursts and every
/// emitter's `fired`), but for what each script keeps.
#[test]
fn emits_in_csharp_make_the_luau_sparks_world_at_every_step() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_sparks_csharp");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::copy(fixtures.join("sparks/scene.toml"), folder.join("scene.toml")).unwrap();
    let cs = "using Coldwave;\n\n[State]\npublic struct Count\n{\n    public int N;\n}\n\npublic static class Sparks\n{\n    public static void Step(float dt, ref Count count)\n    {\n        int n = count.N + 1;\n        count.N = n;\n        if (n % 4 == 1) World.Emit(World.Find(\"fountain\"), 6);\n        if (n % 50 == 10) World.Emit(World.Find(\"ring\"), 60);\n        if (n % 10 == 3) World.Emit(World.Find(\"puff\"), 2);\n    }\n}\n";
    fs::write(folder.join("sparks.cs"), cs).unwrap();
    let project = |script: &str| {
        format!("scene = \"scene.toml\"\nscripts = [\"{script}\"]\n\n[window]\nsize = [320, 180]\n")
    };
    fs::write(folder.join("game.toml"), project("sparks.cs")).unwrap();
    let steps = 180;
    let luau = sums(&fixtures.join("sparks/game.toml"), &["state"], steps);
    let csharp = sums(&folder.join("game.toml"), &["state"], steps);
    let first = luau.iter().zip(&csharp).position(|(one, other)| one != other);
    assert_eq!(first, None, "the worlds part after step {}", first.unwrap_or(0) + 1);
}
