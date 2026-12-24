//! A pilot: a Luau script that plays a game, in a machine of its own beside the game's. It
//! is a hand on the controller, not a part of the game: it reads what the game's scripts
//! can read, holds the game's own inputs with `input.hold`, and has no call that writes in
//! the world. Nothing it keeps is the world's, so what it held is a recording that plays
//! again with no pilot, to the same checksum.

use std::cell::RefCell;
use std::rc::Rc;

use frost_core::{InputFrame, InputMap, PlayerId, Rng, World};
use mlua::{Lua, LuaString, MultiValue, Result, Table, Value as LuaValue, Variadic};

use super::{Entry, ScriptHost};
use crate::api::{self, Context};
use crate::error::ScriptError;

/// Everything a pilot has: Luau's own, and the engine's calls that only read. A table named
/// here is a pilot's whole. Any other call is answered with a refusal, so one the engine
/// gains is refused in a pilot until it is written here.
const HAS: &[&str] = &[
    // Luau's own. `math.random` draws from a source of the pilot's (`random`).
    "assert",
    "bit32",
    "buffer",
    "coroutine",
    "error",
    "getfenv",
    "getmetatable",
    "ipairs",
    "math",
    "newproxy",
    "next",
    "pairs",
    "pcall",
    "rawequal",
    "rawget",
    "rawlen",
    "rawset",
    "select",
    "setfenv",
    "setmetatable",
    "string",
    "table",
    "tonumber",
    "tostring",
    "type",
    "typeof",
    "unpack",
    "utf8",
    "vector",
    "xpcall",
    // The engine's.
    "bone",
    "data",
    "each",
    "events",
    "find",
    "frame.safe",
    "frame.size",
    "get",
    "ground.at",
    "has",
    "input.captured",
    "input.get",
    "input.held",
    "input.hold",
    "input.just_pressed",
    "input.just_released",
    "input.keys",
    "input.person",
    "library",
    "nav.path",
    "physics.cast",
    "physics.ground",
    "physics.joint",
    "physics.linecast",
    "physics.mass",
    "physics.overlap",
    "physics.paused",
    "physics.ray",
    "physics.raycast",
    "physics.wheels",
    "placed",
    "print",
    "quat.look",
    "quat.mul",
    "quat.rotate",
    "quat.slerp",
    "quat.turn",
    "require",
    "scene.name",
    "screen.project",
    "screen.ray",
    "script.state",
    "stream.loaded",
    "tagged",
    "tuning",
    "ui.focused",
    "ui.measure",
];

/// The farthest a pilot turns a wheel or moves a pointer in a step: a recording has it as a
/// whole number, and one of more than 63 bits cannot be read again.
const FARTHEST: f64 = 1e18;

/// A script that plays a game from beside it: see the top of this file.
pub struct Pilot {
    host: ScriptHost,
    /// What it holds for the step to come.
    held: Rc<RefCell<InputFrame>>,
    /// What it held in the two steps before, the older first. The game's own input of them
    /// may have less: an interface takes the press on a button out of it.
    last: [InputFrame; 2],
}

impl Pilot {
    /// The most lines kept of what a pilot prints in a step, and shown of a play: the last.
    pub const PRINTED: usize = 5;

    /// What a pilot that asks for `call` is told.
    pub(crate) fn refusal(call: &str) -> String {
        format!(
            "a pilot has no `{call}`: it reads the game and holds its inputs (`input.hold(\"jump\")`), and changes nothing else in it. See `frost reference playtest`."
        )
    }

