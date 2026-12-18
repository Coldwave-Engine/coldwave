//! How long the screens of a game take to compile, by stage: the harness behind the
//! numbers in the UI 2 speed write-up, run by hand in a release build:
//!
//! ```text
//! UI2SPEED_GAMES=fixtures/flinthud:fixtures/ui2 \
//!   cargo test --release -p frost_remote --lib tsx::speed_tests -- --ignored --nocapture
//! ```
//!
//! Each game is compiled as a load compiles it (`screens::compile`: its files read, every
//! screen compiled, what changed written), `ROUNDS` times: cold (nothing kept from before),
//! with nothing changed, and with one screen's text changed (a save of that file). Medians,
//! with the median of each stage's span (`tsx.read`, `tsx.theme`, `tsx.components` with
//! `tsx.classes` inside it, `tsx.nodes`, `tsx.form`, `tsx.encode`, `tsx.write`)
//! cold.

use std::path::{Path, PathBuf};
use std::time::Instant;

const ROUNDS: usize = 25;

/// The values and statements the lowering makes of Flint's screen and of ui2's four.
const LOWERED_FLINT: usize = 9_939;
const LOWERED_UI2: usize = 776;

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn worst(values: &[f64]) -> f64 {
    values.iter().copied().fold(0.0, f64::max)
}

fn games() -> Vec<PathBuf> {
    let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    match std::env::var("UI2SPEED_GAMES") {
        Ok(list) => list
            .split(':')
            .map(|game| if Path::new(game).is_absolute() { PathBuf::from(game) } else { top.join(game) })
            .collect(),
        Err(_) => ["fixtures/flinthud", "fixtures/ui2"].map(|game| top.join(game)).to_vec(),
    }
}

#[test]
#[ignore = "a measurement, run by hand in a release build"]
fn compile_speed() {
    let source = crate::source::Source::disk();
    for folder in games() {
        let text = std::fs::read_to_string(folder.join("game.toml")).expect("game.toml");
        let mut project = crate::project::parse(&text).expect("a project").expect("a project");
        let screens = crate::screens::of(&project, &folder, &source);
        crate::screens::furnish(&mut project);
        let texts: Vec<String> = screens
            .iter()
            .map(|screen| std::fs::read_to_string(folder.join(screen)).unwrap_or_default())
            .collect();
        let lines: usize = texts.iter().map(|text| text.lines().count()).sum();
        let mut cold = Vec::new();
        let mut warm = Vec::new();
        let mut spans: std::collections::BTreeMap<String, Vec<f64>> = Default::default();
        for _ in 0..ROUNDS {
            super::forget();
            frost_profile::end_frame();
            let started = Instant::now();
            let (_, faults) = crate::screens::compile(&project, &folder, &source, &screens);
            cold.push(started.elapsed().as_secs_f64() * 1e3);
            assert!(faults.is_empty(), "{faults:?}");
            frost_profile::end_frame();
            for span in frost_profile::last_frame().spans {
                spans.entry(span.name).or_default().push(span.total_ns as f64 / 1e6);
            }
            let started = Instant::now();
            let (_, faults) = crate::screens::compile(&project, &folder, &source, &screens);
            warm.push(started.elapsed().as_secs_f64() * 1e3);
            assert!(faults.is_empty(), "{faults:?}");
        }
        let nodes: usize = screens
            .iter()
            .map(|screen| {
                let text =
                    std::fs::read_to_string(folder.join(crate::screens::part(screen))).unwrap_or_default();
                text.lines().filter(|line| line.starts_with('[')).count()
            })
            .sum();
        let (cold_worst, warm_worst) = (worst(&cold), worst(&warm));
        let ms = median(cold);
        println!(
            "{}: {} screens, {lines} lines, {nodes} nodes: cold {ms:.2} ms (worst {cold_worst:.2}; {:.0} lines/ms, {:.0} nodes/ms), nothing changed {:.3} ms (worst {warm_worst:.3})",
            frost_platform::slashed(&folder),
            screens.len(),
            lines as f64 / ms,
            nodes as f64 / ms,
            median(warm),
        );
        for (name, times) in spans {
            if name.starts_with("tsx.") {
                println!("  {name:<16} {:8.3} ms", median(times));
            }
        }
        // One screen saved: its text differs (a comment at its end), the others are kept.
        let game = crate::screens::game_of(&project);
        let read = |path: &str| std::fs::read_to_string(folder.join(path)).map_err(|e| e.to_string());
        for (at, one) in screens.iter().enumerate() {
            let mut times = Vec::new();
            for round in 0..ROUNDS {
                let inputs: Vec<super::Screen> = screens
                    .iter()
                    .zip(&texts)
                    .enumerate()
                    .map(|(i, (file, text))| super::Screen {
                        file: file.clone(),
                        text: if i == at { format!("{text}\n// saved {round}\n") } else { text.clone() },
                    })
                    .collect();
                let started = Instant::now();
                let compiled = super::compile(&inputs, &read, &game);
                times.push(started.elapsed().as_secs_f64() * 1e3);
                assert!(compiled.is_ok());
            }
            let most = worst(&times);
            println!(
                "  one saved {one:<20} {:5} lines {:8.3} ms (worst {most:.3})",
                texts[at].lines().count(),
                median(times)
            );
        }
        let _ = crate::screens::compile(&project, &folder, &source, &screens);
    }
}

