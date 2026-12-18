//! A 3D game's placing and turning: `place`, which writes where a thing is and how it is
//! turned in one call, and `quat`, the turns a script makes without quaternion algebra of
//! its own. Every number is worked in 64 bits with `frost_core::quat` (sines from `libm`, the
//! same bits on every machine and in a browser) and rounded to the 32 bits a field holds
//! as it is written, as `set` rounds.

use std::cell::RefCell;
use std::rc::Rc;

use frost_core::{quat, Value};
use mlua::{Lua, Result, Table};

use crate::api::Context;

type Four = (f64, f64, f64, f64);

fn four(q: quat::Quat) -> Four {
    (q[0], q[1], q[2], q[3])
}

/// Adds `place` and `quat` to `globals`.
pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let ctx = Rc::clone(context);
    #[allow(clippy::type_complexity)]
    let place = lua.create_function(
        move |lua, (entity, x, y, z, qx, qy, qz, qw): (f64, f64, f64, f64, f64, f64, f64, f64)| {
            let mut ctx = ctx.borrow_mut();
            ctx.sign(lua);
            let entity = ctx.entity(entity)?;
            let placed = ctx.names.borrow_mut().place(ctx.world()?);
            let (transform, handles) = placed.ok_or_else(|| {
                mlua::Error::runtime(
                    "`place` is for a 3D game, whose `Transform` has `z` and a turn: write `space = \"3d\"` at the top of the project file, or `set` x and y in a 2D game.",
                )
            })?;
            let world = ctx.world_mut()?;
            if !world.has(entity, transform) {
                return Err(mlua::Error::runtime(
                    "the entity has no `Transform` to place: give it one (`spawn(\"Transform\", ...)`) first.",
                ));
            }
            for (handle, number) in handles.into_iter().zip([x, y, z, qx, qy, qz, qw]) {
                world.put(entity, handle, &Value::F32(number as f32));
            }
            Ok(())
        },
    )?;
    globals.raw_set("place", place)?;
    let ctx = Rc::clone(context);
    let placed = lua.create_function(move |_, entity: f64| {
        let ctx = ctx.borrow();
        let entity = ctx.entity(entity)?;
        let world = ctx.world()?;
        let place = world.place(entity).ok_or_else(|| {
            mlua::Error::runtime("`placed` needs an entity with a `Transform`: give it one first.")
        })?;
        let spatial =
            world.component("Transform").and_then(|transform| world.field(transform, "qw")).is_some();
        // Rounded to the 32 bits a field holds, as `get` answers.
        let short = |number: f64| f64::from(number as f32);
        let [x, y, z] = place.at.map(short);
        Ok(mlua::Variadic::from_iter(match spatial {
            true => vec![
                x,
                y,
                z,
                short(place.turn[0]),
                short(place.turn[1]),
                short(place.turn[2]),
                short(place.turn[3]),
            ],
            // `libm`'s atan2, the same bits natively and in a browser: a script may keep it.
            false => vec![x, y, short(2.0 * quat::angle(place.turn[2], place.turn[3]).to_degrees())],
        }))
    })?;
    globals.raw_set("placed", placed)?;

    let turns = lua.create_table()?;
    let turn =
        lua.create_function(|_, (yaw, pitch, roll): (f64, f64, f64)| Ok(four(quat::turn(yaw, pitch, roll))))?;
    turns.raw_set("turn", turn)?;
    let look = lua.create_function(|_, (x, y, z): (f64, f64, f64)| Ok(four(quat::look(x, y, z))))?;
    turns.raw_set("look", look)?;
    let mul =
        lua.create_function(|_, (a, b, c, d, e, f, g, h): (f64, f64, f64, f64, f64, f64, f64, f64)| {
            Ok(four(quat::mul([a, b, c, d], [e, f, g, h])))
        })?;
    turns.raw_set("mul", mul)?;
    #[allow(clippy::type_complexity)]
    let slerp = lua.create_function(
        |_, (a, b, c, d, e, f, g, h, t): (f64, f64, f64, f64, f64, f64, f64, f64, f64)| {
            Ok(four(quat::slerp([a, b, c, d], [e, f, g, h], t)))
        },
    )?;
    turns.raw_set("slerp", slerp)?;
    let rotate = lua.create_function(|_, (a, b, c, d, x, y, z): (f64, f64, f64, f64, f64, f64, f64)| {
        let [x, y, z] = quat::rotate([a, b, c, d], [x, y, z]);
        Ok((x, y, z))
    })?;
    turns.raw_set("rotate", rotate)?;
    globals.raw_set("quat", turns)?;
    Ok(())
}
