//! The changes a client made to the game that are not input (a write to the world, a
//! scene loaded, a save set, a debugger's evaluation), and, for those a command made,
//! the command, so that `game.restore {again}` can make them again in the moment it
//! puts back.

#[cfg(feature = "protocol")]
use std::sync::Arc;

#[cfg(feature = "protocol")]
use serde_json::{json, Map, Value};

#[cfg(feature = "protocol")]
use crate::{catalogue::Trust, error::RemoteError, session::Session};

/// One change a client made to the game that is not input.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Edit {
    /// The step count when it was made.
    pub(crate) step: u64,
    /// The command that made it, when one did: the same for every change one command
    /// made.
    #[cfg(feature = "protocol")]
    pub(crate) made: Option<Arc<Made>>,
}

impl Edit {
    /// A change made at `step`, by no command known yet.
    pub(crate) fn at(step: u64) -> Edit {
        Edit {
            step,
            #[cfg(feature = "protocol")]
            made: None,
        }
    }
}

/// A command that changed the game, as it was asked and answered.
#[cfg(feature = "protocol")]
#[derive(Debug, PartialEq)]
pub(crate) struct Made {
    pub(crate) command: &'static str,
    pub(crate) params: Map<String, Value>,
    pub(crate) result: Value,
    /// Who asked: the trust its connection was granted and the hand it said it is.
    pub(crate) granted: Trust,
    pub(crate) hand: u32,
}

/// After a command that succeeded: the changes it made, from `from` on, are its.
#[cfg(feature = "protocol")]
pub(crate) fn mark(session: &mut Session, from: usize, made: impl FnOnce() -> Made) {
    let Some(edits) = session.game.edits.get_mut(from..).filter(|edits| !edits.is_empty()) else {
        return;
    };
    let made = Arc::new(made());
    for edit in edits.iter_mut().filter(|edit| edit.made.is_none()) {
        edit.made = Some(made.clone());
    }
}

/// The commands that made `edits`, once each, in their order; `None` for a change no
/// command is known to have made.
#[cfg(feature = "protocol")]
fn commands(edits: &[Edit]) -> Vec<(u64, Option<&Arc<Made>>)> {
    let mut commands: Vec<(u64, Option<&Arc<Made>>)> = Vec::new();
    for edit in edits {
        let same = |(_, last): &(u64, Option<&Arc<Made>>)| match (last, &edit.made) {
            (Some(last), Some(made)) => Arc::ptr_eq(last, made),
            _ => false,
        };
        if !commands.last().is_some_and(same) {
            commands.push((edit.step, edit.made.as_ref()));
        }
    }
    commands
}

/// Each command that made `edits`, as `game.restore` tells it: the step it was made at,
/// the command, the hand that sent it and the name of what it changed.
#[cfg(feature = "protocol")]
pub(crate) fn told(session: &Session, edits: &[Edit]) -> Value {
    let one = |(step, made): (u64, Option<&Arc<Made>>)| {
        let Some(made) = made else {
            return json!({"step": step, "what": null, "hand": null, "who": null, "name": null});
        };
        let who = session.hands.who(made.hand).map(|(who, _)| who);
        // What it changed, by the name a person knows it by, as `session.writes` says it.
        let name = ["name", "entity", "slot"].iter().find_map(|key| made.params.get(*key));
        let name = name.or(made.result.get("entity")).cloned().unwrap_or(Value::Null);
        json!({"step": step, "what": made.command, "hand": made.hand, "who": who, "name": name})
    };
    Value::Array(commands(edits).into_iter().map(one).collect())
}

