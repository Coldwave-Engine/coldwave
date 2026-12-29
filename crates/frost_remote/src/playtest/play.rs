//! One play of a game from its start: who holds the inputs, and what is noted on the way.
//!
//! The player is the project's pilot, asked before each step what it holds, or the project's
//! recording. The play ends at the step that wins or loses the game or finds it stuck
//! (`verdict.rs`), at one that fails, or at its last. In a project with no `[playtest]`
//! nothing but its last step ends it, and a failed step is noted and played past.

use std::path::Path;

#[cfg(feature = "luau")]
use serde_json::json;
use serde_json::Value;

use super::changed::Changes;
use super::verdict::{Outcome, Rules};
use crate::error::RemoteError;
use crate::game::{Game, Source};
use crate::goal::Goal;
use crate::project::playtest::Playtest;
use crate::session::Session;

/// The most places that failed noted; more are counted.
const MOST_FAILURES: usize = 8;

/// Who holds the inputs.
pub(crate) enum Player {
    /// The project's recording: past its end, and in a game with none, nothing is held.
    Recording,
    /// The pilot, its file as the project names it, and the last lines it printed.
    #[cfg(feature = "luau")]
    Pilot { name: String, pilot: Box<frost_script::Pilot>, printed: Vec<Value> },
}

/// What a play found.
#[derive(Default)]
pub(super) struct Played {
    /// How it ended by the project's `[playtest]`, and why in words; `None` with no table.
    pub(super) end: Option<(Outcome, String)>,
    pub(super) steps: u64,
    /// The first failure at each place, with its step.
    pub(super) failures: Vec<(u64, RemoteError)>,
    /// How many steps failed.
    pub(super) failed: u64,
    /// The first step that met each goal, and what each stood at when the play ended.
    pub(super) met: Vec<Option<u64>>,
    pub(super) at_end: Vec<Option<Value>>,
    /// The first step that held each action, and the last that held any (0 for none).
    pub(super) held: Vec<Option<u64>>,
    pub(super) held_last: u64,
    pub(super) changed: Vec<Value>,
    /// The last lines the pilot printed.
    pub(super) printed: Vec<Value>,
}

impl Player {
    /// The one the `[playtest]` of the project file at `path` names, ready to play `game`,
    /// whose files are in `source`. Refuses a pilot that cannot play, and a table that names
    /// none for a game with no recording (`E0614`).
    pub(crate) fn of(
        path: &Path,
        table: Option<&Playtest>,
        game: &Game,
        source: &Source,
    ) -> Result<Self, RemoteError> {
        let Some(table) = table else { return Ok(Player::Recording) };
        let refused = |line: usize, problem: String| RemoteError::Playtest {
            code: "E0614",
            path: path.to_owned(),
            line: Some(line),
            problem,
        };
        let Some((name, line)) = &table.pilot else {
            return match game.has_recording() {
                true => Ok(Player::Recording),
                false => Err(refused(table.line, "the table says what winning is and no one plays: the project names no pilot and has no recording. Write a script that plays the game and name it, `pilot = \"pilot.luau\"`. See `frost reference playtest`.".to_owned())),
            };
        };
        #[cfg(feature = "luau")]
        return Self::pilot(path, name, game, source).map_err(|error| match error {
            Unfit::File(why) => refused(*line, format!("the pilot \"{name}\" cannot be read: {why}. `pilot` names a Luau script by its path from this file's folder.")),
            Unfit::Mistake(error) => error,
        });
        #[cfg(not(feature = "luau"))]
        {
            let _ = source;
            let built = "is a Luau script, and this engine was built without Luau.";
            Err(refused(*line, format!("the pilot \"{name}\" {built}")))
        }
    }

    /// The pilot in the file `name`, beside the project file at `path`.
    #[cfg(feature = "luau")]
    fn pilot(path: &Path, name: &str, game: &Game, source: &Source) -> Result<Self, Unfit> {
        let file = path.parent().unwrap_or(Path::new("")).join(name);
        // Not noted as read: a pilot is no file of the game's.
        let text = source.raw(&file).map_err(|error| match error {
            RemoteError::Read { reason, .. } => Unfit::File(reason),
            error => Unfit::File(error.to_string()),
        })?;
        let text = std::str::from_utf8(&text).map_err(|_| Unfit::File("it is not text".to_owned()))?;
        let free = crate::project::unbounded(game.map.names(), &game.keys);
        let free = game.map.names().iter().zip(free).filter(|(_, free)| *free);
        let free = free.map(|(action, _)| action.clone()).collect();
        let rest = frost_core::InputFrame::new(game.players, &game.map);
        let scripts = game.script_names.clone();
        let pilot = frost_script::Pilot::beside(game.scripts.host(), rest, scripts, free, name, text)
            .map_err(|error| Unfit::Mistake(mistaken(path, &error, "")))?;
        if !pilot.steps() {
            return Err(Unfit::Mistake(RemoteError::Playtest {
                code: "E0614",
                path: file,
                line: None,
                problem: "the pilot defines no `step`, so it never holds an input. Write `function step(dt) ... end` at its top level: it is called before each step of the game, and what it holds with `input.hold` is that step's input. See `frost reference playtest`.".to_owned(),
            }));
        }
        Ok(Player::Pilot { name: name.to_owned(), pilot: Box::new(pilot), printed: Vec::new() })
    }

