//! `frost test GAME.toml --recordings DIR`: many recordings of one game, each held to the
//! run it records, against the game as it is now; one line for all of them, and the first
//! that fails named with its step, its value and the line that wrote it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use frost_platform::slashed;

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().expect("the frost binary runs")
}

fn git(folder: &Path, args: &[&str]) -> bool {
    let identity =
        ["-c", "user.name=test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"];
    Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(identity)
        .args(args)
        .output()
        .is_ok_and(|ran| ran.status.success())
}

/// A walk along a corridor whose right end is a wall at x = 40: the level.
const SCRIPT: &str = "local WALL = 40
function step(dt)
    local hero = find(\"hero\")
    local x = get(hero, \"Transform\", \"x\") + input.get(\"right\") - input.get(\"left\")
    set(hero, \"Transform\", \"x\", math.min(x, WALL))
end
";

/// Three recordings of the game: still, to the left, and to the right into the wall.
const RUNS: [(&str, &str); 3] = [
    ("still", "[{ steps = 120 }]"),
    ("left", "[{ steps = 10 }, { steps = 100, left = 1 }]"),
    ("right", "[{ steps = 10 }, { steps = 100, right = 1 }]"),
];

/// The game committed in a repository of its own, its recordings in `runs/` each written
/// with the run it comes to. `None`, after saying so, on a machine without git.
fn game(test: &str) -> Option<(PathBuf, PathBuf)> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("runs")).unwrap();
    if !git(&folder, &["init", "-q"]) {
        println!("SKIPPED {test}: this machine has no git");
        return None;
    }
    let game = folder.join("game.toml");
    let project =
        "scene = \"s.toml\"\nscripts = [\"walk.luau\"]\n\n[input]\nactions = [\"left\", \"right\"]\n";
    fs::write(&game, project).unwrap();
    fs::write(folder.join("s.toml"), "[hero]\nTransform = { x = 0, y = 0 }\n").unwrap();
    fs::write(folder.join("walk.luau"), SCRIPT).unwrap();
    let runs = folder.join("runs");
    for (name, recording) in RUNS {
        let text =
            format!("recording = {recording}\nreplay = {{ steps = 120, checksum = \"0000000000000000\" }}\n");
        fs::write(runs.join(format!("{name}.toml")), text).unwrap();
    }
    let wrote = frost(&["test", game.to_str().unwrap(), "--recordings", runs.to_str().unwrap(), "--write"]);
    let said = String::from_utf8_lossy(&wrote.stdout);
    assert!(wrote.status.success(), "{said}{}", String::from_utf8_lossy(&wrote.stderr));
    assert!(
        said.ends_with(&format!("written 3 recordings against {}: each written\n", slashed(&game))),
        "{said}"
    );
    assert!(fs::read_to_string(runs.join("right.toml")).unwrap().contains("checkpoints = ["));
    assert!(git(&folder, &["add", "-A"]) && git(&folder, &["commit", "-q", "-m", "the game"]));
    Some((game, runs))
}

fn tested(game: &Path, runs: &Path) -> Output {
    frost(&["test", game.to_str().unwrap(), "--recordings", runs.to_str().unwrap()])
}

#[test]
fn a_folder_of_recordings_is_held_to_the_game_as_it_is_now() {
    let Some((game, runs)) = game("frost_test_recordings") else { return };
    let held = tested(&game, &runs);
    let said = String::from_utf8_lossy(&held.stdout);
    assert_eq!(said, format!("tested 3 recordings against {}: all passed\n", slashed(&game)));
    assert!(held.status.success());

    // The level changes: the wall moves in to x = 30. The walk to the right runs into it,
    // the other two never go there.
    fs::write(game.with_file_name("walk.luau"), SCRIPT.replace("WALL = 40", "WALL = 30")).unwrap();
    let failed = tested(&game, &runs);
    let said = String::from_utf8_lossy(&failed.stdout);
    assert_eq!(failed.status.code(), Some(1), "{said}");
    let right = runs.join("right.toml");
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines.len(), 2, "the first failure and one line for all: {said}");
    assert!(
        lines[0].starts_with(&format!(
            "{}: FAILED: at step 41 hero.Transform.x is 30.0 and was 31.0; last written by script walk.luau:5 in step. That is the first step that differs from the game as committed",
            slashed(&right)
        )),
        "{said}"
    );
    assert_eq!(
        lines[1],
        format!("tested 3 recordings against {}: 1 failed ({})", slashed(&game), slashed(&right))
    );

    // A recording that says no run to hold it to fails, and says what to write.
    fs::write(runs.join("new.toml"), "recording = [{ steps = 5, left = 1 }]\n").unwrap();
    let said = String::from_utf8_lossy(&tested(&game, &runs).stdout).into_owned();
    assert!(said.contains("new.toml: FAILED: it says no run to hold it to"), "{said}");
    assert!(
        said.ends_with(&format!("2 failed ({}, {})\n", slashed(&runs.join("new.toml")), slashed(&right))),
        "{said}"
    );
}
