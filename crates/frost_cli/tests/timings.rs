//! A game exported with its timings (`[export] timings`) is the same game: its recorded run's
//! checksums, at every checkpoint, and every picture taken off-screen (`--shot`) are those of
//! the game without, byte for byte, because the timings are drawn over a window's picture
//! alone and are no part of the world. And an export with `--timings` ships a project that
//! names the engine it was made with.

use std::path::{Path, PathBuf};
use std::process::Command;

fn frost() -> Command {
    Command::new(env!("CARGO_BIN_EXE_frost"))
}

/// `fixtures/2d` copied into a folder of its own, its project file with `extra` added.
fn copied(name: &str, extra: &str) -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d");
    let to = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("timings-{name}"));
    let _ = std::fs::remove_dir_all(&to);
    std::fs::create_dir_all(&to).unwrap();
    std::fs::create_dir_all(to.join("shots")).unwrap();
    for file in ["game.toml", "demo.toml", "demo.luau", "shots/early.png", "shots/end.png"] {
        std::fs::copy(from.join(file), to.join(file)).unwrap();
    }
    let project = to.join("game.toml");
    let text = std::fs::read_to_string(&project).unwrap();
    std::fs::write(&project, format!("{text}{extra}")).unwrap();
    project
}

/// The lines that say a checksum, and the shots' bytes, of a run of `game` to step 150.
fn run(game: &Path) -> Option<(Vec<String>, Vec<Vec<u8>>)> {
    let folder = game.parent().unwrap();
    let shots: Vec<PathBuf> = [0, 75, 150].iter().map(|step| folder.join(format!("at-{step}.png"))).collect();
    let mut command = frost();
    command.args(["run", "--headless", "--steps", "150"]);
    for (step, shot) in [0, 75, 150].iter().zip(&shots) {
        let mut said = std::ffi::OsString::from(format!("{step}="));
        said.push(shot);
        command.arg("--shot").arg(said);
    }
    let run = command.arg(game).output().unwrap();
    let said = String::from_utf8_lossy(&run.stderr);
    if said.contains("E0201") {
        println!("SKIPPED: this machine has no graphics adapter (E0201)");
        return None;
    }
    assert!(run.status.success(), "{said}");
    let out = String::from_utf8_lossy(&run.stdout);
    let sums = out.lines().filter(|line| line.contains("checksum: ")).map(str::to_owned).collect();
    Some((sums, shots.iter().map(|shot| std::fs::read(shot).unwrap()).collect()))
}

#[test]
fn a_game_with_its_timings_plays_the_same_run_and_takes_the_same_pictures() {
    let (off, on) = (copied("off", ""), copied("on", "\n[export]\ntimings = true\n"));
    let Some((off_sums, off_shots)) = run(&off) else { return };
    let (on_sums, on_shots) = run(&on).unwrap();
    assert_eq!(off_sums.len(), 2, "{off_sums:?}");
    assert_eq!(on_sums, off_sums, "the run's checksums");
    assert!(on_shots == off_shots, "a picture taken off-screen has no timings");
    // And the recorded run and its golden pictures hold, as `frost test` holds them.
    let test = frost().arg("test").arg(&on).output().unwrap();
    assert!(test.status.success(), "{}", String::from_utf8_lossy(&test.stdout));
}

#[test]
fn an_export_with_timings_says_so_and_ships_the_engine_in_its_project() {
    let game = copied("export", "");
    let out = game.with_file_name("site");
    let export = frost()
        .args(["export", "desktop", "--timings", "--files", "loose"])
        .arg(&game)
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&export.stderr);
    assert!(export.status.success(), "{said}");
    assert!(said.contains("this build shows its frame times over the game"), "{said}");
    let shipped = std::fs::read_to_string(out.join("game/game.toml")).unwrap();
    let line = shipped.lines().find(|line| line.starts_with("timings = ")).expect("the key, written");
    let version = env!("CARGO_PKG_VERSION");
    assert!(line.starts_with(&format!("timings = \"{version} r")), "{line}");
    assert!(shipped.contains("[export]"), "{shipped}");
}
