//! `tuning`: the numbers of the project's `[tuning]` table, read by name.
//!
//! `tuning.jump` is the value the project file gives `jump`, or the one a tool set in
//! its place. A name the project does not have stops the step, so a misspelt one is
//! not a quiet nil; a script cannot write one.
//!
//! The script reference has one row for this and no more: it is held to a budget of
//! tokens that was all but spent. The rest is said where a tool's author reads:
//! `AGENTS.md`, `frost protocol tuning.set`, and the errors here, which name the table
//! and show an entry.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Lua, LuaString, Result, Table, Value as LuaValue};

use crate::api::Context;

/// Installs the `tuning` table into `globals`.
pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let ctx = Rc::clone(context);
    let read = lua.create_function(move |_, (_, name): (LuaValue, LuaString)| {
        let (ctx, name) = (ctx.borrow(), name.to_str()?);
        match ctx.tuning.iter().find(|(known, _)| *known == *name) {
            Some((_, value)) => Ok(*value),
            None => {
                let names: Vec<&str> = ctx.tuning.iter().map(|(known, _)| known.as_str()).collect();
                let have = if names.is_empty() { "none".to_owned() } else { names.join(", ") };
                Err(mlua::Error::runtime(format!(
                    "there is no tuning value named \"{}\". The project's: {have}. A tuning value is a number under `[tuning]` in the project file, as `{} = 1`.",
                    &*name, &*name
                )))
            }
        }
    })?;
    let write = lua.create_function(|_, (_, name, _): (LuaValue, LuaValue, LuaValue)| -> Result<()> {
        Err(mlua::Error::runtime(format!(
            "`tuning.{}` cannot be written by a script. Its value is the project file's, under `[tuning]`; keep what changes while the game runs in `state`.",
            name.to_string()?
        )))
    })?;
    let meta = lua.create_table()?;
    meta.raw_set("__index", read)?;
    meta.raw_set("__newindex", write)?;
    meta.raw_set("__metatable", false)?;
    let tuning = lua.create_table()?;
    tuning.set_metatable(Some(meta))?;
    globals.raw_set("tuning", tuning)
}
