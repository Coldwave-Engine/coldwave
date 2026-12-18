//! `fixtures/fill`: one game at two shapes. Its own recording replays in the frame the
//! project writes (320 by 180) and phone.toml's in the frame its recording says (390 by
//! 180): the script reads each frame's width, and the label the interface holds to the
//! top right corner moves with the corner.

use std::path::Path;
use std::process::Command;

fn state(project: &str) -> serde_json::Value {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/fill").join(project);
    let run = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["run", "--headless", "--steps", "120", "--state"])
        .arg(&game)
        .output()
        .unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let printed = String::from_utf8(run.stdout).unwrap();
    let line = printed.lines().find_map(|line| line.strip_prefix("state: ")).unwrap();
    serde_json::from_str::<serde_json::Value>(line).unwrap()["fill.luau"].clone()
}

#[test]
fn the_same_game_runs_in_the_frame_its_recording_was_made_in() {
    let (wide, phone) = (state("game.toml"), state("phone.toml"));
    assert_eq!((wide["width"].as_f64(), wide["height"].as_f64()), (Some(320.0), Some(180.0)));
    assert_eq!((phone["width"].as_f64(), phone["height"].as_f64()), (Some(390.0), Some(180.0)));
    let moved = phone["label"].as_f64().unwrap() - wide["label"].as_f64().unwrap();
    assert_eq!(moved, 70.0, "the label held to the top right corner, 70 units further right");
}
