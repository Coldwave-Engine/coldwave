//! `frost test GAME.toml --recordings DIR`: a folder of recordings of one game, each held
//! to the run it records, against the game as it is now.
//!
//! ```text
//! $ frost test level/game.toml --recordings runs
//! runs/r0417.toml: FAILED: at step 212 hero.Transform.x is 118.0 and was 96.0; last written by ... That is the first step that differs from the game as committed ...
//! tested 1000 recordings against level/game.toml: 3 failed (runs/r0417.toml, runs/r0688.toml, runs/r0901.toml)
//! ```
//!
//! A recording is a recording's own file (`recording = [...]`, what `input.history`
//! returns and `recording = "run.toml"` names) with the run it comes to beside it:
//! `replay = { steps, checksum }` and `checkpoints`, as a project file has them. Each is
//! played on a fresh load of the game ([`frost_remote::Session::play_recording`]) and held to them by the
//! game's own test ([`crate::test::play`]), the recordings of the folder up to six at the
//! same time ([`crate::test::each_in_order`]). Only the first that fails, in the folder's
//! order, is played again beside the game as accepted or committed, to name its step,
//! its value and the line that wrote it; the rest are counted and named on the last line.
//! `--write` writes what each comes to into its file instead (one with no `replay` yet
//! starts from `replay = { steps = N, checksum = "0000000000000000" }`, as a project does).

use std::path::{Path, PathBuf};

use frost_platform::slashed;
use frost_remote::{recording_replay, with_replay, Replay};

use crate::differs::playing;
use crate::run::RunError;
use crate::test::{at_once, each_in_order, entries, play, SET, USAGE};

/// Takes `--recordings DIR` out of `args`: the folder, when it is there.
pub(crate) fn folder(args: &mut Vec<String>) -> Result<Option<PathBuf>, RunError> {
    let Some(at) = args.iter().position(|arg| arg == "--recordings") else { return Ok(None) };
    let folder = args.get(at + 1).cloned().ok_or_else(|| {
        let problem = "`--recordings` needs a folder after it: one that holds recordings of the game, each with the `replay` it comes to.";
        RunError::Usage(problem.to_owned(), USAGE)
    })?;
    args.drain(at..at + 2);
    Ok(Some(PathBuf::from(folder)))
}

/// Plays every recording under `folder` against the one game `given` names: `Ok(true)`
/// when each held. `others`: an option of `frost test` that does not go with it was given.
pub(crate) fn test(given: &[PathBuf], folder: &Path, write: bool, others: bool) -> Result<bool, RunError> {
    let [game] = given else {
        let problem =
            "`--recordings DIR` plays the recordings in DIR against one game: name its project file once.";
        return Err(RunError::Usage(problem.to_owned(), USAGE));
    };
    if others {
        let problem = "`--recordings DIR` goes with `--write` and `--set` alone: its answer is one line.";
        return Err(RunError::Usage(problem.to_owned(), USAGE));
    }
    let mut files = Vec::new();
    every(folder, &mut files);
    if files.is_empty() {
        let problem = format!(
            "{} holds no recording: a `.toml` file with `recording = [...]` and the `replay` it comes to.",
            slashed(folder)
        );
        return Err(RunError::Usage(problem, USAGE));
    }
    loaded(game).map_err(RunError::Game)?;
    frost_script::hold_prints();
    let mut failed: Vec<PathBuf> = Vec::new();
    each_in_order(
        &files,
        at_once(files.len()),
        |file| held(game, file, write, false),
        |file, held| {
            if held.is_err() {
                failed.push(file.to_owned());
            }
        },
    );
    if let Some(first) = failed.first().filter(|_| !write) {
        let said = held(game, first, false, true).err().unwrap_or_default();
        // What writes a recording's run is this command's `--write`, not the game's.
        let again = format!("`frost test {} --recordings {} --write`", slashed(game), slashed(folder));
        let said = said.replace("`frost test --write`", &again);
        println!("{}: FAILED: {said}", slashed(first));
    }
    let count =
        if files.len() == 1 { "1 recording".to_owned() } else { format!("{} recordings", files.len()) };
    let verb = if write { "written" } else { "tested" };
    let said = match failed.len() {
        0 if write => "each written".to_owned(),
        0 => "all passed".to_owned(),
        many => {
            let mut named: Vec<String> = failed.iter().take(5).map(|file| slashed(file)).collect();
            if many > 5 {
                named.push(format!("and {} more", many - 5));
            }
            format!("{many} failed ({})", named.join(", "))
        }
    };
    println!("{verb} {count} against {}: {said}", slashed(game));
    Ok(failed.is_empty())
}

/// The game at `game`, loaded with the tuning values `--set` gives, as `frost test` loads it.
pub(crate) fn loaded(game: &Path) -> Result<frost_remote::Session, frost_remote::RemoteError> {
    let set = SET.get().map_or(&[][..], Vec::as_slice);
    frost_remote::Session::load_keeping_tuned(game, |_, _| None, set)
}

/// Every `.toml` file under `folder`, in name order; hidden folders are not looked into.
fn every(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in entries(folder) {
        let hidden = entry.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.'));
        match entry.is_dir() {
            true if !hidden => every(&entry, files),
            false if entry.extension().is_some_and(|ext| ext == "toml") => files.push(entry),
            _ => {}
        }
    }
}

/// Plays the recording at `file` against `game` and holds it to the run it records, or
/// with `write` writes that run into it. `tell`: a failure says where, beside an earlier
/// game. `Err` is why it failed.
fn held(game: &Path, file: &Path, write: bool, tell: bool) -> Result<(), String> {
    let text = std::fs::read_to_string(file).map_err(|error| format!("it cannot be read: {error}"))?;
    let replay = recording_replay(&text).map_err(|error| format!("it is not a recording: {error}"))?;
    let Some(replay) = replay else {
        return Err("it says no run to hold it to: write `replay = { steps = 600, checksum = \"0000000000000000\" }` in it, with the steps to play, and run `frost test GAME.toml --recordings DIR --write`".to_owned());
    };
    let mut session = loaded(game).map_err(|error| format!("the game does not load. {error}"))?;
    session.play_recording(file, &text).map_err(|error| format!("it cannot be played: {error}"))?;
    playing(Some((file.to_owned(), text.clone(), replay.clone())), tell);
    let played = play(game, &mut session, &replay, write);
    playing(None, true);
    let (now, world) = played?;
    if write {
        let now = Replay { work: None, ..now };
        let text = with_replay(&text, &now).ok_or("it has no `replay` to write over")?;
        return std::fs::write(file, text).map_err(|error| format!("it cannot be written: {error}"));
    }
    // A recording that records no checkpoints is held to the world of its last step.
    match replay.checkpoints.is_none() && world != replay.checksum {
        true => Err(format!(
            "step {} has world checksum {world:016x}, and `replay` says {:016x}",
            replay.steps, replay.checksum
        )),
        false => Ok(()),
    }
}
