//! `nav.request`, `nav.path` and `nav.cancel`: a script asks for a path round what stands
//! still and reads it at a later step. The host finds no path: an ask and its answer are
//! kept in the world ([`frost_core::nav_ask`]), where the physics answers it by a rule
//! that counts work and never time, so the same game has the same path at the same step
//! on every machine.

use std::cell::RefCell;
use std::rc::Rc;

use frost_core::NavTaken;
use mlua::{Lua, Result, Table, Value as LuaValue, Variadic};

use crate::api::{number, Context};
use crate::rules::NO_MESH;

/// Whether the game is 3D: its `Transform` has a `z`.
fn spatial(ctx: &Rc<RefCell<Context>>) -> bool {
    let ctx = ctx.borrow();
    let Ok(world) = ctx.world() else { return false };
    world.component("Transform").and_then(|transform| world.field(transform, "z")).is_some()
}

/// The number of an ask, as a script was given it.
fn asked(call: &str, written: &LuaValue) -> Result<u32> {
    match number(written) {
        Some(id) if id.fract() == 0.0 && (1.0..=f64::from(u32::MAX)).contains(&id) => Ok(id as u32),
        _ => Err(mlua::Error::runtime(format!("`{call}` needs the number `nav.request` gave."))),
    }
}

/// Installs the `nav` table into `globals`.
pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let nav = lua.create_table()?;
    let ctx = Rc::clone(context);
    let request = lua.create_function(move |lua, given: Variadic<LuaValue>| {
        let call = "nav.request";
        let _timed = crate::api::timed(lua, call);
        let three = spatial(&ctx);
        if three && !ctx.borrow().queries.as_ref().is_some_and(|queries| queries.paths3d()) {
            return Err(mlua::Error::runtime(format!("`{call}{NO_MESH}.")));
        }
        if ctx.borrow().queries.is_none() {
            return Err(mlua::Error::runtime(format!("`{call}` needs physics, which bakes the grid paths are found on from the colliders, and this game has none: no scene of it gives an entity a physics component and its project file has no `[physics]` table. Add `[physics]` to the project file (an empty table will do).")));
        }
        // Two ends, each two numbers, or three in a 3D game.
        let sides = if three { 3 } else { 2 };
        let mut ends = [[0.0f32; 3]; 2];
        for at in 0..2 * sides {
            match given.get(at).and_then(number).filter(|n| n.is_finite()) {
                Some(n) => ends[at / sides][at % sides] = n as f32,
                None => {
                    let takes = if three { "x1, y1, z1, x2, y2, z2" } else { "x1, y1, x2, y2" };
                    return Err(mlua::Error::runtime(format!(
                        "`{call}` takes `{call}({takes})`: where the path starts and where it should end, each a number."
                    )));
                }
            }
        }
        let mut ctx = ctx.borrow_mut();
        Ok(frost_core::nav_ask(ctx.world_mut()?, ends[0], ends[1]))
    })?;
    nav.raw_set("request", request)?;
    let ctx = Rc::clone(context);
    let path = lua.create_function(move |lua, id: LuaValue| {
        let call = "nav.path";
        let _timed = crate::api::timed(lua, call);
        let id = asked(call, &id)?;
        let three = spatial(&ctx);
        let mut ctx = ctx.borrow_mut();
        // A pilot looks at the path and leaves it to the game that asked for it.
        let taken = match ctx.looks {
            true => frost_core::nav_look(ctx.world()?, id),
            false => frost_core::nav_take(ctx.world_mut()?, id),
        };
        let found = match taken {
            NavTaken::Waiting => return Ok((LuaValue::Nil, LuaValue::Nil)),
            NavTaken::Found(found) => found,
            NavTaken::Unknown => {
                return Err(mlua::Error::runtime(format!(
                    "`{call}` was given {id}, which is no path being waited for: its path was read already (it is handed over once: keep the list), it was cancelled, or `nav.request` never gave that number."
                )))
            }
        };
        let points = lua.create_table_with_capacity(found.points.len(), 0)?;
        for [x, y, z] in found.points {
            let point = lua.create_table_with_capacity(0, 3)?;
            point.raw_set("x", x)?;
            point.raw_set("y", y)?;
            if three {
                point.raw_set("z", z)?;
            }
            points.raw_push(point)?;
        }
        Ok((LuaValue::Table(points), LuaValue::Boolean(found.partial)))
    })?;
    nav.raw_set("path", path)?;
    let ctx = Rc::clone(context);
    let cancel = lua.create_function(move |_, id: LuaValue| {
        let id = asked("nav.cancel", &id)?;
        let mut ctx = ctx.borrow_mut();
        Ok(frost_core::nav_cancel(ctx.world_mut()?, id))
    })?;
    nav.raw_set("cancel", cancel)?;
    globals.raw_set("nav", nav)
}