/// One case compiled `TSXFAST_TIMES` times for a count from outside (a malloc counter
/// loaded into the process, a sampling profiler): the first game of `UI2SPEED_GAMES`,
/// `TSXFAST_CASE` `cold` (nothing kept), `nothing` (nothing changed) or `save` (its
/// largest screen's text changed each time). Compiled once before, so a count taken at
/// 1 and at 11 times differs by ten compiles of the case alone.
#[test]
#[ignore = "a measurement, run by hand in a release build"]
fn compile_times() {
    let source = crate::source::Source::disk();
    let folder = games().remove(0);
    let times: usize = std::env::var("TSXFAST_TIMES").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
    let case = std::env::var("TSXFAST_CASE").unwrap_or_else(|_| "cold".into());
    let text = std::fs::read_to_string(folder.join("game.toml")).expect("game.toml");
    let mut project = crate::project::parse(&text).expect("a project").expect("a project");
    let screens = crate::screens::of(&project, &folder, &source);
    crate::screens::furnish(&mut project);
    let texts: Vec<String> = screens
        .iter()
        .map(|screen| std::fs::read_to_string(folder.join(screen)).unwrap_or_default())
        .collect();
    let largest = (0..texts.len()).max_by_key(|at| texts[*at].len()).unwrap_or(0);
    let game = crate::screens::game_of(&project);
    let read = |path: &str| std::fs::read_to_string(folder.join(path)).map_err(|e| e.to_string());
    let (_, faults) = crate::screens::compile(&project, &folder, &source, &screens);
    assert!(faults.is_empty(), "{faults:?}");
    let mut inputs: Vec<super::Screen> = screens
        .iter()
        .zip(&texts)
        .map(|(file, text)| super::Screen { file: file.clone(), text: text.clone() })
        .collect();
    for round in 0..times {
        match case.as_str() {
            "nothing" => {
                let (_, faults) = crate::screens::compile(&project, &folder, &source, &screens);
                assert!(faults.is_empty());
            }
            "save" => {
                inputs[largest].text = format!("{}\n// saved {round}\n", texts[largest]);
                assert!(super::compile(&inputs, &read, &game).is_ok());
            }
            _ => {
                super::forget();
                let (_, faults) = crate::screens::compile(&project, &folder, &source, &screens);
                assert!(faults.is_empty());
            }
        }
    }
}

