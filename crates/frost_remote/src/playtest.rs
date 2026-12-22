//! `game.playtest`: whether the game can still be won, in one ask.
//!
//! The project's `[playtest]` says what winning, losing and getting on are, and names a
//! pilot: a script that plays the game from beside it (`frost_script`'s `host/pilot.rs`).
//! The game is loaded aside from its files (`Session::aside`), so the game served is not
//! touched, and played from its start (`playtest/play.rs`) until the table says how it ended
//! (`playtest/verdict.rs`). The answer says that in a sentence, with the step, what changed
//! last (`playtest/changed.rs`) and a picture, and names a recording of what the pilot held:
//! any `frost` plays it again with no pilot, to the same checksum. With no pilot named the
//! project's recording plays, and the answer says so.
//!
//! On the way the play notes what else is wrong (`playtest/found.rs`): each step that failed,
//! what the run sounds like, actions no input reaches, and goals given that nothing reaches.
//! A project with no `[playtest]` gets that much of a play of its recording, and is told what
//! to write.
//!
//! The answer is text of at most [`MOST_BYTES`]; the picture is beside it.

use std::fmt;
use std::fs;
use std::path::Path;

use frost_core::Value as FieldValue;
use frost_platform::slashed;
use serde_json::{json, Value};

use self::play::{Played, Player};
use self::verdict::{Outcome, Rules};
use crate::catalogue::Args;
use crate::commands::{field_value, MAX_STEPS};
use crate::error::RemoteError;
use crate::game::{Game, Source};
use crate::goal::{named, Goal};
use crate::next::{ask, step as outside};
use crate::project::playtest::Playtest;
use crate::session::Session;

mod changed;
mod found;
mod play;
mod verdict;

/// The most bytes of the answer's text: what an agent reads without weighing whether to.
pub(crate) const MOST_BYTES: usize = 4_096;

/// The most goals of one ask: each is a row of the answer, and may be a search.
const MOST_GOALS: usize = 8;

/// The largest side of the still, in pixels.
const STILL: u32 = 480;

/// Who played, as a sentence names it.
enum By {
    Pilot(String),
    Recording,
    /// No one: the game has no recording and the project no `[playtest]`.
    Rest,
}

impl fmt::Display for By {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            By::Pilot(name) => name,
            By::Recording => "the project's recording",
            By::Rest => "the game at rest",
        })
    }
}

fn bad(problem: String) -> RemoteError {
    RemoteError::BadParams { command: "game.playtest".to_owned(), problem }
}

/// `text`, cut where it takes more than `most` bytes of an answer.
fn clipped(text: &str, most: usize) -> String {
    let mut bytes = 0;
    let over = text.char_indices().find(|(_, char)| {
        bytes += json!(char).to_string().len() - 2;
        bytes > most
    });
    match over {
        Some((at, _)) => format!("{}...", &text[..at]),
        None => text.to_owned(),
    }
}

/// A value of the game's as a row of the answer has it: a long text cut, and a fraction as
/// the shortest number that is the same to seven digits.
fn short(value: Value) -> Value {
    let less = match &value {
        Value::String(text) => json!(clipped(text, 60)),
        Value::Number(number) if number.is_f64() => {
            field_value(&FieldValue::F32(number.as_f64().unwrap_or_default() as f32))
        }
        _ => Value::Null,
    };
    // Null too for a number too large to be cut so.
    if less.is_null() {
        value
    } else {
        less
    }
}

/// Holds the `[playtest]` of the project file at `path` to its loaded game: all that can be
/// known without playing, for `frost check`.
pub(crate) fn checked(path: &Path, game: &Game, source: &Source) -> Result<(), RemoteError> {
    let table = game.read_as.as_ref().and_then(|project| project.playtest.as_ref());
    let Some(table) = table else { return Ok(()) };
    Rules::read(path, table, game)?;
    Player::of(path, Some(table), game, source).map(drop)
}

