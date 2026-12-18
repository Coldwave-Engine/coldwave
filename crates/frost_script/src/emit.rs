//! `emit(thing, n)`: lets n of a thing's specks go, as its `Emitter` says they look. It
//! makes one `Burst` through `frost_core::emit`, which C#'s `World.Emit` calls too, so the
//! same emits make the same world in either.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Lua, Result, Table};

use crate::api::{timed, Context};

/// Adds `emit` to `globals`.
pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let ctx = Rc::clone(context);
    let emit = lua.create_function(move |lua, (entity, count): (f64, f64)| {
        let _timed = timed(lua, "emit");
        let mut ctx = ctx.borrow_mut();
        ctx.sign(lua);
        let thing = ctx.entity(entity)?;
        let world = ctx.world_mut()?;
        let made = frost_core::emit(world, thing, count).map_err(mlua::Error::runtime)?;
        ctx.number(made)
    })?;
    globals.raw_set("emit", emit)
}
