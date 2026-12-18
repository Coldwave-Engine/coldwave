//! `frost test --restore`: whether a game put back to a snapshot goes on as it did.
//!
//! ```text
//! $ frost test --restore fixtures/pong
//! fixtures/pong/game.toml: ok: 2124 steps, put back at 8 checkpoints: each went on the same
//! ```
//!
//! A snapshot (`game.snapshot`, and `game.try` which plays from one) holds the world,
//! the scripts' `state`, the physics and the input. It does not hold a script's own
//! variables: a `local` at the top of a script keeps, after `game.restore`, the value it
//! had in the future the game came back from. Nothing is run again and nothing is set
//! back to what it was at load. A game that keeps something there which later steps
//! read is put back wrong, and no command says so.
//!
//! This finds such a game. It plays the recording and, at every checkpoint (step 0,
//! each of the project's `checkpoints`, or every [`RunSum::EVERY`] steps when it has
//! none), takes a snapshot, plays to the next, puts the snapshot back and plays the
//! same steps again: the world's checksum after each step has to be what it was the
//! first time. It is evidence, not proof: a variable that no step in the recording
//! reads differently is not seen.

use frost_remote::{Replay, RunSum, Session};

/// Why a stretch did not go on the same, said to the game's author.
pub(crate) const WHY: &str = "A snapshot does not hold what a script keeps in a variable of its own (a `local` outside its functions, or a field of a table it made): after a restore it still has the value from the future the game came back from. Move it into `state`, which a snapshot holds, or, for a cache built from `state`, empty it in the script's `on_restore()`, which runs when the game is put back; until then `game.restore` and `game.try` are wrong for this game.";

/// The same, for a game whose scripts are all C#: what such a script keeps of its own is
/// a static field, and what a snapshot holds of it is its `[State]` struct.
const WHY_CSHARP: &str = "A snapshot does not hold what a script keeps in a static field: after a restore it still has the value from the future the game came back from. Move it into the script's `[State]` struct, which a snapshot holds, or, if it is a cache the script can build again, empty it in `OnRestore()`; until then `game.restore` and `game.try` are wrong for this game.";

/// The advice for this game's scripts: a game with a script of each kind is told both.
fn why(session: &Session) -> String {
    let scripts = session.scripts();
    match scripts.iter().filter(|name| name.ends_with(".cs")).count() {
        0 => WHY.to_owned(),
        all if all == scripts.len() => WHY_CSHARP.to_owned(),
        _ => format!("{WHY} In a C# script that variable is a static field, and what a snapshot holds is its `[State]` struct."),
    }
}

/// The steps to take a snapshot at, the last being where the recording ends.
fn marks(replay: &Replay) -> Vec<u64> {
    let mut marks = vec![0];
    match &replay.checkpoints {
        Some(stored) if !stored.is_empty() => marks.extend(stored.iter().map(|(step, _)| *step)),
        _ => marks.extend((1..).map(|n| n * RunSum::EVERY).take_while(|step| *step < replay.steps)),
    }
    marks.push(replay.steps);
    marks.retain(|step| *step <= replay.steps);
    marks.sort_unstable();
    marks.dedup();
    marks
}

/// Plays on the recording to `step`, with the world's checksum after each step.
pub(crate) fn run(session: &mut Session, step: u64) -> Result<Vec<u64>, String> {
    let mut sums = Vec::new();
    while session.steps() < step {
        if let Err(error) = session.step_recorded() {
            return Err(format!("step {} failed. {error}", session.steps()));
        }
        sums.push(session.checksum());
    }
    Ok(sums)
}

