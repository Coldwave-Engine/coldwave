//! `ui.focus`: a script names the node that should have the interface's focus, and
//! `ui.focused` answers which has it, as the interface keeps it in the world. The host
//! does not know the interface: it leaves the request in the world, where the interface
//! finds it at the end of the step. And `frame.size` and `frame.safe`, for a script that
//! places things by the frame's edges, and `frame.background`; and `frame.fps` and
//! `frame.scale` and `frame.tier`, what the game asks of the display, which are not the world's.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Lua, Result, Table, Value as LuaValue};

use crate::api::{number, Context};

pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let ui = lua.create_table()?;
    let ctx = Rc::clone(context);
    let focus = lua.create_function(move |_, node: LuaValue| {
        let Some(node) = number(&node) else {
            return Err(mlua::Error::runtime(
                "`ui.focus` needs an entity: the node that should have the focus, as `find` gives it.",
            ));
        };
        let mut ctx = ctx.borrow_mut();
        let node = ctx.entity(node)?;
        frost_core::ask_focus(ctx.world_mut()?, node);
        Ok(())
    })?;
    ui.raw_set("focus", focus)?;
    let ctx = Rc::clone(context);
    let focused = lua.create_function(move |_, ()| {
        let mut ctx = ctx.borrow_mut();
        let Some(read) = ctx.focused.clone() else { return Ok(None) };
        let Some(node) = read.focused(ctx.world()?) else { return Ok(None) };
        ctx.number(node).map(Some)
    })?;
    ui.raw_set("focused", focused)?;
    let ctx = Rc::clone(context);
    ui.raw_set("measure", lua.create_function(move |_, (text, style): (String, Option<String>)| {
        let ctx = ctx.borrow();
        let style = style.as_deref().unwrap_or("");
        ctx.measure.as_ref().and_then(|metrics| metrics.measure(&text, style))
            .ok_or_else(|| mlua::Error::runtime(format!("`ui.measure` cannot measure style `{style}`. Use a style declared under [fonts], or omit it for the built-in font.")))
    })?)?;
    globals.raw_set("ui", ui)?;
    let frame = lua.create_table()?;
    let ctx = Rc::clone(context);
    frame.raw_set("size", lua.create_function(move |_, ()| Ok(ctx.borrow().size))?)?;
    let ctx = Rc::clone(context);
    frame.raw_set(
        "safe",
        lua.create_function(move |_, ()| {
            let [left, right, top, bottom] = ctx.borrow().safe;
            Ok((left, right, top, bottom))
        })?,
    )?;
    let ctx = Rc::clone(context);
    frame.raw_set(
        "background",
        lua.create_function(move |_, colour: LuaValue| {
            let colour =
                number(&colour).filter(|n| n.fract() == 0.0 && (0.0..=f64::from(0xff_ffff)).contains(n));
            let colour = colour.ok_or_else(|| {
                mlua::Error::runtime(
                    "`frame.background` needs a colour as a whole number 0xRRGGBB, like 0x101820.",
                )
            })?;
            let mut ctx = ctx.borrow_mut();
            ctx.world_mut()?.set_state(frost_core::FRAME_BACKGROUND, frost_core::Data::Number(colour));
            Ok(())
        })?,
    )?;
    // With no argument each answers what the game asks now; with one it asks that first.
    // What a screen makes of it is never read, so a recorded run reads what it read.
    let ctx = Rc::clone(context);
    frame.raw_set(
        "fps",
        lua.create_function(move |_, fps: LuaValue| {
            let mut ctx = ctx.borrow_mut();
            ctx.world()?;
            if !fps.is_nil() {
                let asked = number(&fps).unwrap_or(f64::NAN);
                ctx.display.fps =
                    frost_core::Display::fps_of("`frame.fps`", asked).map_err(mlua::Error::runtime)?;
            }
            Ok(ctx.display.fps)
        })?,
    )?;
    let ctx = Rc::clone(context);
    frame.raw_set(
        "scale",
        lua.create_function(move |_, scale: LuaValue| {
            let mut ctx = ctx.borrow_mut();
            ctx.world()?;
            if !scale.is_nil() {
                let asked = number(&scale).unwrap_or(f64::NAN);
                ctx.display.scale =
                    frost_core::Display::scale_of("`frame.scale`", asked).map_err(mlua::Error::runtime)?;
            }
            Ok(ctx.display.scale)
        })?,
    )?;
    // A tier asks for all it names at once: its cap, its scale and what it is drawn with.
    let ctx = Rc::clone(context);
    frame.raw_set(
        "tier",
        lua.create_function(move |_, tier: LuaValue| {
            let mut ctx = ctx.borrow_mut();
            ctx.world()?;
            if !tier.is_nil() {
                // Anything but a tier's name is no tier, and is said back as written.
                let name = tier.to_string().unwrap_or_default();
                ctx.display = frost_core::Display::tier_of("`frame.tier`", &ctx.tiers, &name)
                    .map_err(mlua::Error::runtime)?;
            }
            Ok(ctx.display.tier_in(&ctx.tiers).map(str::to_owned))
        })?,
    )?;
    globals.raw_set("frame", frame)
}

impl crate::ScriptHost {
    /// Tells the scripts the project's quality tiers: what `frame.tier` asks among.
    pub fn set_tiers(&mut self, tiers: Vec<(String, frost_core::Display)>) {
        self.context.borrow_mut().tiers = tiers;
    }
}

impl crate::ScriptHost {
    /// Lets `ui.focused()` ask the interface; with none given it answers nil.
    pub fn set_focused(&mut self, focused: Rc<dyn frost_core::Focused>) {
        self.context.borrow_mut().focused = Some(focused);
    }
}
