//! `frost test` from the outside: every fixture held to what its project file says, and a
//! game that no longer comes to its checksum.

mod recorded;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use frost_platform::slashed;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().expect("the frost binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn every_fixture_passes_its_own_replay_and_shots() {
    let output = frost(&["test", fixtures().to_str().unwrap()]);
    let said = text(&output.stdout);
    assert!(output.status.success(), "{said}{}", text(&output.stderr));
    // A line that starts further in is a warning about the game above it: told, and no
    // failure for an author. For the engine's own games one is: none of them is too
    // loud to be played as it is.
    assert!(!said.contains("W0438"), "{said}");
    let lines: Vec<&str> = said.lines().filter(|line| !line.starts_with(' ')).collect();
    // The folder is the count: every fixture with a project file, whatever their number.
    let games = recorded::count(&fixtures());
    assert!(games > 1, "the fixtures were found");
    assert!(
        text(&output.stderr).contains("next: frost projects "),
        "a folder of games: the command that lists them, from here"
    );
    assert_eq!(lines.last(), Some(&format!("tested {games} games: all passed").as_str()), "{said}");
    // Every fixture says what its recorded game comes to, so none passes by saying nothing.
    assert!(
        lines[..games]
            .iter()
            .all(|line| line.contains(".toml: ok: ") && line.contains(" steps to run checksum ")),
        "{said}"
    );
    let pong = lines.iter().find(|line| line.contains("/pong/")).unwrap();
    assert!(pong.contains(": ok: 2124 steps to run checksum 6647a5b3f2657606, 2 shots "), "{pong}");
}