/// Plays a game's replay, putting it back once in every stretch between two
/// checkpoints. `Ok` is the rest of the game's line; `Err` is how it failed.
pub(crate) fn held(session: &mut Session, replay: &Replay) -> Result<String, String> {
    let marks = marks(replay);
    for stretch in marks.windows(2) {
        let (from, to) = (stretch[0], stretch[1]);
        let before = session.checksum();
        let (id, _) = session.snapshot().map_err(|error| error.to_string())?;
        let first = run(session, to)?;
        session.restore(id).map_err(|error| error.to_string())?;
        if session.checksum() != before {
            return Err(format!(
                "put back to step {from}, the world has checksum {:016x} and it was {before:016x} when the snapshot was taken: that is the engine's mistake, not the game's. Please report it with this project.",
                session.checksum()
            ));
        }
        let again = run(session, to)?;
        session.forget(Some(id)).map_err(|error| error.to_string())?;
        if let Some(parted) = first.iter().zip(&again).position(|(one, other)| one != other) {
            let step = from + parted as u64 + 1;
            return Err(format!(
                "put back to step {from} and played again to step {to}, the game first goes another way at step {step}: its world checksum is {:016x}, and it was {:016x} the first time. {}",
                again[parted],
                first[parted],
                why(session)
            ));
        }
    }
    let count = marks.len() - 1;
    let places = if count == 1 { "1 checkpoint".to_owned() } else { format!("{count} checkpoints") };
    Ok(format!("{} steps, put back at {places}: each went on the same", replay.steps))
}

/// The stretch of a replay that plain `frost test` plays twice: from the stored checkpoint
/// nearest the middle of the run to the next one, or half way and at most
/// [`RunSum::EVERY`] steps on in a project that has none.
pub(crate) fn stretch(replay: &Replay) -> (u64, u64) {
    let marks = marks(replay);
    let middle = replay.steps / 2;
    match &replay.checkpoints {
        Some(stored) if !stored.is_empty() => {
            let from = marks.iter().rposition(|step| *step <= middle).unwrap_or(0);
            (marks[from], marks.get(from + 1).copied().unwrap_or(replay.steps))
        }
        _ => (middle, replay.steps.min(middle + RunSum::EVERY)),
    }
}

/// Puts the game back to the snapshot `id`, taken at step `from`, and plays the
/// recording again to where it stands now: every step has to come to the world it came
/// to the first time, whose checksums are `first`. The sound of the second time is
/// not on the tape. `Err` is how the game failed.
pub(crate) fn again(session: &mut Session, id: u64, from: u64, first: &[u64]) -> Result<(), String> {
    let to = session.steps();
    let again = session.off_the_tape(|session| {
        session.restore(id).map_err(|error| error.to_string())?;
        let again = run(session, to)?;
        session.forget(Some(id)).map_err(|error| error.to_string())?;
        Ok::<_, String>(again)
    })?;
    match first.iter().zip(&again).position(|(one, other)| one != other) {
        None => Ok(()),
        Some(parted) => Err(format!(
            "put back to step {from} and played again to step {to}, the game first goes another way at step {}: its world checksum is {:016x}, and it was {:016x} the first time. {}",
            from + parted as u64 + 1,
            again[parted],
            first[parted],
            why(session)
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stretch_played_twice_starts_at_the_checkpoint_nearest_the_middle() {
        let replay =
            |steps, checkpoints| Replay { steps, checksum: 0, checkpoints, work: None, engine: None };
        assert_eq!(stretch(&replay(1000, Some(vec![(256, 1), (300, 2), (512, 3), (768, 4)]))), (300, 512));
        assert_eq!(stretch(&replay(2124, Some(vec![(256, 1), (1024, 2), (1280, 3)]))), (1024, 1280));
        assert_eq!(stretch(&replay(200, Some(vec![]))), (100, 200));
        assert_eq!(stretch(&replay(30, None)), (15, 30));
        assert_eq!(stretch(&replay(47_000, None)), (23_500, 23_500 + RunSum::EVERY));
        assert_eq!(stretch(&replay(0, None)), (0, 0));
    }

    #[test]
    fn a_snapshot_is_taken_at_the_start_and_at_every_checkpoint_within_the_replay() {
        let with = Replay {
            steps: 250,
            checksum: 0,
            checkpoints: Some(vec![(100, 1), (130, 2), (200, 3)]),
            work: None,
            engine: None,
        };
        assert_eq!(marks(&with), [0, 100, 130, 200, 250]);
        let without =
            Replay { steps: 2 * RunSum::EVERY, checksum: 0, checkpoints: None, work: None, engine: None };
        assert_eq!(marks(&without), [0, RunSum::EVERY, 2 * RunSum::EVERY]);
        let none = Replay { steps: 0, checksum: 0, checkpoints: None, work: None, engine: None };
        assert_eq!(marks(&none), [0]);
    }
}
