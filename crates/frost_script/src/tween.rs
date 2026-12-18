//! `tween`: a script's way to start a change the animation system carries out. It only
//! spawns an entity with a `Tween` component, which a game built with animation
//! declares; this crate knows the component by its name and field names, as scripts know
//! `Transform`, and nothing of the crate that steps it.

use std::cell::RefCell;
use std::rc::Rc;

use frost_core::Value;
use mlua::{Lua, LuaString, Result, Table};

use crate::api::Context;

/// Adds `tween` to `globals`.
pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let ctx = Rc::clone(context);
    let tween = lua.create_function(
        move |lua,
              (entity, component, field, to, seconds, options): (
            f64,
            LuaString,
            LuaString,
            f32,
            f32,
            Option<Table>,
        )| {
            let _timed = crate::api::timed(lua, "tween");
            let mut ctx = ctx.borrow_mut();
            ctx.sign(lua);
            let target = ctx.entity(entity)?;
            let (names, world) = (&ctx.names, ctx.world()?);
            let tween = names.borrow_mut().tween(world).ok_or_else(|| {
                mlua::Error::runtime(
                    "this game was built without animation, so `tween` does nothing here. Build the player with its `anim` feature.",
                )
            })?;
            let held = names.borrow_mut().component(world, &component).ok_or_else(|| {
                let declared: Vec<&str> = world.components().map(|c| world.schema(c).name()).collect();
                let name = component.to_string_lossy();
                mlua::Error::runtime(format!(
                    "no component is named \"{name}\", so there is nothing to tween.{}",
                    frost_core::meant::did_you_mean(&name, declared)
                ))
            })?;
            let known = names.borrow_mut().field(world, held, &field);
            let (component, field) = (component.to_str()?, field.to_str()?);
            let now = match known.and_then(|known| world.value(target, known)) {
                Some(Value::F32(now)) => now,
                Some(Value::I32(now)) => now as f32,
                Some(Value::F64(now)) => now as f32,
                Some(Value::U32(now)) => now as f32,
                Some(_) => {
                    return Err(mlua::Error::runtime(format!(
                        "`{}.{}` is not a number, and a tween changes numbers only.",
                        &*component, &*field
                    )))
                }
                None => {
                    return Err(mlua::Error::runtime(format!(
                        "the entity has no `{}.{}` to tween. Give it the component first, and check the field's name.",
                        &*component, &*field
                    )))
                }
            };
            let text = |key: &str, otherwise: &str| -> Result<String> {
                let written: Option<String> = options.as_ref().map(|options| options.get(key)).transpose()?.flatten();
                Ok(written.unwrap_or_else(|| otherwise.to_owned()))
            };
            let from: Option<f32> = options.as_ref().map(|options| options.get("from")).transpose()?.flatten();
            // In the order of `names::TWEEN`.
            let values = [
                Value::I32(target.index() as i32),
                Value::I32(target.generation() as i32),
                Value::Str(component.to_string()),
                Value::Str(field.to_string()),
                Value::F32(from.unwrap_or(now)),
                Value::F32(to),
                Value::F32(seconds),
                Value::Str(text("ease", "linear")?),
                Value::Str(text("loop", "")?),
                Value::Str(text("done", "")?),
            ];
            let (kind, fields) = tween;
            let mut fields = fields.into_iter();
            let values = values.map(|value| (fields.next().expect("a field for each value"), value));
            let world = ctx.world_mut()?;
            let made = world.spawn();
            // A new entity takes a component the world has, and these are its fields.
            let _ = world.insert_holding(made, kind, values);
            ctx.number(made)
        },
    )?;
    globals.raw_set("tween", tween)
}
