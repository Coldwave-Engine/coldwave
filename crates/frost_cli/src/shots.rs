//! `frost check --shots`: take the game's named frames again and say which changed.
//!
//! ```text
//! $ frost check --shots game.toml
//! checked 17 files: no problems
//! shots/win.png: changed: 12.40% of the frame differs, by up to 255 of 255 (step 3509)
//! shots/title.png: changed: 0.02% of the frame differs, by up to 31 of 255; it is all one colour (step 60)
//! shots/boss.png: new: no picture of it is kept yet (step 2400)
//! checked 4 shots: 2 changed, 1 new, 1 the same
//! ```
//!
//! A shot is a line of the project's `shots` list: a name and a step. The game is run
//! with no window on its recorded input, and after each shot's step the frame is
//! compared with `shots/NAME.png` beside the project file. Changed shots come first,
//! the most changed at the top; shots that are the same are only counted. The exit
//! status is 1 when a shot changed or has no picture. `--write-shots` keeps the frames
//! as they are now instead of comparing: that is how a person accepts a change, and the
//! pictures are checked in. Pictures need a graphics adapter (`E0201` without one).

use std::fs;
use std::path::Path;

use frost_platform::slashed;
use frost_remote::{compare, Session};

use crate::run::RunError;

/// What became of one shot.
enum Outcome {
    Same,
    /// How many pixels differ, of how many, by how much at most, and what is wrong with
    /// the frame as a whole.
    Changed(u64, u64, u8, Option<&'static str>),
    New,
    Written,
    /// Written because no picture of it was kept: its first (`frost test --write`).
    Taken,
    /// Written over a kept picture that differed (`frost test --write --accept-shots`),
    /// with what a held `--write` left beside it taken away.
    Replaced,
    /// A kept picture that differed and was not written over (`frost test --write` without
    /// `--accept-shots`): the frame as it is now is beside it in `shots/NAME.new.png`, and
    /// where they differ in `shots/NAME.diff.png`.
    Held,
}

/// What a taking of the shots may write.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Write {
    /// Nothing: each shot is compared with its picture.
    Nothing,
    /// Every picture, kept or not (`--write-shots`, the maintainer's step).
    Every,
    /// What `frost test --write` takes: a picture that is not kept yet. One that differs
    /// from the kept one is held: written beside it as `NAME.new.png`, with what changed
    /// drawn in `NAME.diff.png`, and the kept one left as it is.
    Firsts,
    /// What `frost test --write --accept-shots` accepts: a picture that is not kept yet,
    /// and one that differs from the kept one, over which it is written; the `NAME.new.png`
    /// and `NAME.diff.png` a held `--write` left beside it are taken away.
    Accept,
}

/// Removes the frame now and the picture of what changed that a held `--write` wrote
/// beside the shot `name` (`NAME.new.png`, `NAME.diff.png`), when there are any.
fn leftovers(folder: &Path, name: &str) {
    for end in [".new.png", ".diff.png"] {
        let _ = fs::remove_file(folder.join(format!("{name}{end}")));
    }
}

/// Takes every shot of the game at `game` and compares each with its picture, or
/// writes it as `write` says.
fn take(game: &Path, write: Write) -> Result<Vec<(frost_remote::Shot, Outcome)>, RunError> {
    let mut session = Session::load(game)?;
    let shots = session.shots().to_vec();
    let folder = session.folder().join("shots");
    let failed = |path: &Path, error: std::io::Error| RunError::Write {
        path: path.to_owned(),
        reason: error.to_string(),
    };
    let mut taken = Vec::new();
    for shot in shots {
        while session.steps() < shot.step {
            session.step_recorded()?;
        }
        let frame = session.capture_with(u32::MAX, u32::MAX, shot.overlay)?;
        let file = folder.join(format!("{}.png", shot.name));
        let kept = fs::read(&file);
        let outcome = match (write, kept) {
            (Write::Every, _) | (Write::Accept | Write::Firsts, Err(_)) => {
                fs::create_dir_all(&folder).map_err(|error| failed(&folder, error))?;
                fs::write(&file, &frame.png).map_err(|error| failed(&file, error))?;
                if write == Write::Every {
                    Outcome::Written
                } else {
                    Outcome::Taken
                }
            }
            (Write::Nothing, Err(_)) => Outcome::New,
            (_, Ok(kept)) => {
                let compared = compare(&file, &kept, &frame.png)?;
                match compared.same() {
                    true => {
                        // The game draws its kept picture again: what an earlier held
                        // `--write` left beside it says nothing now.
                        if write != Write::Nothing {
                            leftovers(&folder, &shot.name);
                        }
                        Outcome::Same
                    }
                    false if write == Write::Accept => {
                        fs::write(&file, &frame.png).map_err(|error| failed(&file, error))?;
                        // What a `--write` without `--accept-shots` left to look at goes
                        // once the picture is accepted: the kept picture is the only one.
                        leftovers(&folder, &shot.name);
                        Outcome::Replaced
                    }
                    false if write == Write::Firsts => {
                        let diff = folder.join(format!("{}.diff.png", shot.name));
                        let shown = frost_remote::difference(&file, &kept, &frame.png)?;
                        fs::write(&diff, shown).map_err(|error| failed(&diff, error))?;
                        let new = folder.join(format!("{}.new.png", shot.name));
                        fs::write(&new, &frame.png).map_err(|error| failed(&new, error))?;
                        Outcome::Held
                    }
                    false => Outcome::Changed(
                        compared.differing,
                        compared.pixels(),
                        compared.largest,
                        compared.dull,
                    ),
                }
            }
        };
        taken.push((shot, outcome));
    }
    Ok(taken)
}

