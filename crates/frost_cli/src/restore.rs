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
//! first time. Then it loads the game again and plays each of those stretches first on
//! other input than the recording's and then, put back, on the recording: a game over a
//! network does that whenever it guessed wrong what a player holds, and a cache keyed by
//! a thing's number, filled on the guess, is seen no other way. It is evidence,
//! not proof: a variable that no step in the recording reads differently is not seen.

use std::path::Path;

use frost_remote::{Replay, RunSum, Session};

/// Why a stretch did not go on the same, said to the game's author.
const WHY: &str = "A snapshot does not hold what a script keeps in a variable of its own (a `local` outside its functions, or a field of a table it made): after a restore it still has the value from the future the game came back from. Move it into `state`, which a snapshot holds, or, for a cache built from `state`, empty it in the script's `on_restore()`, which runs when the game is put back; until then `game.restore` and `game.try` are wrong for this game.";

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
fn run(session: &mut Session, step: u64) -> Result<Vec<u64>, String> {
    let mut sums = Vec::new();
    while session.steps() < step {
        stepped(session)?;
        sums.push(session.checksum());
    }
    Ok(sums)
}

fn stepped(session: &mut Session) -> Result<(), String> {
    session.step_recorded().map_err(|error| format!("step {} failed. {error}", session.steps()))
}

/// Plays a game's replay, putting it back once in every stretch between two checkpoints,
/// and then the replay of the game loaded again, which plays each stretch on other input
/// first ([`guessed`]). `Ok` is the rest of the game's line; `Err` is how it failed.
pub(crate) fn held(session: &mut Session, replay: &Replay) -> Result<String, String> {
    let marks = marks(replay);
    let mut sums = Vec::new();
    for stretch in marks.windows(2) {
        let (from, to) = (stretch[0], stretch[1]);
        let before = session.checksum();
        let id = taken(session)?;
        let first = run(session, to)?;
        put_back(session, id)?;
        if session.checksum() != before {
            return Err(format!(
                "put back to step {from}, the world has checksum {:016x} and it was {before:016x} when the snapshot was taken: that is the engine's mistake, not the game's. Please report it with this project.",
                session.checksum()
            ));
        }
        goes_on(session, from, &first, "")?;
        session.forget(Some(id)).map_err(|error| error.to_string())?;
        sums.extend(first);
    }
    guessed(session.path(), &marks, &sums)?;
    let count = marks.len() - 1;
    let places = if count == 1 { "1 checkpoint".to_owned() } else { format!("{count} checkpoints") };
    Ok(format!("{} steps, put back at {places}: each went on the same", replay.steps))
}

fn taken(session: &mut Session) -> Result<u64, String> {
    session.snapshot().map(|(id, _)| id).map_err(|error| error.to_string())
}

fn put_back(session: &mut Session, id: u64) -> Result<(), String> {
    session.restore(id).map_err(|error| error.to_string())
}

/// Plays the game at `game`, loaded again, on the recording to the first of `marks`, and
/// each stretch between two of them on other input than the recording's and then, put back,
/// on the recording: every step has to come to the world whose checksum `sums` has, the
/// first being the one after the first mark. It is what a game over a network does when it
/// guessed wrong what a player holds, and what no play of the same input twice sees: a
/// cache in a script's own variable that the wrong guess filled. The game that played the
/// stretch before would have that cache filled right, so this is another. A step that fails
/// on the other input ends the guess and nothing more: no one played it.
fn guessed(game: &Path, marks: &[u64], sums: &[u64]) -> Result<(), String> {
    frost_script::quietly(|| {
        let mut session = crate::differs::loaded_again(game)?;
        while session.steps() < marks[0] {
            stepped(&mut session)?;
        }
        for stretch in marks.windows(2) {
            let (from, to) = (stretch[0], stretch[1]);
            let id = taken(&mut session)?;
            while session.steps() < to && session.step_astray().is_ok() {}
            put_back(&mut session, id)?;
            session.forget(Some(id)).map_err(|error| error.to_string())?;
            let first = &sums[(from - marks[0]) as usize..(to - marks[0]) as usize];
            goes_on(&mut session, from, first, GUESSED)?;
        }
        Ok(())
    })
}

/// Said of a stretch played on other input before it was played again.
const GUESSED: &str = ", first on other input, as over a network when a player's input is guessed wrong, and then on the recording";

/// Plays on from step `from`, where the game was put back to, and holds each step to its
/// checksum in `first`. The first that differs is how it failed, with the value.
fn goes_on(session: &mut Session, from: u64, first: &[u64], how: &str) -> Result<(), String> {
    let to = from + first.len() as u64;
    for sum in first {
        stepped(session)?;
        let now = session.checksum();
        if now == *sum {
            continue;
        }
        let differs =
            crate::differs::from_the_start(session, *sum).map_or(String::new(), |said| format!(" {said}"));
        let survived = match how {
            "" => "",
            _ => " Something kept outside `state` and the world survived the wrong guess, and over a network the machine that guessed goes another way than the one that did not.",
        };
        return Err(format!(
            "put back to step {from} and played again to step {to}{how}, the game first goes another way at step {}: its world checksum is {now:016x}, and it was {sum:016x} the first time.{differs}{survived} {}",
            session.steps(),
            why(session)
        ));
    }
    Ok(())
}

/// The one stretch of a run that plain `frost test` plays again: once for every game, and
/// once more for a game with a `[net]` table, after other input ([`guessed`]).
pub(crate) struct Twice {
    from: u64,
    to: u64,
    id: Option<u64>,
    first: Vec<u64>,
}

impl Twice {
    /// The stretch of `replay`; none of it when the run is `written` and held to nothing.
    pub(crate) fn of(replay: &Replay, written: bool) -> Self {
        let (from, to) = if written { (0, 0) } else { stretch(replay) };
        Self { from, to, id: None, first: Vec::new() }
    }

    /// Before a step of the run.
    pub(crate) fn before(&mut self, session: &mut Session) -> Result<(), String> {
        if session.steps() == self.from && self.from < self.to {
            self.id = Some(taken(session)?);
        }
        Ok(())
    }

    /// After a step of the run: at the stretch's end it is played again.
    pub(crate) fn after(&mut self, session: &mut Session) -> Result<(), String> {
        let Some(id) = self.id.filter(|_| session.steps() <= self.to) else { return Ok(()) };
        self.first.push(session.checksum());
        if session.steps() < self.to {
            return Ok(());
        }
        session.off_the_tape(|session| {
            put_back(session, id)?;
            session.forget(Some(id)).map_err(|error| error.to_string())?;
            goes_on(session, self.from, &self.first, "")
        })
    }

    /// After the run.
    pub(crate) fn end(self, session: &Session) -> Result<(), String> {
        if self.first.is_empty() || !session.netted() {
            return Ok(());
        }
        guessed(session.path(), &[self.from, self.to], &self.first)
    }
}

/// The stretch of a replay that plain `frost test` plays twice: from the stored checkpoint
/// nearest the middle of the run to the next one, or half way and at most
/// [`RunSum::EVERY`] steps on in a project that has none.
fn stretch(replay: &Replay) -> (u64, u64) {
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