/// `game.playtest`.
pub(crate) fn game_playtest(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let goals: Vec<Value> = args.get("goals").and_then(Value::as_array).cloned().unwrap_or_default();
    if goals.len() > MOST_GOALS {
        return Err(bad(format!(
            "\"goals\" has {} goals, and takes at most {MOST_GOALS} an ask.",
            goals.len()
        )));
    }
    let budget = args.get("budget").and_then(Value::as_u64).unwrap_or(600);
    if budget == 0 || budget > MAX_STEPS {
        return Err(bad(format!("\"budget\" is {budget}, but must be from 1 to {MAX_STEPS} steps a try.")));
    }
    let steps = args.get("steps").and_then(Value::as_u64);
    if let Some(steps) = steps.filter(|steps| *steps > MAX_STEPS) {
        return Err(bad(format!("\"steps\" is {steps}, but must be at most {MAX_STEPS}.")));
    }
    // Whatever names what the game has not is refused before anything is played.
    let path = session.path().to_owned();
    let mut aside = session.aside(false)?;
    let table = aside.game.read_as.as_ref().and_then(|project| project.playtest.clone());
    let mut player = Player::of(&path, table.as_ref(), &aside.game, session.source())?;
    let by = match player.name() {
        Some(name) => By::Pilot(name.to_owned()),
        None if aside.has_recording() => By::Recording,
        None => By::Rest,
    };
    let mut end = table.as_ref().map_or(MAX_STEPS, |table| table.steps);
    if !matches!(by, By::Pilot(_)) {
        aside.own_recording()?;
        end = end.min(aside.recorded_steps().max(aside.replay().map_or(0, |replay| replay.steps)));
    }
    let mut rules = table.as_ref().map(|table| Rules::read(&path, table, &aside.game)).transpose()?;
    let read = goals.iter().map(|goal| Goal::read(&aside.game, ("game.playtest", "goals"), goal));
    let read: Vec<Goal> = read.collect::<Result<_, _>>()?;
    let end = steps.unwrap_or(end);
    let mut played =
        crate::keyframes::quietly(|| play::play(&mut aside, &mut player, rules.as_mut(), &read, end))?;

    let outcome = played.end.as_ref().map(|(outcome, _)| *outcome);
    let kept = Kept::of(session, &mut aside, outcome, played.steps);
    let mut items = found::failures(&played, &by, &kept, session.folder());
    items.extend(found::sound(&aside, &played, &by, &kept));
    items.extend(found::unreached_actions(&aside, &played, &by));
    let mut rows = Vec::new();
    for (at, goal) in goals.iter().enumerate() {
        let by_whom = if matches!(by, By::Pilot(_)) { "pilot" } else { "recording" };
        let (row, item) = match played.met[at] {
            Some(step) => {
                (json!({"goal": goal, "reached": true, "step": step, "by": by_whom, "inputs": null}), None)
            }
            None => {
                found::search(session, goal, budget, &by, played.at_end[at].take().unwrap_or(Value::Null))?
            }
        };
        rows.push(row);
        items.extend(item);
    }
    let asked = Asked { table: table.as_ref(), rules: rules.as_ref(), by: &by, kept: &kept, aside: &aside };
    let mut answer = json!({
        "outcome": outcome.map(Outcome::name),
        "step": played.steps,
        "line": asked.line(&played, &items),
        "played_by": match &by {
            By::Pilot(name) => json!(name),
            By::Recording => json!("recording"),
            By::Rest => Value::Null,
        },
        "progress": rules.as_ref().map_or_else(Vec::new, Rules::progress),
        "changed": played.changed,
        "recording": kept.recording,
        // A step that failed left its world part way.
        "checksum": (outcome != Some(Outcome::Failed)).then(|| format!("{:016x}", aside.checksum())),
        "still": kept.still,
        "printed": played.printed,
        "failed": played.failed,
        "items": items,
        "goals": rows,
        "next": asked.next(&played),
    });
    bound(&mut answer);
    answer["png"] = json!(kept.png);
    Ok(answer)
}

