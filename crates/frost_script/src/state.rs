//! A script's `state` table, carried to and from the world.
//!
//! While a script runs, `state` is an ordinary Luau table. Between steps its contents
//! live in the world as [`Data`], so a snapshot of the world holds them, the checksum
//! covers them, and a world that was rolled back brings the script's state back with it.
//!
//! That is also what limits `state`: it holds what can be stored, which is numbers,
//! strings, true and false, and tables of those with number or string keys. A function,
//! a coroutine, a buffer, a vector, a table with a metatable, a table inside itself, or a
//! string that is not UTF-8 is refused at the end of the step that put it there
//! ([`ScriptError::State`](crate::ScriptError::State)). A table reached by two paths is
//! stored once per path, so after a rollback the two are separate tables. Engine sound
//! loop handles are the exception: their identity is kept as a reserved `$sound.loop`
//! record, and their methods are rebuilt when state is restored.

use std::cmp::Ordering;

use frost_core::{Data, DataKey};
use mlua::{Lua, Table, Value as LuaValue};

/// How deep tables may nest inside `state`. A table that contains itself nests without
/// end and is caught by the same limit.
const DEPTH: usize = 32;

/// Why a value cannot be kept: where it is, written as a script would (`state.foes[2].ai`),
/// and what is wrong with it.
pub(crate) struct Refused {
    pub(crate) path: String,
    pub(crate) problem: String,
}

/// Whether the Luau table holds exactly what `data` holds. Allocates nothing, so a step
/// that leaves `state` alone costs one walk over it.
pub(crate) fn same(table: &Table, data: &Data) -> bool {
    let Data::Table(entries) = data else { return false };
    if table.metatable().is_some() {
        return false;
    }
    let mut seen = 0;
    // `for_each` walks the table as `pairs` does (Luau's own order), without the
    // reference `pairs` makes of each key and of the table at each turn.
    let walked = table.for_each::<LuaValue, LuaValue>(|key, value| {
        let found = match &key {
            LuaValue::Integer(key) => find(entries, |entry| number_key(entry, *key as f64)),
            LuaValue::Number(key) => find(entries, |entry| number_key(entry, *key)),
            LuaValue::String(key) => find(entries, |entry| text_key(entry, &key.as_bytes())),
            _ => None,
        };
        let matches = match (found, &value) {
            (Some(Data::Bool(kept)), LuaValue::Boolean(now)) => kept == now,
            (Some(Data::Number(kept)), LuaValue::Integer(now)) => {
                frost_core::bits(*kept) == frost_core::bits(*now as f64)
            }
            (Some(Data::Number(kept)), LuaValue::Number(now)) => {
                frost_core::bits(*kept) == frost_core::bits(*now)
            }
            (Some(Data::Text(kept)), LuaValue::String(now)) => kept.as_bytes() == &*now.as_bytes(),
            (Some(kept @ Data::Table(_)), LuaValue::Table(now)) => same(now, kept),
            (Some(Data::Table(entries)), LuaValue::UserData(now))
                if now.is::<crate::sound::loops::Handle>() =>
            {
                let Ok(handle) = now.borrow::<crate::sound::loops::Handle>() else { return Err(stop()) };
                matches!(entries.as_slice(), [(DataKey::Text(key), Data::Number(id))] if key == crate::sound::loops::KEY && *id == handle.0 as f64)
            }
            _ => false,
        };
        seen += 1;
        if matches {
            Ok(())
        } else {
            Err(stop())
        }
    });
    walked.is_ok() && seen == entries.len()
}

/// What ends a walk of a table early: an error that allocates nothing.
fn stop() -> mlua::Error {
    mlua::Error::RuntimeError(String::new())
}

fn find(entries: &[(DataKey, Data)], order: impl Fn(&DataKey) -> Ordering) -> Option<&Data> {
    entries.binary_search_by(|(key, _)| order(key)).ok().map(|at| &entries[at].1)
}

/// How a stored key orders against a number, in the order tables are kept in.
fn number_key(entry: &DataKey, key: f64) -> Ordering {
    match entry {
        DataKey::Number(entry) => entry.total_cmp(&key),
        DataKey::Text(_) => Ordering::Greater,
    }
}

fn text_key(entry: &DataKey, key: &[u8]) -> Ordering {
    match entry {
        DataKey::Number(_) => Ordering::Less,
        DataKey::Text(entry) => entry.as_bytes().cmp(key),
    }
}

/// How a script names the entry under `key` of the table it names `path`
/// (`state.foes[2]`, `state.hero`). Built only for a refusal: a capture that keeps
/// everything formats nothing.
fn joined(path: &str, key: &LuaValue) -> String {
    match key {
        LuaValue::Integer(key) => format!("{path}[{key}]"),
        LuaValue::Number(key) => format!("{path}[{key}]"),
        LuaValue::String(key) => format!("{path}.{}", key.to_string_lossy()),
        _ => path.to_owned(),
    }
}

