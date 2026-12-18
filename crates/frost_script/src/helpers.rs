//! `timer`, `play` and `tagged`: what nearly every game wrote for itself, named as a
//! person new to the engine reaches for it. Each is made of what the world has already:
//! a timer is a `Tween` of no field, which animation counts down and which sends a plain
//! event; `play` writes a `Clip` (2D) or a `Pose` (3D); `tagged` reads `Tags.list`.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Lua, LuaString, Result, Table, Value as LuaValue};

use crate::api::{world_error, Context};
use crate::rules::{play_writes, tagged_things, timer_values};

/// Adds `timer`, `play` and `tagged` to `globals`.
pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let ctx = Rc::clone(context);
    let timer = lua.create_function(move |lua, (seconds, event, third, fourth): (f64, LuaString, LuaValue, LuaValue)| {
        let mut ctx = ctx.borrow_mut();
        ctx.sign(lua);
        let (about, options) = match (&third, &fourth) {
            (LuaValue::Table(options), _) => (None, Some(options.clone())),
            (LuaValue::Nil, LuaValue::Table(options)) => (None, Some(options.clone())),
            (LuaValue::Nil, _) => (None, None),
            (thing, options) => {
                let thing = crate::api::number(thing).ok_or_else(|| {
                    mlua::Error::runtime("`timer(seconds, \"event\", entity?, { loop = true })`: the third is the entity the event is about, or the options. See `frost reference timer`.")
                })?;
                (Some(ctx.entity(thing)?), if let LuaValue::Table(options) = options { Some(options.clone()) } else { None })
            }
        };
        if !(seconds.is_finite() && seconds > 0.0) {
            return Err(mlua::Error::runtime(format!("`timer` was given {seconds} seconds: a timer waits a number of seconds above 0. See `frost reference timer`.")));
        }
        let looped = match options.as_ref().map(|options| options.get::<LuaValue>("loop")).transpose()? {
            None | Some(LuaValue::Nil) | Some(LuaValue::Boolean(false)) => "",
            Some(LuaValue::Boolean(true)) => "restart",
            Some(LuaValue::String(word)) if word.as_bytes() == b"restart" => "restart",
            Some(_) => return Err(mlua::Error::runtime("a timer's `loop` is true or false. See `frost reference timer`.")),
        };
        let (names, world) = (&ctx.names, ctx.world()?);
        let (kind, fields) = names.borrow_mut().tween(world).ok_or_else(|| {
            mlua::Error::runtime("this game was built without animation, which counts timers down. Build the player with its `anim` feature.")
        })?;
        let event = event.to_str()?.to_owned();
        if event.is_empty() {
            return Err(mlua::Error::runtime("`timer` sends an event when it rings: name it, `timer(2, \"spawn\")`. See `frost reference timer`."));
        }
        let values = timer_values(about, seconds as f32, looped, &event);
        let world = ctx.world_mut()?;
        let made = world.spawn();
        let _ = world.insert(made, kind);
        for (field, value) in fields.into_iter().zip(&values) {
            world.put(made, field, value);
        }
        ctx.number(made)
    })?;
    globals.raw_set("timer", timer)?;

    let ctx = Rc::clone(context);
    let play = lua.create_function(move |lua, (thing, clip, options): (f64, LuaString, Option<Table>)| {
        let mut ctx = ctx.borrow_mut();
        ctx.sign(lua);
        let thing = ctx.entity(thing)?;
        let fade: Option<f32> = options.map(|options| options.get("fade")).transpose()?.flatten();
        let clip = clip.to_str()?.to_owned();
        let writes = play_writes(ctx.world()?, thing, &clip, fade).map_err(mlua::Error::runtime)?;
        let world = ctx.world_mut()?;
        for (part, field, value) in writes {
            let kind = world.component(part).expect("found as the writes were made");
            world.set(thing, kind, field, value).map_err(world_error)?;
        }
        Ok(())
    })?;
    globals.raw_set("play", play)?;

    let ctx = Rc::clone(context);
    let tagged = lua.create_function(move |lua, tag: LuaString| {
        let mut ctx = ctx.borrow_mut();
        let things = tagged_things(ctx.world()?, &tag.to_str()?);
        let numbers = things.into_iter().map(|thing| ctx.number(thing)).collect::<Result<Vec<f64>>>()?;
        lua.create_sequence_from(numbers)
    })?;
    globals.raw_set("tagged", tagged)
}