/// Takes every shot of the game at `game`, writing each when `write` is set, and says
/// what became of each as `frost check --json` gives it: `shots`, one `{path, step,
/// outcome}` each (`same`, `changed`, `new` or `written`), and `wrote`, the pictures
/// written with the SHA-256 of their bytes. Nothing is printed.
pub(crate) fn json(game: &Path, write: bool) -> Result<(serde_json::Value, serde_json::Value), RunError> {
    let taken = take(game, if write { Write::Every } else { Write::Nothing })?;
    let folder = game.parent().unwrap_or(Path::new("")).join("shots");
    let (mut shots, mut wrote) = (Vec::new(), Vec::new());
    for (shot, outcome) in &taken {
        let path = slashed(&Path::new("shots").join(format!("{}.png", shot.name)));
        let said = match outcome {
            Outcome::Same => "same",
            Outcome::Changed(..) | Outcome::Held => "changed",
            Outcome::New => "new",
            Outcome::Written | Outcome::Taken | Outcome::Replaced => {
                let bytes = fs::read(folder.join(format!("{}.png", shot.name))).unwrap_or_default();
                wrote.push(crate::test::written(&path, &bytes));
                "written"
            }
        };
        shots.push(serde_json::json!({"path": path, "step": shot.step, "outcome": said}));
    }
    Ok((serde_json::Value::Array(shots), serde_json::Value::Array(wrote)))
}

/// A picture `frost test --write` wrote: `shots/NAME.png`, its step, and the note `--json`
/// gives of the file written.
pub(crate) type First = (String, u64, serde_json::Value);

/// What `frost test` made of the game's shots.
pub(crate) struct Compared {
    /// How many are not as their pictures have them, or have none (never, with
    /// `accept`), and the step of the last of those.
    pub(crate) differ: (usize, u64),
    /// Each shot that had no picture and was taken now (`accept`).
    pub(crate) firsts: Vec<First>,
    /// Each shot whose picture differed and was written over (`accept`).
    pub(crate) replaced: Vec<First>,
    /// Each shot whose kept picture differed and was not written over (`frost test
    /// --write` without `--accept-shots`): its picture, step, `NAME.new.png` and
    /// `NAME.diff.png`.
    pub(crate) held: Vec<(String, u64, String, String)>,
}

/// Takes the game's shots and compares each with its picture; with `accept` (`frost test
/// --write`), writes a shot that has no picture, and one that differs over the kept one.
/// Nothing is printed. For `frost test`.
pub(crate) fn compared(game: &Path, write: Write) -> Result<Compared, RunError> {
    let taken = take(game, write)?;
    let differ =
        || taken.iter().filter(|(_, outcome)| matches!(outcome, Outcome::Changed(..) | Outcome::New));
    let folder = game.parent().unwrap_or(Path::new("")).join("shots");
    let note = |name: &str| {
        let path = slashed(&Path::new("shots").join(name));
        let bytes = fs::read(folder.join(name)).unwrap_or_default();
        let note = crate::test::written(&path, &bytes);
        (path, note)
    };
    let first = |shot: &frost_remote::Shot| {
        let (path, written) = note(&format!("{}.png", shot.name));
        (path, shot.step, written)
    };
    let of = |wanted: fn(&Outcome) -> bool| taken.iter().filter(move |(_, outcome)| wanted(outcome));
    let firsts = of(|outcome| matches!(outcome, Outcome::Taken)).map(|(shot, _)| first(shot)).collect();
    let replaced = of(|outcome| matches!(outcome, Outcome::Replaced)).map(|(shot, _)| first(shot)).collect();
    let shown = |name: &str, end: &str| slashed(&Path::new("shots").join(format!("{name}{end}")));
    let held = of(|outcome| matches!(outcome, Outcome::Held))
        .map(|(shot, _)| {
            (
                shown(&shot.name, ".png"),
                shot.step,
                shown(&shot.name, ".new.png"),
                shown(&shot.name, ".diff.png"),
            )
        })
        .collect();
    let last = differ().map(|(shot, _)| shot.step).max().unwrap_or(0);
    Ok(Compared { differ: (differ().count(), last), firsts, replaced, held })
}