    /// Loads the pilot `name` to play the game that `game` is the Luau host of (a game in
    /// C# has one too), and tells it what that host was told as the game loaded: its
    /// libraries, its data, its frame, what answers a ray. `rest` is the game's input with
    /// nothing held, `scripts` are the game's, whose `state` it may read, and `unbounded`
    /// its actions whose value has no end (a wheel's or a pointer's motion).
    pub fn beside(
        game: &ScriptHost,
        rest: InputFrame,
        scripts: Vec<String>,
        unbounded: Vec<String>,
        name: &str,
        source: &str,
    ) -> std::result::Result<Self, ScriptError> {
        let held = Rc::new(RefCell::new(rest.clone()));
        let mut host = ScriptHost::made(|lua, globals, context| {
            hold(lua, globals, context, &held, unbounded)?;
            state(lua, globals, context, scripts)?;
            random(lua, globals)?;
            confine(lua, globals)
        });
        {
            let (told, mut context) = (game.context.borrow(), host.context.borrow_mut());
            context.bindings.clone_from(&told.bindings);
            context.libraries.clone_from(&told.libraries);
            context.data.clone_from(&told.data);
            context.tuning.clone_from(&told.tuning);
            context.queries.clone_from(&told.queries);
            context.grounds.clone_from(&told.grounds);
            context.measure.clone_from(&told.measure);
            context.focused.clone_from(&told.focused);
            context.size = told.size;
            context.safe = told.safe;
            context.looks = true;
        }
        host.keep_prints();
        host.load(name, source)?;
        Ok(Self { host, held, last: [rest.clone(), rest] })
    }

    /// Whether the pilot defines `step(dt)`: one that does not never holds anything.
    pub fn steps(&self) -> bool {
        self.host.scripts.iter().any(|script| script.step.is_some())
    }

    /// The last lines the pilot printed since the last call, in order.
    pub fn take_prints(&mut self) -> Vec<crate::Printed> {
        self.host.take_prints()
    }

    /// The input the pilot holds for the step to come, having looked at `world` as the last
    /// step left it, in the scene `scene`. Its `input.get` and `input.just_pressed` answer
    /// what it held in the steps before. Every input is at rest until it holds it, each step
    /// anew, and the pointer is captured for a player the game asks it of, as a window grants
    /// it. The world is lent and handed back as it was.
    pub fn step(
        &mut self,
        world: &mut World,
        map: &InputMap,
        scene: &str,
        dt: f32,
    ) -> std::result::Result<InputFrame, ScriptError> {
        let [before, last] = &self.last;
        let mut rest = last.clone();
        rest.rest();
        for player in (0..rest.players()).map(PlayerId) {
            rest.set_captured(player, world.captures(player));
        }
        *self.held.borrow_mut() = rest;
        self.host.input_before(before);
        {
            let mut context = self.host.context.borrow_mut();
            context.seconds = dt;
            scene.clone_into(&mut context.current);
        }
        self.host.lend(world, last, map);
        let done = self.host.run_from(0, Entry::Step, &LuaValue::Number(f64::from(dt)));
        *world = self.host.context.borrow_mut().world.take().expect("the world was lent in before");
        done?;
        let held = self.held.borrow().clone();
        self.last.rotate_left(1);
        self.last[1].clone_from(&held);
        Ok(held)
    }
}

/// Adds `input.hold(action, value?, player?)`: 1 when the value is left out, 1 and 0 for
/// true and false.
fn hold(
    lua: &Lua,
    globals: &Table,
    context: &Rc<RefCell<Context>>,
    held: &Rc<RefCell<InputFrame>>,
    unbounded: Vec<String>,
) -> Result<()> {
    let (ctx, held) = (Rc::clone(context), Rc::clone(held));
    let hold = lua.create_function(move |_, given: Variadic<LuaValue>| {
        let refused = |why: String| {
            mlua::Error::runtime(format!(
                "`input.hold` {why}: `input.hold(\"jump\")`, `input.hold(\"move_x\", -1)`, `input.hold(\"fire\", true, 1)` for player 1. See `frost reference playtest`."
            ))
        };
        let Some(LuaValue::String(name)) = given.first() else {
            return Err(refused("takes the action's name first".to_owned()));
        };
        let player = match given.get(2).map(api::number) {
            None => 0.0,
            Some(Some(player)) => player,
            Some(None) => return Err(refused("takes the player third, a number from 0".to_owned())),
        };
        let (player, action) = ctx.borrow().action(player, name)?;
        // A nil written out is a mistake and not a value left out: `input.hold("fire", taget)`.
        let value = match given.get(1) {
            None | Some(LuaValue::Boolean(true)) => 1.0,
            Some(LuaValue::Boolean(false)) => 0.0,
            Some(value) => api::number(value)
                .ok_or_else(|| refused(format!("was given a {} to hold", value.type_name())))?,
        };
        let free = value.abs() <= FARTHEST && unbounded.iter().any(|known| *name == **known);
        if !(-1.0..=1.0).contains(&value) && !free {
            return Err(refused(format!(
                "was given {value}, and an input is from -1 to 1 (an axis), or 1 for a held button and 0 for a released one"
            )));
        }
        held.borrow_mut().set(player, action, value as f32);
        Ok(())
    })?;
    globals.raw_get::<Table>("input")?.raw_set("hold", hold)
}