    /// The pilot's file, for a play that one plays.
    pub(super) fn name(&self) -> Option<&str> {
        match self {
            Player::Recording => None,
            #[cfg(feature = "luau")]
            Player::Pilot { name, .. } => Some(name),
        }
    }

    /// The last lines the pilot printed.
    fn printed(&mut self) -> Vec<Value> {
        match self {
            Player::Recording => Vec::new(),
            #[cfg(feature = "luau")]
            Player::Pilot { printed, .. } => std::mem::take(printed),
        }
    }

    /// Plays one step. The outer error is the pilot's own mistake, which says nothing of the
    /// game; the inner one is the step's.
    fn step(&mut self, aside: &mut Session) -> Result<Result<(), RemoteError>, RemoteError> {
        match self {
            Player::Recording => Ok(aside.step_recorded()),
            #[cfg(feature = "luau")]
            Player::Pilot { name, pilot, printed } => {
                let game = &mut aside.game;
                let (step, dt) = (game.time.steps() + 1, game.time.step_seconds());
                let held = pilot.step(&mut game.world, &game.map, &game.scene_now, dt);
                for line in pilot.take_prints() {
                    let of = line.file.filter(|file| file != name);
                    printed.push(json!({"step": step, "file": of.as_ref().unwrap_or(name), "line": line.line, "text": super::clipped(&line.text, 120)}));
                }
                printed.drain(..printed.len().saturating_sub(frost_script::Pilot::PRINTED));
                game.input = held.map_err(|error| {
                    let last =
                        printed.last().map(|last| format!("; the last it printed is {}", last["text"]));
                    mistaken(
                        &aside.path,
                        &error,
                        &format!(" (before step {step}{})", last.unwrap_or_default()),
                    )
                })?;
                Ok(aside.step())
            }
        }
    }
}

/// Why a pilot cannot play: its file, or what is in it.
#[cfg(feature = "luau")]
enum Unfit {
    File(String),
    Mistake(RemoteError),
}

/// The pilot's own error, at its line and as what it is: not the game's.
#[cfg(feature = "luau")]
fn mistaken(path: &Path, error: &frost_script::ScriptError, at: &str) -> RemoteError {
    let said = error.to_string();
    let said = said.split_once(": ").map_or(said.as_str(), |(_, said)| said).trim_end_matches('.');
    RemoteError::Playtest {
        code: "E0614",
        path: path.parent().unwrap_or(Path::new("")).join(error.file()),
        line: error.line(),
        problem: format!("{said}{at}. The mistake is the pilot's and not the game's, so nothing is known yet of whether the game can be won: mend the pilot and ask again."),
    }
}

/// Plays `aside` to `end`, or to where `rules` ends it.
pub(super) fn play(
    aside: &mut Session,
    player: &mut Player,
    mut rules: Option<&mut Rules>,
    goals: &[Goal],
    end: u64,
) -> Result<Played, RemoteError> {
    #[cfg(feature = "tape")]
    aside.tape_sound();
    let mut changes = Changes::of(&aside.game);
    let actions = aside.actions().len();
    let mut played = Played { met: vec![None; goals.len()], held: vec![None; actions], ..Default::default() };
    while aside.steps() < end {
        let before = aside.steps();
        let stepped = player.step(aside)?;
        let step = aside.steps().max(before + 1);
        #[cfg(feature = "tape")]
        aside.forget_tape();
        // As it was given, before the interface took the press on a button out of it.
        let given = aside.game.history.last().map_or(&[][..], |(_, values, ..)| values.as_slice());
        for (at, _) in given.iter().enumerate().filter(|(_, value)| **value != 0.0) {
            // Each player has every action, one player after another.
            played.held[at % actions].get_or_insert(step);
            played.held_last = step;
        }
        if let Err(error) = stepped {
            played.fail(step, error);
            if rules.is_some() {
                played.end = Some((Outcome::Failed, String::new()));
            }
            if rules.is_some() || aside.steps() == before {
                break;
            }
        }
        changes.look(&aside.game, step);
        for (goal, met) in goals.iter().zip(&mut played.met).filter(|(_, met)| met.is_none()) {
            *met = goal.met(&aside.game).map(|_| step);
        }
        played.end = rules.as_deref_mut().and_then(|rules| rules.after(&aside.game, step));
        if played.end.is_some() {
            break;
        }
    }
    if rules.is_some() && played.end.is_none() {
        played.end = Some((Outcome::OutOfSteps, "neither won nor lost".to_owned()));
    }
    played.at_end = goals.iter().map(|goal| goal.now(&aside.game)).collect();
    played.steps = aside.steps();
    played.changed = changes.last(&aside.game);
    played.printed = player.printed();
    Ok(played)
}

impl Played {
    /// Notes a step that failed, each place once.
    fn fail(&mut self, step: u64, error: RemoteError) {
        self.failed += 1;
        let place = |error: &RemoteError| (error.file().map(Path::to_owned), error.line());
        let known = self.failures.iter().any(|(_, known)| place(known) == place(&error));
        if !known && self.failures.len() < MOST_FAILURES {
            self.failures.push((step, error));
        }
    }
}
