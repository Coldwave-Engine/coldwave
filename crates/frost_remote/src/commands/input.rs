//! `input.set`: one action held, or several at once in the map form game.try writes.

use frost_core::PlayerId;
use serde_json::{json, Value};

use super::relative;
use super::values::number;
use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

pub(crate) fn input_set(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let refused =
        |problem: &str| RemoteError::BadParams { command: "input.set".into(), problem: problem.into() };
    let one = args.get("action").is_some() || args.get("value").is_some();
    let pairs: Vec<(String, f64)> = match (args.get("actions").and_then(Value::as_object), one) {
        (Some(_), true) => {
            return Err(refused(
                "give action and value, or actions: one of the two forms. Nothing was changed.",
            ))
        }
        (Some(actions), false) => {
            let mut pairs = Vec::new();
            for (name, value) in actions {
                let value = value.as_f64().ok_or_else(|| {
                    refused(&format!(
                        "\"actions\" gives {name} {value}, which is not a number. Nothing was changed."
                    ))
                })?;
                pairs.push((name.clone(), value));
            }
            pairs
        }
        (None, _) => {
            let (Some(action), Some(value)) = (args.get("action").and_then(Value::as_str), args.get("value"))
            else {
                return Err(refused("\"action\" and \"value\" are missing: give both, as {player, action: \"jump\", value: 1}, or several at once as {player, actions: {jump: 1, move_x: -1}}."));
            };
            vec![(action.to_owned(), value.as_f64().unwrap_or_default())]
        }
    };
    // Every one is checked first, so a refusal holds none of them.
    let mut checked = Vec::new();
    for (name, value) in &pairs {
        checked.push(one_input(session, args, name, *value)?);
    }
    let mut held = serde_json::Map::new();
    let mut last = json!({});
    for (player, action, name, value) in checked {
        session.set_input(PlayerId(player as u8), action, value);
        held.insert(name.clone(), json!(number(value)));
        last = json!({"player": player, "action": name, "value": number(value)});
    }
    last["actions"] = match args.get("actions") {
        Some(_) => Value::Object(held),
        None => Value::Null,
    };
    Ok(last)
}

/// One action of `input.set` checked: the player, the action, its name and the value.
fn one_input(
    session: &Session,
    args: &Args,
    name: &str,
    value: f64,
) -> Result<(u64, frost_core::ActionId, String, f32), RemoteError> {
    let action = session.action(name).ok_or_else(|| RemoteError::UnknownName {
        what: "input action",
        name: name.to_owned(),
        known: session.actions().to_vec(),
    })?;
    let player = args.get("player").and_then(Value::as_u64).unwrap_or_default();
    if player >= u64::from(session.players()) {
        return Err(RemoteError::UnknownName {
            what: "player",
            name: player.to_string(),
            known: (0..session.players()).map(|player| player.to_string()).collect(),
        });
    }
    // The pointer's motion has no end (`MouseDeltaX`, `MouseWheel`): any finite value.
    let free = relative(session, name);
    if !(-1.0..=1.0).contains(&value) && !(free && value.is_finite() && value.abs() <= f64::from(f32::MAX)) {
        return Err(RemoteError::BadParams {
            command: "input.set".into(),
            problem: format!(
                "\"value\" is {value}, but must be from -1 to 1: an axis, or 1 for a held button and 0 for a released one. Nothing was changed."
            ),
        });
    }
    Ok((player, action, name.to_owned(), value as f32))
}
