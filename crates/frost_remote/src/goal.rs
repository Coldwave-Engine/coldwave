//! A goal: what a client waits for while the game steps. One shape, wherever one is
//! written: the `until` of `game.step` and of `game.try`, the `goals` of `game.playtest`,
//! the `win` and the `lose` of a project's `[playtest]`.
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
//! goal, not even `!=`. An entity is one that lives, or one a scene of the game has: a goal
//! may wait for the boss of the last scene from the first.
//!
//! A goal is looked at after each step and never before the first, so a goal that
//! already holds is reached by the first step that leaves it holding. An event is seen
//! only in the step that sent it.
//!
//! A [`Read`] is a goal on a value with nothing to compare it with, `{"field": ...,
//! "entity": ...}` or `{"state": ..., "script": ...}`: a value that is followed from step to
//! step, as the `progress` of a `[playtest]` is.

use frost_core::{ComponentId, Data, DataKey, Entity};
use serde_json::{json, Value};
use toml::de::DeTable;

use crate::commands::{data_value, field_value, thing};
use crate::error::RemoteError;
use crate::game::Game;
use crate::query::{holds, place_for, Test, OPS};

const GOAL: &str = "a goal. A goal is one of {scene: NAME}, {event: NAME}, {field: \"Component.field\", op, value, entity} and {state: \"key\", op, value, script}: op is one of = != < <= > >= and may be left out for =; entity and script may be left out for any.";
const READ: &str = "a value to follow. It is one of {field: \"Component.field\", entity} and {state: \"key\", script}, with no op and no value: entity and script may be left out for any.";

/// What to wait for: see the top of this file.
pub(crate) enum Goal<'a> {
    Scene(&'a str),
    Event(&'a str),
    /// The condition, and the entity it is asked of.
    Field(Test<'a>, Option<&'a str>),
    State {
        key: Key<'a>,
        op: &'a str,
        value: &'a Value,
    },
}

/// A value of the game's with nothing to compare it with: see the top of this file.
pub(crate) enum Read<'a> {
    Field { component: ComponentId, field: &'a str, entity: Option<&'a str> },
    State(Key<'a>),
}

/// A key of a script's `state`, or of any script's.
pub(crate) struct Key<'a> {
    /// The keys from `state` down to the value.
    path: Vec<&'a str>,
    script: Option<&'a str>,
}

/// What was given for a goal or a read, and the game it is held to.
struct Given<'a, 'g> {
    game: &'g Game,
    /// The command it is for, and what that calls it: `game.step`, `until`.
    of: (&'g str, &'g str),
    given: &'a Value,
    /// What it should be.
    shape: &'static str,
}

impl<'a> Given<'a, '_> {
    fn bad(&self, problem: String) -> RemoteError {
        RemoteError::BadParams { command: self.of.0.to_owned(), problem }
    }

    fn not_one(&self) -> RemoteError {
        self.bad(format!("\"{}\" is {}, which is not {}", self.of.1, self.given, self.shape))
    }

    fn only(&self, allowed: &[&str]) -> bool {
        self.given.as_object().is_some_and(|given| given.keys().all(|key| allowed.contains(&key.as_str())))
    }

    fn text(&self, name: &str) -> Result<Option<&'a str>, RemoteError> {
        match self.given.get(name) {
            Some(value) => value.as_str().map(Some).ok_or_else(|| self.not_one()),
            None => Ok(None),
        }
    }

    fn entity(&self) -> Result<Option<&'a str>, RemoteError> {
        let named = self.text("entity")?;
        if let Some(name) = named.filter(|name| thing(self.game, name).is_err()) {
            if !in_a_scene(self.game, name) {
                // Which scene the game is in now is no part of why.
                let (entity, scene, step) = (name.to_owned(), String::new(), self.game.time.steps());
                return Err(RemoteError::UnknownEntity { entity, scene, step });
            }
        }
        Ok(named)
    }

    /// The key of `state` named `key`, in the script given or in any.
    fn state(&self, key: &'a str) -> Result<Key<'a>, RemoteError> {
        let script = self.text("script")?;
        let known = &self.game.script_names;
        if let Some(name) = script.filter(|name| !known.iter().any(|known| known == name)) {
            return Err(RemoteError::UnknownName {
                what: "script",
                name: name.to_owned(),
                known: known.clone(),
            });
        }
        Ok(Key { path: key.split('.').collect(), script })
    }
}

