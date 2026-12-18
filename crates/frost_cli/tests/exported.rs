//! `frost test --exported`: a game exported and held to the game `frost` plays.
//! The games in C#, which are where an exported game has gone another way, are in
//! `csharp_aot.rs`, and a browser's two players in `web.rs` and `web_csharp.rs`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn frost(args: &[&str], chrome: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_frost"));
    command.args(args);
    if let Some(chrome) = chrome {
        command.env("FROST_CHROME", chrome);
    }
    command.output().expect("the frost binary runs")
}

fn fixture(name: &str) -> String {
    let folder: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name);
    folder.to_str().unwrap().to_owned()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn a_game_exported_for_the_desktop_is_played_reset_and_sought_to_the_run_frost_plays() {
    let game = fixture("2d/game.toml");
    let tested = frost(&["test", "--exported", &game], None);
    let (said, told) = (text(&tested.stdout), text(&tested.stderr));
    assert!(tested.status.success(), "{said}{told}");
    let project = std::fs::read_to_string(&game).unwrap();
    let replay = project.lines().find(|line| line.starts_with("replay = ")).unwrap();
    let kept = replay.split("checksum = \"").nth(1).unwrap().split('"').next().unwrap();
    let line = format!(
        "{game}: ok: exported for the desktop, 150 steps to run checksum {kept}; the same again after a reset, and at steps 75, 0 and 150 after seeks\n"
    );
    assert_eq!(said, format!("{line}tested 1 game exported: all passed\n"), "{told}");
    // The hint names the game by the path it was given, which works from here.
    assert!(told.ends_with(&format!("next: frost store check android {game}\n")), "{told}");

    // For a program: the same, as one line.
    let tested = frost(&["test", "--exported", "desktop", "--json", &game], None);
    let answer: serde_json::Value = serde_json::from_slice(&tested.stdout).unwrap();
    assert_eq!(answer["exported"], "desktop");
    assert_eq!((answer["passed"].as_u64(), answer["failed"].as_u64()), (Some(1), Some(0)), "{answer}");
    assert_eq!(answer["runs"][0]["state"], "passed", "{answer}");
    assert_eq!(answer["runs"][0]["steps"], 150, "{answer}");
}

#[test]
fn a_game_with_no_recorded_run_is_said_so_and_one_asked_for_in_a_browser_with_none_is_not_passed() {
    // Nothing recorded: nothing to play exported, and nothing failed.
    let empty = fixture("empty/scene.toml");
    let tested = frost(&["test", "--exported", &empty], None);
    let said = text(&tested.stdout);
    assert!(tested.status.success(), "{said}");
    assert!(
        said.contains(": no recorded run: nothing to play exported (no `replay` in the project)\n"),
        "{said}"
    );
    assert!(said.ends_with("tested 1 game exported: 1 has no recorded run\n"), "{said}");

    // A browser asked for where there is none: the desktop's part is said, and the game
    // is not passed.
    let game = fixture("2d/game.toml");
    let tested = frost(&["test", "--exported", "web", &game], Some("/no/chrome/here"));
    let said = text(&tested.stdout);
    assert_eq!(tested.status.code(), Some(1), "{said}");
    assert!(said.contains(": NOT PLAYED: exported for the desktop, 150 steps to run checksum "), "{said}");
    assert!(
        said.contains("; NOT PLAYED IN A BROWSER: no Chrome was found on this machine (FROST_CHROME names one that is somewhere else)\n"),
        "{said}"
    );
    assert!(said.ends_with("tested 1 game exported: 1 not played in a browser\n"), "{said}");
}