/// Drops rows until the answer is at most [`MOST_BYTES`], each from the list that is the
/// longest then, and says how many. What changed and what was printed lose their oldest.
/// The first item, which the line points at, is never dropped: its words are cut short.
fn bound(answer: &mut Value) {
    const LISTS: [&str; 6] = ["items", "goals", "next", "progress", "changed", "printed"];
    const SAID: usize = 80;
    const WORDS: usize = 1200;
    let mut left_out = 0;
    let over = answer.to_string().len() + SAID > MOST_BYTES;
    if let Some(words) = answer["items"][0]["said"].as_str().filter(|_| over).map(str::to_owned) {
        // Counted as the answer writes them: a quote or a line's end is two bytes of it.
        let mut held = 0;
        let fits = |c: &char| {
            held += json!(c.to_string()).to_string().len() - 2;
            held <= WORDS
        };
        let short: String = words.chars().take_while(fits).collect();
        if short.len() < words.len() {
            answer["items"][0]["said"] = json!(format!("{short}... (cut short)"));
        }
    }
    while answer.to_string().len() + SAID > MOST_BYTES {
        let least = |list: &str| usize::from(list == "items");
        let more = |list: &&str| answer[*list].as_array().is_some_and(|rows| rows.len() > least(list));
        let longest = LISTS.into_iter().filter(more).max_by_key(|list| answer[*list].to_string().len());
        let Some((list, rows)) = longest.and_then(|list| Some((list, answer[list].as_array_mut()?))) else {
            break;
        };
        let last = rows.len() - 1;
        rows.remove(if matches!(list, "changed" | "printed") { 0 } else { last });
        left_out += 1;
    }
    if left_out > 0 {
        let line = answer["line"].as_str().unwrap_or_default();
        answer["line"] = json!(format!("{line} {left_out} more rows than fit in this answer are left out."));
    }
}

/// What is kept of a play beside the project file, in `.frost/playtest/`: its input as a
/// recording with the run it comes to, and a picture of the world it ended in. Nothing is
/// kept for a project with no `[playtest]`, and no file for a game that is not on disk.
#[derive(Default)]
struct Kept {
    /// The project file, and the recording and the picture: each as a path from where the
    /// engine was given the project file.
    game: String,
    recording: Option<String>,
    still: Option<String>,
    /// The picture itself.
    png: Option<String>,
    /// ` --set NAME=VALUE` for each number of `[tuning]` that was not the project's.
    set: String,
    /// What could not be kept, in sentences.
    lacks: Vec<String>,
}

impl Kept {
    fn of(session: &mut Session, aside: &mut Session, outcome: Option<Outcome>, steps: u64) -> Self {
        let mut kept = Kept { game: slashed(session.path()), ..Default::default() };
        let Some(outcome) = outcome.filter(|_| steps > 0) else { return kept };
        for (name, value) in session.game.tuning.set_values() {
            kept.set += &format!(" --set {}", quoted(&format!("{name}={value}")));
        }
        let picture = session.lending(aside, |aside| aside.capture_within(STILL, STILL));
        let picture = picture.map_err(|error| kept.lacks.push(format!("There is no still: {error}"))).ok();
        kept.png = picture.as_ref().map(|frame| crate::commands::base64(&frame.png));
        if !matches!(session.source(), Source::Disk(..)) {
            return kept;
        }
        let name = session.path().file_stem().unwrap_or_default().to_string_lossy();
        let folder = session.folder().join(".frost/playtest");
        let mut write = |ending: &str, bytes: &[u8]| {
            let file = folder.join(format!("{name}.{ending}"));
            // Whole, whoever reads it or plays the same game meanwhile.
            let made = frost_platform::beside(&file);
            let written = fs::create_dir_all(&folder)
                .and_then(|()| fs::write(&made, bytes))
                .and_then(|()| fs::rename(&made, &file));
            if written.is_err() {
                let _ = fs::remove_file(&made);
            }
            let failed =
                |error| kept.lacks.push(format!("{} could not be written ({error}).", slashed(&file)));
            written.map_err(failed).ok().map(|()| slashed(&file))
        };
        let mut text =
            format!("# How game.playtest last played this game: {} at step {steps}.\n", outcome.name());
        if outcome != Outcome::Failed {
            text += &format!("replay = {{ steps = {steps}, checksum = \"{:016x}\" }}\n", aside.checksum());
        }
        kept.recording = write("toml", (text + &aside.recording()).as_bytes());
        kept.still = picture.and_then(|frame| write("png", &frame.png));
        kept
    }

