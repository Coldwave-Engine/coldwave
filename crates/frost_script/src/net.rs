//! `net.host`, `net.join`, `net.cancel`, `net.state` and `net.player`: what a game's own
//! menu asks of the network and is told of it (`docs/multiplayer.md`). The requests are
//! output, as sounds are: written down here and done by the program after the step,
//! never in the world. What `net.state` answers the program set before the step.
//!
//! Once the game plays with peers, every peer plays the same steps and must come to the
//! same world, so a script is told nothing that differs between them: `net.state`,
//! `net.player` and the requests are refused then (`E0544`). `net.window` is a number of
//! the project's, and answers always.

use std::cell::RefCell;
use std::rc::Rc;

use frost_core::{NetPhase, NetRequest, NetState};
use mlua::{Lua, Result, Table, Value as LuaValue};

use crate::rules::{ask, playing};

/// What scripts asked of the network and the host has not handed on yet, and where this
/// machine stands with it as the host was last told.
#[derive(Default)]
pub(crate) struct Asked {
    pub(crate) asked: Vec<NetRequest>,
    pub(crate) state: NetState,
    /// What scripts said to the page (`page.rs`).
    #[cfg(feature = "page")]
    pub(crate) page: Vec<frost_core::PageSaid>,
}

/// An address given, or none.
fn address(call: &str, given: &LuaValue) -> Result<Option<String>> {
    match given {
        LuaValue::Nil => Ok(None),
        LuaValue::String(text) => Ok(Some(text.to_str()?.to_owned())),
        _ => Err(mlua::Error::runtime(format!(
            "`{call}` needs an address as text, IP:PORT (\"127.0.0.1:7170\") or a room's code (\"K7MX2Q\"), or nothing for the project's `[net] relay` or `address`."
        ))),
    }
}

/// Installs the `net` table into `globals`.
pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Asked>>) -> Result<()> {
    let net = lua.create_table()?;
    let request = |call: &'static str, make: fn(Option<String>) -> NetRequest| {
        let ctx = Rc::clone(context);
        lua.create_function(move |_, given: LuaValue| {
            let at = address(call, &given)?;
            let ctx = &mut *ctx.borrow_mut();
            ask(&mut ctx.asked, &ctx.state, call, make(at)).map_err(mlua::Error::runtime)
        })
    };
    net.raw_set("host", request("net.host", |address| NetRequest::Host { address })?)?;
    net.raw_set("join", request("net.join", |address| NetRequest::Join { address })?)?;
    let ctx = Rc::clone(context);
    let cancel = lua.create_function(move |_, ()| {
        let ctx = &mut *ctx.borrow_mut();
        ask(&mut ctx.asked, &ctx.state, "net.cancel", NetRequest::Cancel).map_err(mlua::Error::runtime)
    })?;
    net.raw_set("cancel", cancel)?;
    let ctx = Rc::clone(context);
    let state = lua.create_function(move |lua, ()| {
        let ctx = ctx.borrow();
        let state = &ctx.state;
        if state.phase == NetPhase::Playing {
            return Err(mlua::Error::runtime(playing("net.state")));
        }
        let table = lua.create_table()?;
        table.raw_set("phase", state.phase.name())?;
        table.raw_set("player", state.player)?;
        table.raw_set("players", state.players)?;
        table.raw_set("joined", state.joined)?;
        table.raw_set("address", state.address.clone())?;
        table.raw_set("words", state.words.clone())?;
        table.raw_set("room", state.room.clone())?;
        table.raw_set("invited", state.invited.clone())?;
        if let Some((code, words)) = &state.refused {
            let refused = lua.create_table()?;
            refused.raw_set("code", code.as_str())?;
            refused.raw_set("words", words.as_str())?;
            table.raw_set("refused", refused)?;
        }
        Ok(table)
    })?;
    net.raw_set("state", state)?;
    let ctx = Rc::clone(context);
    let player = lua.create_function(move |_, ()| {
        let ctx = ctx.borrow();
        match ctx.state.phase {
            NetPhase::Playing => Err(mlua::Error::runtime(playing("net.player"))),
            _ => Ok(ctx.state.player),
        }
    })?;
    net.raw_set("player", player)?;
    let ctx = Rc::clone(context);
    // A number of the game's, the same on every machine: asked while it plays too.
    net.raw_set("window", lua.create_function(move |_, ()| Ok(ctx.borrow().state.window))?)?;
    globals.raw_set("net", net)
}
