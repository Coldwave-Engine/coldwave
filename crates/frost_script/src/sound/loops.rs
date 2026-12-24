//! Loop handles carry only an identity; playback is output, outside script state.
use super::*;
use mlua::{AnyUserData, UserDataMethods};
use std::any::Any;

use crate::rules::{times_of, CUTOFF};

pub(crate) const KEY: &str = "$sound.loop";
/// A loop's identity and the sound context it belongs to, a `RefCell<Context>`. A type of
/// the standard library's alone: mlua writes a userdata type's whole path into the program,
/// and an export under a player's name carries none of the engine's.
pub(crate) type Handle = (u64, Rc<dyn Any>);
fn asked(handle: &Handle, request: impl FnOnce(&Context) -> Result<SoundRequest>) -> Result<()> {
    let context = Rc::clone(&handle.1).downcast::<RefCell<Context>>().expect("a loop's context");
    let request = request(&context.borrow())?;
    ask(&context, request)
}
fn register(lua: &Lua) -> Result<()> {
    lua.register_userdata_type::<Handle>(|methods| {
        methods.add_meta_method(mlua::MetaMethod::Eq, |_, this, other: AnyUserData| {
            Ok(other.borrow::<Handle>().is_ok_and(|other| this.0 == other.0 && Rc::ptr_eq(&this.1, &other.1)))
        });
        methods.add_method("set", |_, this, options: Table| {
            let options = Some(options);
            only("loop:set", &options, &["volume", "pitch", "pan", "at", "cutoff"])?;
            let partial = |key, range| -> Result<Option<f32>> {
                let value: LuaValue = options.as_ref().unwrap().raw_get(key)?;
                if value.is_nil() {
                    Ok(None)
                } else {
                    level("loop:set", key, number(&value), range).map(Some)
                }
            };
            let mut volume = partial("volume", (0.0, 1.0))?;
            let pitch = partial("pitch", (0.25, 4.0))?;
            let mut pan = partial("pan", (-1.0, 1.0))?;
            let cutoff = partial("cutoff", CUTOFF)?;
            let at: LuaValue = options.as_ref().unwrap().raw_get("at")?;
            if !at.is_nil() && pan.is_some() {
                return Err(mlua::Error::runtime("`loop:set` needs either `pan` or `at`, not both."));
            }
            asked(this, |context| {
                if !at.is_nil() {
                    let (place, gain) = placed(context, &options)?;
                    pan = Some(place);
                    if let Some(level) = volume.as_mut() {
                        *level *= gain;
                    }
                }
                Ok(SoundRequest::SetLoop { id: this.0, volume, pitch, pan, cutoff })
            })
        });
        methods.add_method("stop", |_, this, ()| asked(this, |_| Ok(SoundRequest::StopLoop(this.0))));
    })
}
pub(crate) fn make(lua: &Lua, id: u64) -> Result<AnyUserData> {
    let context = lua.app_data_ref::<Rc<RefCell<Context>>>().expect("sound context").clone();
    let handle: Handle = (id, context);
    lua.create_any_userdata(handle)
}
pub(super) fn install(lua: &Lua, sound: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    lua.set_app_data(Rc::clone(context));
    register(lua)?;
    let ctx = Rc::clone(context);
    let looping = lua.create_function(move |lua, (name, options): (LuaString, Option<Table>)| {
        only("sound.loop", &options, &["volume", "pitch", "pan", "at", "times", "cutoff", "player"])?;
        let times: LuaValue =
            options.as_ref().map(|o| o.raw_get("times")).transpose()?.unwrap_or(LuaValue::Nil);
        let times = match (times.is_nil(), number(&times)) {
            (true, _) => 0,
            (false, given) => times_of("sound.loop", given).map_err(mlua::Error::runtime)?,
        };
        let volume = option("sound.loop", &options, "volume", (0.0, 1.0))?;
        let pitch = option("sound.loop", &options, "pitch", (0.25, 4.0))?;
        let cutoff: LuaValue =
            options.as_ref().map(|o| o.raw_get("cutoff")).transpose()?.unwrap_or(LuaValue::Nil);
        let cutoff = match cutoff.is_nil() {
            true => 0.0,
            false => level("sound.loop", "cutoff", number(&cutoff), CUTOFF)?,
        };
        let written: LuaValue =
            options.as_ref().map(|o| o.raw_get("pan")).transpose()?.unwrap_or(LuaValue::Nil);
        let (pan, gain) = if written.is_nil() {
            placed(&ctx.borrow(), &options)?
        } else {
            if options
                .as_ref()
                .is_some_and(|o| !o.raw_get::<LuaValue>("at").unwrap_or(LuaValue::Nil).is_nil())
            {
                return Err(mlua::Error::runtime("`sound.loop` needs either `pan` or `at`, not both."));
            }
            (level("sound.loop", "pan", number(&written), (-1.0, 1.0))?, 1.0)
        };
        let player = player_of("sound.loop", &ctx.borrow(), &options)?;
        let id =
            ctx.borrow().sound_id.checked_add(2).filter(|id| *id < (1 << 53)).ok_or_else(|| {
                mlua::Error::runtime("sound loop identities are exhausted; restart the game.")
            })?;
        ask(
            &ctx,
            SoundRequest::Loop {
                id,
                name: name.to_str()?.to_owned(),
                state: frost_core::LoopState {
                    times,
                    cutoff,
                    player,
                    ..frost_core::LoopState::new(volume * gain, pitch, pan)
                },
            },
        )?;
        ctx.borrow_mut().sound_id = id;
        make(lua, id)
    })?;
    sound.raw_set("loop", looping)
}
