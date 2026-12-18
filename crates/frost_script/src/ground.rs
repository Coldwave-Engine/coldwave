//! `ground.at(x, z)`: the ground under a point of a 3D world, as the protocol's
//! `ground.at` answers it (the host is handed the one [`frost_core::Grounds`] both ask).

use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Lua, Result, Table, Value as LuaValue};

use crate::api::Context;

pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let ground = lua.create_table()?;
    let ctx = Rc::clone(context);
    let at = lua.create_function(move |lua, (x, z): (LuaValue, LuaValue)| {
        let call = "ground.at";
        let _timed = crate::api::timed(lua, call);
        let metres = |what: &str, given: &LuaValue| match given {
            LuaValue::Integer(n) => Ok(*n as f64),
            LuaValue::Number(n) if n.is_finite() => Ok(*n),
            _ => Err(mlua::Error::runtime(format!("`{call}` needs {what} to be a number of metres."))),
        };
        let (x, z) = (metres("x", &x)?, metres("z", &z)?);
        let grounds = ctx.borrow().grounds.clone();
        let Some(grounds) = grounds else { return Ok(LuaValue::Nil) };
        let found = {
            let ctx = ctx.borrow();
            grounds.at(ctx.world()?, x, z)
        };
        let Some(found) = found else { return Ok(LuaValue::Nil) };
        let row = lua.create_table()?;
        row.raw_set("entity", ctx.borrow_mut().number(found.entity)?)?;
        row.raw_set("height", found.height)?;
        for (name, value) in ["nx", "ny", "nz"].into_iter().zip(found.normal) {
            row.raw_set(name, f64::from(value))?;
        }
        let layers = lua.create_table()?;
        for weight in found.layers {
            layers.raw_push(f64::from(weight))?;
        }
        row.raw_set("layers", layers)?;
        Ok(LuaValue::Table(row))
    })?;
    ground.raw_set("at", at)?;
    globals.raw_set("ground", ground)
}
