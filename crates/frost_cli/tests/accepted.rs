//! What `frost test --write` accepts is kept beside the game, and a failing test is told
//! against it: the first step, the value and the line, with no git.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use frost_platform::slashed;
use serde_json::{json, Value};

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().expect("the frost binary runs")
}

fn said(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Moves the ball by `by` a step, from its `from`th step on, and by 1 before.
fn script(from: u32, by: &str) -> String {
    format!(
        "function step(dt)
    local ball = find(\"ball\")
    state.n = (state.n or 0) + 1
    local x = get(ball, \"Transform\", \"x\")
    set(ball, \"Transform\", \"x\", x + (if state.n >= {from} then {by} else 1))
end
"
    )
}

/// A game in a folder git does not track, its replay written and accepted.
fn accepted(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    let project =
        "scene = \"s.toml\"\nscripts = [\"go.luau\"]\nreplay = { steps = 600, checksum = \"0000000000000000\" }\n";
    fs::write(&game, project).unwrap();
    fs::write(folder.join("s.toml"), "[ball]\nTransform = { x = 0, y = 0 }\n").unwrap();
    fs::write(folder.join("go.luau"), script(1, "1")).unwrap();
    let wrote = frost(&["test", "--write", game.to_str().unwrap()]);
    assert!(wrote.status.success(), "{}", said(&wrote));
    assert!(said(&wrote).contains(", kept as accepted in "), "{}", said(&wrote));
    game
}

#[test]
fn a_failing_test_is_told_against_what_was_last_accepted() {
    let game = accepted("frost_accepted_told");
    let kept = game.with_file_name(".frost/accepted/game");
    let manifest: Value =
        serde_json::from_str(&fs::read_to_string(kept.join("manifest.json")).unwrap()).unwrap();
    let names: Vec<&str> =
        manifest["files"].as_array().unwrap().iter().map(|file| file["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["game.toml", "s.toml", "go.luau"], "{manifest}");
    assert!(manifest["files"]
        .as_array()
        .unwrap()
        .iter()
        .all(|file| file["kept"].is_string() && file["hash"].is_string()));

    // A change: the step, the value and the line, against the accepted game.
    fs::write(game.with_file_name("go.luau"), script(131, "1.5")).unwrap();
    let output = frost(&["test", game.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        said(&output).contains("FAILED: at step 131 ball.Transform.x is 131.5 and was 131.0; last written by script go.luau:5 in step. That is the first step that differs from the game as accepted (by `frost test --write`); changed since then: go.luau. If the change is meant"),
        "{}",
        said(&output)
    );
    // The next command shows every part that changed, and why, against what was accepted.
    let told = String::from_utf8_lossy(&output.stderr);
    assert!(told.ends_with(&format!("next: frost prove {} --against accepted\n", slashed(&game))), "{told}");

    // Accepted, and changed again: told against the new acceptance (it parts at step 131,
    // where it is slower than what was accepted), not the old (which it leaves at 400).
    assert!(frost(&["test", "--write", game.to_str().unwrap()]).status.success());
    assert!(frost(&["test", game.to_str().unwrap()]).status.success(), "what was accepted passes");
    fs::write(game.with_file_name("go.luau"), script(400, "1.5")).unwrap();
    let output = frost(&["test", game.to_str().unwrap()]);
    assert!(
        said(&output).contains("FAILED: at step 131 ball.Transform.x is 131.0 and was 131.5"),
        "{}",
        said(&output)
    );
    // A file the accepted game had is gone, and named so.
    let s = game.with_file_name("s.toml");
    let scene = fs::read(&s).unwrap();
    fs::remove_file(&s).unwrap();
    assert!(said(&frost(&["test", game.to_str().unwrap()])).contains("s.toml"));
    fs::write(&s, scene).unwrap();

    // Kept in another folder, and named there.
    let elsewhere = game.with_file_name("kept-by-someone");
    let _ = fs::remove_dir_all(&elsewhere);
    fs::rename(&kept, &elsewhere).unwrap();
    let output = frost(&["test", game.to_str().unwrap()]);
    assert!(!said(&output).contains("as accepted"), "nothing is kept beside it now: {}", said(&output));
    let output = frost(&["test", "--against", elsewhere.to_str().unwrap(), game.to_str().unwrap()]);
    assert!(
        said(&output).contains("FAILED: at step 131 ball.Transform.x is 131.0 and was 131.5"),
        "{}",
        said(&output)
    );
    assert!(
        said(&output).contains("That is the first step that differs from the game as accepted in "),
        "{}",
        said(&output)
    );
}

/// Asks a served game the lines, one request each, and returns each reply.
fn served(game: &Path, requests: &[serde_json::Value]) -> Vec<Value> {
    use std::io::Write;
    let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["serve", game.to_str().unwrap()])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let lines: Vec<String> = requests.iter().map(|request| request.to_string()).collect();
    child.stdin.take().unwrap().write_all((lines.join("\n") + "\n").as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn a_series_is_read_of_the_accepted_game_beside_the_game_now() {
    let game = accepted("frost_accepted_series");
    fs::write(game.with_file_name("go.luau"), script(131, "1.5")).unwrap();
    let series = |id: u32, against: Option<&str>| {
        let mut params = serde_json::json!({"entity": "ball", "component": "Transform", "field": "x", "from": 129, "to": 132});
        if let Some(against) = against {
            params["against"] = serde_json::json!(against);
        }
        serde_json::json!({"jsonrpc": "2.0", "id": id, "method": "world.series", "params": params})
    };
    let replies =
        served(&game, &[series(1, None), series(2, Some("accepted")), series(3, Some("yesterday"))]);
    let values = |reply: &Value| -> Vec<f64> {
        reply["result"]["values"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one["value"].as_f64().unwrap())
            .collect()
    };
    assert_eq!(values(&replies[0]), [129.0, 130.0, 131.5, 133.0], "now: {}", replies[0]);
    assert_eq!(values(&replies[1]), [129.0, 130.0, 131.0, 132.0], "accepted: {}", replies[1]);
    assert_eq!(
        (&replies[0]["result"]["against"], &replies[1]["result"]["against"]),
        (&Value::Null, &"accepted".into())
    );
    assert_eq!(replies[2]["error"]["data"]["code"], "E0413", "{}", replies[2]);

    // With nothing accepted, said so.
    fs::remove_dir_all(game.with_file_name(".frost")).unwrap();
    let replies = served(&game, &[series(1, Some("accepted"))]);
    let message = replies[0]["error"]["message"].as_str().unwrap();
    assert!(message.contains("nothing is accepted for this game"), "{message}");
}

#[test]
fn a_test_says_what_it_found_as_one_line_of_json_for_a_program() {
    let game = accepted("frost_accepted_json");
    let line = |output: &Output| -> Value {
        let text = said(output);
        assert_eq!(text.lines().count(), 1, "one line for the whole test: {text}");
        serde_json::from_str(text.trim()).unwrap()
    };
    let passing = line(&frost(&["test", "--json", game.to_str().unwrap()]));
    assert_eq!(
        (&passing["passed"], &passing["failed"], &passing["no_replay"]),
        (&json!(1), &json!(0), &json!(0))
    );
    let run = &passing["runs"][0];
    assert_eq!(run["state"], "passed", "{run}");
    assert_eq!(
        (&run["passed"], &run["steps"], &run["against"], &run["differs"]),
        (&json!(true), &json!(600), &Value::Null, &Value::Null),
        "{run}"
    );

    fs::write(game.with_file_name("go.luau"), script(131, "1.5")).unwrap();
    let output = frost(&["test", "--json", game.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    let failing = line(&output);
    assert_eq!(failing["failed"], 1);
    let run = &failing["runs"][0];
    assert_eq!(
        (&run["passed"], &run["steps"], &run["against"]),
        (&json!(false), &json!(600), &json!("accepted")),
        "{run}"
    );
    let differs = &run["differs"];
    assert_eq!(
        (
            &differs["step"],
            &differs["thing"],
            &differs["part"],
            &differs["field"],
            &differs["now"],
            &differs["was"],
            &differs["more"]
        ),
        (
            &json!(131),
            &json!("ball"),
            &json!("Transform"),
            &json!("x"),
            &json!(131.5),
            &json!(131.0),
            &json!(0)
        ),
        "{differs}"
    );
    assert_eq!(
        (&differs["written"]["file"], &differs["written"]["line"]),
        (&json!("go.luau"), &json!(5)),
        "{differs}"
    );
    assert!(
        run["said"].as_str().unwrap().starts_with("at step 131 ball.Transform.x is 131.5 and was 131.0"),
        "{run}"
    );
}

/// A game in a folder of its own whose script is `source`, its replay written and accepted.
fn accepted_with(test: &str, source: &str) -> PathBuf {
    let game = accepted(test);
    fs::write(game.with_file_name("go.luau"), source).unwrap();
    assert!(frost(&["test", "--write", game.to_str().unwrap()]).status.success());
    game
}

#[test]
fn a_difference_that_ends_says_where_and_one_that_lasts_says_none() {
    // The ball is put at its step's number: a change from step 131 to 140 is gone after.
    let put = |change: &str| {
        format!(
            "function step(dt)\n    local ball = find(\"ball\")\n    state.n = (state.n or 0) + 1\n    set(ball, \"Transform\", \"x\", state.n{change})\nend\n"
        )
    };
    let game = accepted_with("frost_accepted_until", &put(""));
    fs::write(
        game.with_file_name("go.luau"),
        put(" + (if state.n >= 131 and state.n <= 140 then 0.5 else 0)"),
    )
    .unwrap();
    let report: Value =
        serde_json::from_str(said(&frost(&["test", "--json", game.to_str().unwrap()])).trim()).unwrap();
    let differs = &report["runs"][0]["differs"];
    assert_eq!((&differs["step"], &differs["until"]), (&json!(131), &json!(140)), "{differs}");
    // A change that lasts to the end of the recording: null.
    fs::write(game.with_file_name("go.luau"), put(" + (if state.n >= 131 then 0.5 else 0)")).unwrap();
    let report: Value =
        serde_json::from_str(said(&frost(&["test", "--json", game.to_str().unwrap()])).trim()).unwrap();
    assert_eq!(report["runs"][0]["differs"]["until"], Value::Null, "{report}");
}

#[test]
fn the_events_of_the_accepted_game_are_read_beside_the_game_s_own() {
    let sends = |at: u32| {
        format!("function step(dt)\n    state.n = (state.n or 0) + 1\n    if state.n == {at} then send(\"rang\", nil, state.n) end\nend\n")
    };
    let game = accepted_with("frost_accepted_events", &sends(10));
    fs::write(game.with_file_name("go.luau"), sends(20)).unwrap();
    let ask = |id: u32, method: &str, params: Value| json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
    let replies = served(
        &game,
        &[
            ask(1, "game.seek", json!({"step": 30})),
            ask(2, "events.since", json!({"name": "rang"})),
            ask(3, "events.since", json!({"name": "rang", "against": "accepted"})),
            ask(4, "events.since", json!({"name": "rang", "against": "accepted", "to": 5})),
        ],
    );
    let steps = |reply: &Value| -> Vec<u64> {
        reply["result"]["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|event| event["step"].as_u64().unwrap())
            .collect()
    };
    assert_eq!(
        (steps(&replies[1]), &replies[1]["result"]["against"]),
        (vec![20], &Value::Null),
        "{}",
        replies[1]
    );
    assert_eq!(
        (steps(&replies[2]), &replies[2]["result"]["against"]),
        (vec![10], &json!("accepted")),
        "{}",
        replies[2]
    );
    assert_eq!(steps(&replies[3]), [] as [u64; 0], "only to step 5: {}", replies[3]);
    assert_eq!(replies[2]["result"]["step"], 30, "the game served is where it was");
}

/// A game whose recording is a file of its own, `run.toml`, and a test the editor saved
/// beside it, `walk.toml`, whose recording is `tests/walk.run`: each walks the ball right
/// as its recording says, one unit a step and a unit more while `right` is held, for 600
/// steps, long enough that a test puts the game back to a snapshot on the way.
fn recorded(test: &str, from: u32, by: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    if from == 1 {
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("tests")).unwrap();
        let project = |recording: &str| {
            format!("scene = \"s.toml\"\nscripts = [\"go.luau\"]\nreplay = {{ steps = 600, checksum = \"0000000000000000\" }}\n\n[input]\nactions = [\"right\"]\nrecording = \"{recording}\"\n")
        };
        fs::write(folder.join("game.toml"), project("run.toml")).unwrap();
        fs::write(folder.join("walk.toml"), project("tests/walk.run")).unwrap();
        fs::write(folder.join("s.toml"), "[ball]\nTransform = { x = 0, y = 0 }\n").unwrap();
        fs::write(
            folder.join("run.toml"),
            "recording = [\n    { steps = 30 },\n    { steps = 570, right = 1 },\n]\n",
        )
        .unwrap();
        fs::write(
            folder.join("tests/walk.run"),
            "recording = [\n    { steps = 300, right = 1 },\n    { steps = 300 },\n]\n",
        )
        .unwrap();
    }
    let script = format!(
        "function step(dt)\n    local ball = find(\"ball\")\n    state.n = (state.n or 0) + 1\n    local x = get(ball, \"Transform\", \"x\")\n    set(ball, \"Transform\", \"x\", x + (if state.n >= {from} then {by} else 1) + input.get(\"right\"))\nend\n"
    );
    fs::write(folder.join("go.luau"), script).unwrap();
    folder
}

#[test]
fn a_game_and_a_saved_test_whose_recordings_are_files_of_their_own_are_accepted_with_them() {
    let folder = recorded("frost_accepted_recorded", 1, "1");
    let place = folder.to_str().unwrap();
    // Twice: the first writes the replay's checkpoints, and the second, as a game that
    // has them is, plays the game from a moment kept on the way.
    for _ in 0..2 {
        let wrote = frost(&["test", "--write", place]);
        assert!(wrote.status.success(), "{}", said(&wrote));
    }
    for (kept, recording) in
        [(".frost/accepted/game", "run.toml"), (".frost/accepted/walk", "tests/walk.run")]
    {
        let manifest: Value =
            serde_json::from_str(&fs::read_to_string(folder.join(kept).join("manifest.json")).unwrap())
                .unwrap();
        let names: Vec<&str> =
            manifest["files"].as_array().unwrap().iter().map(|file| file["name"].as_str().unwrap()).collect();
        assert!(names.contains(&recording), "{kept} keeps the recording it was played on: {names:?}");
    }

    // From step 300 a step takes the ball half a unit further.
    recorded("frost_accepted_recorded", 300, "1.5");
    let output = frost(&["test", "--json", place]);
    assert_eq!(output.status.code(), Some(1), "{}", said(&output));
    let found: Value = serde_json::from_str(said(&output).trim()).unwrap();
    let runs = found["runs"].as_array().unwrap();
    // The game's own: 30 steps of 1, then 2 a step; the saved test's: 2 a step from the first.
    for (run, was, now) in [("game.toml", 570.0, 570.5), ("walk.toml", 600.0, 600.5)] {
        let run = runs.iter().find(|one| one["run"].as_str().unwrap().ends_with(run)).unwrap();
        let differs = &run["differs"];
        assert_eq!(
            (&run["against"], &differs["step"], &differs["now"], &differs["was"]),
            (&json!("accepted"), &json!(300), &json!(now), &json!(was)),
            "{run}"
        );
        assert_eq!(
            (&differs["written"]["file"], &differs["written"]["line"]),
            (&json!("go.luau"), &json!(5)),
            "{run}"
        );
    }

    // An older `frost` kept no recording: the failure says so and how to keep it again.
    let manifest = folder.join(".frost/accepted/game/manifest.json");
    let mut kept: Value = serde_json::from_str(&fs::read_to_string(&manifest).unwrap()).unwrap();
    kept["files"].as_array_mut().unwrap().retain(|file| file["name"] != "run.toml");
    fs::write(&manifest, kept.to_string()).unwrap();
    let older = said(&frost(&["test", folder.join("game.toml").to_str().unwrap()]));
    assert!(
        older.contains("The game as accepted was kept without run.toml, which it reads (an older `frost` kept no recording)")
            && older.contains("Run `frost test --write` once with the game as you accept it")
            && !older.contains("E0401"),
        "{older}"
    );
}

/// The repro, as a person meets it, with nothing but what `frost` ships: the Ballast
/// template in a folder of its own with no git, accepted, then its walking speed
/// changed. Its recording is `run.toml`, and the game `frost test --write` keeps has been
/// loaded again on the way, so the file it plays must be kept whether or not that game
/// has read it yet.
#[test]
fn the_ballast_template_accepted_then_changed_names_the_step_against_what_was_accepted() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_accepted_ballast_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("g");
    let made = frost(&["new", game.to_str().unwrap(), "--template", "ballast"]);
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let wrote = frost(&["test", "--write", game.to_str().unwrap()]);
    assert!(wrote.status.success(), "{}", said(&wrote));

    let script = game.join("main.luau");
    let before = fs::read_to_string(&script).unwrap();
    let after = before.replacen(
        "local RUN, JUMP, GRAVITY, FASTEST = 80,",
        "local RUN, JUMP, GRAVITY, FASTEST = 90,",
        1,
    );
    assert_ne!(before, after, "the template's walking speed is where this test expects it");
    fs::write(&script, after).unwrap();
    // The line that writes the hero's walking speed, found by its text.
    let line =
        before.lines().position(|line| line.contains("set(hero, \"Mover\", \"vx\", move * RUN)")).unwrap()
            + 1;

    let output = frost(&["test", "--json", game.join("game.toml").to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1), "{}", said(&output));
    let found: Value = serde_json::from_str(said(&output).trim()).unwrap();
    let run = &found["runs"][0];
    let differs = &run["differs"];
    assert_eq!(
        (
            &run["against"],
            &differs["thing"],
            &differs["part"],
            &differs["field"],
            &differs["now"],
            &differs["was"]
        ),
        (&json!("accepted"), &json!("hero"), &json!("Mover"), &json!("vx"), &json!(-90.0), &json!(-80.0)),
        "{run}"
    );
    assert!(differs["step"].as_u64().is_some_and(|step| step > 0), "{run}");
    assert_eq!(
        (&differs["written"]["file"], &differs["written"]["line"]),
        (&json!("main.luau"), &json!(line)),
        "{run}"
    );
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn another_run_of_the_game_is_read_beside_the_one_played() {
    let folder = recorded("frost_accepted_another_run", 1, "1");
    let wrote = frost(&["test", "--write", folder.to_str().unwrap()]);
    assert!(wrote.status.success(), "{}", said(&wrote));
    // From step 2 a step takes the ball a unit further.
    recorded("frost_accepted_another_run", 2, "2");
    let x = |run: Option<&str>, against: Option<&str>| {
        let mut params =
            json!({"entity": "ball", "component": "Transform", "field": "x", "from": 40, "to": 40});
        if let Some(run) = run {
            params["run"] = json!(run);
        }
        if let Some(against) = against {
            params["against"] = json!(against);
        }
        json!({"jsonrpc": "2.0", "id": 1, "method": "world.series", "params": params})
    };
    let events = json!({"jsonrpc": "2.0", "id": 2, "method": "events.since", "params": {"run": "walk.toml", "to": 40}});
    let bad = |run: &str| json!({"jsonrpc": "2.0", "id": 3, "method": "world.series", "params": {"entity": "ball", "component": "Transform", "field": "x", "run": run}});
    let replies = served(
        &folder.join("game.toml"),
        &[
            x(None, None),
            x(Some("walk.toml"), None),
            x(Some("walk.toml"), Some("accepted")),
            events,
            bad("../game.toml"),
            bad("s.toml"),
            x(None, None),
        ],
    );
    let value = |at: usize| replies[at]["result"]["values"][0]["value"].clone();
    let run = |at: usize| (replies[at]["result"]["run"].clone(), replies[at]["result"]["against"].clone());
    // The game's own: 1 a step and from step 31 one more while `right` is held, from step 2 by 2.
    assert_eq!(
        (value(0), run(0)),
        (json!(1.0 + 39.0 * 2.0 + 10.0), (Value::Null, Value::Null)),
        "{}",
        replies[0]
    );
    // The saved test holds `right` from the first step.
    assert_eq!(
        (value(1), run(1)),
        (json!(2.0 + 39.0 * 3.0), (json!("walk.toml"), Value::Null)),
        "{}",
        replies[1]
    );
    // And as it was accepted, a unit a step and one for `right`.
    assert_eq!((value(2), run(2)), (json!(80.0), (json!("walk.toml"), json!("accepted"))), "{}", replies[2]);
    assert_eq!(
        (&replies[3]["result"]["run"], &replies[3]["result"]["events"]),
        (&json!("walk.toml"), &json!([]))
    );
    for at in [4, 5] {
        let message = replies[at]["error"]["message"].as_str().unwrap_or_default();
        assert!(
            message.contains("a run is a project file with a `replay` in the game's folder"),
            "{}",
            replies[at]
        );
    }
    // The game served did not move: its own series is as it was.
    assert_eq!(value(6), value(0));
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn an_accept_is_undone_by_putting_its_files_back_and_then_what_was_accepted_before() {
    let game = accepted("frost_accepted_unaccept");
    let folder = game.parent().unwrap().to_owned();
    let manifest = || fs::read_to_string(folder.join(".frost/accepted/game/manifest.json")).unwrap();
    // The first Accept is taken back only once its write is: refused, and nothing changes.
    let kept = manifest();
    let none = frost(&["test", "--unaccept", game.to_str().unwrap()]);
    assert_eq!(none.status.code(), Some(1));
    assert!(
        said(&none).contains("game.toml is not as it was before the last Accept, the game's first"),
        "{}",
        said(&none)
    );
    assert_eq!(manifest(), kept);

    // A change, accepted.
    let (game_then, script_then, accepted_then) =
        (fs::read(&game).unwrap(), fs::read(folder.join("go.luau")).unwrap(), manifest());
    fs::write(folder.join("go.luau"), script(131, "1.5")).unwrap();
    assert!(frost(&["test", "--write", game.to_str().unwrap()]).status.success());
    assert_ne!(manifest(), accepted_then);

    // Undone before its files are: refused, and nothing changes.
    let early = frost(&["test", "--unaccept", "--json", game.to_str().unwrap()]);
    let answer: Value = serde_json::from_str(said(&early).trim()).unwrap();
    assert_eq!((early.status.code(), &answer["runs"][0]["wrote"]), (Some(1), &json!([])), "{answer}");
    assert!(answer["runs"][0]["said"]
        .as_str()
        .unwrap()
        .contains("game.toml is not as it was before the last Accept"));
    assert_ne!(manifest(), accepted_then);

    // The editor puts the files back; then the accepted copy goes back too, and the test holds.
    fs::write(&game, &game_then).unwrap();
    fs::write(folder.join("go.luau"), &script_then).unwrap();
    let undone = frost(&["test", "--unaccept", "--json", game.to_str().unwrap()]);
    let answer: Value = serde_json::from_str(said(&undone).trim()).unwrap();
    assert!(undone.status.success(), "{answer}");
    assert_eq!(manifest(), accepted_then);
    let wrote = &answer["runs"][0]["wrote"][0];
    assert!(wrote["path"].as_str().unwrap().ends_with(".frost/accepted/game/manifest.json"), "{answer}");
    assert!(frost(&["test", game.to_str().unwrap()]).status.success());
    // Once: the copy from before went back, and none is kept now.
    let again = frost(&["test", "--unaccept", game.to_str().unwrap()]);
    assert_eq!(again.status.code(), Some(1));
}

/// Every folder and file under `folder`, the engine's own `.frost` among them, with the bytes
/// of each file (`None` for a folder), sorted.
fn listing(folder: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(at) = folders.pop() {
        for entry in fs::read_dir(&at).unwrap().flatten() {
            match entry.file_type().unwrap().is_dir() {
                true => {
                    found.push((entry.path(), None));
                    folders.push(entry.path());
                }
                false => found.push((entry.path(), Some(fs::read(entry.path()).unwrap()))),
            }
        }
    }
    found.sort();
    found
}

#[test]
fn the_first_accept_is_undone_to_the_byte_and_so_is_the_next() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_accepted_first_undone");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    let project =
        "scene = \"s.toml\"\nscripts = [\"go.luau\"]\nreplay = { steps = 600, checksum = \"0000000000000000\" }\n";
    fs::write(&game, project).unwrap();
    fs::write(folder.join("s.toml"), "[ball]\nTransform = { x = 0, y = 0 }\n").unwrap();
    fs::write(folder.join("go.luau"), script(1, "1")).unwrap();
    // Nothing accepted yet, no .frost at all: the editor's walk left .frost/accepted/ here.
    let before = listing(&folder);
    assert!(frost(&["test", "--write", game.to_str().unwrap()]).status.success());
    assert!(folder.join(".frost/accepted/game/manifest.json").is_file());
    // The editor puts back the file the Accept wrote; the engine takes back the rest.
    fs::write(&game, project).unwrap();
    let undone = frost(&["test", "--unaccept", "--json", game.to_str().unwrap()]);
    assert!(undone.status.success(), "{}", said(&undone));
    assert_eq!(listing(&folder), before, "every folder and every byte as before the Accept");

    // Accepted, then a change accepted on top and undone: as it stood after the first.
    assert!(frost(&["test", "--write", game.to_str().unwrap()]).status.success());
    let accepted_once = listing(&folder);
    let (game_then, script_then) = (fs::read(&game).unwrap(), fs::read(folder.join("go.luau")).unwrap());
    fs::write(folder.join("go.luau"), script(131, "1.5")).unwrap();
    assert!(frost(&["test", "--write", game.to_str().unwrap()]).status.success());
    fs::write(&game, &game_then).unwrap();
    fs::write(folder.join("go.luau"), &script_then).unwrap();
    assert!(frost(&["test", "--unaccept", game.to_str().unwrap()]).status.success());
    assert_eq!(listing(&folder), accepted_once, "every folder and every byte as after the first Accept");
    // And that one is undone too, as the first Accept of the game.
    fs::write(&game, project).unwrap();
    assert!(frost(&["test", "--unaccept", game.to_str().unwrap()]).status.success());
    assert_eq!(listing(&folder), before);
    let none = frost(&["test", "--unaccept", game.to_str().unwrap()]);
    assert_eq!(none.status.code(), Some(1), "nothing is accepted now");
}

#[test]
fn a_saved_test_says_which_game_it_is_a_test_of() {
    let folder = recorded("frost_accepted_test_of", 1, "1");
    let walk = folder.join("walk.toml");
    let wrote = frost(&["test", "--write", folder.to_str().unwrap()]);
    assert!(wrote.status.success(), "{}", said(&wrote));
    // --write wrote the key into the saved test, and only there.
    let text = fs::read_to_string(&walk).unwrap();
    assert!(text.starts_with("test_of = \"game.toml\"\n"), "{text}");
    assert!(!fs::read_to_string(folder.join("game.toml")).unwrap().contains("test_of"));
    // It plays nothing differently: the test holds, and each run says whose it is.
    let tested = frost(&["test", "--json", folder.to_str().unwrap()]);
    assert!(tested.status.success(), "{}", said(&tested));
    let runs: Value = serde_json::from_str(said(&tested).trim()).unwrap();
    let of: Vec<(&str, &Value)> = runs["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|run| (run["run"].as_str().unwrap().rsplit('/').next().unwrap(), &run["test_of"]))
        .collect();
    assert_eq!(of, [("game.toml", &Value::Null), ("walk.toml", &json!("game.toml"))]);
    let listed = frost(&["projects", folder.to_str().unwrap(), "--json"]);
    let listed: Value = serde_json::from_str(said(&listed).trim()).unwrap();
    assert_eq!(listed[1], json!({"file": "walk.toml", "space": "2d", "scenes": 1, "test_of": "game.toml"}));
    // One naming a project file that is not there is refused by frost check.
    fs::write(&walk, text.replacen("test_of = \"game.toml\"", "test_of = \"gone.toml\"", 1)).unwrap();
    let checked = frost(&["check", walk.to_str().unwrap()]);
    assert_eq!(checked.status.code(), Some(1));
    assert!(said(&checked).contains("E0445: `test_of` names gone.toml"), "{}", said(&checked));
    let _ = fs::remove_dir_all(&folder);
}
