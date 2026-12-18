//! `game.playtest`: one report of what a play of the game finds wrong, over what the
//! engine answers apart already. An agent no longer has to know to ask each.
//!
//! The game is loaded aside from its files (`Session::aside`), so the game served is not
//! touched, and played on its recording to its end. On the way it notes each step that
//! failed (a script's error, with its file and line), each goal given reached (`goal.rs`,
//! as `game.step {until}` looks), and what the run sounds like (the tape `frost run --wav`
//! writes, `W0438` when it goes over full scale). A goal the recording does not reach is
//! searched for by `game.try` from step 0 of another game loaded aside, one try a
//! candidate: nothing held, then each action held at 1 and each axis at -1, each for
//! `budget` steps. The actions are read against the project's bindings (`input.keys`,
//! the pointer and the finger slots). Nothing new is measured: every item is an answer of
//! an existing command, gathered.
//!
//! Not in the report: things that left the frame and never came back. Nothing the engine
//! answers follows a thing against the frame over a run, and the report adds no such
//! mechanism of its own.

use serde_json::{json, Map, Value};

use crate::catalogue::{find, Args};
use crate::commands::MAX_STEPS;
use crate::error::RemoteError;
use crate::goal::Goal;
use crate::next::{ask, step as outside};
use crate::session::Session;

/// The most distinct failures the report lists; more are counted.
const MOST_FAILURES: usize = 8;
/// The most tries a goal's search makes.
const MOST_TRIES: usize = 32;

fn bad(problem: String) -> RemoteError {
    RemoteError::BadParams { command: "game.playtest".to_owned(), problem }
}

/// What a play on the recording found: the failures, each goal's first step met.
struct Played {
    steps: u64,
    checksum: u64,
    failures: Vec<Value>,
    failed: u64,
    met: Vec<Option<u64>>,
    at_end: Vec<Option<Value>>,
    /// Each action's first step the recording held it at another value than rest.
    held: Vec<Option<u64>>,
    items: Vec<Value>,
}

pub(crate) fn game_playtest(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let goals: Vec<Value> = args.get("goals").and_then(Value::as_array).cloned().unwrap_or_default();
    let budget = args.get("budget").and_then(Value::as_u64).unwrap_or(600);
    if budget == 0 || budget > MAX_STEPS {
        return Err(bad(format!("\"budget\" is {budget}, but must be from 1 to {MAX_STEPS} steps a try.")));
    }
    let end = match args.get("steps").and_then(Value::as_u64) {
        Some(steps) if steps > MAX_STEPS => {
            return Err(bad(format!("\"steps\" is {steps}, but must be at most {MAX_STEPS}.")))
        }
        Some(steps) => steps,
        None => session.recorded_steps(),
    };
    // A goal that names what the game has not is refused before anything is played.
    for goal in &goals {
        Goal::read(session, "game.playtest", goal)?;
    }
    let mut played = crate::keyframes::quietly(|| play(session, &goals, end))?;
    let mut items = std::mem::take(&mut played.items);
    items.extend(unreached_actions(session, &played));
    let mut found = Vec::new();
    for (at, goal) in goals.iter().enumerate() {
        let (answer, item) = match played.met[at] {
            Some(step) => (
                json!({"goal": goal, "reached": true, "step": step, "by": "recording", "inputs": null}),
                None,
            ),
            None => search(session, goal, budget, played.at_end[at].take().unwrap_or(Value::Null))?,
        };
        found.push(answer);
        items.extend(item);
    }
    Ok(json!({
        "step": session.steps(),
        "played": played.steps,
        "checksum": format!("{:016x}", played.checksum),
        "failed": played.failed,
        "items": items,
        "goals": found,
    }))
}

/// Plays a game loaded aside on its recording to `end`, noting what failed, each goal's
/// first step met and what the run sounds like.
fn play(session: &Session, goals: &[Value], end: u64) -> Result<Played, RemoteError> {
    let mut aside = session.aside(false)?;
    #[cfg(feature = "tape")]
    aside.tape_sound();
    let read: Vec<Goal> =
        goals.iter().map(|goal| Goal::read(&aside, "game.playtest", goal)).collect::<Result<_, _>>()?;
    let mut played = Played {
        steps: 0,
        checksum: 0,
        failures: Vec::new(),
        failed: 0,
        met: vec![None; goals.len()],
        at_end: vec![None; goals.len()],
        held: vec![None; aside.actions().len()],
        items: Vec::new(),
    };
    let folder = aside.path().parent().unwrap_or(std::path::Path::new("")).to_owned();
    while aside.steps() < end {
        let before = aside.steps();
        if let Err(error) = aside.step_recorded() {
            played.failed += 1;
            let (file, line) = (error.file_in(&folder), error.line());
            let message = error.to_string();
            let seen = played
                .failures
                .iter()
                .any(|known| known["file"] == json!(file) && known["line"] == json!(line));
            if !seen && played.failures.len() < MOST_FAILURES {
                played.failures.push(json!({"file": file, "line": line}));
                let step = aside.steps().max(before + 1);
                let at = file
                    .as_deref()
                    .map(|file| format!("{file}:{}", line.unwrap_or_default()))
                    .unwrap_or_default();
                played.items.push(json!({
                    "kind": "failed", "step": step, "code": error.code(), "file": file, "line": line, "message": message,
                    "said": format!("step {step} failed{}: {message}", if at.is_empty() { String::new() } else { format!(" at {at}") }),
                    "next": ask("game_seek", json!({"step": step - 1}), "the last good world before it failed; game_step 1 from there fails again with the error's data"),
                }));
            }
            if aside.steps() == before {
                break;
            }
        }
        let step = aside.steps();
        for (at, goal) in read.iter().enumerate() {
            if played.met[at].is_none() && goal.met(&aside) {
                played.met[at] = Some(step);
            }
        }
        for (at, value) in aside.game.played.values().iter().take(played.held.len()).enumerate() {
            if *value != 0.0 && played.held[at].is_none() {
                played.held[at] = Some(step);
            }
        }
    }
    for (at, goal) in read.iter().enumerate() {
        played.at_end[at] = goal.now(&aside);
    }
    played.steps = aside.steps();
    played.checksum = aside.checksum();
    played.items.extend(sound(&aside, played.steps));
    Ok(played)
}

