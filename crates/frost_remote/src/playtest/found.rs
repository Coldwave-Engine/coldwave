//! What a play finds wrong besides how it ended: steps that failed, a run over full scale
//! or silent, actions no input reaches, and goals nothing reaches. Nothing new is measured:
//! every item is an answer of an existing command, gathered, with its step and the one ask
//! to make next.

use std::path::Path;

use serde_json::{json, Map, Value};

use super::play::Played;
use super::{By, Kept};
use crate::catalogue::find;
use crate::error::RemoteError;
use crate::next::{ask, step as outside};
use crate::session::Session;

/// The most tries a goal's search makes.
const MOST_TRIES: usize = 32;

/// The steps that failed, each place once.
pub(super) fn failures(played: &Played, by: &By, kept: &Kept, folder: &Path) -> Vec<Value> {
    let item = |(step, error): &(u64, RemoteError)| {
        let (file, line) = (error.file_in(folder), error.line());
        let at = file.as_deref().map(|file| format!(" at {file}:{}", line.unwrap_or_default()));
        let why = "the last good world before it failed; one more step fails again";
        let next = match (by, kept.again(step - 1, "--state")) {
            (By::Pilot(_), Some(again)) => outside(format!("`{again}` prints {why}")),
            (By::Pilot(_), None) => {
                outside(format!("mend{}, then ask again", at.as_deref().unwrap_or(" it")))
            }
            _ => ask("game_seek", json!({"step": step - 1}), why),
        };
        json!({
            "kind": "failed", "step": step, "code": error.code(), "file": file, "line": line,
            "said": format!("step {step} failed: {error}"), "next": next,
        })
    };
    played.failures.iter().map(item).collect()
}

/// What the run sounds like: over full scale (`W0438`), or nothing heard of a game that
/// has sounds.
#[cfg(feature = "tape")]
pub(super) fn sound(aside: &Session, played: &Played, by: &By, kept: &Kept) -> Option<Value> {
    let end = played.steps;
    let next = |why: &str| match (by, kept.again(end, "--sounds")) {
        (By::Pilot(_), Some(again)) => outside(format!("`{again}` prints {why}")),
        _ => ask("audio_requests", json!({}), why),
    };
    if let (Some((moments, step)), Some(warning)) = (aside.taped_clipped(), aside.taped_too_loud()) {
        return Some(json!({
            "kind": "sound", "what": "over", "step": step, "moments": moments, "peak": aside.taped_peak(),
            "said": warning,
            "next": next("the sounds asked for, with their steps and volumes: which play at once there"),
        }));
    }
    let silent = !aside.sounds().is_empty() && aside.taped_peak().is_some_and(|peak| peak == 0.0);
    silent.then(|| json!({
        "kind": "sound", "what": "silent", "step": end, "moments": 0, "peak": 0.0,
        "said": format!("the game has {} sounds and the {end} steps played make no sound at all", aside.sounds().len()),
        "next": next("the sounds the game asked for: none, or asked at volume 0"),
    }))
}

#[cfg(not(feature = "tape"))]
pub(super) fn sound(_: &Session, _: &Played, _: &By, _: &Kept) -> Option<Value> {
    None
}

/// The actions no key, button, stick, pointer or finger slot reaches: a person can never
/// give them, whatever the play held.
pub(super) fn unreached_actions(aside: &Session, played: &Played, by: &By) -> Vec<Value> {
    let pointer = aside.pointer();
    let reached = |action: &str| {
        aside.keys().iter().any(|bound| bound.action == action)
            || pointer.is_some_and(|pointer| pointer.x == action || pointer.y == action)
            || aside.fingers().iter().any(|slot| {
                [&slot.x, &slot.y, &slot.press].into_iter().any(|named| named.as_deref() == Some(action))
            })
    };
    let item = |(action, held): (&String, &Option<u64>)| {
        let recorded = held.map(|step| format!("; {by} holds it from step {step}, which no person can"));
        json!({
            "kind": "action", "step": held, "action": action, "recorded": held.is_some(),
            "said": format!("no input reaches {action}: no key, button, stick, pointer or finger slot is bound to it{}", recorded.unwrap_or_default()),
            "next": outside(format!("bind {action} under [input.keys] in the project file (input_keys lists the names), or take it out of [input] actions")),
        })
    };
    aside.actions().iter().zip(&played.held).filter(|(action, _)| !reached(action)).map(item).collect()
}

/// Searches for a goal the play did not reach: `game.try` from step 0 of a game loaded
/// aside, with nothing held and then each action held, each for `budget` steps. The goal's
/// row, and an item when no try reaches it.
pub(super) fn search(
    session: &Session,
    goal: &Value,
    budget: u64,
    by: &By,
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
        "said": format!("nothing reached {goal}: not {by}, nor nothing held, nor each action held alone for {budget} steps ({tried} tries); when the play ended it stood at {at_end}"),
        "next": ask("game_try", json!({"inputs": [{"steps": budget}], "until": goal}), "a try of your own toward it: fill inputs with the stretches that lead there"),
    });
    Ok((found, Some(item)))
}
