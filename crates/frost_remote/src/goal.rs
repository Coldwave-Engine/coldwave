//! A goal: what a client waits for while the game steps. One shape, wherever a command
//! takes one (the `until` of `game.step` and of `game.try`):
//!
//! ```text
//! {"scene": "room2.toml"}                            the game is in that scene
//! {"event": "won"}                                   an event of that name was sent in the step
//! {"field": "Transform.x", "op": ">", "value": 400}  some entity's field compares so
//! {"field": "Transform.x", "op": ">", "value": 400, "entity": "hero"}    that entity's does
//! {"state": "room", "op": ">=", "value": 2}          some script's `state.room` compares so
//! {"state": "run.best", "value": 3, "script": "main.luau"}               that script's does
//! ```
//!
//! `op` is one of `= != < <= > >=` and may be left out for `=`. A field goal is one
//! condition of `world.query`'s `where`. A state goal names a key of a script's `state`,
//! with dots between the keys of tables inside tables; a key that is not there meets no
//! goal, not even `!=`.
//!
//! A goal is looked at after each step and never before the first, so a goal that
//! already holds is reached by the first step that leaves it holding. An event is seen
//! only in the step that sent it.

use frost_core::{Data, DataKey};
use serde_json::{json, Value};

use crate::commands::entity;
use crate::error::RemoteError;
use crate::query::{holds, Test, OPS};
use crate::session::Session;

const SHAPE: &str = "A goal is one of {scene: NAME}, {event: NAME}, {field: \"Component.field\", op, value, entity} and {state: \"key\", op, value, script}: op is one of = != < <= > >= and may be left out for =; entity and script may be left out for any.";

/// What to wait for: see the top of this file.
pub(crate) enum Goal<'a> {
    Scene(&'a str),
    Event(&'a str),
    /// The condition, and the entity it is asked of.
    Field(Test<'a>, Option<&'a str>),
    State {
        /// The keys from `state` down to the value.
        path: Vec<&'a str>,
        op: &'a str,
        value: &'a Value,
        script: Option<&'a str>,
    },
}

impl<'a> Goal<'a> {
    /// Reads the goal `command` was given as `until`, and refuses one that names a scene,
    /// a component, a field, an entity or a script the game does not have. An event's
    /// name and a key of `state` cannot be checked: a script may make either at any time.
    pub(crate) fn read(session: &Session, command: &str, given: &'a Value) -> Result<Self, RemoteError> {
        let bad = |problem: String| RemoteError::BadParams { command: command.to_owned(), problem };
        let not_one = || bad(format!("\"until\" is {given}, which is not a goal. {SHAPE}"));
        let keys: Vec<&str> = given.as_object().into_iter().flatten().map(|(key, _)| key.as_str()).collect();
        let only = |allowed: &[&str]| keys.iter().all(|key| allowed.contains(key));
        let text = |name: &str| match given.get(name) {
            Some(value) => value.as_str().map(Some).ok_or_else(not_one),
            None => Ok(None),
        };
        if let (Some(name), true) = (text("scene")?, only(&["scene"])) {
            if !session.scenes().contains(&name) {
                let loaded = session.scenes().into_iter().map(str::to_owned).collect();
                return Err(RemoteError::NoScene { scene: name.to_owned(), loaded });
            }
            return Ok(Goal::Scene(name));
        }
        if let (Some(name), true) = (text("event")?, only(&["event"])) {
            return Ok(Goal::Event(name));
        }
        if keys.contains(&"field") && only(&["field", "op", "value", "entity"]) {
            let test = Test::read(session.world(), given, command, "goal on a field")?;
            let named = text("entity")?;
            if let Some(named) = named {
                entity(session, named)?;
            }
            return Ok(Goal::Field(test, named));
        }
        if let (Some(key), true) = (text("state")?, only(&["state", "op", "value", "script"])) {
            let op = given.get("op").map_or(Some("="), Value::as_str).filter(|op| OPS.contains(op));
            let (Some(op), Some(value)) = (op, given.get("value")) else { return Err(not_one()) };
            let ordered = value.is_number() || ["=", "!="].contains(&op);
            if !(ordered && (value.is_number() || value.is_boolean() || value.is_string())) {
                return Err(bad(format!(
                    "the goal on state \"{key}\" cannot compare with `{op} {value}`. A number takes any op and a number; true, false and text take = or != and a value of their kind."
                )));
            }
            let script = text("script")?;
            if let Some(name) = script.filter(|name| !session.scripts().iter().any(|known| known == name)) {
                return Err(RemoteError::UnknownName {
                    what: "script",
                    name: name.to_owned(),
                    known: session.scripts().to_vec(),
                });
            }
            return Ok(Goal::State { path: key.split('.').collect(), op, value, script });
        }
        Err(not_one())
    }

    /// Whether the goal holds now, after a step.
    /// What the goal's field or key stands at now, for a goal of a field or of `state`
    /// (each entity's value, at most three, when no entity is named); `None` for a scene
    /// or an event. What `game.try` says of a goal it did not reach.
    pub(crate) fn now(&self, session: &Session) -> Option<Value> {
        let world = session.world();
        match self {
            Goal::Scene(_) | Goal::Event(_) => None,
            Goal::Field(test, named) => {
                let entity = match named {
                    Some(named) => Some(entity(session, named).ok()?),
                    None => None,
                };
                Some(test.now(world, entity))
            }
            Goal::State { path, script, .. } => world
                .states()
                .filter(|(name, _)| script.is_none_or(|script| script == *name))
                .find_map(|(_, state)| path.iter().try_fold(state, |data, key| inside(data, key)))
                .map(|held| match held {
                    Data::Number(number) => json!(number),
                    Data::Bool(value) => json!(value),
                    Data::Text(text) => json!(text),
                    Data::Numbers(_) => json!(held.text()),
                    Data::Table(_) => json!("a table"),
                }),
        }
    }

    pub(crate) fn met(&self, session: &Session) -> bool {
        let world = session.world();
        match self {
            Goal::Scene(name) => session.game.scene_now == *name,
            Goal::Event(name) => world.new_events().iter().any(|event| world.event_name(event.id) == *name),
            // An entity that is gone meets nothing.
            Goal::Field(test, Some(named)) => {
                entity(session, named).is_ok_and(|entity| test.passes(world, entity))
            }
            Goal::Field(test, None) => test.any(world),
            Goal::State { path, op, value, script } => world
                .states()
                .filter(|(name, _)| script.is_none_or(|script| script == *name))
                .filter_map(|(_, state)| path.iter().try_fold(state, |data, key| inside(data, key)))
                .any(|held| {
                    let ordering = match (held, value) {
                        (Data::Number(held), value) => {
                            value.as_f64().and_then(|value| held.partial_cmp(&value))
                        }
                        (Data::Bool(held), Value::Bool(value)) => Some(held.cmp(value)),
                        (Data::Text(held), Value::String(value)) => Some(held.as_str().cmp(value.as_str())),
                        _ => None,
                    };
                    holds(op, ordering)
                }),
        }
    }
}

/// What a table holds under a key written as text: a text key, or a number key written
/// the way a script would print it (`"2"` for `[2]`).
fn inside<'d>(data: &'d Data, key: &str) -> Option<&'d Data> {
    let Data::Table(entries) = data else { return None };
    let number = key.parse::<f64>().ok();
    entries
        .iter()
        .find(|(held, _)| match held {
            DataKey::Text(held) => held == key,
            DataKey::Number(held) => number == Some(*held),
        })
        .map(|(_, value)| value)
}