impl<'a> Goal<'a> {
    /// Reads the goal that `of`, a command and what it calls it, was given, and refuses one
    /// that names a scene, a component, a field, an entity or a script the game does not
    /// have. An event's name and a key of `state` cannot be checked: a script may make
    /// either at any time.
    pub(crate) fn read(game: &Game, of: (&str, &str), given: &'a Value) -> Result<Self, RemoteError> {
        let it = Given { game, of, given, shape: GOAL };
        if let (Some(name), true) = (it.text("scene")?, it.only(&["scene"])) {
            if !game.scene_names().any(|known| known == name) {
                let loaded = game.scene_names().map(str::to_owned).collect();
                return Err(RemoteError::NoScene { scene: name.to_owned(), loaded });
            }
            return Ok(Goal::Scene(name));
        }
        if let (Some(name), true) = (it.text("event")?, it.only(&["event"])) {
            return Ok(Goal::Event(name));
        }
        if given.get("field").is_some() && it.only(&["field", "op", "value", "entity"]) {
            let test = Test::read(&game.world, given, of.0, "goal on a field")?;
            return Ok(Goal::Field(test, it.entity()?));
        }
        if let (Some(key), true) = (it.text("state")?, it.only(&["state", "op", "value", "script"])) {
            let op = given.get("op").map_or(Some("="), Value::as_str).filter(|op| OPS.contains(op));
            let (Some(op), Some(value)) = (op, given.get("value")) else { return Err(it.not_one()) };
            let ordered = value.is_number() || ["=", "!="].contains(&op);
            if !(ordered && (value.is_number() || value.is_boolean() || value.is_string())) {
                return Err(it.bad(format!(
                    "the goal on state \"{key}\" cannot compare with `{op} {value}`. A number takes any op and a number; true, false and text take = or != and a value of their kind."
                )));
            }
            return Ok(Goal::State { key: it.state(key)?, op, value });
        }
        Err(it.not_one())
    }

    /// What the goal's field or key stands at now, for a goal of a field or of `state`
    /// (each entity's value, at most three, when no entity is named); `None` for a scene
    /// or an event. What `game.try` says of a goal it did not reach.
    pub(crate) fn now(&self, game: &Game) -> Option<Value> {
        match self {
            Goal::Scene(_) | Goal::Event(_) => None,
            Goal::Field(test, named) => {
                let entity = match named {
                    Some(named) => Some(thing(game, named).ok()?),
                    None => None,
                };
                Some(test.now(&game.world, entity))
            }
            Goal::State { key, .. } => key.held(game).next().map(|held| match held {
                Data::Table(_) => json!("a table"),
                held => data_value(held),
            }),
        }
    }

    /// What meets the goal now, after a step: the scene, the event, or the first value that
    /// compares so. `None` when nothing does.
    pub(crate) fn met(&self, game: &Game) -> Option<Value> {
        let world = &game.world;
        match self {
            Goal::Scene(name) => (game.scene_now == *name).then(|| json!(name)),
            Goal::Event(name) => {
                let sent = world.new_events().iter().any(|event| world.event_name(event.id) == *name);
                sent.then(|| json!(name))
            }
            // An entity that is gone meets nothing.
            Goal::Field(test, Some(named)) => test.met(world, thing(game, named).ok()?),
            Goal::Field(test, None) => test.any(world),
            Goal::State { key, op, value } => key
                .held(game)
                .find(|held| {
                    let ordering = match (held, value) {
                        (Data::Number(held), value) => {
                            value.as_f64().and_then(|value| held.partial_cmp(&value))
                        }
                        (Data::Bool(held), Value::Bool(value)) => Some(held.cmp(value)),
                        (Data::Text(held), Value::String(value)) => Some(held.as_str().cmp(value.as_str())),
                        _ => None,
                    };
                    holds(op, ordering)
                })
                .map(data_value),
        }
    }
}

