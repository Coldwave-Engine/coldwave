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
//! stored once per path, so after a rollback the two are separate tables, as every table
//! inside `state` is a new one then: nothing a script kept in a `local` by a table finds
//! it. Engine sound
//! loop handles are the exception: their identity is kept as a reserved `$sound.loop`
//! record, and their methods are rebuilt when state is restored.
//!
//! A step changes few of the values a script keeps, so both ways go by what is known: a
//! table is read beside what it held last ([`changed`]), and what did not change stays the
//! memory it was; a rollback writes the values that differ into copies of the tables
//! ([`turn`]).

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashSet;

use frost_core::{Data, DataKey, Entries, Word};
use mlua::{Function, Lua, Table, Value as LuaValue};

/// How deep tables may nest inside `state`. A table that contains itself nests without
/// end and is caught by the same limit.
const DEPTH: usize = 32;

/// Why a value cannot be kept: where it is, written as a script would (`state.foes[2].ai`),
/// and what is wrong with it.
pub(crate) struct Refused {
    pub(crate) path: String,
    pub(crate) problem: String,
}

/// What ends a walk of a table early: an error that allocates nothing.
fn stop() -> mlua::Error {
    mlua::Error::RuntimeError(String::new())
}

/// How a stored key orders against one of Luau's, in the order tables are kept in. One that
/// cannot be stored is equal to none.
fn against(entry: &DataKey, key: &LuaValue) -> Ordering {
    let number = |key: f64| match entry {
        DataKey::Number(entry) => entry.total_cmp(&key),
        DataKey::Text(_) => Ordering::Greater,
    };
    match (key, entry) {
        (LuaValue::Integer(key), _) => number(*key as f64),
        (LuaValue::Number(key), _) => number(*key),
        (LuaValue::String(key), DataKey::Text(entry)) => entry.as_bytes().cmp(&key.as_bytes()),
        _ => Ordering::Less,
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

/// How a table was walked last: for each entry, in the order Luau hands them out, its place
/// in the stored table, which is in key order, and the walk of the table under it. A hint
/// and no more: an entry that is not the one at its place has every entry looked for.
#[derive(Default)]
pub(crate) struct Walk(Vec<(usize, Option<Box<Walk>>)>);

/// Reads the Luau table into data. `path` says how a script names the table; it is
/// asked only when something is refused.
pub(crate) fn capture(table: &Table, path: &dyn Fn() -> String) -> Result<Data, Refused> {
    let now = changed(table, &Entries::default(), &mut Walk::default(), path, 0)?;
    Ok(Data::Table(now.unwrap_or_default()))
}

/// Reads the Luau table, which was walked by `walk` and held `was` then: `None` when it
/// holds that still. A table under it that did not change is the memory it is in `was`.
pub(crate) fn changed(
    table: &Table,
    was: &Entries,
    walk: &mut Walk,
    path: &dyn Fn() -> String,
    depth: usize,
) -> Result<Option<Entries>, Refused> {
    if depth > DEPTH {
        return Err(refuse(path(), &format!("is nested more than {DEPTH} tables deep, or holds itself")));
    }
    if table.metatable().is_some() {
        return Err(refuse(path(), "has a metatable, which would be lost"));
    }
    let (mut new, mut next, mut refused) = (Vec::new(), 0, None);
    // `for_each` walks the table as `pairs` does (Luau's own order), without the
    // reference `pairs` makes of each key and of the table at each turn: a third less
    // work for a capture of numbers and small tables (measured on Arena's `state`).
    let walked = table.for_each::<LuaValue, LuaValue>(|key, value| {
        let known = walk.0.get_mut(next).and_then(|(at, under)| Some((*at, was.get(*at)?, under)));
        let Some((at, (_, before), under)) = known.filter(|(_, (known, _), _)| against(known, &key).is_eq())
        else {
            return Err(stop());
        };
        next += 1;
        let place = || joined(&path(), &key);
        match differs(&value, Some(before), under, &place, depth) {
            Ok(None) => Ok(()),
            Ok(Some(value)) => {
                new.push((at, value));
                Ok(())
            }
            Err(no) => {
                refused = Some(no);
                Err(stop())
            }
        }
    });
    if let Some(refused) = refused {
        return Err(refused);
    }
    if walked.is_err() || next != was.len() {
        return sorted(table, was, walk, path, depth);
    }
    if new.is_empty() {
        return Ok(None);
    }
    let mut now = was.clone();
    let entries: &mut Vec<_> = &mut now;
    for (at, value) in new {
        entries[at].1 = value;
    }
    Ok(Some(now))
}

/// [`changed`] for a table whose keys are others, or come in another order, than `walk`
/// has them: each is looked for in `was`, and `walk` is made the walk of the table now.
fn sorted(
    table: &Table,
    was: &Entries,
    walk: &mut Walk,
    path: &dyn Fn() -> String,
    depth: usize,
) -> Result<Option<Entries>, Refused> {
    let mut walks: Vec<_> = was.iter().map(|_| None).collect();
    for (at, under) in walk.0.drain(..) {
        if let Some(known) = walks.get_mut(at) {
            *known = under;
        }
    }
    let (mut entries, mut refused) = (Vec::with_capacity(was.len()), None);
    let mut take = |key: &LuaValue, value: &LuaValue| {
        let known = was.binary_search_by(|(known, _)| against(known, key)).ok();
        let mut under = known.and_then(|at| walks[at].take());
        let before = known.map(|at| &was[at].1);
        let place = || joined(&path(), key);
        let stored = match known {
            Some(at) => was[at].0.clone(),
            None => key_of(key, path)?,
        };
        let value = differs(value, before, &mut under, &place, depth)?;
        let value = value.or_else(|| before.cloned()).unwrap_or_else(Data::empty);
        entries.push((stored, value, entries.len(), under));
        Ok(())
    };
    let walked = table.for_each::<LuaValue, LuaValue>(|key, value| {
        take(&key, &value).map_err(|no| {
            refused = Some(no);
            stop()
        })
    });
    if let Some(refused) = refused {
        return Err(refused);
    }
    walked.map_err(|error| refuse(path(), &format!("could not be read ({error})")))?;
    entries.sort_by(|(a, ..), (b, ..)| a.order(b));
    walk.0.resize_with(entries.len(), Default::default);
    let place = |(at, (key, value, turn, under))| {
        walk.0[turn] = (at, under);
        (key, value)
    };
    let now: Entries = entries.into_iter().enumerate().map(place).collect();
    Ok((now != *was).then_some(now))
}

fn refuse(path: String, problem: &str) -> Refused {
    Refused { path, problem: problem.to_owned() }
}

/// How many words [`word`] keeps before it begins again: keys a game makes up as it plays
/// would else pile up.
const WORDS: usize = 4096;

/// The text of a key as one memory for every table that has it: a script gives its tables
/// the same few names, and comparing each step's keys then reads those few and no others.
fn word(text: &str) -> Word {
    thread_local! {
        static HELD: RefCell<HashSet<Word>> = RefCell::default();
    }
    HELD.with_borrow_mut(|held| {
        if let Some(word) = held.get(text) {
            return word.clone();
        }
        if held.len() >= WORDS {
            held.clear();
        }
        let word = Word::from(text);
        held.insert(word.clone());
        word
    })
}

/// A key of a table being read, as data.
fn key_of(key: &LuaValue, path: &dyn Fn() -> String) -> Result<DataKey, Refused> {
    Ok(match key {
        LuaValue::Integer(key) => DataKey::Number(*key as f64),
        LuaValue::Number(key) => DataKey::Number(*key),
        LuaValue::String(key) => match key.to_str() {
            Ok(key) => DataKey::Text(word(&key)),
            Err(_) => return Err(refuse(path(), "has a key that is a string but not UTF-8 text")),
        },
        other => {
            let problem = format!("has a {} as a key; a key is a number or a string", other.type_name());
            return Err(refuse(path(), &problem));
        }
    })
}

/// A value of a table being read, as data: `None` when it is `before`. `at` is how a script
/// names it and `under` the walk of the table it is, if it is one.
fn differs(
    value: &LuaValue,
    before: Option<&Data>,
    under: &mut Option<Box<Walk>>,
    at: &dyn Fn() -> String,
    depth: usize,
) -> Result<Option<Data>, Refused> {
    let now = match value {
        LuaValue::Boolean(value) => Data::Bool(*value),
        LuaValue::Integer(value) => Data::Number(*value as f64),
        LuaValue::Number(value) => Data::Number(*value),
        LuaValue::String(value) => {
            if matches!(before, Some(Data::Text(before)) if before.as_bytes() == &*value.as_bytes()) {
                return Ok(None);
            }
            match value.to_str() {
                Ok(value) => Data::Text(value.to_owned()),
                Err(_) => return Err(refuse(at(), "is a string but not UTF-8 text")),
            }
        }
        LuaValue::Table(value) => {
            let under = under.get_or_insert_default();
            let now = match before {
                Some(Data::Table(was)) => changed(value, was, under, at, depth + 1)?,
                _ => {
                    let now = changed(value, &Entries::default(), under, at, depth + 1)?;
                    Some(now.unwrap_or_default())
                }
            };
            return Ok(now.map(Data::Table));
        }
        LuaValue::UserData(value) if value.is::<crate::sound::loops::Handle>() => {
            let id =
                value.borrow::<crate::sound::loops::Handle>().map_err(|e| refuse(at(), &e.to_string()))?.0;
            Data::table(vec![(DataKey::Text(crate::sound::loops::KEY.into()), Data::Number(id as f64))])
        }
        other => return Err(refuse(at(), &format!("is a {}", other.type_name()))),
    };
    Ok((before != Some(&now)).then_some(now))
}

/// Makes the Luau table hold exactly what `data` holds. The table itself stays the same
/// table, so a script that kept a reference to `state` still has it.
pub(crate) fn fill(lua: &Lua, table: &Table, data: &Data) -> mlua::Result<()> {
    table.clear()?;
    let Data::Table(entries) = data else { return Ok(()) };
    for (key, value) in entries {
        put(table, key, made(lua, value)?)?;
    }
    Ok(())
}

fn put(table: &Table, key: &DataKey, value: LuaValue) -> mlua::Result<()> {
    match key {
        DataKey::Number(key) => table.raw_set(*key, value),
        DataKey::Text(key) => table.raw_set(key.as_str(), value),
    }
}

/// The number of the sound loop these entries are the record of, if they are one.
fn sound_loop(entries: &Entries) -> Option<u64> {
    match entries.as_slice() {
        [(DataKey::Text(key), Data::Number(id))] if key == crate::sound::loops::KEY => Some(*id as u64),
        _ => None,
    }
}

/// A stored value made for Luau.
fn made(lua: &Lua, value: &Data) -> mlua::Result<LuaValue> {
    Ok(match value {
        Data::Bool(value) => LuaValue::Boolean(*value),
        Data::Number(value) => LuaValue::Number(*value),
        Data::Text(value) => LuaValue::String(lua.create_string(value)?),
        Data::Numbers(_) => LuaValue::String(lua.create_string(&*value.text().unwrap_or_default())?),
        Data::Table(entries) => match sound_loop(entries) {
            Some(id) => LuaValue::UserData(crate::sound::loops::make(lua, id)?),
            None => {
                let made = lua.create_table()?;
                fill(lua, &made, value)?;
                LuaValue::Table(made)
            }
        },
    })
}

/// [`fill`] for a table that holds `was`: makes it hold `now`, writing what differs. Every
/// table inside is a new one after it, as after `fill`: a copy of the one there, by
/// Luau's `table.clone`, whose entries keep the order Luau walks them in. An error leaves
/// the table to be filled.
pub(crate) fn turn(
    lua: &Lua,
    globals: &Table,
    table: &Table,
    was: &Entries,
    now: &Entries,
) -> mlua::Result<()> {
    let copy = globals.raw_get::<Table>("table")?.raw_get("clone")?;
    turned(lua, table, was, now, &copy)
}

fn turned(lua: &Lua, table: &Table, was: &Entries, now: &Entries, copy: &Function) -> mlua::Result<()> {
    let keyed = was.shared_with(now)
        || was.len() == now.len() && was.iter().zip(now).all(|((was, _), (now, _))| was == now);
    let mut entries = Vec::new();
    for (at, (key, value)) in now.iter().enumerate() {
        let at = if keyed { Some(at) } else { was.binary_search_by(|(known, _)| known.order(key)).ok() };
        let before = at.map(|at| &was[at].1);
        let value = match (before, value) {
            (Some(Data::Table(was)), Data::Table(now))
                if sound_loop(was).is_none() && sound_loop(now).is_none() =>
            {
                let held: Table = match key {
                    DataKey::Number(key) => table.raw_get(*key)?,
                    DataKey::Text(key) => table.raw_get(key.as_str())?,
                };
                let held: Table = copy.call(held)?;
                turned(lua, &held, was, now, copy)?;
                LuaValue::Table(held)
            }
            (Some(before), now) if keyed && !matches!(now, Data::Table(_)) && before == now => continue,
            _ => made(lua, value)?,
        };
        match keyed {
            true => put(table, key, value)?,
            false => entries.push((key, value)),
        }
    }
    if !keyed {
        table.clear()?;
        for (key, value) in entries {
            put(table, key, value)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`turn`] is what a rollback goes by and [`fill`] what stands in when it fails, to the
    /// same end: only this says that it does not fail.
    #[test]
    fn a_table_is_turned_into_another_without_being_filled_again() {
        let lua = Lua::new();
        let table = |text: &str| -> Table { lua.load(text).eval().unwrap() };
        let read = |table: &Table| match capture(table, &|| "state".to_owned()) {
            Ok(Data::Table(entries)) => entries,
            _ => panic!("it is refused"),
        };
        let was = "return { n = 1, a = { 1, 2, { deep = true } }, b = { x = 1 }, gone = {} }";
        let forms = [
            "return { n = 2, a = { 1, 2, { deep = true } }, b = { x = 1 }, gone = {} }",
            "return { n = 1, a = { 1, 2, { deep = false, more = {} } }, b = { x = 1 }, gone = 3 }",
            "return { n = {}, a = { 1, 2, 3, 4 }, b = { x = 1 }, new = { 'text' } }",
            "return {}",
        ];
        for form in forms {
            let (held, now) = (table(was), read(&table(form)));
            let kept: Table = held.raw_get("b").unwrap();
            turn(&lua, &lua.globals(), &held, &read(&held), &now).unwrap();
            assert_eq!(read(&held), now);
            let after = held.raw_get::<Option<Table>>("b").unwrap();
            assert!(after.is_none_or(|after| after.to_pointer() != kept.to_pointer()), "a new table");
        }
    }
}
