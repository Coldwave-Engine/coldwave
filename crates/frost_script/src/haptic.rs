//! `haptic.play` and `haptic.on`: a buzz in the player's hand. A request is written down
//! beside the sounds, and like them is in no world and no checksum; whoever has a window
//! hands it to the system.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use frost_core::{Haptic, SoundRequest};
use mlua::{Lua, Result, Table, Value as LuaValue};

use crate::api::Context;
use crate::sound::{ask, only, player_of};

/// Installs the `haptic` table into `globals`.
pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let haptic = lua.create_table()?;
    let ctx = Rc::clone(context);
    let play = lua.create_function(move |_, (kind, options): (LuaValue, Option<Table>)| {
        // Anything but a kind's name is no kind, and is said back as written.
        let name = kind.to_string().unwrap_or_default();
        let kind = Haptic::named("haptic.play", &name).map_err(mlua::Error::runtime)?;
        only("haptic.play", &options, &["player"])?;
        let player = player_of("haptic.play", &ctx.borrow(), &options)?;
        if ctx.borrow().haptics_off.get() {
            return Ok(());
        }
        ask(&ctx, SoundRequest::Haptic(kind, player))
    })?;
    haptic.raw_set("play", play)?;
    let ctx = Rc::clone(context);
    let on = lua.create_function(move |_, on: LuaValue| {
        let ctx = ctx.borrow();
        let off = &ctx.haptics_off;
        match on {
            LuaValue::Nil => {}
            LuaValue::Boolean(on) => off.set(!on),
            _ => return Err(mlua::Error::runtime(
                "`haptic.on` needs true or false, or nothing to answer whether the game's haptics are on.",
            )),
        }
        Ok(!off.get())
    })?;
    haptic.raw_set("on", on)?;
    globals.raw_set("haptic", haptic)
}

impl crate::ScriptHost {
    /// Gives the scripts the switch `haptic.on` turns: true while the game's haptics are
    /// off. A game in both languages gives its two hosts one.
    pub fn set_haptics(&mut self, off: Rc<Cell<bool>>) {
        self.context.borrow_mut().haptics_off = off;
    }
}
