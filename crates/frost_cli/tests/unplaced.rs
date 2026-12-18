//! What `frost test --json` says of a failing run that names no step: the stretch of steps
//! its run first differs in, why no step could be named, and whether accepting it as it
//! stands is sound.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{json, Value};

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().expect("the frost binary runs")
}

/// The one run of `frost test --json` on `game`.
fn tested(game: &Path) -> Value {
    let output = frost(&["test", "--json", game.to_str().unwrap()]);
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let said: Value = serde_json::from_str(text.trim()).unwrap_or_else(|_| panic!("not JSON: {text}"));
    said["runs"][0].clone()
}

/// Moves the ball by `by` a step from its `from`th step on, by 1 before; from `fails` on
/// the step fails.
fn script(from: u32, by: &str, fails: u32) -> String {
    format!(
        "function step(dt)
    local ball = find(\"ball\")
    state.n = (state.n or 0) + 1
    if state.n >= {fails} then error(\"the ball is lost\") end
    local x = get(ball, \"Transform\", \"x\")
    set(ball, \"Transform\", \"x\", x + (if state.n >= {from} then {by} else 1))
end
"
    )
}

/// A game in a folder of its own, outside any repository, its replay written and
/// accepted.
fn accepted(test: &str) -> PathBuf {
    let folder =
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{test}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    let project =
        "scene = \"s.toml\"\nscripts = [\"go.luau\"]\nreplay = { steps = 600, checksum = \"0000000000000000\" }\n";
    fs::write(&game, project).unwrap();
    fs::write(folder.join("s.toml"), "[ball]\nTransform = { x = 0, y = 0 }\n").unwrap();
    fs::write(folder.join("go.luau"), script(1, "1", 100_000)).unwrap();
    let wrote = frost(&["test", "--write", game.to_str().unwrap()]);
    assert!(wrote.status.success(), "{}", String::from_utf8_lossy(&wrote.stdout));
    game
}

#[test]
fn a_failing_run_that_names_no_step_says_where_why_and_whether_to_accept() {
    let game = accepted("frost_unplaced");
    let folder = game.parent().unwrap().to_owned();
    let passed = tested(&game);
    assert_eq!(
        (&passed["stretch"], &passed["reason"], &passed["accept_sound"]),
        (&Value::Null, &Value::Null, &json!(true)),
        "{passed}"
    );
    // A game with no C# has the field all the same, and nothing in it.
    assert_eq!(passed.get("dotnet"), Some(&Value::Null), "{passed}");

    // Told against what was accepted, the step is named: no reason is owed.
    fs::write(folder.join("go.luau"), script(131, "1.5", 100_000)).unwrap();
    let named = tested(&game);
    assert_eq!(named["differs"]["step"], 131, "{named}");
    assert_eq!(
        (&named["stretch"], &named["reason"], &named["accept_sound"]),
        (&json!({"from": 0, "to": 256}), &Value::Null, &json!(true)),
        "{named}"
    );

    // With nothing kept to play beside it, the stretch and the reason are all there is.
    fs::remove_dir_all(folder.join(".frost")).unwrap();
    let alone = tested(&game);
    assert_eq!(
        (&alone["differs"], &alone["stretch"]),
        (&Value::Null, &json!({"from": 0, "to": 256})),
        "{alone}"
    );
    assert_eq!(
        alone["reason"],
        "No earlier game is kept to play beside this one: nothing was accepted and the folder is not a repository."
    );
    assert_eq!(alone["accept_sound"], true, "it only plays to other checksums");

    // A step that fails: no stretch, and accepting it is not sound.
    fs::write(folder.join("go.luau"), script(1, "1", 300)).unwrap();
    let failed = tested(&game);
    assert_eq!((&failed["stretch"], &failed["accept_sound"]), (&Value::Null, &json!(false)), "{failed}");
    let reason = failed["reason"].as_str().unwrap_or_default();
    assert!(reason.starts_with("Step 300 fails"), "{failed}");

    // A game that does not load.
    fs::write(folder.join("s.toml"), "[ball\n").unwrap();
    let broken = tested(&game);
    assert_eq!(
        (&broken["reason"], &broken["accept_sound"], &broken["stretch"]),
        (&json!("The game does not load, so its run cannot be played."), &json!(false), &Value::Null),
        "{broken}"
    );
    // No sentence carries an engine code.
    for run in [&alone, &failed, &broken] {
        assert!(!run["reason"].as_str().unwrap().contains("E0"), "{run}");
    }
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn what_write_wrote_is_named_with_the_hash_of_its_bytes() {
    let game = accepted("frost_wrote");
    let folder = game.parent().unwrap().to_owned();
    // A changed script: --write writes the project file's new replay, and says so.
    fs::write(folder.join("go.luau"), script(131, "1.5", 100_000)).unwrap();
    let output = frost(&["test", "--write", "--json", game.to_str().unwrap()]);
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let said: Value = serde_json::from_str(text.trim()).unwrap_or_else(|_| panic!("not JSON: {text}"));
    let wrote = &said["runs"][0]["wrote"];
    let hash = frost_assets::sha256::sha256(&fs::read(&game).unwrap());
    let path = frost_platform::slashed(&game);
    assert_eq!(wrote, &json!([{"path": path, "sha256": hash.trim_start_matches("sha256:")}]), "{said}");
    // Written again with nothing changed, nothing is written.
    let again: Value = serde_json::from_str(
        String::from_utf8_lossy(&frost(&["test", "--write", "--json", game.to_str().unwrap()]).stdout).trim(),
    )
    .unwrap();
    assert_eq!(again["runs"][0]["wrote"], json!([]), "{again}");
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn check_says_which_pictures_write_shots_wrote_with_their_hashes() {
    // A copy of the 2D fixture, whose pictures are not to be written over.
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d");
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_wrote_shots_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("shots")).unwrap();
    for name in ["game.toml", "demo.toml", "demo.luau"] {
        fs::copy(from.join(name), folder.join(name)).unwrap();
    }
    let game = folder.join("game.toml");
    let output = frost(&["check", "--json", "--shots", "--write-shots", game.to_str().unwrap()]);
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    if String::from_utf8_lossy(&output.stderr).contains("E0201") {
        println!("SKIPPED: this machine has no graphics adapter (E0201)");
        return;
    }
    let said: Value = serde_json::from_str(text.trim()).unwrap_or_else(|_| panic!("not JSON: {text}"));
    if said.to_string().contains("E0201") {
        println!("SKIPPED: this machine has no graphics adapter (E0201)");
        return;
    }
    let wrote = said["wrote"].as_array().unwrap_or_else(|| panic!("{said}"));
    assert_eq!(wrote.len(), 2, "the fixture's two shots: {said}");
    for file in wrote {
        let bytes = fs::read(folder.join(file["path"].as_str().unwrap())).unwrap();
        let hash = frost_assets::sha256::sha256(&bytes);
        assert_eq!(file["sha256"], hash.trim_start_matches("sha256:"), "{file}");
    }
    let outcomes: Vec<&Value> =
        said["shots"].as_array().unwrap().iter().map(|shot| &shot["outcome"]).collect();
    assert_eq!(outcomes, [&json!("written"), &json!("written")]);
    // Checked again, each is the same, and nothing is written.
    let output = frost(&["check", "--json", "--shots", game.to_str().unwrap()]);
    let again: Value = serde_json::from_str(String::from_utf8_lossy(&output.stdout).trim()).unwrap();
    assert_eq!((&again["wrote"], output.status.success()), (&json!([]), true), "{again}");
    let outcomes: Vec<&Value> =
        again["shots"].as_array().unwrap().iter().map(|shot| &shot["outcome"]).collect();
    assert_eq!(outcomes, [&json!("same"), &json!("same")]);
    fs::remove_dir_all(&folder).unwrap();
}