/// Adds `script.state(name)`: a copy of what a script of the game keeps between steps, as
/// the last step left it.
fn state(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>, scripts: Vec<String>) -> Result<()> {
    let ctx = Rc::clone(context);
    let state = lua.create_function(move |lua, name: Option<LuaString>| {
        let name = name.map(|name| name.to_string_lossy()).unwrap_or_default();
        if !scripts.contains(&name) {
            return Err(mlua::Error::runtime(format!(
                "`script.state` takes the name of one of the game's scripts, and \"{name}\" is none of them: {}. See `frost reference playtest`.",
                if scripts.is_empty() { "it has none".to_owned() } else { scripts.join(", ") }
            )));
        }
        let table = lua.create_table()?;
        let mut ctx = ctx.borrow_mut();
        ctx.world()?;
        // Nothing returns between the taking and the putting back.
        let world = ctx.world.take().expect("asked for just above");
        // The numbers the game's scripts keep for things are good in the pilot's own calls.
        ctx.know(&world);
        let filled = world.state(&name).map_or(Ok(()), |held| crate::state::fill(lua, &table, held));
        ctx.world = Some(world);
        filled.map(|()| table)
    })?;
    let script = lua.create_table()?;
    script.raw_set("state", state)?;
    globals.raw_set("script", script)
}

/// Replaces `math.random` with a source of the pilot's own, the same in every play: the
/// world's is the game's, and a draw from it would make another game.
fn random(lua: &Lua, globals: &Table) -> Result<()> {
    let source = RefCell::new(Rng::new(0));
    let random = lua.create_function(move |_, (first, second): (Option<f64>, Option<f64>)| {
        crate::math::drawn(&mut source.borrow_mut(), first, second)
    })?;
    globals.raw_get::<Table>("math")?.raw_set("random", random)
}

/// Replaces every call that is not in [`HAS`] with one that says a pilot has none of it.
fn confine(lua: &Lua, globals: &Table) -> Result<()> {
    let refusal = |name: &str| {
        let said = Pilot::refusal(name);
        lua.create_function(move |_, _: MultiValue| -> Result<()> {
            Err(mlua::Error::runtime(said.as_str()))
        })
    };
    let members = |table: &Table| table.pairs::<String, LuaValue>().collect::<Result<Vec<_>>>();
    for (name, value) in members(globals)? {
        match value {
            _ if HAS.contains(&name.as_str()) => {}
            LuaValue::Function(_) => globals.raw_set(name.as_str(), refusal(&name)?)?,
            // `_G` is the globals themselves.
            LuaValue::Table(family) if family != *globals => {
                for (member, value) in members(&family)? {
                    let dotted = format!("{name}.{member}");
                    if value.is_function() && !HAS.contains(&dotted.as_str()) {
                        family.raw_set(member, refusal(&dotted)?)?;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pilot(source: &str) -> Pilot {
        let rest = InputFrame::new(1, &InputMap::new());
        Pilot::beside(&ScriptHost::new(), rest, Vec::new(), Vec::new(), "pilot.luau", source).unwrap()
    }

    #[test]
    fn everything_a_pilot_is_said_to_have_is_there() {
        let checks: String = HAS.iter().map(|name| format!("assert({name} ~= nil, \"{name}\")\n")).collect();
        pilot(&checks);
    }

    /// Whatever [`HAS`] names, now and later.
    #[test]
    fn a_pilot_has_the_world_to_look_at_and_not_to_write_in() {
        let pilot = pilot("");
        let mut context = pilot.host.context.borrow_mut();
        context.world = Some(World::new());
        assert!(context.world().is_ok() && context.world_mut().is_err());
    }
}
