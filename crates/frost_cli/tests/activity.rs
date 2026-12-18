//! The CLI replays focus changes from a project's input or a standalone recording.

use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn a_headless_run_reads_away_and_back_at_the_recorded_steps() {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/away/game.toml");
    let run = |input: Option<&Path>| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_frost"));
        command.args(["run", "--headless", "--steps", "8", "--state"]);
        if let Some(input) = input {
            command.arg("--input").arg(input);
        }
        let output = command.arg(&game).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap()
    };
    let first = run(None);
    assert_eq!(first, run(None));
    let state = first.lines().find_map(|line| line.strip_prefix("state: ")).unwrap();
    let state: serde_json::Value = serde_json::from_str(state).unwrap();
    assert_eq!(state["main.luau"]["away"], serde_json::json!([2]));
    assert_eq!(state["main.luau"]["back"], serde_json::json!([5]));
    assert_eq!(state["main.luau"]["step"], 8);
    let input = Path::new(env!("CARGO_TARGET_TMPDIR")).join("away-run.toml");
    fs::write(&input, "recording = [{ steps = 8 }]\nactivity = [{ step = 2, event = \"away\" }, { step = 5, event = \"back\" }]\n").unwrap();
    assert_eq!(first, run(Some(&input)));
    fs::remove_file(input).unwrap();
}
