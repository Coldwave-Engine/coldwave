//! `input.capture(player, on)` and `input.captured(player)`: a game asks for a player's
//! pointer to be captured (hidden and held, its motion read as `MouseDeltaX` and
//! `MouseDeltaY`), which is world state; and reads whether the device holds it so, which
//! is recorded input, since a person or a browser may refuse it. And `input.person(player)`,
//! recorded input too: whether a person plays that player.

use crate::api::Context;
use mlua::{Lua, Result, Table};
use std::{cell::RefCell, rc::Rc};

pub(crate) fn install(lua: &Lua, input: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let ctx = Rc::clone(context);
    input.raw_set(
        "capture",
        lua.create_function(move |lua, (player, on): (f64, Option<bool>)| {
            let _span = crate::api::timed(lua, "input.capture");
            let mut ctx = ctx.borrow_mut();
            let player = ctx.player(player)?;
            ctx.world_mut()?.capture(player, on.unwrap_or(true));
            Ok(())
        })?,
    )?;
    let ctx = Rc::clone(context);
    input.raw_set(
        "captured",
        lua.create_function(move |_, player: f64| {
            let ctx = ctx.borrow();
            let player = ctx.player(player)?;
            Ok(ctx.frame.captured(player))
        })?,
    )?;
    let ctx = Rc::clone(context);
    input.raw_set(
        "person",
        lua.create_function(move |_, player: f64| {
            let ctx = ctx.borrow();
            let player = ctx.player(player)?;
            Ok(ctx.frame.person(player))
        })?,
    )?;
    Ok(())
}