/// Reads the Luau table into data. `path` says how a script names the table; it is
/// asked only when something is refused.
pub(crate) fn capture(table: &Table, path: &dyn Fn() -> String, depth: usize) -> Result<Data, Refused> {
    if depth > DEPTH {
        return Err(refuse(path(), &format!("is nested more than {DEPTH} tables deep, or holds itself")));
    }
    if table.metatable().is_some() {
        return Err(refuse(path(), "has a metatable, which would be lost"));
    }
    let mut entries = Vec::new();
    let mut refused = None;
    // `for_each` walks the table as `pairs` does (Luau's own order), without the
    // reference `pairs` makes of each key and of the table at each turn: a third less
    // work for a capture of numbers and small tables (measured on Arena's `state`).
    let walked = table.for_each::<LuaValue, LuaValue>(|key, value| match entry(&key, &value, path, depth) {
        Ok(entry) => {
            entries.push(entry);
            Ok(())
        }
        Err(no) => {
            refused = Some(no);
            Err(stop())
        }
    });
    if let Some(refused) = refused {
        return Err(refused);
    }
    walked.map_err(|error| refuse(path(), &format!("could not be read ({error})")))?;
    Ok(Data::table(entries))
}

fn refuse(path: String, problem: &str) -> Refused {
    Refused { path, problem: problem.to_owned() }
}

/// One entry of a table being captured, as data: see [`capture`].
fn entry(
    key: &LuaValue,
    value: &LuaValue,
    path: &dyn Fn() -> String,
    depth: usize,
) -> Result<(DataKey, Data), Refused> {
    let at = || joined(&path(), key);
    let stored = match key {
        LuaValue::Integer(key) => DataKey::Number(*key as f64),
        LuaValue::Number(key) => DataKey::Number(*key),
        LuaValue::String(key) => match key.to_str() {
            Ok(key) => DataKey::Text(key.to_owned()),
            Err(_) => return Err(refuse(path(), "has a key that is a string but not UTF-8 text")),
        },
        other => {
            let problem = format!("has a {} as a key; a key is a number or a string", other.type_name());
            return Err(refuse(path(), &problem));
        }
    };
    let value = match value {
        LuaValue::Boolean(value) => Data::Bool(*value),
        LuaValue::Integer(value) => Data::Number(*value as f64),
        LuaValue::Number(value) => Data::Number(*value),
        LuaValue::String(value) => match value.to_str() {
            Ok(value) => Data::Text(value.to_owned()),
            Err(_) => return Err(refuse(at(), "is a string but not UTF-8 text")),
        },
        LuaValue::Table(value) => capture(value, &at, depth + 1)?,
        LuaValue::UserData(value) if value.is::<crate::sound::loops::Handle>() => {
            let id =
                value.borrow::<crate::sound::loops::Handle>().map_err(|e| refuse(at(), &e.to_string()))?.0;
            Data::Table(vec![(DataKey::Text(crate::sound::loops::KEY.to_owned()), Data::Number(id as f64))])
        }
        other => return Err(refuse(at(), &format!("is a {}", other.type_name()))),
    };
    Ok((stored, value))
}

/// Makes the Luau table hold exactly what `data` holds. The table itself stays the same
/// table, so a script that kept a reference to `state` still has it.
pub(crate) fn fill(lua: &Lua, table: &Table, data: &Data) -> mlua::Result<()> {
    table.clear()?;
    let Data::Table(entries) = data else { return Ok(()) };
    for (key, value) in entries {
        let value = match value {
            Data::Bool(value) => LuaValue::Boolean(*value),
            Data::Number(value) => LuaValue::Number(*value),
            Data::Text(value) => LuaValue::String(lua.create_string(value)?),
            Data::Numbers(_) => LuaValue::String(lua.create_string(&*value.text().unwrap_or_default())?),
            Data::Table(entries) if matches!(entries.as_slice(), [(DataKey::Text(key), Data::Number(_))] if key == crate::sound::loops::KEY) =>
            {
                let Data::Number(id) = entries[0].1 else { unreachable!() };
                LuaValue::UserData(crate::sound::loops::make(lua, id as u64)?)
            }
            inner @ Data::Table(_) => {
                let made = lua.create_table()?;
                fill(lua, &made, inner)?;
                LuaValue::Table(made)
            }
        };
        match key {
            DataKey::Number(key) => table.raw_set(*key, value)?,
            DataKey::Text(key) => table.raw_set(key.as_str(), value)?,
        }
    }
    Ok(())
}
