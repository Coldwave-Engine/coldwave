//! The screens run by the engine (`frost_ui::screens`): the recorded run to the bit, the
//! same whether a component runs only the statements whose inputs changed (as always) or
//! every component runs whole every step (`FROST_SCREENS_ALL=1`), write for write, effect
//! for effect and event for event; an idle screen that costs nothing; and a ticking clock
//! that costs the few statements that read it.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `frost` with every component run every step (`all`), or replayed when it may be.
fn frost(all: bool, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_frost"));
    command.args(args).current_dir(root());
    match all {
        true => command.env("FROST_SCREENS_ALL", "1"),
        false => command.env_remove("FROST_SCREENS_ALL"),
    };
    command.output().expect("the frost binary runs")
}

fn said(out: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
}

fn run_checksum(all: bool, steps: &str, game: &str) -> String {
    let out = frost(all, &["run", "--headless", "--steps", steps, game]);
    assert!(out.status.success(), "{}", said(&out));
    let text = said(&out);
    text.lines()
        .find_map(|line| line.strip_prefix("run checksum: "))
        .unwrap_or_else(|| panic!("no run checksum in {text}"))
        .to_owned()
}

#[test]
fn the_screens_run_by_the_engine_replay_the_recorded_run_to_the_bit() {
    let project = std::fs::read_to_string(root().join("fixtures/ui2/game.toml")).expect("the fixture");
    let recorded = project
        .lines()
        .find_map(|line| line.strip_prefix("replay = "))
        .and_then(|replay| replay.split("checksum = \"").nth(1))
        .and_then(|rest| rest.split('"').next())
        .expect("a recorded checksum");
    for all in [false, true] {
        assert_eq!(
            run_checksum(all, "660", "fixtures/ui2/game.toml"),
            recorded,
            "every component run: {all}"
        );
    }
}

#[test]
fn an_idle_screen_runs_no_component_and_writes_nothing() {
    // After its recording, fixtures/ui2 stands in its shop with nothing changing.
    let out = frost(false, &["bench", "--json", "--warm", "700", "--steps", "900", "fixtures/ui2/game.toml"]);
    assert!(out.status.success(), "{}", said(&out));
    let json: Value = serde_json::from_slice(&out.stdout).expect("json");
    let counters = &json["games"][0]["counters"];
    let worst = |name: &str| {
        counters
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["name"] == name))
            .and_then(|row| row["worst"].as_f64())
            .unwrap_or(0.0)
    };
    assert_eq!(worst("screens.runs"), 0.0, "{counters}");
    assert_eq!(worst("screens.partial"), 0.0, "{counters}");
    assert_eq!(worst("screens.bindings"), 0.0, "{counters}");
    assert_eq!(worst("screens.writes"), 0.0, "{counters}");
    assert!(worst("screens.replayed") > 0.0, "the shop's components are replayed: {counters}");
}

/// A copy of a fixture in the tests' own folder, its project file changed by `change`.
fn copy_of(fixture: &str, name: &str, change: impl Fn(String) -> String) -> PathBuf {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).expect("a folder");
        for entry in std::fs::read_dir(from).expect("the fixture").flatten() {
            let (path, named) = (entry.path(), entry.file_name());
            if named == ".frost" || named == "shots" {
                continue;
            }
            if path.is_dir() {
                copy(&path, &to.join(&named));
            } else {
                std::fs::copy(&path, to.join(&named)).expect("a copy");
            }
        }
    }
    let to = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&to);
    copy(&root().join(fixture), &to);
    let project = std::fs::read_to_string(to.join("game.toml")).expect("a project");
    std::fs::write(to.join("game.toml"), change(project)).expect("the project");
    to.join("game.toml")
}

