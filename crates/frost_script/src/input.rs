//! `input`: what the players do this step, by the project's action names. A script reads
//! actions, never a device, so a recording, a test and a protocol client drive a game
//! alike. `input.just_pressed` and `input.just_released` hold this step's input against
//! the step before's, which the host is handed with it: both are input, so a replay, a
//! snapshot put back and a rollback answer them as the game first did.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Lua, LuaString, Result, Table, Value as LuaValue};

use crate::api::Context;

/// Adds `input` to `globals`.
pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let input = lua.create_table()?;
    let ctx = Rc::clone(context);
    let get = lua.create_function(move |lua, (first, second): (LuaValue, LuaValue)| {
        let (player, action) = ordered(lua, &ctx, "get", first, second)?;
        let ctx = ctx.borrow();
        let (player, action) = ctx.action(player, &action)?;
        Ok(ctx.frame.get(player, action))
    })?;
    input.raw_set("get", get)?;

    let ctx = Rc::clone(context);
    let held = lua.create_function(move |lua, (first, second): (LuaValue, LuaValue)| {
        let (player, action) = ordered(lua, &ctx, "held", first, second)?;
        let ctx = ctx.borrow();
        let (player, action) = ctx.action(player, &action)?;
        Ok(ctx.frame.held(player, action))
    })?;
    input.raw_set("held", held)?;

    // True only on the step the action's state changes: down this step and not the step
    // before, or the other way round.
    for (name, down) in [("just_pressed", true), ("just_released", false)] {
        let ctx = Rc::clone(context);
        let changed = lua.create_function(move |_, (action, player): (LuaString, Option<f64>)| {
            let ctx = ctx.borrow();
            let (player, action) = ctx.action(player.unwrap_or(0.0), &action)?;
            let (now, before) = (ctx.frame.held(player, action), ctx.before.held(player, action));
            Ok(now == down && before != down)
        })?;
        input.raw_set(name, changed)?;
    }

    let ctx = Rc::clone(context);
    input.raw_set(
        "keys",
        lua.create_function(move |lua, (action, player): (LuaString, Option<f64>)| {
            let ctx = ctx.borrow();
            let (player, action) = ctx.action(player.unwrap_or(0.0), &action)?;
            let keys = frost_core::input_keys(&ctx.bindings, &ctx.frame, player, ctx.map.name(action));
            lua.create_sequence_from(keys)
        })?,
    )?;
    crate::capture::install(lua, &input, context)?;
    globals.raw_set("input", input)
}

/// The player and the action of `input.get` and `input.held`: `("action", player?)`, the
/// player 0 when left out. The order before, `(player, "action")`, still works and is said
/// once as `W0314`; anything else is refused naming the order.
fn ordered(
    lua: &Lua,
    ctx: &Rc<RefCell<Context>>,
    call: &str,
    first: LuaValue,
    second: LuaValue,
) -> Result<(f64, LuaString)> {
    match (first, second) {
        (LuaValue::String(action), LuaValue::Nil) => Ok((0.0, action)),
        (LuaValue::String(action), player) => match crate::api::number(&player) {
            Some(player) => Ok((player, action)),
            None => Err(refused(call)),
        },
        (player, LuaValue::String(action)) => match crate::api::number(&player) {
            Some(player) => {
                let old = format!("input.{call}(player, \"action\")");
                let new = format!("input.{call}(\"action\", player)");
                crate::renamed::said(lua, &mut ctx.borrow_mut(), &old, &new);
                Ok((player, action))
            }
            None => Err(refused(call)),
        },
        _ => Err(refused(call)),
    }
}

fn refused(call: &str) -> mlua::Error {
    mlua::Error::runtime(format!(
        "`input.{call}` takes the action's name first, then the player (0 when left out): `input.{call}(\"jump\")`, `input.{call}(\"move_x\", 1)`. See `frost reference input.{call}`."
    ))
}
