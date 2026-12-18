//! Save to screen for a game's screens (UI 2), measured: a screen saved while the game
//! runs is compiled again, its changed nodes made again and its logic swapped
//! (`Session::file_changed`), and the next step runs it. Run by hand in a release build:
//!
//! ```text
//! UI2SPEED_GAMES=fixtures/flinthud:fixtures/ui2 \
//!   cargo test --release -p frost_remote --test screens_reload -- --ignored --nocapture
//! ```
//!
//! The swap is of the screens' form. Each game is copied, its first screen saved again and
//! again with a comment added (its nodes the same) and with one class changed (one node
//! made again), medians of 15 saves.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use frost_remote::Session;

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        if entry.path().is_dir() {
            copy(&entry.path(), &to.join(&name));
        } else {
            fs::copy(entry.path(), to.join(&name)).unwrap();
        }
    }
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

#[test]
#[ignore = "a measurement, run by hand in a release build"]
fn a_saved_screen_is_on_screen_in() {
    let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let games = std::env::var("UI2SPEED_GAMES").unwrap_or_else(|_| "fixtures/flinthud:fixtures/ui2".into());
    for game in games.split(':') {
        let from = if Path::new(game).is_absolute() { PathBuf::from(game) } else { top.join(game) };
        let to = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("ui2speed-reload-{}", from.file_name().unwrap().to_string_lossy()));
        let _ = fs::remove_dir_all(&to);
        copy(&from, &to);
        // The first screen a scene of the game includes.
        let mut scenes: Vec<PathBuf> = fs::read_dir(&to).unwrap().flatten().map(|e| e.path()).collect();
        scenes.sort();
        let screen = scenes
            .iter()
            .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
            .flat_map(|path| {
                fs::read_to_string(path).unwrap_or_default().lines().map(str::to_owned).collect::<Vec<_>>()
            })
            .find_map(|line| line.split('"').find(|part| part.ends_with(".tsx")).map(str::to_owned))
            .expect("a screen");
        let path = to.join(&screen);
        let text = fs::read_to_string(&path).unwrap();
        let mut session = Session::load(&to.join("game.toml")).expect("the game loads");
        for _ in 0..30 {
            session.step().expect("a step");
        }
        let lines = text.lines().count();
        for (what, edit) in [
            (
                "a comment added",
                Box::new(|n: usize| format!("{text}\n// saved {n}\n")) as Box<dyn Fn(usize) -> String>,
            ),
            (
                "one class changed",
                Box::new(|n: usize| {
                    let class = if n.is_multiple_of(2) { "className=\"" } else { "className=\"z-0 " };
                    text.replacen("className=\"", class, 1)
                }),
            ),
        ] {
            let (mut swaps, mut steps) = (Vec::new(), Vec::new());
            for n in 0..15 {
                fs::write(&path, edit(n)).unwrap();
                let started = Instant::now();
                session.file_changed(&path, SystemTime::now()).expect("the save is taken in");
                swaps.push(started.elapsed().as_secs_f64() * 1e3);
                let started = Instant::now();
                session.step().expect("a step after");
                steps.push(started.elapsed().as_secs_f64() * 1e3);
            }
            println!(
                "{game}: {screen} ({lines} lines), {what}: compiled, remade and swapped in {:.2} ms, the next step {:.2} ms",
                median(swaps),
                median(steps),
            );
        }
    }
}