/// A project with no recorded run: no recording, replay, checkpoints, work or shots.
fn unrecorded(project: String) -> String {
    let mut out = String::new();
    let mut skipping = false;
    for line in project.lines() {
        if skipping {
            skipping = line != "]";
            continue;
        }
        if line.starts_with("checkpoints = [") || line.starts_with("work = [") {
            skipping = true;
            continue;
        }
        if ["replay = ", "shots = ", "recording = "].iter().any(|key| line.starts_with(key)) {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// What the screens did, line by line, played for `steps` with every component run whole
/// or not (`FROST_SCREENS_TRAIL`).
fn trail(all: bool, steps: &str, game: &Path, name: &str) -> String {
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{all}.trail"));
    let _ = std::fs::remove_file(&file);
    let mut command = Command::new(env!("CARGO_BIN_EXE_frost"));
    command.args(["run", "--headless", "--steps", steps]).arg(game).current_dir(root());
    command.env("FROST_SCREENS_TRAIL", &file);
    match all {
        true => command.env("FROST_SCREENS_ALL", "1"),
        false => command.env_remove("FROST_SCREENS_ALL"),
    };
    let out = command.output().expect("the frost binary runs");
    assert!(out.status.success(), "{}", said(&out));
    std::fs::read_to_string(&file).unwrap_or_default()
}

#[test]
fn a_screen_run_in_part_does_what_it_does_run_whole() {
    // A screen made for it: a list made at every render kept in state and compared by
    // identity, here and in a child; effects with and without dependencies, with a cleanup,
    // in one component, the one skipped while the other runs; a component that comes and
    // goes. It plays itself, on its timers.
    let held = copy_of("fixtures/ui2", "screens-held", unrecorded);
    let screen = include_str!("screens_engine/held.tsx");
    std::fs::write(held.with_file_name("ui").join("menu.tsx"), screen).expect("the screen");
    for (game, steps) in [
        (root().join("fixtures/ui2/game.toml"), "660"),
        (root().join("fixtures/flinthud/game.toml"), "1500"),
        (held, "1200"),
    ] {
        let name =
            game.parent().and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy().into_owned();
        let (part, whole) = (trail(false, steps, &game, &name), trail(true, steps, &game, &name));
        assert!(part.lines().filter(|l| l.starts_with("step ")).count() >= 600, "{name}: a step a line");
        for (at, (a, b)) in part.lines().zip(whole.lines()).enumerate() {
            let step = part.lines().take(at).filter(|l| l.starts_with("step ")).count() + 1;
            assert_eq!(a, b, "{name}: in step {step}, line {at}, run in part and run whole differ");
        }
        assert_eq!(part.lines().count(), whole.lines().count(), "{name}: one trail ends early");
        if name == "screens-held" {
            for seen in [
                "send every",
                "send row",
                "send maybe",
                "stop ",
                "effect ",
                "Text.text kept true",
                "Text.text fresh true",
                "Text.text 3 ",
            ] {
                assert!(part.contains(seen), "the screen did `{seen}`");
            }
        }
    }
}

/// The counters of `frost bench --json`, each (median, worst) a step.
fn counters(args: &[&str]) -> impl Fn(&str) -> (f64, f64) {
    let out = frost(false, &[&["bench", "--json"], args].concat());
    assert!(out.status.success(), "{}", said(&out));
    let json: Value = serde_json::from_slice(&out.stdout).expect("json");
    let rows = json["games"][0]["counters"].as_array().cloned().unwrap_or_default();
    move |name: &str| {
        let row = rows.iter().find(|row| row["name"] == name);
        let of = |key: &str| row.and_then(|row| row[key].as_f64()).unwrap_or(0.0);
        (of("median"), of("worst"))
    }
}

#[test]
fn a_ticking_clock_runs_the_statements_that_read_it() {
    // Flint's recorded run, mostly playing: each step the round's clock moves, and with it
    // the root's read of it, the two components it passes it to (their low-time test and
    // the clock's text) and the pause's text. Nothing runs whole.
    let at = counters(&["--steps", "2000", "fixtures/flinthud/game.toml"]);
    let median = |name: &str| at(name).0;
    assert_eq!(median("screens.bindings"), 8.0, "statements run");
    assert_eq!(median("screens.partial"), 4.0, "components run in part");
    assert_eq!(median("screens.runs"), 0.0, "components run whole");
    assert_eq!(median("screens.nodes"), 126.0, "expressions evaluated");
    assert_eq!(median("screens.made"), 3.0, "heap slots made: the three children's props");
    assert_eq!(median("screens.writes"), 0.0, "fields written");
}

#[test]
fn an_idle_title_runs_nothing() {
    // Flint's front with no input, once its entrance is over: every component replayed.
    let game = copy_of("fixtures/flinthud", "flint-idle", unrecorded);
    let at = counters(&["--warm", "600", "--steps", "400", &game.to_string_lossy()]);
    for name in ["bindings", "partial", "runs", "nodes", "calls", "made", "writes"] {
        assert_eq!(at(&format!("screens.{name}")).1, 0.0, "screens.{name}, the worst step");
    }
    assert_eq!(at("screens.replayed").1, 46.0, "every component replayed");
}