/// What the run sounds like: over full scale (`W0438`), or nothing heard of a game that
/// has sounds.
#[cfg(feature = "tape")]
fn sound(aside: &Session, end: u64) -> Option<Value> {
    if let (Some((moments, step)), Some(warning)) = (aside.taped_clipped(), aside.taped_too_loud()) {
        return Some(json!({
            "kind": "sound", "what": "over", "step": step, "moments": moments, "peak": aside.taped_peak(),
            "said": warning,
            "next": ask("audio_requests", json!({}), "the sounds asked for, with their steps and volumes: which play at once there"),
        }));
    }
    let silent = !aside.sounds().is_empty() && aside.taped_peak().is_some_and(|peak| peak == 0.0);
    silent.then(|| json!({
        "kind": "sound", "what": "silent", "step": end, "moments": 0, "peak": 0.0,
        "said": format!("the game has {} sounds and the {end} steps played make no sound at all", aside.sounds().len()),
        "next": ask("audio_requests", json!({}), "the sounds the game asked for: none, or asked at volume 0"),
    }))
}

#[cfg(not(feature = "tape"))]
fn sound(_: &Session, _: u64) -> Option<Value> {
    None
}

/// The actions no key, button, stick, pointer or finger slot reaches: a person can never
/// give them, whatever the recording holds.
fn unreached_actions(session: &Session, played: &Played) -> Vec<Value> {
    let pointer = session.pointer();
    let reached = |action: &str| {
        session.keys().iter().any(|bound| bound.action == action)
            || pointer.is_some_and(|pointer| pointer.x == action || pointer.y == action)
            || session.fingers().iter().any(|slot| {
                [&slot.x, &slot.y, &slot.press].into_iter().any(|named| named.as_deref() == Some(action))
            })
    };
    let actions = session.actions();
    actions
        .iter()
        .enumerate()
        .filter(|(_, action)| !reached(action))
        .map(|(at, action)| {
            let held = played.held.get(at).copied().flatten();
            let recorded = match held {
                Some(step) => format!("; the recording holds it from step {step}, which no person can"),
                None => String::new(),
            };
            json!({
                "kind": "action", "step": held, "action": action, "recorded": held.is_some(),
                "said": format!("no input reaches {action}: no key, button, stick, pointer or finger slot is bound to it{recorded}"),
                "next": outside(format!("bind {action} under [input.keys] in the project file (input_keys lists the names), or take it out of [input] actions")),
            })
        })
        .collect()
}

/// Searches for a goal the recording did not reach: `game.try` from step 0 of a game
/// loaded aside, with nothing held and then each action held, each for `budget` steps.
fn search(
    session: &Session,
    goal: &Value,
    budget: u64,
    at_end: Value,
) -> Result<(Value, Option<Value>), RemoteError> {
    let mut aside = session.aside(false)?;
    let start = find("game.snapshot").expect("declared").within(&mut aside, &Map::new())?["id"].clone();
    let held = |action: &str, value: i32| {
        let mut stretch = Map::new();
        stretch.insert("steps".to_owned(), json!(budget));
        stretch.insert(action.to_owned(), json!(value));
        Value::Object(stretch)
    };
    let mut tries = vec![json!({"steps": budget})];
    for action in session.actions() {
        tries.push(held(action, 1));
        if session.keys().iter().any(|bound| bound.action == *action && bound.negative.is_some()) {
            tries.push(held(action, -1));
        }
    }
    tries.truncate(MOST_TRIES);
    let tried = tries.len();
    for inputs in tries {
        let params = json!({"from": start, "inputs": [inputs.clone()], "until": goal});
        let Value::Object(params) = params else { continue };
        let answer =
            crate::keyframes::quietly(|| find("game.try").expect("declared").within(&mut aside, &params));
        if let Ok(answer) = answer {
            if answer["reached"] == json!(true) {
                let found = json!({"goal": goal, "reached": true, "step": answer["step"], "by": "search", "inputs": [inputs]});
                return Ok((found, None));
            }
        }
    }
    let found = json!({"goal": goal, "reached": false, "step": null, "by": null, "inputs": null});
    let item = json!({
        "kind": "goal", "step": budget, "goal": goal, "tried": tried, "at_end": at_end,
        "said": format!("no try reached {goal}: the recording, nothing held, and each action held alone for {budget} steps ({tried} tries); at the recording's end it stood at {at_end}"),
        "next": ask("game_try", json!({"inputs": [{"steps": budget}], "until": goal}), "a try of your own toward it: fill inputs with the stretches that lead there"),
    });
    Ok((found, Some(item)))
}
