//! The protocol's two commands about saves: `save.list` and `save.set`.

use frost_core::{Data, DataKey};
use serde_json::{json, Map, Value};

use crate::catalogue::Args;
use crate::commands::data_value;
use crate::error::RemoteError;
use crate::session::Session;

/// JSON as plain data: a list becomes a table with keys 1 to n, an object a table of
/// names. `null` has no place in a save and is refused with where it is.
pub(crate) fn data(value: &Value, path: &str) -> Result<Data, RemoteError> {
    Ok(match value {
        Value::Null => {
            return Err(RemoteError::Save {
                problem: format!("`{path}` is null, and a game keeps numbers, strings, true or false, lists and objects. Leave the key out."),
            })
        }
        Value::Bool(value) => Data::Bool(*value),
        Value::Number(value) => Data::Number(value.as_f64().unwrap_or(f64::NAN)),
        Value::String(value) => Data::Text(value.clone()),
        Value::Array(items) => {
            let item = |(at, item)| Ok((DataKey::Number((at + 1) as f64), data(item, &format!("{path}[{}]", at + 1))?));
            Data::Table(items.iter().enumerate().map(item).collect::<Result<_, RemoteError>>()?)
        }
        Value::Object(named) => {
            let item = |(key, item): (&String, &Value)| Ok((DataKey::Text(key.as_str().into()), data(item, &format!("{path}.{key}"))?));
            let entries: Vec<_> = named.iter().map(item).collect::<Result<_, RemoteError>>()?;
                        Data::table(entries)
        }
    })
}

pub(crate) fn save_list(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    let slots: Map<String, Value> =
        session.saves().iter().map(|(slot, held)| (slot.clone(), data_value(held))).collect();
    Ok(json!({"step": session.steps(), "place": session.saves_place(), "slots": slots}))
}

pub(crate) fn save_set(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let held = args.get("data").map(|value| data(value, "data")).transpose()?;
    session.set_save(args.text("slot"), held)?;
    save_list(session, args)
}