#[test]
fn a_game_that_no_longer_comes_to_its_checksum_or_does_not_load_fails_with_status_1() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test");
    let _ = fs::remove_dir_all(&folder);
    for name in ["changed", "broken", "plain"] {
        fs::create_dir_all(folder.join(name)).unwrap();
    }
    let scene = "[dot]\nTransform = { x = 1, y = 0 }\n";
    let script = "print(\"loud\", 7)\nfunction step(dt)\n  local dot = find(\"dot\")\n  set(dot, \"Transform\", \"x\", get(dot, \"Transform\", \"x\") + 1)\nend\n";
    let project = |replay: &str| format!("scene = \"s.toml\"\nscripts = [\"go.luau\"]\n{replay}");
    for name in ["changed", "broken", "plain"] {
        fs::write(folder.join(name).join("s.toml"), scene).unwrap();
        fs::write(folder.join(name).join("go.luau"), script).unwrap();
    }
    let wrong = "replay = { steps = 5, checksum = \"0000000000000001\" }\n";
    fs::write(folder.join("changed/game.toml"), project(wrong)).unwrap();
    fs::write(folder.join("broken/game.toml"), project("replay = { steps = 5 }\n")).unwrap();
    fs::write(folder.join("plain/game.toml"), project("")).unwrap();

    let output = frost(&["test", folder.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    let said = text(&output.stdout);
    let lines: Vec<&str> = said.lines().collect();
    // What a script printed is shown under a game that failed, and only there.
    const PRINTED: &str = "  printed: loud\t7";
    assert_eq!(lines.iter().filter(|line| **line == PRINTED).count(), 1, "{said}");
    assert_eq!(lines[2], PRINTED, "{said}");
    // Nothing else is said, but the next command, on the first game that failed.
    let next = format!("next: frost prove {}\n", slashed(&folder.join("broken/game.toml")));
    assert_eq!(text(&output.stderr), next);
    let lines: Vec<&str> = lines.into_iter().filter(|line| *line != PRINTED).collect();
    assert_eq!(lines.len(), 4, "{said}");
    assert!(
        lines[0].contains("broken/game.toml: FAILED: it does not load.")
            && lines[0].contains("E0408 line 3: `replay.checksum` is missing"),
        "{said}"
    );
    assert!(
        lines[1].contains("changed/game.toml: FAILED: step 5 has world checksum ")
            && lines[1].contains("and `replay` says 0000000000000001"),
        "{said}"
    );
    assert!(lines[1].contains("`replay` does not say which engine wrote it"), "a gentle word: {said}");
    assert!(
        lines[2]
            .ends_with("plain/game.toml: no recorded run: nothing to replay (no `replay` in the project)"),
        "{said}"
    );
    assert_eq!(lines[3], "tested 3 games: 2 failed, 1 has no recorded run");

    // The checksum the failure names is the one to write: with it the game passes.
    let now = lines[1].split("has world checksum ").nth(1).unwrap()[..16].to_owned();
    let right = format!("replay = {{ steps = 5, checksum = \"{now}\" }}\n");
    fs::write(folder.join("changed/game.toml"), project(&right)).unwrap();
    let one = frost(&["test", folder.join("changed/game.toml").to_str().unwrap()]);
    assert!(one.status.success(), "{}", text(&one.stdout));
    assert!(text(&one.stdout).ends_with("tested 1 game: all passed\n"));
    // A replay another engine wrote says so when it no longer holds, and points at
    // the list of changes; written again, it names this engine, and then holds.
    let file = folder.join("changed/game.toml");
    let other = "replay = { steps = 5, checksum = \"0000000000000001\", engine = \"0.0.1 r1\" }\n";
    fs::write(&file, project(other)).unwrap();
    let said = text(&frost(&["test", file.to_str().unwrap()]).stdout);
    assert!(
        said.contains("The engine changed too: `replay` was written by engine 0.0.1 r1 and this is ")
            && said.contains("`frost changes 1` prints the "),
        "{said}"
    );
    // The version, the revision (how many entries CHANGES.md has) and the commit, which
    // ends in `+` when the build was of changes not committed.
    let version = text(&frost(&["--version"]).stdout);
    let (engine, rest) = version.trim().strip_prefix("frost ").unwrap().split_once(" (commit ").unwrap();
    let (engine, commit) = (engine.to_owned(), rest.split(',').next().unwrap().trim_end_matches('+'));
    // After the line's `)`, each feature beyond the plain build: none in the plain one,
    // ` +csharp +dotnet` in the build with C#.
    let features = version.trim_end().rsplit_once(')').unwrap().1;
    let built = [(cfg!(feature = "csharp"), " +csharp"), (cfg!(feature = "dotnet"), " +dotnet")];
    let wanted: String = built.iter().filter(|(on, _)| *on).map(|(_, said)| *said).collect();
    assert_eq!(features, wanted, "{version}");
    assert!(commit.len() == 12 && commit.bytes().all(|byte| byte.is_ascii_hexdigit()), "{version}");
    let notes = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../CHANGES.md")).unwrap();
    let entries = notes.lines().filter(|line| line.starts_with("- **")).count();
    assert_eq!(engine, format!("{} r{entries}", env!("CARGO_PKG_VERSION")), "{version}");
    let since = text(&frost(&["changes", &(entries - 1).to_string()]).stdout);
    let newest = notes.lines().find(|line| line.starts_with("- **")).unwrap();
    assert!(
        since.starts_with(&format!(
            "1 change since revision {} (this engine is {engine}), newest first:\n\n{newest}\n",
            entries - 1
        )) && since.matches("\n- **").count() == 1,
        "{since}"
    );
    let none = frost(&["changes", "soon"]);
    assert!(text(&none.stderr).contains("E0501: `soon` is not a revision."), "{none:?}");
    let wrote = frost(&["test", "--write", file.to_str().unwrap()]);
    assert!(wrote.status.success(), "{}", text(&wrote.stdout));
    let written = fs::read_to_string(&file).unwrap();
    assert!(written.contains(&format!("\", engine = \"{engine}\" }}\n")), "{written}");
    assert!(frost(&["test", file.to_str().unwrap()]).status.success());
    let again = text(&frost(&["test", "--write", file.to_str().unwrap()]).stdout);
    assert!(again.contains(", as written"), "{again}");
    assert_eq!(fs::read_to_string(&file).unwrap(), written, "a replay that holds is left as it is");
    // What the hint below is for: a game with nothing accepted to be told against.
    fs::remove_dir_all(folder.join("changed/.frost")).unwrap();
    // Its own engine, and the checksum still does not hold: the game changed.
    let step = fs::read_to_string(folder.join("changed/go.luau")).unwrap().replace("+ 1", "+ 2");
    fs::write(folder.join("changed/go.luau"), step).unwrap();
    let said = text(&frost(&["test", file.to_str().unwrap()]).stdout);
    assert!(
        said.contains("FAILED") && said.contains(&format!("written by this engine ({engine})")),
        "{said}"
    );
    fs::write(folder.join("changed/go.luau"), script).unwrap();

    // A bad checksum is a problem of the project file, with its line.
    fs::write(folder.join("changed/game.toml"), project("replay = { steps = 5, checksum = \"53612952\" }\n"))
        .unwrap();
    let short = text(&frost(&["test", folder.join("changed").to_str().unwrap()]).stdout);
    assert!(
        short.contains("E0408 line 3: `replay.checksum` is \"53612952\", which is not a checksum"),
        "{short}"
    );
}

#[test]
fn what_only_running_a_game_finds_is_said_by_run_and_by_test() {
    // The outside report: a script despawns one end of a joint, and nothing said so.
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_warned");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let body = "Collider = {}\nBody = {}\n";
    let scene = format!(
        "[a]\nTransform = {{ x = 10, y = 100 }}\n{body}Joint = {{ to = \"b\" }}\n[b]\nTransform = {{ x = 30, y = 100 }}\n{body}"
    );
    let script = "function step(dt)\n  if state.done then return end\n  state.done = true\n  despawn(find(\"b\"))\nend\n";
    fs::write(folder.join("s.toml"), scene).unwrap();
    fs::write(folder.join("m.luau"), script).unwrap();
    let project = "scene = \"s.toml\"\nscripts = [\"m.luau\"]\n";
    let game = folder.join("game.toml");
    fs::write(&game, project).unwrap();
    let warning =
        "warning: W1112 a: what its `Joint` joined was despawned, so the joint was removed with it.";

    // Loading it finds nothing: the check passes, and says where to look.
    let checked = frost(&["check", game.to_str().unwrap()]);
    assert!(checked.status.success() && text(&checked.stdout).contains("no problems"), "{checked:?}");

    let ran = frost(&["run", "--headless", "--steps", "5", game.to_str().unwrap()]);
    assert!(ran.status.success(), "{ran:?}");
    let warned = text(&ran.stderr);
    assert_eq!(warned.matches("W1112").count(), 1, "once: {warned}");
    assert!(warned.starts_with(&format!("frost run: {warning}")), "{warned}");

    let said = text(&ran.stdout);
    let checksum = said.lines().find_map(|line| line.strip_prefix("world checksum: ")).unwrap();
    fs::write(&game, format!("{project}replay = {{ steps = 5, checksum = \"{checksum}\" }}\n")).unwrap();
    let tested = frost(&["test", game.to_str().unwrap()]);
    let said = text(&tested.stdout);
    assert!(tested.status.success(), "a warning fails nothing: {said}");
    let lines: Vec<&str> = said.lines().collect();
    assert!(
        lines[0].contains(&format!(": ok: 5 steps to world checksum {checksum} (of the last step alone")),
        "{said}"
    );
    assert!(lines[1].starts_with(&format!("  {warning}")), "{said}");
    assert_eq!(lines[2], "tested 1 game: all passed");
}

#[test]
fn check_lists_what_the_physics_warns_of_in_the_scene_as_loaded() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_check_physics");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let scene = "[a]\nTransform = { x = 10, y = 10 }\nCollider = {}\nJoint = { to = \"b\" }\n[b]\nTransform = { x = 30, y = 10 }\nCollider = {}\n";
    fs::write(folder.join("s.toml"), scene).unwrap();
    let game = folder.join("game.toml");
    fs::write(&game, "scene = \"s.toml\"\n").unwrap();
    let checked = frost(&["check", game.to_str().unwrap()]);
    let said = text(&checked.stdout);
    assert!(checked.status.success(), "a warning fails nothing: {said}");
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(
        lines,
        [
            "warning: W1114 a: its `Joint` joins two things that never move, so it holds nothing. Give one of them a `Body`.",
            "checked 2 files: 1 warning (it loads and plays its first second; `frost test` plays the whole recording)"
        ]
    );
    // A polygon with a dent stops the load: an error, with status 1.
    let dented = "[a]\nTransform = { x = 10, y = 10 }\nCollider = { shape = \"polygon\", points = \"0,0 10,0 5,-5 5,10\" }\nBody = {}\n";
    fs::write(folder.join("s.toml"), dented).unwrap();
    let checked = frost(&["check", game.to_str().unwrap()]);
    let said = text(&checked.stdout);
    assert_eq!(checked.status.code(), Some(1), "{said}");
    assert!(
        said.contains("E1103: ") && said.contains("it is not convex") && said.contains("1 error"),
        "{said}"
    );
}

/// A game whose last scene throws away what went before: a dot that moves, then an end
/// screen. `speed` is how far the dot goes each step, from step `from` on (1 before it).
fn two_scenes(folder: &Path, speed: u32, from: u32) {
    fs::create_dir_all(folder).unwrap();
    fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
    fs::write(folder.join("end.toml"), "[over]\nTransform = {}\n").unwrap();
    let script = format!(
        "state.n = 0\nfunction step(dt)\n  state.n += 1\n  local dot = find(\"dot\")\n  if dot then\n    local by = state.n >= {from} and {speed} or 1\n    set(dot, \"Transform\", \"x\", get(dot, \"Transform\", \"x\") + by)\n  end\n  if state.n == 300 then scene.load(\"end.toml\") end\nend\n"
    );
    fs::write(folder.join("go.luau"), script).unwrap();
}

#[test]
fn the_checksum_is_of_the_whole_run_and_a_failure_says_where_the_game_first_strayed() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_run");
    let _ = fs::remove_dir_all(&folder);
    two_scenes(&folder, 1, 0);
    let game = folder.join("game.toml");
    let head = "# A game.\nscene = \"s.toml\"\nscenes = [\"end.toml\"]\nscripts = [\"go.luau\"]\n";
    let old = |checksum: &str| {
        format!("{head}# What it comes to.\nreplay = {{ steps = 320, checksum = \"{checksum}\" }} # kept\n\n[window]\nsize = [64, 36]\n")
    };
    let test = |args: &[&str]| {
        let mut all = vec!["test"];
        all.extend(args);
        all.push(game.to_str().unwrap());
        let output = frost(&all);
        (output.status.success(), text(&output.stdout).lines().next().unwrap().to_owned())
    };

    // A project from before: held to the world of its last step alone, and it says so.
    fs::write(&game, old("0000000000000000")).unwrap();
    let (passed, said) = test(&[]);
    assert!(!passed && said.contains(": FAILED: step 320 has world checksum "), "{said}");
    let world = said.split("has world checksum ").nth(1).unwrap()[..16].to_owned();
    fs::write(&game, old(&world)).unwrap();
    let (passed, said) = test(&[]);
    assert!(
        passed
            && said.ends_with("(of the last step alone: `frost test --write` makes it cover the whole run)"),
        "{said}"
    );
    // That is the gap: the dot goes twice as fast, the end screen forgets it, and the
    // old checksum still holds.
    two_scenes(&folder, 2, 0);
    assert!(test(&[]).0, "the world of the last step is the same");
    two_scenes(&folder, 1, 0);

    // `--write` makes the checksum the whole run's, with a checkpoint every 256 steps
    // and one where the scene started; the rest of the file is as it was.
    let (passed, said) = test(&["--write"]);
    assert!(
        passed && said.contains(": written (its last world is what `replay` said), kept as accepted in "),
        "{said}"
    );
    let written = fs::read_to_string(&game).unwrap();
    let run = written.split("checksum = \"").nth(1).unwrap()[..16].to_owned();
    assert_ne!(run, world);
    assert!(written.starts_with(head) && written.ends_with("\n\n[window]\nsize = [64, 36]\n"), "{written}");
    assert!(
        written.contains(&format!("replay = {{ steps = 320, checksum = \"{run}\", engine = \""))
            && written.contains("\" } # kept\n"),
        "{written}"
    );
    let marks: Vec<&str> = written
        .split("[")
        .filter(|part| part.starts_with(|c: char| c.is_ascii_digit()) && part.contains(", \""))
        .collect();
    assert!(
        marks.len() == 2 && marks[0].starts_with("256, \"") && marks[1].starts_with("300, \""),
        "{written}"
    );
    let (passed, said) = test(&[]);
    assert!(passed && said.ends_with(&format!(": ok: 320 steps to run checksum {run}")), "{said}");
    // Written again it is the same file.
    let (passed, said) = test(&["--write"]);
    assert!(passed && said.contains(", as written, kept as accepted in "), "{said}");
    assert_eq!(fs::read_to_string(&game).unwrap(), written);
    // With no game accepted beside it (and no git), the checkpoints are what say where.
    fs::remove_dir_all(game.with_file_name(".frost")).unwrap();

    // Now the same change fails, and the line says where: before the first checkpoint,
    // between two of them, and after the last.
    for (from, between) in [(0, "between step 0 and step 256"), (270, "between step 256 and step 300")] {
        two_scenes(&folder, 2, from);
        let (passed, said) = test(&[]);
        assert!(
            !passed && said.contains(&format!(": FAILED: the game first goes another way {between}: ")),
            "{said}"
        );
        assert!(
            said.contains("`frost test --write` writes the new ones. `replay` was written by this engine ("),
            "{said}"
        );
    }
    two_scenes(&folder, 1, 0);
    fs::write(&game, written.replace("[300, ", "[299, ")).unwrap();
    let (passed, said) = test(&[]);
    assert!(
        !passed && said.contains("between step 256 and step 299"),
        "a checkpoint is at its own step: {said}"
    );
    fs::write(&game, written.replace("320", "310")).unwrap();
    let (passed, said) = test(&[]);
    assert!(
        !passed
            && said.contains(
                ": FAILED: the game goes another way after step 300: the run checksum at step 310 is "
            ),
        "{said}"
    );

    // Checkpoints with no replay, out of order or past the end are the project's mistakes.
    for (text, problem) in [
        ("checkpoints = []\n", "E0408 line 5: `checkpoints` is here with no `replay` beside it."),
        ("replay = { steps = 9, checksum = \"0000000000000000\" }\ncheckpoints = [[4, \"0000000000000000\"], [4, \"0000000000000000\"]]\n", "E0408 line 6: `checkpoints[1]` is at step 4, which is not after the one before it."),
        ("replay = { steps = 9, checksum = \"0000000000000000\" }\ncheckpoints = [[10, \"0000000000000000\"]]\n", "E0408 line 6: `checkpoints[0]` is 10, but a step of the replay is a whole number from 0 to 9."),
        ("replay = { steps = 9, checksum = \"0000000000000000\" }\ncheckpoints = [[1, \"00\"]]\n", "E0408 line 6: `checkpoints[0]` is \"00\", which is not a checksum"),
    ] {
        fs::write(&game, format!("{head}{text}")).unwrap();
        let (passed, said) = test(&[]);
        assert!(!passed && said.contains(problem), "{said}");
    }
}