/// What the compiler makes, written to the folder `TSXFAST_DUMP` for a byte-for-byte
/// comparison of two compilers: each game of `UI2SPEED_GAMES` as its load compiles it, each
/// first-try set of `fixtures/ui2/corpus` as its test does, and every `.tsx` named in
/// `TSXFAST_FILES` (one a line) alone, against the corpus's game. Each case's file holds
/// its nodes and its form, or each error with its code, byte and sentence.
#[test]
#[ignore = "a measurement, run by hand"]
fn compile_dump() {
    let Ok(out) = std::env::var("TSXFAST_DUMP") else { return };
    let out = Path::new(&out);
    std::fs::create_dir_all(out).expect("the dump folder");
    let source = crate::source::Source::disk();
    let said = |compiled: Result<super::Compiled, super::Faults>| -> String {
        match compiled {
            Ok(compiled) => {
                let mut text = String::new();
                for (file, part) in &compiled.parts {
                    text.push_str(&format!("=== {file}\n{part}"));
                }
                text.push_str(&format!("=== form\n{}", compiled.form));
                text
            }
            Err(faults) => {
                faults.iter().map(|(file, f)| format!("{file} {} {} {}\n", f.at, f.code, f.said)).collect()
            }
        }
    };
    let name = |path: &Path| frost_platform::slashed(path).replace(['/', '.'], "_");
    for folder in games() {
        let text = std::fs::read_to_string(folder.join("game.toml")).expect("game.toml");
        let mut project = crate::project::parse(&text).expect("a project").expect("a project");
        let screens = crate::screens::of(&project, &folder, &source);
        crate::screens::furnish(&mut project);
        let game = crate::screens::game_of(&project);
        let inputs: Vec<super::Screen> = screens
            .iter()
            .map(|file| super::Screen {
                file: file.clone(),
                text: std::fs::read_to_string(folder.join(file)).unwrap(),
            })
            .collect();
        let read = |path: &str| std::fs::read_to_string(folder.join(path)).map_err(|e| e.to_string());
        super::forget();
        std::fs::write(out.join(name(&folder)), said(super::compile(&inputs, &read, &game))).unwrap();
    }
    let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let corpus = top.join("fixtures/ui2/corpus");
    let mut sets: Vec<_> =
        std::fs::read_dir(&corpus).expect("the corpus").flatten().map(|e| e.path()).collect();
    sets.sort();
    for set in sets {
        let theme = std::fs::read_to_string(set.join("ui/theme.css")).unwrap_or_default();
        let read =
            |path: &str| if path == "ui/theme.css" { Ok(theme.clone()) } else { Err("not there".to_owned()) };
        for screen in ["menu", "hud", "shop"] {
            let text = std::fs::read_to_string(set.join(format!("ui/{screen}.tsx"))).expect("a screen");
            let screen = super::Screen { file: format!("ui/{screen}.tsx"), text };
            super::forget();
            let made = said(super::compile(std::slice::from_ref(&screen), &read, &super::tests::road()));
            std::fs::write(out.join(format!("{}_{}", name(&set), screen.file.replace('/', "_"))), made)
                .unwrap();
        }
    }
    for file in std::env::var("TSXFAST_FILES").unwrap_or_default().lines().filter(|l| !l.is_empty()) {
        let path = Path::new(file);
        let folder = path.parent().and_then(Path::parent).unwrap_or(path);
        let read = |p: &str| std::fs::read_to_string(folder.join(p)).map_err(|e| e.to_string());
        let leaf = path.file_name().unwrap().to_string_lossy();
        let screen =
            super::Screen { file: format!("ui/{leaf}"), text: std::fs::read_to_string(path).unwrap() };
        super::forget();
        let made = said(super::compile(std::slice::from_ref(&screen), &read, &super::tests::road()));
        std::fs::write(out.join(format!("alone_{}", name(path))), made).unwrap();
    }
}

