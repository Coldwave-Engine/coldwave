//! What a failing `frost test` says when every checksum holds and the scripts' work
//! does not: the first step whose work differs and the lines that did the difference.
//!
//! Work, the scripts' loop turns and calls, is the same on every machine for the same
//! game, so the game as it was (accepted, or committed: `differs.rs`'s witnesses) is
//! played beside the game on disk, each on a thread of its own (the profiler keeps a
//! table per thread), and their work is compared step by step. At the first step that
//! differs both are played to it again with every unit of work taken with the line that
//! did it (`frost_profile::set_sample_every(1)`), and the lines whose work changed are
//! named. Nothing here runs for a game that passes.

use std::collections::BTreeMap;
use std::path::Path;

use frost_remote::Session;

/// Where a game's files come from: its folder, or a witness's files read over it.
#[derive(Clone)]
enum Played {
    Disk,
    Files(Vec<(String, Vec<u8>)>),
}

fn load(game: &Path, played: &Played) -> Result<Session, String> {
    match played {
        Played::Disk => Session::load(game),
        Played::Files(files) => Session::from_files(game, files.clone()),
    }
    .map_err(|error| error.to_string())
}

/// The work of each step from 1 to `upto`, and each step's world checksum, played on a
/// thread of its own.
fn steps(game: &Path, played: &Played, upto: u64) -> Result<Vec<(u64, u64)>, String> {
    let (game, played) = (game.to_owned(), played.clone());
    std::thread::spawn(move || {
        let mut session = load(&game, &played)?;
        let mut each = Vec::new();
        while session.steps() < upto {
            let before = session.script_work();
            session.step_recorded().map_err(|error| error.to_string())?;
            each.push((session.script_work().saturating_sub(before), session.checksum()));
        }
        Ok(each)
    })
    .join()
    .map_err(|_| "it stopped on the way".to_owned())?
}

/// Every unit of work step `step` did, by the line that did it (`FILE:LINE`), played on
/// a thread of its own with every unit taken.
fn lines(game: &Path, played: &Played, step: u64) -> Result<BTreeMap<String, u64>, String> {
    let (game, played) = (game.to_owned(), played.clone());
    std::thread::spawn(move || {
        let mut session = load(&game, &played)?;
        while session.steps() + 1 < step {
            session.step_recorded().map_err(|error| error.to_string())?;
        }
        frost_profile::set_sample_every(1);
        session.step_recorded().map_err(|error| error.to_string())?;
        frost_profile::set_sample_every(0);
        // The step is kept once the next begins: one more is played (whether or not it
        // fails, it began).
        let _ = session.step_recorded();
        let mut by_line = BTreeMap::new();
        for (frames, count) in frost_profile::samples(step, step) {
            if let Some(frame) = frames.last() {
                *by_line.entry(format!("{}:{}", frame.file, frame.line)).or_default() += count;
            }
        }
        Ok(by_line)
    })
    .join()
    .map_err(|_| "it stopped on the way".to_owned())?
}

/// A sentence to add to a work failure found by step `upto`: where the work
/// first differs from the game as it was, and the lines. Empty when no earlier game is
/// kept, or the one kept is not the same game (its worlds differ).
pub(crate) fn told(game: &Path, upto: u64, against: Option<&Path>) -> String {
    for witness in crate::differs::witnesses(game, against) {
        let (named, was) = (witness.named, Played::Files(witness.files));
        let (Ok(old), Ok(new)) = (steps(game, &was, upto), steps(game, &Played::Disk, upto)) else {
            continue;
        };
        let pairs = old.iter().zip(&new).enumerate();
        if pairs.clone().any(|(_, (old, new))| old.1 != new.1) {
            // Not the same game: its worlds differ, so its work says nothing of this one's.
            continue;
        }
        let Some((at, ((old_work, _), (new_work, _)))) = pairs.clone().find(|(_, (old, new))| old.0 != new.0)
        else {
            continue;
        };
        let step = at as u64 + 1;
        let lines = match (lines(game, &was, step), lines(game, &Played::Disk, step)) {
            (Ok(before), Ok(after)) => changed(&before, &after),
            _ => String::new(),
        };
        return format!(
            " It first differs from {named} at step {step}: {new_work} loop turns and calls, and {old_work} there{lines}."
        );
    }
    String::new()
}

/// The lines whose work changed most, as "; most at main.luau:438 (40 → 160)".
fn changed(before: &BTreeMap<String, u64>, after: &BTreeMap<String, u64>) -> String {
    let mut all: Vec<(&String, u64, u64)> = before
        .keys()
        .chain(after.keys())
        .map(|line| (line, before.get(line).copied().unwrap_or(0), after.get(line).copied().unwrap_or(0)))
        .filter(|(_, was, now)| was != now)
        .collect();
    all.sort_by(|a, b| b.1.abs_diff(b.2).cmp(&a.1.abs_diff(a.2)).then(a.0.cmp(b.0)));
    all.dedup_by(|a, b| a.0 == b.0);
    if all.is_empty() {
        return String::new();
    }
    let named: Vec<String> =
        all.iter().take(3).map(|(line, was, now)| format!("{line} ({was} → {now})")).collect();
    format!("; the lines whose work changed: {}", named.join(", "))
}

/// What a work failure says for a game with screens whose work fell (CHANGES.md): the
/// engine runs its screens now, where Luau ran them when `work` was written, so its scripts
/// do less, and that alone is said plainly. `None` for any other game or change.
pub(crate) fn screens(game: &Path, (now, was): (u64, u64), step: u64, found: &str) -> Option<String> {
    let form = game.parent().unwrap_or(Path::new("")).join(frost_remote::SCREENS_MADE.0).join("screens.form");
    let change = (now as f64 / was.max(1) as f64 - 1.0) * 100.0;
    (now < was && form.is_file()).then(|| format!(
        "the scripts' work by step {step} is {now} loop turns and calls, and `work` says {was} ({change:+.2} %), and every checksum holds. This game has screens: the engine runs them now, where Luau ran them when `work` was written, so its scripts do less. When that is all that changed, `frost test --write` writes the new work.{found}"
    ))
}