#[test]
fn a_game_with_no_recorded_run_is_said_apart_and_is_neither_a_pass_nor_a_failure() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_no_replay");
    let _ = fs::remove_dir_all(&folder);
    let scene = "[dot]\nTransform = { x = 1, y = 0 }\n";
    let project = |replay: &str| format!("scene = \"s.toml\"\n{replay}");
    for (name, replay) in [
        ("both/held", "replay = { steps = 5, checksum = \"0000000000000000\" }\n"),
        ("both/plain", ""),
        ("none", ""),
    ] {
        fs::create_dir_all(folder.join(name)).unwrap();
        fs::write(folder.join(name).join("s.toml"), scene).unwrap();
        fs::write(folder.join(name).join("game.toml"), project(replay)).unwrap();
    }
    let held = folder.join("both/held/game.toml");
    assert!(frost(&["test", "--write", held.to_str().unwrap()]).status.success());
    let json = |place: &Path| -> serde_json::Value {
        let output = frost(&["test", "--json", place.to_str().unwrap()]);
        assert_eq!(output.status.code(), Some(0), "nothing failed: {}", text(&output.stdout));
        serde_json::from_str(text(&output.stdout).trim()).unwrap()
    };

    // One game with a recorded run and one without: one passes, and only one.
    let output = frost(&["test", folder.join("both").to_str().unwrap()]);
    let said = text(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{said}");
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines.len(), 3, "{said}");
    assert!(
        text(&output.stderr).contains("next: frost projects "),
        "a folder of games: the command that lists them, from here"
    );
    assert!(lines[0].contains("held/game.toml: ok: 5 steps to run checksum "), "{said}");
    assert!(
        lines[1]
            .ends_with("plain/game.toml: no recorded run: nothing to replay (no `replay` in the project)"),
        "{said}"
    );
    assert_eq!(lines[2], "tested 2 games: 1 passes, 1 has no recorded run");
    let both = json(&folder.join("both"));
    assert_eq!(
        (&both["passed"], &both["failed"], &both["no_replay"]),
        (&serde_json::json!(1), &serde_json::json!(0), &serde_json::json!(1)),
        "{both}"
    );
    let (run, plain) = (&both["runs"][0], &both["runs"][1]);
    assert_eq!((&run["state"], &run["passed"], &run["steps"]), (&"passed".into(), &true.into(), &5.into()));
    // `passed` stays for the programs that read it, false only for a failure; `state` is
    // what tells a pass from no recorded run.
    assert_eq!(
        (&plain["state"], &plain["passed"], &plain["steps"]),
        (&"no_replay".into(), &true.into(), &serde_json::Value::Null),
        "{plain}"
    );

    // A folder where no game has one: nothing passed, nothing failed, exit status 0.
    let output = frost(&["test", folder.join("none").to_str().unwrap()]);
    let said = text(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{said}");
    assert!(said.ends_with("tested 1 game: 1 has no recorded run\n") && !said.contains(": ok: "), "{said}");
    let none = json(&folder.join("none"));
    assert_eq!(
        (&none["passed"], &none["failed"], &none["no_replay"], &none["runs"][0]["state"]),
        (&serde_json::json!(0), &serde_json::json!(0), &serde_json::json!(1), &"no_replay".into()),
        "{none}"
    );

    // It fails all the same when it does not load.
    fs::write(folder.join("none/game.toml"), "scene = \"gone.toml\"\n").unwrap();
    let output = frost(&["test", "--json", folder.join("none").to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    let broken: serde_json::Value = serde_json::from_str(text(&output.stdout).trim()).unwrap();
    assert_eq!((&broken["failed"], &broken["no_replay"]), (&serde_json::json!(1), &serde_json::json!(0)));
    assert_eq!(
        (&broken["runs"][0]["state"], &broken["runs"][0]["passed"]),
        (&"failed".into(), &false.into()),
        "{broken}"
    );
}

#[test]
fn write_takes_the_whole_of_a_recording_longer_than_replay_steps() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_longer");
    let _ = fs::remove_dir_all(&folder);
    two_scenes(&folder, 1, 0);
    let game = folder.join("game.toml");
    let path = game.to_str().unwrap();
    let project = |steps: u32| {
        format!("scene = \"s.toml\"\nscenes = [\"end.toml\"]\nscripts = [\"go.luau\"]\nreplay = {{ steps = 100, checksum = \"0000000000000000\" }}\n\n[input]\nactions = [\"move_x\"]\nrecording = [{{ steps = {steps}, move_x = 1 }}]\n\n[input.keys]\nmove_x = {{ negative = \"Left\", positive = \"Right\" }}\n")
    };
    // A recording as long as the run: --write keeps the length.
    fs::write(&game, project(100)).unwrap();
    assert!(frost(&["test", "--write", path]).status.success());
    assert!(fs::read_to_string(&game).unwrap().contains("steps = 100,"), "as long as before");
    // Recorded on to step 150: the run written is the recording's whole length, and said.
    let text_now = fs::read_to_string(&game)
        .unwrap()
        .replace("{ steps = 100, move_x = 1 }", "{ steps = 150, move_x = 1 }");
    fs::write(&game, text_now).unwrap();
    let written = frost(&["test", "--write", path]);
    let said = text(&written.stdout);
    assert!(written.status.success(), "{said}");
    let now = fs::read_to_string(&game).unwrap();
    assert!(now.contains("replay = { steps = 150,"), "{now}");
    assert!(said.contains("150 steps"), "{said}");
    let tested = frost(&["test", path]);
    assert!(tested.status.success(), "{}", text(&tested.stdout));
}

/// A project's first recording: `frost test --write` says what to write where there
/// is no `replay`, or one with no checksum, and writes the real checksum over sixteen zeros.
#[test]
fn a_first_recording_is_told_what_to_write_and_then_written() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_first");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    let project = |replay: &str| format!("scene = \"s.toml\"\nscripts = [\"go.luau\"]\n{replay}");
    fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
    let script = "function step(dt)\n  local dot = find(\"dot\")\n  set(dot, \"Transform\", \"x\", get(dot, \"Transform\", \"x\") + 1)\nend\n";
    fs::write(folder.join("go.luau"), script).unwrap();
    let write = || {
        frost(&[
            "test",
            "--write",
            "--against",
            folder.join("kept").to_str().unwrap(),
            game.to_str().unwrap(),
        ])
    };

    // No `replay`: nothing is written, and the line says what to write.
    fs::write(&game, project("")).unwrap();
    let output = write();
    let said = text(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{said}");
    assert!(
        said.contains("game.toml: no recorded run: nothing to write (no `replay` in the project). For its first recording write `replay = { steps = 600, checksum = \"0000000000000000\" }` in the project file, with the steps to play, and run this again: it writes the real checksum over the zeros\n"),
        "{said}"
    );
    assert_eq!(fs::read_to_string(&game).unwrap(), project(""), "the file is as it was");

    // A `replay` with its steps and no checksum: the refusal has the line to write, with those steps.
    fs::write(&game, project("replay = { steps = 5 }\n")).unwrap();
    let output = write();
    let said = text(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{said}");
    assert!(
        said.contains("E0408 line 3: `replay.checksum` is missing. A `replay` has both. For a run not recorded yet write sixteen zeros for the checksum, `replay = { steps = 5, checksum = \"0000000000000000\" }`, and run `frost test --write` on this file: it plays the steps and writes the real checksum over them."),
        "{said}"
    );

    // As it says: the zeros are written over, and the game then passes.
    fs::write(&game, project("replay = { steps = 5, checksum = \"0000000000000000\" }\n")).unwrap();
    let output = write();
    let said = text(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{said}{}", text(&output.stderr));
    assert!(said.contains("game.toml: ACCEPTED: 5 steps to run checksum "), "{said}");
    let written = fs::read_to_string(&game).unwrap();
    assert!(
        written.contains("replay = { steps = 5, checksum = \"") && !written.contains("0000000000000000"),
        "{written}"
    );
    let output = frost(&["test", game.to_str().unwrap()]);
    assert!(
        text(&output.stdout).contains("game.toml: ok: 5 steps to run checksum "),
        "{}",
        text(&output.stdout)
    );
}