    /// The command that plays the recording again to step `steps`, with no pilot; none when
    /// nothing was written.
    fn again(&self, steps: u64, options: &str) -> Option<String> {
        let (file, game) = (quoted(self.recording.as_deref()?), quoted(&self.game));
        Some(format!("frost run --headless --steps {steps} --input {file}{} {options} {game}", self.set))
    }
}

/// `text` as one word of a command line.
fn quoted(text: &str) -> String {
    match text.chars().all(|c| c.is_ascii_alphanumeric() || "/._-=".contains(c)) {
        true => text.to_owned(),
        false => format!("'{}'", text.replace('\'', "'\\''")),
    }
}

/// What the answer's words are made of.
struct Asked<'a> {
    table: Option<&'a Playtest>,
    rules: Option<&'a Rules<'a>>,
    by: &'a By,
    kept: &'a Kept,
    /// The game as the play left it.
    aside: &'a Session,
}

impl Asked<'_> {
    /// The play in sentences: how it ended and why, who played, and whatever else has to be
    /// known to believe it.
    fn line(&self, played: &Played, items: &[Value]) -> String {
        let steps = played.steps;
        let Some((outcome, why)) = &played.end else {
            let played = match self.by {
                By::Recording => format!("The project's recording was played to step {steps}."),
                _ if steps > 0 => format!("{steps} steps were played with nothing held."),
                _ => "Nothing was played: the game has no recording.".to_owned(),
            };
            return format!("{played} The project file has no `[playtest]`, so nothing says whether the game can be won: `next` has what to write.");
        };
        let mut said = vec![match outcome {
            Outcome::Failed => {
                let error = played.failures.first().map(|(_, error)| error);
                let file = error.and_then(|error| error.file_in(self.aside.folder()));
                let at = file.map(|file| match error.and_then(RemoteError::line) {
                    Some(line) => format!(" at {file}:{line}"),
                    None => format!(" at {file}"),
                });
                let code = error.map_or("", RemoteError::code);
                format!(
                    "failed at step {steps}{} ({code}), which `items` has in full.",
                    at.unwrap_or_default()
                )
            }
            Outcome::OutOfSteps => format!("out of steps at step {steps}: {why}."),
            outcome => format!("{} at step {steps}: {why}.", outcome.name()),
        }];
        let standing = self.rules.map(Rules::standing).filter(|said| !said.is_empty());
        if let (Some(standing), false) = (standing, *outcome == Outcome::Won) {
            said.push(format!("{standing}."));
        }
        match self.by {
            By::Pilot(name) => {
                said.push(format!("{name} played it."));
                said.extend(self.idle(*outcome, played));
            }
            _ => {
                said.push("The project's recording played it.".to_owned());
                if *outcome != Outcome::Won {
                    said.push("A recording goes on as it was made whatever the game does, so this does not say the game cannot be won: a pilot (`pilot` in `[playtest]`) does.".to_owned());
                }
            }
        }
        let unreached: Vec<&str> = items
            .iter()
            .filter(|item| item["kind"] == "action" && item["recorded"] == true)
            .filter_map(|item| item["action"].as_str())
            .collect();
        if !unreached.is_empty() {
            said.push(format!(
                "It held {}, which no input a person has reaches, so a person cannot play it so.",
                unreached.join(", ")
            ));
        }
        if !self.kept.set.is_empty() {
            said.push(format!("The numbers set here were in the play and are not in its recording: give frost run{} to play it again.", self.kept.set));
        }
        said.extend(self.kept.lacks.iter().cloned());
        clipped(&said.join(" "), 1_200)
    }

    /// What to know of a pilot that held nothing in the whole play, or in more than half of
    /// the time that the game stood still.
    fn idle(&self, outcome: Outcome, played: &Played) -> Option<String> {
        let stood = played.steps - self.rules.map_or(0, Rules::since);
        let since = match played.held_last {
            0 if outcome == Outcome::Won => {
                return Some("It held no input at all: the game is won with no one playing it.".to_owned())
            }
            0 => "at all".to_owned(),
            step if outcome == Outcome::Stuck && (played.steps - step) * 2 > stood => {
                format!("since step {step}")
            }
            _ => return None,
        };
        Some(format!(
            "It held no input {since}: look at the pilot first, since the game may be as good as it was."
        ))
    }

    /// The asks to make next, at most three.
    fn next(&self, played: &Played) -> Vec<Value> {
        let steps = played.steps;
        let Some((outcome, _)) = &played.end else {
            return vec![
                outside("say in the project file what winning is and who plays, then ask again: `[playtest]` with `win = { field = \"Game.mode\", value = \"win\" }`, `lose`, `progress = [{ field = \"Game.score\" }]` and `pilot = \"pilot.luau\"`".to_owned()),
                ask("reference_read", json!({"name": "playtest"}), "the table, and a pilot to start from"),
            ];
        };
        let mut next = Vec::new();
        match outcome {
            Outcome::Won => {}
            Outcome::Failed => next.push(outside("mend what `items` names, then ask again".to_owned())),
            Outcome::OutOfSteps => {
                let over = !matches!(self.by, By::Pilot(_)) && steps >= self.aside.recorded_steps();
                let more = match self.table.is_some_and(|table| table.progress.is_empty()) {
                    _ if over => "the recording is over there: name a `pilot` in `[playtest]`, which plays the game as it is now",
                    true => "name what getting on is as `progress` in `[playtest]`, so that a game that stands still is said to be stuck, and at which step",
                    false => "the game still got on: give the play more `steps`, or a pilot that plays faster",
                };
                next.push(outside(more.to_owned()));
            }
            Outcome::Lost | Outcome::Stuck => {
                if *outcome == Outcome::Stuck {
                    let state = self.kept.again(steps, "--state");
                    next.extend(
                        state.map(|again| outside(format!("`{again}` prints what the scripts keep there"))),
                    );
                } else if let Some((what, blame)) = self.blame(played) {
                    next.push(outside(format!("`{blame}` says which line wrote {what} last")));
                }
                let options = format!(
                    "--frames {} --from {} --every 30",
                    quoted(&format!("{}-frames", outcome.name())),
                    steps.saturating_sub(120).max(1)
                );
                if let Some(again) = self.kept.again(steps, &options) {
                    next.push(outside(format!("`{again}` draws the last two seconds")));
                }
            }
        }
        next
    }

    /// The command that says who wrote the last thing that changed besides what the game is
    /// won and lost by, and what that thing is.
    fn blame(&self, played: &Played) -> Option<(String, String)> {
        // `frost blame` takes no `--set`.
        let file = quoted(self.kept.recording.as_deref().filter(|_| self.kept.set.is_empty())?);
        let table = self.table?;
        let ends = [Some(&table.win), table.lose.as_ref()]
            .into_iter()
            .flatten()
            .map(|written| named(&written.value));
        let ends: Vec<String> = ends.collect();
        let whats = played.changed.iter().rev().filter_map(|row| row["what"].as_str());
        let (what, whole) = whats
            .filter(|what| !ends.iter().any(|end| end == what))
            .find_map(|what| Some((what, self.whole(what)?)))?;
        let command = format!(
            "frost blame {} --input {file} --step {} {}",
            quoted(&self.kept.game),
            played.steps,
            quoted(&whole)
        );
        Some((what.to_owned(), command))
    }

    /// `game.Game.hp` for `Game.hp`, `boss.Foe.hp` for `boss's Foe.hp`: as `frost blame` takes
    /// a field. `None` for a key of a script's `state`, and for a thing that is gone.
    fn whole(&self, what: &str) -> Option<String> {
        let world = &self.aside.game.world;
        let (thing, field) = match what.split_once("'s ") {
            Some((thing, field)) => (Some(world.named(thing)?), field),
            None => (None, what),
        };
        let has = [world.component(field.split_once('.')?.0)?];
        let thing = thing.or_else(|| world.query(&has).next())?;
        let name = world.name_of(thing).map_or_else(|| crate::commands::id(thing), str::to_owned);
        Some(format!("{name}.{field}"))
    }
}