/// The work a compile does, counted (not timed, so a busy machine moves nothing): Flint's
/// screen and ui2's four compiled cold, with nothing changed, and with one saved. A count
/// that rises fails here: more nodes, more values and statements lowered, any screen made
/// again when nothing changed, more than the saved one, or more units of the form placed
/// afresh on a save (the saved screen's own, `form::Assembled`).
#[test]
fn a_compile_does_no_more_work_than_it_did() {
    // Nodes, values and statements lowered, screens made: cold, nothing, a save; units of
    // the form placed afresh on that save.
    let held = [
        ("fixtures/flinthud", [835, LOWERED_FLINT], [1, 0, 1], 70),
        ("fixtures/ui2", [84, LOWERED_UI2], [4, 0, 1], 3),
    ];
    let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (game, [nodes, lowered], [cold, nothing, saved], afresh) in held {
        let folder = top.join(game);
        let text = std::fs::read_to_string(folder.join("game.toml")).expect("game.toml");
        let mut project = crate::project::parse(&text).expect("a project").expect("a project");
        let files = crate::screens::of(&project, &folder, &crate::source::Source::disk());
        crate::screens::furnish(&mut project);
        let game_of = crate::screens::game_of(&project);
        let read = |path: &str| std::fs::read_to_string(folder.join(path)).map_err(|e| e.to_string());
        let mut inputs: Vec<super::Screen> = files
            .iter()
            .map(|file| super::Screen {
                file: file.clone(),
                text: std::fs::read_to_string(folder.join(file)).unwrap(),
            })
            .collect();
        let made = || super::MADE.with(std::cell::Cell::get);
        super::forget();
        let before = made();
        let first = super::compile(&inputs, &read, &game_of).expect("it compiles");
        let made_cold = made() - before;
        let counted: usize =
            first.parts.iter().map(|(_, part)| part.lines().filter(|l| l.starts_with('[')).count()).sum();
        let values: usize =
            super::KEPT.with_borrow(|kept| files.iter().map(|file| kept[file].made.1.block.size).sum());
        let before = made();
        let again = super::compile(&inputs, &read, &game_of).expect("it compiles");
        let made_nothing = made() - before;
        assert!(
            std::rc::Rc::ptr_eq(&first.form, &again.form),
            "{game}: the form was written again with nothing changed"
        );
        inputs[0].text.push_str("\n// saved\n");
        let before = made();
        super::compile(&inputs, &read, &game_of).expect("it compiles");
        let made_saved = made() - before;
        let placed = super::ASSEMBLED.with_borrow(|kept| kept.afresh());
        // A theme changed makes again every screen that imports it, and no other.
        let theme = |path: &str| {
            read(path).map(|text| if path.ends_with(".css") { text + "\n/* saved */\n" } else { text })
        };
        let importing = inputs.iter().filter(|screen| screen.text.contains(".css\"")).count();
        let before = made();
        super::compile(&inputs, &theme, &game_of).expect("it compiles");
        assert_eq!(made() - before, importing as u64, "{game}: a theme's change");
        assert!(importing > 0, "{game}: a screen imports the theme");
        let now = ([counted, values], [made_cold, made_nothing, made_saved], placed);
        println!("{game}: {now:?}");
        assert!(
            counted <= nodes && values <= lowered,
            "{game}: {now:?}, held {:?}",
            ([nodes, lowered], [cold, nothing, saved], afresh)
        );
        assert!(made_cold <= cold && made_nothing <= nothing && made_saved <= saved, "{game}: {now:?}");
        assert!(placed <= afresh, "{game}: {now:?}: more of the form placed afresh on a save");
    }
}

/// A save in a game of sixty screens (ui2's four, fifteen times over). Saved with no new
/// words outside its components (a comment), it makes no screen again and places nothing
/// afresh: every component is as it was, so the screen is what it was. Saved with new
/// words, it makes that one screen again, and every unit after it is placed afresh (its
/// strings are numbered anew): held at what it is, the next work on assembly.
#[test]
fn a_save_among_sixty_screens_touches_what_it_touches_among_four() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ui2");
    let text = std::fs::read_to_string(folder.join("game.toml")).expect("game.toml");
    let mut project = crate::project::parse(&text).expect("a project").expect("a project");
    let files = crate::screens::of(&project, &folder, &crate::source::Source::disk());
    crate::screens::furnish(&mut project);
    let game = crate::screens::game_of(&project);
    let read = |path: &str| std::fs::read_to_string(folder.join(path)).map_err(|e| e.to_string());
    let four: Vec<(String, String)> = files
        .iter()
        .map(|file| (file.clone(), std::fs::read_to_string(folder.join(file)).unwrap()))
        .collect();
    let copied = |copies: usize| -> Vec<super::Screen> {
        (0..copies)
            .flat_map(|copy| {
                four.iter().map(move |(file, text)| super::Screen {
                    file: file.replace(".tsx", &format!("{copy}.tsx")),
                    text: text.clone(),
                })
            })
            .collect()
    };
    let made = || super::MADE.with(std::cell::Cell::get);
    // The last of the first four saved: among four, and the eighth copy's among sixty.
    let mut work = Vec::new();
    for (copies, at) in [(1, 3), (15, 4 * 7 + 3)] {
        for edit in [false, true] {
            let mut screens = copied(copies);
            super::forget();
            super::compile(&screens, &read, &game).expect("it compiles");
            screens[at].text = if edit {
                screens[at].text.replacen('>', "> saved", 1)
            } else {
                format!("{}\n// saved\n", screens[at].text)
            };
            let before = made();
            let saved = super::compile(&screens, &read, &game).expect("it compiles");
            let placed = super::ASSEMBLED.with_borrow(|kept| kept.afresh());
            let one = made() - before;
            super::forget();
            let cold = super::compile(&screens, &read, &game).expect("it compiles");
            assert_eq!(saved.form, cold.form, "a kept assembly differs from a cold one");
            work.push((one, placed));
        }
    }
    println!(
        "saved among four, among sixty, a comment then words (screens made, units placed afresh): {work:?}"
    );
    assert!(work[0] == (0, 0) && work[2] == (0, 0), "{work:?}: a comment saved makes or places something");
    assert!(work[1].0 == 1 && work[3].0 == 1, "{work:?}: words saved make one screen again");
    assert!(work[3].1 <= 31, "{work:?}: words saved among sixty place more afresh than they did");
}

