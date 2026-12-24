//! Where a step's input went: `blame.input`.
//!
//! A person presses a key and nothing happens; an agent asks why. Most of the answer is
//! kept already: every step's input as it was given (`Game::history`, with whether each
//! player's pointer was captured), the events each step sent (`events::Log`) and the
//! clock's rate. Two things are not, and are kept here, in a program with the protocol
//! only: the steps in which the interface took the pointer's press, with the node it was
//! on (`Interface::took`, the press it takes out of the scripts' input), and the keys
//! that went down bound to no action (`Play`'s `loose.rs`), which never reach the game.
//! Each is written once a press, not once a step, and only when a press is taken or a
//! loose key struck: a game nobody asks of pays a look at one `Option` a step.
//!
//! The record is part of the event log, so of its one line of time: loading the game
//! again starts it empty, putting a moment back starts it at that step, and a question
//! played aside keeps it as it was. It keeps the latest
//! [`MOST`] of each kind.

use std::collections::VecDeque;

use frost_core::{Entity, PlayerId};
use frost_platform::Key;
use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::commands::{event_value, id};
use crate::error::RemoteError;
use crate::session::Session;

/// The most runs of taken presses, and of loose keys, kept.
const MOST: usize = 4096;

/// What the game keeps nowhere else of where input went.
#[derive(Default)]
pub(crate) struct Went {
    /// Steps up to this one are not known: the record started again there, or forgot them.
    start: u64,
    /// Runs of steps in which the interface took a player's press of the pointer: the first
    /// and the last step, the player and the node the press was on (null when none was,
    /// under a modal one).
    taken: VecDeque<(u64, u64, (PlayerId, Option<Entity>))>,
    /// Keys that went down bound to no action, with the step that read the keys after.
    loose: VecDeque<(u64, Key)>,
}

impl Went {
    /// Takes what the interface said of the step that came to `step`.
    pub(crate) fn took(&mut self, step: u64, took: (PlayerId, Option<Entity>)) {
        match self.taken.back_mut() {
            Some((_, last, held)) if *last + 1 == step && *held == took => *last = step,
            _ => self.taken.push_back((step, step, took)),
        }
        if self.taken.len() > MOST {
            if let Some((_, last, _)) = self.taken.pop_front() {
                self.start = self.start.max(last);
            }
        }
    }

    /// A key that went down bound to no action, before the step that comes to `step`.
    pub(crate) fn loose(&mut self, step: u64, key: Key) {
        self.loose.push_back((step, key));
        if self.loose.len() > MOST {
            if let Some((gone, _)) = self.loose.pop_front() {
                self.start = self.start.max(gone);
            }
        }
    }

    /// Starts the record again, empty, in a game that stands at `step`.
    pub(crate) fn restart(&mut self, step: u64) {
        self.taken.clear();
        self.loose.clear();
        self.start = step;
    }

    /// Whether the interface held a player's press in the step that came to `step`, and on
    /// which node.
    fn taken_at(&self, step: u64, player: usize) -> Option<Option<Entity>> {
        let of = |held: PlayerId| usize::from(held.0) == player;
        let mut runs = self.taken.iter().rev();
        runs.find(|(first, last, held)| of(held.0) && (*first..=*last).contains(&step)).map(|run| run.2 .1)
    }
}

/// The input the step that came to `step` was given: every player's values, and which
/// players' pointers were captured. At rest for step 0 and any step the history lacks.
fn given(session: &Session, step: u64) -> (Vec<f32>, u16) {
    let history = &session.game.history;
    let total: u64 = history.iter().map(|run| run.0).sum();
    let mut at = session.steps().saturating_sub(total);
    for (steps, values, marks) in history.iter() {
        if step > at && step <= at + steps {
            return (values.clone(), marks.captured);
        }
        at += steps;
    }
    (vec![0.0; session.game.input.values().len()], 0)
}

/// A number as an answer gives it.
fn number(value: f32) -> Value {
    json!(f64::from(value))
}

/// One action of one player that changed, with where it went.
struct Changed<'a> {
    step: u64,
    player: usize,
    action: &'a str,
    was: f32,
    value: f32,
}

