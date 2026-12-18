//! `save.get`, `save.set`, `save.delete` and `save.slots`: what a script keeps from one
//! run of the game to the next. The host does not know where: the game hands it a
//! [`frost_core::Saves`], and this file only carries tables to and from it, the way
//! `state` is carried to and from the world. Nothing here reaches a file.

use std::cell::RefCell;
use std::rc::Rc;

use frost_core::Saves;
use mlua::{Lua, LuaString, Result, Table, Value as LuaValue};

use crate::api::Context;
use crate::state;

fn keeper(context: &Rc<RefCell<Context>>, call: &str) -> Result<Rc<dyn Saves>> {
    context.borrow().saves.clone().ok_or_else(|| {
        mlua::Error::runtime(format!(
            "`{call}` needs somewhere to keep saves, and this program gave the scripts none."
        ))
    })
}

/// Where a call to `save` was made, for its error: the line that called and the lines
/// that called that, nearest first, when it has callers. The error's own line is the
/// game script's that was running, which is not where the call is when a library made it.
fn called(lua: &Lua) -> String {
    let mut lines = Vec::new();
    for level in 1..12 {
        let at = lua.inspect_stack(level, |frame| {
            let source = frame.source();
            let file = source.short_src.filter(|_| source.what != "C")?;
            Some(format!("{file} line {}", frame.current_line()?))
        });
        match at {
            Some(Some(line)) if lines.len() < 4 => lines.push(line),
            Some(_) => {}
            None => break,
        }
    }
    // One line is the error's own: it has no callers to add.
    match lines.len() > 1 {
        true => format!(" Called at {}.", lines.join(", from ")),
        false => String::new(),
    }
}

/// An error of a call to `save`, with where the call was made.
fn refused(lua: &Lua, problem: String) -> mlua::Error {
    mlua::Error::runtime(problem + &called(lua))
}

/// Installs the `save` table into `globals`.
pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let save = lua.create_table()?;

    let ctx = Rc::clone(context);
    let get = lua.create_function(move |lua, slot: LuaString| {
        let _timed = crate::api::timed(lua, "save.get");
        let kept = keeper(&ctx, "save.get")?.get(&slot.to_str()?).map_err(|problem| refused(lua, problem))?;
        let Some(kept) = kept else { return Ok(LuaValue::Nil) };
        // A table of the script's own each time: changing it changes no save.
        let table = lua.create_table()?;
        state::fill(lua, &table, &kept)?;
        Ok(LuaValue::Table(table))
    })?;
    save.raw_set("get", get)?;

    let ctx = Rc::clone(context);
    let set = lua.create_function(move |lua, (slot, data): (LuaString, LuaValue)| {
        let _timed = crate::api::timed(lua, "save.set");
        let LuaValue::Table(data) = data else {
            let given = if crate::api::number(&data).is_some() { "number" } else { data.type_name() };
            return Err(refused(lua, format!(
                "`save.set` keeps a table, like save.set(\"profile\", {{ best = 120 }}), but was given a {given}. To empty a slot: save.delete."
            )));
        };
        let slot = slot.to_str()?;
        let data = state::capture(&data, &|| "data".to_owned(), 0).map_err(|unfit| {
            let problem = format!(
                "the slot \"{}\" cannot hold `{}`: it {}. A save holds numbers, strings, true or false, and tables of those.",
                &*slot, unfit.path, unfit.problem
            );
            refused(lua, problem)
        })?;
        keeper(&ctx, "save.set")?.set(&slot, data).map_err(|problem| refused(lua, problem))
    })?;
    save.raw_set("set", set)?;

    let ctx = Rc::clone(context);
    let delete = lua.create_function(move |lua, slot: LuaString| {
        let _timed = crate::api::timed(lua, "save.delete");
        keeper(&ctx, "save.delete")?.delete(&slot.to_str()?).map_err(|problem| refused(lua, problem))
    })?;
    save.raw_set("delete", delete)?;

    let ctx = Rc::clone(context);
    let slots = lua.create_function(move |lua, ()| {
        let _timed = crate::api::timed(lua, "save.slots");
        lua.create_sequence_from(keeper(&ctx, "save.slots")?.slots())
    })?;
    save.raw_set("slots", slots)?;
    globals.raw_set("save", save)
}
