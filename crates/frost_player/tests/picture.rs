//! `frost_player --picture-at N --out FILE.png`: the exported program's own picture.

use std::path::Path;
use std::process::Command;

/// The 2D fixture's picture at step 150, taken by the player, is pixel for pixel the shot
/// `frost check --shots` keeps for that step (fixtures/2d/shots/early.png): the same drawing,
/// the same machine. It is written with no window: the program ends without ever playing
/// live ("frost_player: playing" is what it prints once a window is open), and says how
/// long it took to its first frame.
#[test]
fn the_player_draws_a_step_of_its_recording_off_screen_as_frost_does() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d");
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("player-picture-150.png");
    let _ = std::fs::remove_file(&out);
    let run = Command::new(env!("CARGO_BIN_EXE_frost_player"))
        .arg(fixture.join("game.toml"))
        .args(["--picture-at", "150", "--out"])
        .arg(&out)
        .output()
        .unwrap();
    let printed = String::from_utf8_lossy(&run.stdout);
    let said = String::from_utf8_lossy(&run.stderr);
    if said.contains("E0201") {
        println!("SKIPPED: this machine has no graphics adapter (E0201)");
        return;
    }
    assert!(run.status.success(), "{printed}\n{said}");
    assert!(!printed.contains("frost_player: playing"), "a window was opened: {printed}");
    let started = printed.lines().find_map(|line| line.strip_prefix("started in ")).expect(&printed);
    let seconds: f64 = started.strip_suffix(" s").unwrap().parse().unwrap();
    assert!(seconds > 0.0, "{printed}");

    let read = |path: &Path| frost_assets::image::decode(&std::fs::read(path).unwrap()).unwrap();
    let (taken, kept) = (read(&out), read(&fixture.join("shots/early.png")));
    assert_eq!((taken.0, taken.1), (kept.0, kept.1), "the frame's size");
    let differ = taken.2.chunks(4).zip(kept.2.chunks(4)).filter(|(a, b)| a != b).count();
    assert_eq!(differ, 0, "pixels that differ from the kept shot");
}
