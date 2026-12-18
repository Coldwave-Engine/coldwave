//! Headless joint reads and camera projection; writes use ordinary Bone components.
use crate::api::Context;
use mlua::{Lua, Result, Table, Variadic};
use std::{cell::RefCell, rc::Rc};

pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let ctx = Rc::clone(context);
    globals.raw_set(
        "bone",
        lua.create_function(move |_, (entity, name): (f64, String)| {
            let ctx = ctx.borrow();
            let entity = ctx.entity(entity)?;
            let p = ctx.world()?.joint(entity, &name).map_err(mlua::Error::runtime)?;
            Ok(Variadic::from_iter(p.at.into_iter().chain(p.turn).map(|n| f64::from(n as f32))))
        })?,
    )?;
    let screen = lua.create_table()?;
    let ctx = Rc::clone(context);
    screen.raw_set(
        "project",
        lua.create_function(move |_, (entity, x, y, z): (f64, f64, f64, f64)| {
            let ctx = ctx.borrow();
            let entity = ctx.entity(entity)?;
            let [x, y, z] = frost_core::screen_project(ctx.world()?, entity, ctx.size, [x, y, z], &[])
                .map_err(mlua::Error::runtime)?;
            Ok((x, y, z))
        })?,
    )?;
    let ctx = Rc::clone(context);
    screen.raw_set(
        "ray",
        lua.create_function(move |_, (entity, x, y): (f64, f64, f64)| {
            let ctx = ctx.borrow();
            let entity = ctx.entity(entity)?;
            let (at, dir) = frost_core::screen_ray(ctx.world()?, entity, ctx.size, [x, y], &[])
                .map_err(mlua::Error::runtime)?;
            Ok(Variadic::from_iter(at.into_iter().chain(dir)))
        })?,
    )?;
    globals.raw_set("screen", screen)
}