/// Takes every shot of the game at `game` and prints what became of each. `Ok(true)`
/// means each is as its picture has it, or was written.
pub(crate) fn shots(game: &Path, write: bool) -> Result<bool, RunError> {
    let mut taken = take(game, if write { Write::Every } else { Write::Nothing })?;
    if taken.is_empty() {
        println!("checked 0 shots: the project lists none. A shot is a line of `shots = [{{ name = \"title\", step = 60 }}]` in the project file.");
        return Ok(true);
    }
    // The most changed first; a frame that is wrong as a whole before one that is not.
    let rank = |outcome: &Outcome| match outcome {
        Outcome::Changed(differing, _, _, dull) => (0, u8::from(dull.is_none()), u64::MAX - differing),
        Outcome::New | Outcome::Held => (1, 0, 0),
        Outcome::Written | Outcome::Taken | Outcome::Replaced | Outcome::Same => (2, 0, 0),
    };
    taken.sort_by_key(|(shot, outcome)| (rank(outcome), shot.step));
    let (mut changed, mut new, mut same) = (0, 0, 0);
    for (shot, outcome) in &taken {
        let file = slashed(&Path::new("shots").join(format!("{}.png", shot.name)));
        match outcome {
            Outcome::Changed(differing, pixels, largest, dull) => {
                changed += 1;
                let share = *differing as f64 * 100.0 / (*pixels).max(1) as f64;
                let dull = dull.map(|dull| format!("; {dull}")).unwrap_or_default();
                println!("{file}: changed: {share:.2}% of the frame differs, by up to {largest} of 255{dull} (step {})", shot.step);
            }
            Outcome::New => {
                new += 1;
                println!("{file}: new: no picture of it is kept yet (step {})", shot.step);
            }
            // Only `frost test --write` holds a picture; `frost check --shots` never does.
            Outcome::Held => changed += 1,
            Outcome::Written | Outcome::Taken | Outcome::Replaced => {
                println!("{file}: written (step {})", shot.step)
            }
            Outcome::Same => same += 1,
        }
    }
    let count = |number: usize| format!("{number} shot{}", if number == 1 { "" } else { "s" });
    match write {
        true => println!("wrote {}", count(taken.len())),
        false => println!("checked {}: {changed} changed, {new} new, {same} the same", count(taken.len())),
    }
    if changed + new > 0 {
        println!("To see a frame as it is now: frost run --headless --steps STEP --shot now.png {}. To keep every frame as it is now: frost check --shots --write-shots.", slashed(game));
    }
    Ok(changed + new == 0)
}

/// What a `--write` says of a kept picture that changed, left for a person to look at.
pub(crate) const UNREPLACED: &str = "NOT replaced";

/// The rest of `frost test --write`'s line for a game whose kept pictures changed
/// (`held`, as [`Compared`] has them): the result first, then the run (`replayed`), a
/// line for each picture, and what to do last, with the command that accepts them.
pub(crate) fn unreplaced(held: &[(String, u64, String, String)], replayed: &str, game: &Path) -> String {
    let pictures: String = held
        .iter()
        .map(|(path, step, new, diff)| {
            format!("\n  {path} (step {step}): new frame {new}, difference {diff}")
        })
        .collect();
    let (one, it) = (held.len() == 1, if held.len() == 1 { "it" } else { "them" });
    format!(
        "{} kept {} changed and {} {UNREPLACED}; the run was written\n  {replayed}{pictures}\n  look at {it}; if the change is meant, accept {it}: frost test --write --accept-shots {}",
        held.len(),
        if one { "picture" } else { "pictures" },
        if one { "was" } else { "were" },
        crate::next::quote(&slashed(game)),
    )
}