/// A screen saved component by component (words put in one element after another, each
/// save moving every component after it, and an error put in and taken out) makes what a
/// compile with nothing kept makes, every byte and every error at its place, and makes
/// afresh only the component the words went into.
#[test]
fn a_screen_saved_component_by_component_is_what_a_cold_compile_makes() {
    let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for game in ["fixtures/flinthud", "fixtures/ui2", "fixtures/kestle"] {
        let folder = top.join(game);
        let text = std::fs::read_to_string(folder.join("game.toml")).expect("game.toml");
        let mut project = crate::project::parse(&text).expect("a project").expect("a project");
        let files = crate::screens::of(&project, &folder, &crate::source::Source::disk());
        crate::screens::furnish(&mut project);
        let game_of = crate::screens::game_of(&project);
        let read = |path: &str| std::fs::read_to_string(folder.join(path)).map_err(|e| e.to_string());
        let said = |made: Result<super::Compiled, super::Faults>| match made {
            Ok(made) => format!("{:?}\n{}", made.parts, made.form),
            Err(faults) => format!("{faults:?}"),
        };
        let mut inputs: Vec<super::Screen> = files
            .iter()
            .map(|file| super::Screen {
                file: file.clone(),
                text: std::fs::read_to_string(folder.join(file)).unwrap(),
            })
            .collect();
        super::forget();
        super::compile(&inputs, &read, &game_of).expect("it compiles");
        for at in 0..inputs.len() {
            let words: Vec<usize> = inputs[at]
                .text
                .match_indices('>')
                .map(|(i, _)| i + 1)
                .filter(|i| inputs[at].text[*i..].starts_with(|c: char| c.is_ascii_alphabetic()))
                .collect();
            let step = words.len().div_ceil(8).max(1);
            // From the last element back, so each place found stays where it was.
            for (n, place) in words.iter().rev().step_by(step).enumerate() {
                let was = inputs[at].text.clone();
                for (put, afresh) in [(format!("w{n} "), Some(1)), (format!("{{nope{n}}}"), None)] {
                    inputs[at].text = format!("{}{put}{}", &was[..*place], &was[*place..]);
                    let kept = said(super::compile(&inputs, &read, &game_of));
                    let made = super::COMPONENTS.with_borrow(|kept| kept[&inputs[at].file].afresh);
                    super::forget();
                    let cold = said(super::compile(&inputs, &read, &game_of));
                    assert_eq!(
                        kept, cold,
                        "{game} {}: a save at byte {place} differs from a cold compile",
                        files[at]
                    );
                    if let Some(afresh) = afresh {
                        assert!(made <= afresh, "{game} {}: {made} components made afresh", files[at]);
                    }
                }
                // Mended (a cold compile of the error kept nothing), as the next save finds it.
                inputs[at].text = format!("{}w{n} {}", &was[..*place], &was[*place..]);
                super::compile(&inputs, &read, &game_of).expect("it compiles");
            }
        }
    }
}