/// Where an action's change at a step that ran went.
fn ran(session: &Session, change: &Changed, captured: u16) -> Value {
    let Changed { step, player, action, was, value } = *change;
    let mut said =
        json!({"step": step, "player": player, "action": action, "was": number(was), "value": number(value)});
    let press = session.game.interface.press().filter(|press| Some(*press) == session.action(action));
    // A press goes to the interface where it took it; its letting go where it held it.
    let held = if value > 0.5 { step } else { step.saturating_sub(1) };
    let taken = press.and_then(|_| session.game.log.went.taken_at(held, player));
    if let Some(node) = taken {
        let events: Vec<Value> = session
            .game
            .log
            .of_step(step)
            .filter(|event| node.is_some() && event.entity == node)
            .map(|event| event_value(session.world(), event))
            .collect();
        let name = node.and_then(|node| session.name_of(node)).map(str::to_owned);
        let called = name.clone().or(node.map(id)).unwrap_or_else(|| "the modal node".to_owned());
        let sent: Vec<&str> = events.iter().filter_map(|event| event["name"].as_str()).collect();
        let what = if value > 0.5 { "press" } else { "letting go" };
        said["went"] = json!("interface");
        said["node"] = json!(node.map(id));
        said["name"] = json!(name);
        said["said"] = json!(match sent.is_empty() {
            true => format!("the interface took the {what} of {action} on {called}, and it sent no event that step: the scripts read {action} as 0"),
            false => format!("the interface took the {what} of {action} on {called}, which sent {}", sent.join(", ")),
        });
        said["events"] = json!(events);
        return said;
    }
    let pointer = session.pointer().filter(|pointer| usize::from(pointer.player) == player);
    let place = pointer.is_some_and(|pointer| pointer.x == action || pointer.y == action);
    if place && player < 16 && captured & (1 << player) != 0 {
        said["went"] = json!("capture");
        said["said"] = json!(format!(
            "{action} moved while player {player}'s pointer is captured: the device holds the pointer's place still, and the game reads its motion (MouseDeltaX, MouseDeltaY)"
        ));
        return said;
    }
    let keys: Vec<&str> = session
        .keys()
        .iter()
        .filter(|bound| bound.action == action && usize::from(bound.player) == player)
        .flat_map(|bound| bound.negative.iter().map(String::as_str).chain([bound.positive.as_str()]))
        .collect();
    said["went"] = json!("action");
    said["said"] = json!(match keys.is_empty() {
        true => format!(
            "the game read {action} as {value}: no key is bound to it, a client or the recording set it"
        ),
        false => format!("the game read {action} as {value} (bound to {})", keys.join(", ")),
    });
    said["keys"] = json!(keys);
    said
}

/// A key that went down bound to no action, before the step `step`.
fn loose(step: u64, key: Key) -> Value {
    let name = key.name();
    json!({
        "step": step, "player": null, "action": null, "key": name, "was": null, "value": null, "went": "unbound",
        "said": format!("{name} went down and no action is bound to it: the game never heard it (input.keys lists the bindings)"),
    })
}

/// Every action of `now` that is not as in `was`.
fn changes<'a>(session: &'a Session, step: u64, was: &[f32], now: &[f32]) -> Vec<Changed<'a>> {
    let actions = session.actions();
    let count = actions.len().max(1);
    let differ = |(_, (old, new)): &(usize, (&f32, &f32))| old.to_bits() != new.to_bits();
    was.iter()
        .zip(now)
        .enumerate()
        .filter(differ)
        .map(|(slot, (was, value))| Changed {
            step,
            player: slot / count,
            action: actions.get(slot % count).map_or("", String::as_str),
            was: *was,
            value: *value,
        })
        .collect()
}

pub(crate) fn blame_input(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let now = session.steps();
    let since = session.game.log.went.start;
    let asked = match args.get("step") {
        None => None,
        Some(asked) => Some(asked.as_u64().filter(|step| *step <= now).ok_or_else(|| RemoteError::BadParams {
            command: "blame.input".to_owned(),
            problem: format!("\"step\" is {asked}, but the game has run {now} steps: ask of one from 1 to {now}, or leave it out for the last."),
        })?),
    };
    let step = asked.unwrap_or(now);
    if asked.is_some() && step > 0 && step <= since {
        return Err(RemoteError::BadParams {
            command: "blame.input".to_owned(),
            problem: format!("step {step} is not known on this line of time: where input went is kept from step {since} on (game.reset, a game.seek back and game.restore start it again where they leave the game). Ask of a later step, or play to it again."),
        });
    }
    let mut inputs = Vec::new();
    let went = &session.game.log.went;
    if step > since {
        let ((was, _), (given, captured)) = (given(session, step - 1), given(session, step));
        inputs
            .extend(changes(session, step, &was, &given).iter().map(|change| ran(session, change, captured)));
        inputs.extend(went.loose.iter().filter(|(at, _)| *at == step).map(|(at, key)| loose(*at, *key)));
    }
    if asked.is_none() {
        // What is held now and no step has read yet.
        let (last, _) = given(session, now);
        let paused = session.rate() == 0.0;
        for change in changes(session, now + 1, &last, session.game.input.values()) {
            let action = change.action;
            inputs.push(json!({
                "step": now + 1, "player": change.player, "action": action, "was": number(change.was),
                "value": number(change.value), "went": if paused { "paused" } else { "next" },
                "said": match paused {
                    true => format!("{action} is held, but the clock is paused (game.time rate 0): no step reads it until game.step, or a rate above 0"),
                    false => format!("{action} is held for step {}, which has not run", now + 1),
                },
            }));
        }
        inputs.extend(went.loose.iter().filter(|(at, _)| *at > now).map(|(at, key)| loose(*at, *key)));
    }
    Ok(json!({"step": now, "asked": step, "since": since, "rate": session.rate(), "inputs": inputs}))
}
