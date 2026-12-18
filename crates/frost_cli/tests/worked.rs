//! A recorded run is held to its scripts' work as well as its checksums: the same on
//! every machine, so a change of work alone fails, told at the step and the line.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().expect("the frost binary runs")
}

fn said(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Moves the ball a unit a step; from its `from`th step on, also adds up 1 to 50 in a
/// local, which changes nothing of the world.
fn script(from: u32) -> String {
    format!(
        "function step(dt)
    local ball = find(\"ball\")
    state.n = (state.n or 0) + 1
    if state.n >= {from} then local s = 0 for i = 1, 50 do s += i end end
    set(ball, \"Transform\", \"x\", get(ball, \"Transform\", \"x\") + 1)
end
"
    )
}

/// A game in a folder git does not track, its replay and work written and accepted.
fn accepted(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    let project =
        "scene = \"s.toml\"\nscripts = [\"go.luau\"]\nreplay = { steps = 600, checksum = \"0000000000000000\" }\n";
    fs::write(&game, project).unwrap();
    fs::write(folder.join("s.toml"), "[ball]\nTransform = { x = 0, y = 0 }\n").unwrap();
    fs::write(folder.join("go.luau"), script(10_000)).unwrap();
    let wrote = frost(&["test", "--write", game.to_str().unwrap()]);
    assert!(wrote.status.success(), "{}", said(&wrote));
    game
}

#[test]
fn work_that_changes_with_every_checksum_holding_fails_at_the_step_and_the_line() {
    let game = accepted("frost_worked_told");
    let text = fs::read_to_string(&game).unwrap();
    assert!(text.contains("\nwork = [\n    [256, "), "{text}");
    assert!(frost(&["test", game.to_str().unwrap()]).status.success(), "what was written holds");

    // Work alone changes from step 300: the same world, more loop turns.
    fs::write(game.with_file_name("go.luau"), script(300)).unwrap();
    let output = frost(&["test", game.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1), "{}", said(&output));
    let said = said(&output);
    for part in [
        "the scripts' work goes another way between step 256 and step 512",
        "Every checksum holds",
        "It first differs from the game as accepted (by `frost test --write`) at step 300",
        "the lines whose work changed: go.luau:4 (0 → ",
        "`frost test --write` writes the new work",
    ] {
        assert!(said.contains(part), "{part:?} in {said}");
    }
}

#[test]
fn a_project_with_no_work_written_is_held_to_none() {
    let game = accepted("frost_worked_absent");
    let text = fs::read_to_string(&game).unwrap();
    let start = text.find("# The scripts' work").unwrap();
    fs::write(&game, &text[..start]).unwrap();
    fs::write(game.with_file_name("go.luau"), script(300)).unwrap();
    let output = frost(&["test", game.to_str().unwrap()]);
    assert!(output.status.success(), "an older project has no work to be held to: {}", said(&output));
}