/// Makes again, in the game as it is now, each command that made `edits`, in their order
/// and as the hand that sent it: an entity one of them made is named by the id it has
/// now in the commands after it. Says how many it made again. A change no command is
/// known to have made is left out; a command that is refused now refuses them all, and
/// the caller puts the game back.
#[cfg(feature = "protocol")]
pub(crate) fn again(session: &mut Session, edits: &[Edit]) -> Result<usize, RemoteError> {
    let mut ids: Vec<(String, String)> = Vec::new();
    let mut n = 0;
    for (step, made) in commands(edits) {
        let Some(made) = made else { continue };
        let refused = |because: RemoteError| RemoteError::NotAgain {
            step,
            command: made.command.to_owned(),
            because: Box::new(because),
        };
        let command = crate::catalogue::find(made.command)
            .ok_or_else(|| refused(RemoteError::UnknownCommand { name: made.command.to_owned() }))?;
        // A restore is a write: it makes again only what a write may make.
        if command.trust > Trust::Write {
            return Err(refused(RemoteError::NotAllowed {
                command: made.command.to_owned(),
                needs: command.trust,
            }));
        }
        let mut params = Value::Object(made.params.clone());
        renamed(&mut params, &ids);
        let Value::Object(params) = params else { unreachable!("an object stays one") };
        let from = session.game.edits.len();
        session.game.world.writing(crate::blame::client(made.granted, made.hand));
        let result = command.again(session, &params).map_err(refused)?;
        same_ids(&made.result, &result, &mut ids);
        let (granted, hand) = (made.granted, made.hand);
        mark(session, from, || Made { command: made.command, params, result, granted, hand });
        n += 1;
    }
    Ok(n)
}

/// Every text in `value` that is an id an entity had is the id it has now.
#[cfg(feature = "protocol")]
fn renamed(value: &mut Value, ids: &[(String, String)]) {
    match value {
        Value::String(text) => {
            if let Some((_, now)) = ids.iter().find(|(then, _)| then == text) {
                text.clone_from(now);
            }
        }
        Value::Array(values) => values.iter_mut().for_each(|value| renamed(value, ids)),
        Value::Object(fields) => fields.values_mut().for_each(|value| renamed(value, ids)),
        _ => {}
    }
}

/// The entities an answer named then and the same answer names now, where they differ.
#[cfg(feature = "protocol")]
fn same_ids(then: &Value, now: &Value, ids: &mut Vec<(String, String)>) {
    match (then, now) {
        (Value::Array(then), Value::Array(now)) => {
            then.iter().zip(now).for_each(|(then, now)| same_ids(then, now, ids));
        }
        (Value::Object(then), Value::Object(now)) => {
            for (key, then) in then {
                match (key.as_str(), then, now.get(key)) {
                    ("entity", Value::String(was), Some(Value::String(is))) if was != is => {
                        ids.push((was.clone(), is.clone()));
                    }
                    (_, then, Some(now)) => same_ids(then, now, ids),
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

#[cfg(all(test, feature = "protocol"))]
mod tests {
    use super::*;

    #[test]
    fn an_entity_made_again_is_named_by_its_new_id_after() {
        let mut ids = Vec::new();
        same_ids(&json!({"entity": "e4.0", "name": ""}), &json!({"entity": "e7.0", "name": ""}), &mut ids);
        same_ids(
            &json!({"writes": [{"entity": "e5.0"}]}),
            &json!({"writes": [{"entity": "e8.1"}]}),
            &mut ids,
        );
        let mut params =
            json!({"entity": "e4.0", "writes": [{"op": "set", "entity": "e5.0"}], "under": "hero"});
        renamed(&mut params, &ids);
        assert_eq!(
            params,
            json!({"entity": "e7.0", "writes": [{"op": "set", "entity": "e8.1"}], "under": "hero"})
        );
    }

    #[test]
    fn a_command_that_made_several_changes_is_one() {
        let made = |command| {
            Some(Arc::new(Made {
                command,
                params: Map::new(),
                result: Value::Null,
                granted: Trust::Write,
                hand: 1,
            }))
        };
        let (set, spawn) = (made("world.set"), made("world.spawn"));
        let edits = [
            Edit { step: 3, made: set.clone() },
            Edit { step: 3, made: set },
            Edit { step: 3, made: None },
            Edit { step: 3, made: None },
            Edit { step: 9, made: spawn },
        ];
        let steps: Vec<_> =
            commands(&edits).into_iter().map(|(step, made)| (step, made.map(|m| m.command))).collect();
        assert_eq!(steps, [(3, Some("world.set")), (3, None), (3, None), (9, Some("world.spawn"))]);
    }
}
