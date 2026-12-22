//! What a play comes to by the project's `[playtest]`: won, lost, stuck, or none of them
//! yet. What the table names is held to the loaded game before anything is played, for the
//! call and for `frost check`; each step is then looked at by the goals and the reads of
//! `goal.rs`. Nothing is guessed: a game is won where its `win` holds and stuck where
//! nothing of its `progress` changed.

use std::path::Path;

use serde_json::{json, Value};

use super::short;
use crate::error::RemoteError;
use crate::game::Game;
use crate::goal::{named, told, words, Goal, Read};
use crate::project::playtest::{Playtest, Written};

/// How a play ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Won,
    Lost,
    Stuck,
    OutOfSteps,
    /// A step of the game failed.
    Failed,
}

impl Outcome {
    /// Its name in the answer.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Outcome::Won => "won",
            Outcome::Lost => "lost",
            Outcome::Stuck => "stuck",
            Outcome::OutOfSteps => "out_of_steps",
            Outcome::Failed => "failed",
        }
    }
}

/// A `[playtest]` held to a loaded game.
pub(crate) struct Rules<'a> {
    table: &'a Playtest,
    win: Goal<'a>,
    lose: Option<Goal<'a>>,
    progress: Vec<Followed<'a>>,
}

/// A read of `progress`, followed from step to step.
struct Followed<'a> {
    name: String,
    read: Read<'a>,
    /// [`Read::version`] when it was last looked at: nothing is read while it is the same.
    version: u64,
    values: Vec<Value>,
    /// The last step that changed it, 0 for none.
    since: u64,
}

impl<'a> Rules<'a> {
    /// Holds `table`, of the project file at `path`, to the game it is of. Refuses what names
    /// something the game has not, and a `win` or a `lose` that holds before the first step
    /// (`E0613`): every play would then end at once, whatever the game does.
    pub(crate) fn read(path: &Path, table: &'a Playtest, game: &Game) -> Result<Self, RemoteError> {
        let of = |written: &'a Written| ("game.playtest", written.key.as_str());
        let condition = |written: &'a Written, ended: &str| {
            let goal = Goal::read(game, of(written), &written.value)
                .map_err(|error| placed(path, written.line, error))?;
            let Some(value) = goal.met(game) else { return Ok(goal) };
            Err(RemoteError::Playtest {
                code: "E0613",
                path: path.to_owned(),
                line: Some(written.line),
                problem: format!(
                    "`{}` holds before the first step: {}. Every play would be {ended} at once, whatever the game does. Compare with a value the game does not start with, or give it another to start with, in the scene or in `on_scene`.",
                    written.key,
                    told(&written.value, &short(value))
                ),
            })
        };
        let progress = table.progress.iter().map(|written| {
            let read = Read::given(game, of(written), &written.value)
                .map_err(|error| placed(path, written.line, error))?;
            Ok(Followed {
                name: named(&written.value),
                version: read.version(game),
                values: read.values(game),
                since: 0,
                read,
            })
        });
        Ok(Self {
            win: condition(&table.win, "won")?,
            lose: table.lose.as_ref().map(|lose| condition(lose, "lost")).transpose()?,
            progress: progress.collect::<Result<_, RemoteError>>()?,
            table,
        })
    }

    /// Looks at the game as step `step` left it: how the play ended there, and why in words.
    /// A step that both wins and loses is lost.
    pub(crate) fn after(&mut self, game: &Game, step: u64) -> Option<(Outcome, String)> {
        for followed in &mut self.progress {
            followed.look(game, step);
        }
        let met = |goal: &Goal, of: &Written| goal.met(game).map(|value| told(&of.value, &short(value)));
        if let Some(why) =
            self.lose.as_ref().zip(self.table.lose.as_ref()).and_then(|(goal, of)| met(goal, of))
        {
            return Some((Outcome::Lost, why));
        }
        if let Some(why) = met(&self.win, &self.table.win) {
            return Some((Outcome::Won, why));
        }
        let since = self.progress.iter().map(|followed| followed.since).max()?;
        (step - since >= self.table.stuck)
            .then(|| (Outcome::Stuck, format!("nothing of progress changed for {} steps", self.table.stuck)))
    }

    /// The last step that changed anything of `progress`: 0 when none did or it has none.
    pub(crate) fn since(&self) -> u64 {
        self.progress.iter().map(|followed| followed.since).max().unwrap_or_default()
    }

    /// Where each read of `progress` stands, for the answer.
    pub(crate) fn progress(&self) -> Vec<Value> {
        let row = |read: &Followed| json!({"read": read.name, "now": read.now(), "since": read.since});
        self.progress.iter().map(row).collect()
    }

    /// The same in words: `Game.wave stood at 4 since step 2601, Game.boss_hp at 59 since
    /// step 3123`. Empty for a table that names no progress.
    pub(crate) fn standing(&self) -> String {
        let one = |(at, read): (usize, &Followed)| {
            let since = match read.since {
                0 => "the start".to_owned(),
                step => format!("step {step}"),
            };
            let stood = if at == 0 { " stood" } else { "" };
            format!("{}{stood} at {} since {since}", read.name, words(&read.now()))
        };
        self.progress.iter().enumerate().map(one).collect::<Vec<_>>().join(", ")
    }
}

impl Followed<'_> {
    fn look(&mut self, game: &Game, step: u64) {
        let version = self.read.version(game);
        if version == std::mem::replace(&mut self.version, version) {
            return;
        }
        let values = self.read.values(game);
        if values != self.values {
            (self.values, self.since) = (values, step);
        }
    }

    /// The value, or the first three of a read that several things or scripts have.
    fn now(&self) -> Value {
        let plain = |value: &Value| match value {
            Value::Array(_) | Value::Object(_) => json!("a table"),
            plain => short(plain.clone()),
        };
        match self.values.as_slice() {
            [] => Value::Null,
            [one] => plain(one),
            many => many.iter().take(3).map(plain).collect(),
        }
    }
}

/// `error`, of what the project file at `path` says on `line`, with its place. What was wrong
/// with a command's parameter is wrong with a value of the file.
fn placed(path: &Path, line: usize, error: RemoteError) -> RemoteError {
    let (code, problem) = match error {
        RemoteError::BadParams { problem, .. } => ("E0408", problem),
        error => {
            let said = error.to_string();
            let problem = said.split_once(": ").map_or(said.as_str(), |(_, problem)| problem).to_owned();
            (error.code(), problem)
        }
    };
    RemoteError::Playtest { code, path: path.to_owned(), line: Some(line), problem }
}
