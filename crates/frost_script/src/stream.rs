//! Loaded-place reads and explicit holds use the same state as the stepper.
use crate::api::Context;
use mlua::{Lua, Result, Table};
use std::{cell::RefCell, rc::Rc};

pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let stream = lua.create_table()?;
    let ctx = Rc::clone(context);
    stream.raw_set(
        "loaded",
        lua.create_function(move |lua, (x, z): (f64, f64)| {
            let _span = crate::api::timed(lua, "stream.loaded");
            frost_core::stream_loaded(ctx.borrow().world()?, x, z).map_err(mlua::Error::runtime)
        })?,
    )?;
    let ctx = Rc::clone(context);
    stream.raw_set(
        "hold",
        lua.create_function(move |lua, (x, z, on): (f64, f64, Option<bool>)| {
            let _span = crate::api::timed(lua, "stream.hold");
            frost_core::stream_hold(ctx.borrow_mut().world_mut()?, x, z, on.unwrap_or(true))
                .map_err(mlua::Error::runtime)
        })?,
    )?;
    globals.raw_set("stream", stream)
}