impl<'a> Read<'a> {
    /// What `of`, a command and what it calls it, was given to read. Refuses what
    /// [`Goal::read`] refuses.
    pub(crate) fn given(game: &Game, of: (&str, &str), given: &'a Value) -> Result<Self, RemoteError> {
        let it = Given { game, of, given, shape: READ };
        if let (Some(text), true) = (it.text("field")?, it.only(&["field", "entity"])) {
            let (component, Some(field)) = place_for(&game.world, text, of.0)? else {
                return Err(it.not_one());
            };
            return Ok(Read::Field { component, field, entity: it.entity()? });
        }
        if let (Some(key), true) = (it.text("state")?, it.only(&["state", "script"])) {
            return Ok(Read::State(it.state(key)?));
        }
        Err(it.not_one())
    }

    /// Another number after any write that [`Read::values`] could show: equal numbers mean
    /// equal values, for a caller that looks at every step.
    pub(crate) fn version(&self, game: &Game) -> u64 {
        let world = &game.world;
        match self {
            Read::Field { component, field, .. } => {
                world.version(*component, field).unwrap_or_default().max(world.names_version())
            }
            Read::State(key) => {
                key.scripts(game).map(|(name, _)| world.state_version(name)).max().unwrap_or_default()
            }
        }
    }

    /// What it stands at now: the value of each thing, or of each script, that has it.
    pub(crate) fn values(&self, game: &Game) -> Vec<Value> {
        let world = &game.world;
        match self {
            Read::Field { component, field, entity } => {
                let things: Vec<Entity> = match entity {
                    Some(named) => thing(game, named).into_iter().collect(),
                    None => world.query(&[*component]).collect(),
                };
                let held = things.into_iter().filter_map(|thing| world.get(thing, *component, field).ok());
                held.map(|held| field_value(&held)).collect()
            }
            Read::State(key) => key.held(game).map(data_value).collect(),
        }
    }
}

impl<'a> Key<'a> {
    /// The scripts it is asked of, each with its state.
    fn scripts<'g>(&self, game: &'g Game) -> impl Iterator<Item = (&'g str, &'g Data)> + use<'a, 'g> {
        let script = self.script;
        game.world.states().filter(move |(name, _)| script.is_none_or(|script| script == *name))
    }

    /// What each of those scripts holds there; one that has not the key is passed over.
    fn held<'g>(&self, game: &'g Game) -> impl Iterator<Item = &'g Data> + use<'_, 'a, 'g> {
        self.scripts(game)
            .filter_map(|(_, state)| self.path.iter().try_fold(state, |data, key| inside(data, key)))
    }
}

/// What a goal or a read is of, as a sentence names it: `Game.mode`, `boss's Foe.hp`,
/// `state.room`, `main.luau's state.room`.
pub(crate) fn named(given: &Value) -> String {
    let text = |name: &str| given.get(name).and_then(Value::as_str);
    let whose = text("entity").or(text("script")).map(|whose| format!("{whose}'s ")).unwrap_or_default();
    match text("field") {
        Some(field) => format!("{whose}{field}"),
        None => format!("{whose}state.{}", text("state").unwrap_or_default()),
    }
}

/// What met a goal, as a sentence says it: `Game.mode is win`, `the scene is room2.toml`.
pub(crate) fn told(given: &Value, met: &Value) -> String {
    let has = |name: &str| given.get(name).is_some();
    match met {
        met if has("scene") => format!("the scene is {}", words(met)),
        met if has("event") => format!("the event {} was sent", words(met)),
        met => format!("{} is {}", named(given), words(met)),
    }
}

/// A value in a sentence: a text without its quotes.
pub(crate) fn words(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => "nothing".to_owned(),
        value => value.to_string(),
    }
}

/// Whether a scene of the game has a thing of this name: one that is not here yet.
fn in_a_scene(game: &Game, name: &str) -> bool {
    let has = |text: &str| {
        DeTable::parse(text).is_ok_and(|scene| scene.get_ref().iter().any(|(key, _)| key.get_ref() == name))
    };
    game.scenes.iter().flat_map(|(_, parts)| parts).any(|(_, text)| has(text))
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
