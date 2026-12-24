//! The script host: one sandboxed Luau machine that steps scripts against a world.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use frost_core::{Entries, InputFrame, InputMap, SoundRequest, World};
use mlua::{Function, Lua, LuaOptions, StdLib, Table, Value as LuaValue};

use crate::api::{self, Context};
use crate::error::ScriptError;
use crate::rules::Written;
use crate::state;

pub(crate) mod bytecode;
#[cfg(feature = "debug")]
mod debugger;
mod keeping;
mod memory;
mod pilot;
pub use bytecode::Bytecode;
#[cfg(feature = "debug")]
pub use debugger::{DebugFrame, DebugVariable, StepKind, Stop, StopReason};
pub use pilot::Pilot;

/// Globals the Luau base library or the binding provide that reach outside the
/// simulation: files (`require`), compiling at play time (`loadstring`) and the state of
/// the garbage collector, which differs between runs.
const REMOVED_GLOBALS: [&str; 4] = ["require", "loadstring", "collectgarbage", "gcinfo"];

/// How many loop turns and function calls one run of one script may make: its `step`, or
/// its top level when it is loaded. Counted by the interpreter, never by the clock, so the
/// same script stops at the same point on every machine. A step that does real work uses
/// a few thousand.
pub(crate) const STEP_BUDGET: u64 = 1_000_000;

/// The counter of one script's work, `script_work NAME`, made once for each name the
/// program sees: a counter's name lives as long as the program, and a game has few
/// scripts.
fn work_counter(script: &str) -> &'static str {
    crate::rules::named_counter("script_work ", script)
}

/// The most memory all scripts of one host may hold together, in bytes.
const MEMORY_LIMIT: usize = 64 * 1024 * 1024;

/// Extra room while a script is loaded or reloaded, so that when the scripts have filled
/// their memory, the fix can still be compiled and run its top level to let go of it.
const LOAD_HEADROOM: usize = 4 * 1024 * 1024;

/// What running a script's top level gave: the functions of it the host calls.
struct Loaded {
    /// The paths of `state` its `keeps_things` said are things.
    things: Vec<String>,
    /// The functions it defines that another engine calls and this one never does.
    strays: Vec<&'static str>,
    step: Option<Function>,
    on_scene: Option<Function>,
    on_restore: Option<Function>,
    /// The code that was compiled for it: its own, then each library it took in.
    #[cfg(feature = "debug")]
    chunks: debugger::Chunks,
}

impl Loaded {
    /// The lines its `step` and its `on_scene` start on, 0 for one it does not define.
    fn lines(&self) -> (u32, u32) {
        let line = |function: &Option<Function>| {
            function.as_ref().and_then(|function| function.info().line_defined).map_or(0, |line| line as u32)
        };
        (line(&self.step), line(&self.on_scene))
    }
}

/// Which of a script's functions a call is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Entry {
    Step,
    Scene,
}

/// One loaded script: its `step` function and the state table it keeps across reloads.
struct Script {
    name: String,
    state: Table,
    step: Option<Function>,
    /// The script's `on_scene(name)`, when it defines one.
    on_scene: Option<Function>,
    /// The script's `on_restore()`, when it defines one: called before the script next
    /// runs whenever the game was put back to another moment or `state` was replaced, so
    /// it can rebuild what its `local`s keep.
    on_restore: Option<Function>,
    /// Whether `state` was put back since the script last ran, so `on_restore` is owed.
    put_back: bool,
    /// The paths of `state` its top level's `keeps_things` said are things.
    things: Vec<String>,
    /// The functions it defines that another engine calls and this one never does.
    strays: Vec<&'static str>,
    /// The lines its `step` and its `on_scene` start on, 0 for one it does not define.
    lines: (u32, u32),
    /// The version of the world's copy of `state` ([`World::state_version`]) that the
    /// table last matched: when the world's is another, the world was rolled back or a
    /// client wrote to it. The world holds the only copy; 0 is no version.
    seen: u64,
    /// Whether the table went on past what the world was last given of it: see
    /// [`ScriptHost::passing`].
    ahead: bool,
    /// What the `state` table holds while no script runs, and how it was walked last:
    /// what a rollback and the next step's end go by.
    held: Option<Entries>,
    walk: state::Walk,
    /// The code breakpoints are set in: see [`Loaded`].
    #[cfg(feature = "debug")]
    chunks: debugger::Chunks,
    /// The source it was last loaded from, for a debugger that asks for it to be
    /// compiled again, and whether it was compiled with the names of its locals.
    #[cfg(feature = "debug")]
    source: (String, bool),
}

/// Runs gameplay scripts written in Luau against a [`World`].
///
/// Scripts are sandboxed: they see the script API and the Luau `table`, `string`, `math`,
/// `bit32`, `utf8`, `buffer`, `vector` and `coroutine` libraries, and nothing that reaches
/// a file, the clock or the network. Luau is interpreted; no code is compiled to machine
/// code.
///
/// A script cannot hang or exhaust the host. One run of a script may make a million loop
/// turns and function calls, and all scripts together may hold 64 MiB; past either, the
/// script is stopped with [`ScriptError::StepBudget`] or [`ScriptError::Memory`] and the
/// host stays usable. Memory a script keeps in `state` stays counted until the script lets
/// go of it; a reload gets a little extra room so the fix can always be loaded.
pub struct ScriptHost {
    lua: Lua,
    globals: Table,
    pub(crate) context: Rc<RefCell<Context>>,
    /// What scripts asked of the network and are told of it (`net.rs`).
    pub(crate) net: Rc<RefCell<crate::net::Asked>>,
    scripts: Vec<Script>,
    /// See [`ScriptHost::passing`].
    passing: bool,
    /// Loop turns and function calls made by the script that is running now.
    spent: Rc<Cell<u64>>,
    /// Every loop turn and call the scripts made since the host was made: what `frost
    /// test` holds a recorded run's work to, the same on every machine.
    work: Cell<u64>,
    /// The machine's place among the counted ones, kept as long as the machine.
    _counted: crate::budget::Counted,
    #[cfg(feature = "debug")]
    debug: debugger::Debugger,
}

impl ScriptHost {
    /// Supplies the checksum of the loaded world or last completed whole step. Set it
    /// before running callbacks; keep it fixed through all stages of the next step.
    /// It is not script state and changes nothing of the world or its checksum. None
    /// when it was not worked out: a session does that work only for a game whose scripts
    /// name `checksum` ([`crate::names_checksum`]), and a read then is refused.
    pub fn set_checksum(&mut self, checksum: Option<u64>) {
        self.context.borrow_mut().checksum = checksum;
    }

    /// Where a [`frost_core::Writer`] of the script kind wrote from: the function whose
    /// line wrote, then up to two that called it, the nearest first. Each is the chunk
    /// (a script or a library, by the name it was loaded under), the line it was at, and
    /// the line the function starts on (0 for the chunk's own top level).
    pub fn written_by(&self, writer: frost_core::Writer) -> Vec<Written> {
        let context = self.context.borrow();
        let site = context.sites.get(writer.a as usize).copied().unwrap_or_default();
        let named = site.iter().filter_map(|(chunk, defined, line)| {
            let at = chunk.checked_sub(1)? as usize;
            let code = context.texts.get(at).cloned().flatten();
            Some(Written { chunk: context.sources.get(at)?.clone(), line: *line, defined: *defined, code })
        });
        named.collect()
    }

    /// A host with no scripts.
    pub fn new() -> Self {
        Self::made(|_, _, _| Ok(()))
    }

    /// A host with no scripts whose machine `finish` changed before its globals were made
    /// read-only.
    fn made(finish: impl FnOnce(&Lua, &Table, &Rc<RefCell<Context>>) -> mlua::Result<()>) -> Self {
        let context = Rc::new(RefCell::new(Context::new()));
        let spent = Rc::new(Cell::new(0));
        let net = Rc::default();
        let (lua, globals, counted) = machine(&context, &net, &spent, finish)
            .expect("a new Luau machine only fails when memory runs out");
        Self {
            lua,
            globals,
            context,
            net,
            scripts: Vec::new(),
            passing: false,
            spent,
            work: Cell::new(0),
            _counted: counted,
            #[cfg(feature = "debug")]
            debug: debugger::Debugger::default(),
        }
    }

    /// Keeps what scripts `print` from now on, with the file and line of each call, for
    /// [`ScriptHost::take_prints`]. The lines are still written where they were. A
    /// program that shows them to a client asks for this; a shipped game does not.
    pub fn keep_prints(&mut self) {
        self.context.borrow_mut().printed.get_or_insert_default();
    }

    /// What scripts printed since the last call, in order. Empty unless
    /// [`ScriptHost::keep_prints`] was called.
    pub fn take_prints(&mut self) -> Vec<crate::Printed> {
        self.context.borrow_mut().printed.as_mut().map(std::mem::take).unwrap_or_default()
    }

    /// What is worth telling the author about the loaded scripts though nothing failed,
    /// each as one line that starts with a stable code. Today: a script that defines no
    /// `step` function (`W0308`), which loads and then never runs.
    pub fn warnings(&self) -> Vec<String> {
        let mut said = Vec::new();
        for script in &self.scripts {
            let named =
                |name: &str| script.strays.iter().find(|stray| crate::guesses::callback(stray) == Some(name));
            if script.step.is_none() {
                let found = match named("step(dt)") {
                    Some(stray) => format!(" It defines `{stray}`, which another engine calls each frame: here that is `function step(dt) ... end`, and a script has no `self` (name the entity: `find(\"hero\")`)."),
                    None => String::new(),
                };
                said.push(format!(
                    "W0308 {}: the script defines no `step` function, so nothing in it runs after it is loaded.{found} Write `function step(dt) ... end` at the top level (lower case, and not `local`), or take the script out of the project.",
                    script.name
                ));
            }
            for stray in &script.strays {
                let right = crate::guesses::callback(stray).unwrap_or_default();
                if script.step.is_none() && right == "step(dt)" {
                    continue;
                }
                said.push(format!(
                    "W0315 {}: the engine never calls `{stray}`, which another engine calls. Here that is {right}. See `frost reference scripts`.",
                    script.name,
                    right = crate::guesses::said_as(right)
                ));
            }
        }
        said.extend(self.context.borrow().renamed.iter().cloned());
        said
    }

    /// Every loop turn and function call the scripts made since this host was made, as
    /// the step budget counts them: the same on every machine and in a browser, so a
    /// recorded run comes to the same work every time it is played.
    pub fn work(&self) -> u64 {
        self.work.get()
    }

    /// Gives the scripts what answers `physics.ray`, `physics.cast` and `physics.overlap`.
    /// Without it those calls fail with a message that says the game runs without physics.
    pub fn set_queries(&mut self, queries: Rc<dyn frost_core::Queries>) {
        self.context.borrow_mut().queries = Some(queries);
    }

    /// Supplies the project's key labels for input hints.
    pub fn set_bindings(&mut self, bindings: Vec<frost_core::InputKey>) {
        self.context.borrow_mut().bindings = bindings;
    }

    /// Supplies the renderer's text metrics for interface queries.
    pub fn set_measure(&mut self, measure: std::rc::Rc<dyn frost_core::TextMeasure>) {
        self.context.borrow_mut().measure = Some(measure);
    }

    /// Lets the scripts ask the world's grounds with `ground.at`: with none given, it
    /// answers nil everywhere.
    pub fn set_grounds(&mut self, grounds: Rc<dyn frost_core::Grounds>) {
        self.context.borrow_mut().grounds = Some(grounds);
    }

    /// Tells the scripts the size of the frame, in frame units: `frame.size()` answers
    /// it and `sound.play` places a sound left to right by its width. Untold, every
    /// sound is in the middle.
    pub fn set_frame(&mut self, width: f32, height: f32) {
        self.context.borrow_mut().size = (width, height);
    }

    /// Says how far in from the frame's left, right, top and bottom its safe part begins,
    /// in its units: what `frame.safe()` answers. All 0 unless a phone's screen (or a run's
    /// `--safe`) gives some.
    pub fn set_safe(&mut self, safe: [f32; 4]) {
        self.context.borrow_mut().safe = safe;
    }

    /// Tells the scripts what the game asks of the display now: what `frame.fps()` and
    /// `frame.scale()` answer until a script asks for another.
    pub fn set_display(&mut self, display: frost_core::Display) {
        self.context.borrow_mut().display = display;
    }

    /// What the game asks of the display: what the host was told, or a script asked since.
    pub fn displayed(&self) -> frost_core::Display {
        self.context.borrow().display
    }

    /// Tells the scripts how far a sound played at a thing in a 3D game is heard: whole
    /// within `near` metres of the camera, nothing past `far` (the project's `[sound]`).
    /// Untold, `frost_core::HEARING`.
    pub fn set_hearing(&mut self, near: f32, far: f32) {
        self.context.borrow_mut().hearing = Some((near, far));
    }

    /// Tells the calls, and no script, whose camera those sounds are heard from: that of the
    /// player the program shows the world to. Untold, player 0's.
    pub fn set_ear(&mut self, player: frost_core::PlayerId) {
        self.context.borrow_mut().ear = player;
    }

    /// Gives the scripts what keeps the game's saves: what `save.get`, `save.set`,
    /// `save.delete` and `save.slots` read and write. Without it those calls fail with a
    /// message that says so. Give it before the scripts are loaded: a script may read a
    /// save at its top level.
    pub fn set_saves(&mut self, saves: Rc<dyn frost_core::Saves>) {
        self.context.borrow_mut().saves = Some(saves);
    }

    /// Next loop identity counter, kept with an output snapshot, never the world.
    pub fn sound_cursor(&self) -> u64 {
        self.context.borrow().sound_id
    }
    /// Restores the loop identity counter alongside the game.
    pub fn put_sound_cursor(&mut self, id: u64) {
        self.context.borrow_mut().sound_id = id;
    }

    /// Takes what scripts asked to be heard since the last call, in the order asked.
    /// Sound is output: none of it is in the world, so a rollback does not bring a
    /// request back and a replay asks again.
    pub fn take_sounds(&mut self) -> Vec<SoundRequest> {
        std::mem::take(&mut self.context.borrow_mut().sounds)
    }

    /// Tells the scripts where this machine stands with the network: what `net.state`
    /// and `net.player` answer from the next step on. Untold, the game is one the
    /// network cannot play (`off`).
    pub fn set_net(&mut self, state: frost_core::NetState) {
        self.net.borrow_mut().state = state;
    }

    /// Takes what scripts asked of the network since the last call (`net.host`,
    /// `net.join`, `net.cancel`), in the order asked. Like sound, none of it is in the
    /// world: the program that plays the game does it, and a replay does nothing.
    pub fn take_net(&mut self) -> Vec<frost_core::NetRequest> {
        std::mem::take(&mut self.net.borrow_mut().asked)
    }

    /// Takes the scene a script asked for with `scene.load` since the last call: the
    /// name it gave, the last one when several asked. The host changes nothing itself;
    /// the caller replaces the world's entities before the next step.
    pub fn take_scene(&mut self) -> Option<String> {
        self.context.borrow_mut().scene.take()
    }

    /// Takes the line that asked for the scene [`ScriptHost::take_scene`] took, when the
    /// world kept its writers then: who the entities that leave with the old scene are
    /// let go by.
    pub fn take_scene_writer(&mut self) -> Option<frost_core::Writer> {
        self.context.borrow_mut().scene_by.take()
    }

    /// The scene a script asked for that is not taken yet, without taking it: one that
    /// `on_scene` asked for waits until the next step ends, and a moment kept between
    /// two steps holds it.
    pub fn scene_asked(&self) -> Option<String> {
        self.context.borrow().scene.clone()
    }

    /// Puts back which scene is asked for and not taken yet: none, or one a kept moment
    /// held.
    pub fn ask_scene(&mut self, scene: Option<String>) {
        let mut context = self.context.borrow_mut();
        context.scene = scene;
        context.scene_by = None;
    }

    /// Writes every script's `state` into the world, as the end of a step does. Call it
    /// once the scripts are loaded, so that the world is whole before the first step: a
    /// snapshot taken then holds what the scripts set up while loading. Fails when a
    /// `state` holds what cannot be stored ([`ScriptError::State`]).
    pub fn keep(&mut self, world: &mut World) -> Result<(), ScriptError> {
        self.scripts.iter_mut().try_for_each(|script| script.store(world))
    }

    /// Gives the host a library: Luau source that scripts loaded afterwards can run with
    /// `library(name)`, to share functions. The source is compiled here, so a mistake in
    /// it is found now, and run only where a script asks for it. A name given twice keeps the
    /// later source.
    pub fn add_library(&mut self, name: &str, source: &str) -> Result<(), ScriptError> {
        let kept = self.context.borrow().bytecode.clone();
        let compiled = bytecode::function(&self.lua, kept.as_ref(), (name, source), None);
        let compiled = compiled.map_err(|error| self.error(name, &error))?;
        let mut context = self.context.borrow_mut();
        context.libraries.retain(|(known, _)| known != name);
        context.libraries.push((name.to_owned(), source.to_owned()));
        context.compiled.retain(|(known, _)| known != name);
        context.compiled.push((name.to_owned(), compiled));
        Ok(())
    }

    /// Gives the host a data file's values, which scripts loaded afterwards read with
    /// `data(name)` as a new plain table each time. A name given twice keeps the later
    /// values.
    pub fn add_data(&mut self, name: &str, values: frost_core::Data) {
        let mut context = self.context.borrow_mut();
        context.data.retain(|(known, _)| known != name);
        context.data.push((name.to_owned(), values));
    }

    /// What the library `name` returns, when it is run as a script's `library(name)`
    /// runs it and returns a plain table with names for keys: each member, by name.
    /// `None` when there is no such library, when running it fails (outside a step it
    /// has no world, so a library that reads the world as it loads fails here), and
    /// when it returns anything else. For tools that describe a game's libraries: the
    /// answer is what the library made, not a reading of its text.
    pub fn library_members(&self, name: &str) -> Option<Vec<(String, crate::Member)>> {
        let library: Function = self.globals.raw_get("library").ok()?;
        let returned = self.guarded(name, || library.call::<LuaValue>(name)).ok()?;
        let sources = self.context.borrow().libraries.clone();
        crate::types::members(&returned, &sources, 0)
    }

    /// What a value the script `name` keeps is, where it is more than a plain value: each
    /// path of `state` its top level's `keeps_things` named, with the kind `thing` (a number
    /// there is a thing's, `generation * 2^32 + slot`), as C#'s `Thing` fields are said.
    /// Nothing for a script that is not loaded, or said none.
    pub fn kinds(&self, name: &str) -> Vec<(&str, &'static str)> {
        let script = self.scripts.iter().find(|script| script.name == name);
        script.map_or_else(Vec::new, |script| {
            script.things.iter().map(|path| (path.as_str(), "thing")).collect()
        })
    }

    /// Loads a script from source text and runs its top level once. `name` is what errors
    /// call the script. Scripts step in the order they were loaded. If the script does
    /// not compile or its top level fails, nothing is loaded.
    pub fn load(&mut self, name: &str, source: &str) -> Result<(), ScriptError> {
        if self.scripts.iter().any(|script| script.name == name) {
            return Err(ScriptError::AlreadyLoaded { script: name.to_owned() });
        }
        let state = self.lua.create_table().map_err(|error| self.error(name, &error))?;
        let loaded = self.run(name, source, &state)?;
        #[cfg(feature = "debug")]
        self.bind(&loaded.chunks);
        self.scripts.push(Script {
            name: name.to_owned(),
            state,
            lines: loaded.lines(),
            step: loaded.step,
            on_scene: loaded.on_scene,
            on_restore: loaded.on_restore,
            put_back: false,
            things: loaded.things,
            strays: loaded.strays,
            seen: 0,
            ahead: false,
            held: None,
            walk: state::Walk::default(),
            #[cfg(feature = "debug")]
            chunks: loaded.chunks,
            #[cfg(feature = "debug")]
            source: (source.to_owned(), self.attached()),
        });
        Ok(())
    }

    /// Replaces a loaded script's code while the game runs. The world is untouched and
    /// the script keeps its `state` table, so play continues from where it was. If the new
    /// source does not compile or its top level fails, the old code keeps running, `state`
    /// is put back as it was at the end of the last step, and the error is returned.
    pub fn reload(&mut self, name: &str, new_source: &str) -> Result<(), ScriptError> {
        let Some(index) = self.scripts.iter().position(|script| script.name == name) else {
            return Err(ScriptError::NotLoaded { script: name.to_owned() });
        };
        // What `state` holds now, to put back if the new top level fails half way. Between
        // steps it is what was stored, so it can be kept; reloads are rare.
        let before = state::capture(&self.scripts[index].state, &|| "state".to_owned()).ok();
        self.scripts[index].held = None;
        match self.run(name, new_source, &self.scripts[index].state) {
            Ok(loaded) => {
                self.scripts[index].lines = loaded.lines();
                self.scripts[index].step = loaded.step;
                self.scripts[index].strays = loaded.strays;
                self.scripts[index].on_scene = loaded.on_scene;
                self.scripts[index].on_restore = loaded.on_restore;
                self.scripts[index].things = loaded.things;
                // The breakpoints of its files are set again, in the new code.
                #[cfg(feature = "debug")]
                {
                    self.bind(&loaded.chunks);
                    self.scripts[index].chunks = loaded.chunks;
                    self.scripts[index].source = (new_source.to_owned(), self.attached());
                }
            }
            Err(error) => {
                // What the failed top level did to `state` is undone. Filling a table only
                // fails when memory runs out, and then the error already says so.
                if let Some(before) = &before {
                    if state::fill(&self.lua, &self.scripts[index].state, before).is_ok() {
                        // Its tables are new ones: what the old code's locals hold of them is not.
                        self.scripts[index].put_back = true;
                    }
                }
                return Err(error);
            }
        }
        Ok(())
    }

    /// Runs one fixed step: calls `step(dt)` in every script that defines it, in load
    /// order. Scripts read `input` by the action names in `map`. The first error stops the
    /// step and is returned; changes the scripts already made to the world stay.
    ///
    /// Each script's `state` is taken from the world before the step, when the world holds
    /// something else than the script last left there (a snapshot was restored), and
    /// written back after it.
    pub fn step(
        &mut self,
        world: &mut World,
        input: &InputFrame,
        map: &InputMap,
        dt: f32,
    ) -> Result<(), ScriptError> {
        self.context.borrow_mut().seconds = dt;
        self.call(world, input, map, mlua::Value::Number(f64::from(dt)), Entry::Step)
    }

    /// Hands the scripts the step before's input, which `input.just_pressed` and
    /// `input.just_released` hold this step's against. A program that steps a game calls it
    /// before each step with the input the step before was given (at rest before the
    /// first): input, like the step's own, so a replay and a snapshot put back answer the
    /// same. Never called, every action was at rest the step before.
    pub fn input_before(&mut self, before: &InputFrame) {
        self.context.borrow_mut().before.clone_from(before);
    }

    /// Tells the scripts that a scene has just started: calls `on_scene(name)` in every
    /// script that defines it, in load order, with the world as the scene's file made it.
    /// Call it right after replacing the world's entities, in the step that asked, so
    /// the scripts fill the new scene before anything draws it. Errors and `state` are
    /// handled as in [`ScriptHost::step`]. A `scene.load` called from `on_scene` is
    /// taken after the next step, like any other.
    pub fn scene_started(
        &mut self,
        world: &mut World,
        input: &InputFrame,
        map: &InputMap,
        name: &str,
    ) -> Result<(), ScriptError> {
        self.context.borrow_mut().current = name.to_owned();
        let name = self.lua.create_string(name).map_err(|error| self.error(name, &error))?;
        self.call(world, input, map, mlua::Value::String(name), Entry::Scene)
    }

    /// Says what `tuning.NAME` answers from now on: every tuning value of the game, by
    /// name. Tell the host before loading scripts, so one that reads a value as it
    /// loads reads this one.
    pub fn tune(&mut self, values: impl IntoIterator<Item = (String, f64)>) {
        self.context.borrow_mut().tuning = values.into_iter().collect();
    }

    /// Tells the host that `world` was put back to another moment (a snapshot was
    /// restored), and which scene the game was in then. Each script takes its `state`
    /// from the world before it next runs; this does the rest: the numbers `state` holds
    /// for entities are good again, `scene.name()` answers `scene`, and every script that
    /// defines `on_restore()` has it called before it next runs. What a script keeps in a
    /// `local` is not put back (the machine is not part of a snapshot): `on_restore` is
    /// where a script empties or rebuilds it.
    pub fn put_back(&mut self, world: &World, scene: &str) {
        let mut context = self.context.borrow_mut();
        context.know(world);
        scene.clone_into(&mut context.current);
        for script in &mut self.scripts {
            script.put_back = true;
            script.let_go();
        }
    }

    /// Whether what `state` holds after the calls from now on stays out of the world: a step
    /// that is played over before anything reads the world. The scripts go on from their
    /// tables; the next call after this is taken back leaves the world whole again, and so does
    /// putting the game back ([`ScriptHost::put_back`]).
    pub fn passing(&mut self, passing: bool) {
        self.passing = passing;
    }

    /// Lends the world to the scripts and calls, in load order, the function of each
    /// that `entry` names, with `argument`.
    fn call(
        &mut self,
        world: &mut World,
        input: &InputFrame,
        map: &InputMap,
        argument: mlua::Value,
        entry: Entry,
    ) -> Result<(), ScriptError> {
        for script in &mut self.scripts {
            script.restore(&self.lua, &self.globals, world);
        }
        self.lend(world, input, map);
        let result = self.restored().and_then(|()| self.run_from(0, entry, &argument));
        self.settle(world, result)
    }

    /// Lends the world to the scripts, with the input they read.
    fn lend(&mut self, world: &mut World, input: &InputFrame, map: &InputMap) {
        let mut context = self.context.borrow_mut();
        context.names.get_mut().fit(world);
        context.world = Some(std::mem::take(world));
        context.frame.clone_from(input);
        if context.map != *map {
            context.map.clone_from(map);
        }
    }

    /// Calls `on_restore()` in every script whose `state` was put back, in load order,
    /// before anything else runs. The world is lent in already.
    fn restored(&mut self) -> Result<(), ScriptError> {
        for index in 0..self.scripts.len() {
            if !std::mem::take(&mut self.scripts[index].put_back) {
                continue;
            }
            let script = &self.scripts[index];
            let Some(function) = &script.on_restore else { continue };
            let _span = frost_profile::span_of("script", &script.name);
            self.guarded(&script.name, || function.call::<()>(()))?;
        }
        Ok(())
    }

    /// Calls the function `entry` names in each script from the one at `first` on, in
    /// load order. The world is lent in already.
    fn run_from(&self, first: usize, entry: Entry, argument: &mlua::Value) -> Result<(), ScriptError> {
        for (index, script) in self.scripts.iter().enumerate().skip(first) {
            let function = match entry {
                Entry::Step => script.step.as_ref(),
                Entry::Scene => script.on_scene.as_ref(),
            };
            let Some(function) = function else { continue };
            let _span = frost_profile::span_of("script", &script.name);
            // The function, as a span of its own at the line it starts on, so the engine
            // calls it makes are seen inside it.
            let (callback, line) = match entry {
                Entry::Step => ("step()", script.lines.0),
                Entry::Scene => ("on_scene()", script.lines.1),
            };
            let _callback =
                frost_profile::keeping().then(|| frost_profile::span_at(callback, &script.name, line));
            // With a debugger attached a step can stop part way: the rest waits for
            // `resume`.
            #[cfg(feature = "debug")]
            if entry == Entry::Step && self.attached() {
                match self.debugged(index, function, argument)? {
                    true => continue,
                    false => return Ok(()),
                }
            }
            let _ = index;
            self.guarded(&script.name, || function.call::<()>(argument.clone()))?;
        }
        Ok(())
    }

    /// Takes the world back from the scripts and ends their call with `result`.
    fn settle(&mut self, world: &mut World, result: Result<(), ScriptError>) -> Result<(), ScriptError> {
        *world = self.context.borrow_mut().world.take().expect("the world was lent in before");
        // A call that stopped in the debugger is not over: `resume` ends it.
        #[cfg(feature = "debug")]
        if self.paused().is_some() {
            return result;
        }
        // The states are stored even when a script failed, like its writes to the world.
        if self.passing && result.is_ok() {
            self.scripts.iter_mut().for_each(|script| script.ahead = true);
            return result;
        }
        let kept = self.scripts.iter_mut().try_for_each(|script| script.store(world));
        result.and(kept)
    }

    /// Compiles `source` and runs its top level in a fresh environment, so a script that
    /// fails half way leaves no half-defined functions behind. Returns its `step` and its
    /// `on_scene`.
    fn run(&self, name: &str, source: &str, state: &Table) -> Result<Loaded, ScriptError> {
        self.context.borrow_mut().loading(name, source);
        self.context.borrow_mut().keeps = Some(Vec::new());
        let run = || {
            let environment = self.lua.create_table()?;
            environment.raw_set("state", state)?;
            let fallback = self.lua.create_table()?;
            fallback.raw_set("__index", &self.globals)?;
            environment.set_metatable(Some(fallback))?;
            crate::math::safe(&environment);
            let kept = self.context.borrow().bytecode.clone();
            let chunk =
                bytecode::function(&self.lua, kept.as_ref(), (name, source), Some(environment.clone()))?;
            #[cfg(feature = "debug")]
            self.context.borrow_mut().taken.replace(vec![(name.to_owned(), chunk.clone())]);
            chunk.call::<()>(())?;
            let mut strays = Vec::new();
            for (name, _) in crate::guesses::CALLBACKS {
                if matches!(environment.raw_get::<mlua::Value>(*name)?, mlua::Value::Function(_)) {
                    strays.push(*name);
                }
            }
            Ok((
                strays,
                environment.raw_get("step")?,
                environment.raw_get("on_scene")?,
                environment.raw_get("on_restore")?,
            ))
        };
        // The limit only fails to change when memory control is missing, and `machine`
        // has already set it once.
        let _ = self.lua.set_memory_limit(MEMORY_LIMIT + LOAD_HEADROOM);
        let result = self.guarded(name, run);
        let things = self.context.borrow_mut().keeps.take().unwrap_or_default();
        #[cfg(feature = "debug")]
        let chunks = self.context.borrow_mut().taken.take().unwrap_or_default();
        // Free what the old code or a failed load left behind before the limit returns.
        let _ = self.lua.gc_collect();
        let _ = self.lua.set_memory_limit(MEMORY_LIMIT);
        result.map(|(strays, step, on_scene, on_restore)| Loaded {
            things,
            strays,
            step,
            on_scene,
            on_restore,
            #[cfg(feature = "debug")]
            chunks,
        })
    }

    /// Runs script code under the step budget and the memory limit.
    fn guarded<T>(&self, name: &str, run: impl FnOnce() -> mlua::Result<T>) -> Result<T, ScriptError> {
        self.spent.set(0);
        self.context.borrow().last.set(None);
        let result = run();
        // The same count is the work the step's scripts did, in a number that is the same
        // on every machine and every run, unlike a time: what a profiler ranks steps by.
        let work = self.spent.get();
        self.work.set(self.work.get() + work);
        if work > 0 && frost_profile::keeping() {
            frost_profile::count("script_work", work);
            frost_profile::count(work_counter(name), work);
        }
        // The count decides, not the error: a script cannot hide an overrun with `pcall`.
        if self.spent.get() > STEP_BUDGET {
            return Err(ScriptError::StepBudget { script: name.to_owned(), budget: STEP_BUDGET });
        }
        result.map_err(|error| self.error(name, &error))
    }

    /// Turns a binding error into ours. After a refused allocation the garbage is freed
    /// at once, so the next call has room to run.
    fn error(&self, name: &str, error: &mlua::Error) -> ScriptError {
        let mut error = ScriptError::from_lua(name, error, MEMORY_LIMIT);
        if let ScriptError::Runtime { entity, line, message, fault, .. } = &mut error {
            let context = self.context.borrow();
            let named =
                |touched| context.world.as_ref().and_then(|world| world.name_of(touched)).map(str::to_owned);
            *entity = context.last.get().map(|touched| Box::new((touched, named(touched))));
            // Where on the line, from the code as it was loaded.
            let code = context.code_of(name);
            let text =
                code.as_deref().zip(*line).and_then(|(code, line)| code.lines().nth(line.checked_sub(1)?));
            *fault = text.map(|text| {
                Box::new(crate::fault(text, message, |dotted| self.known(code.as_deref(), dotted)))
            });
            // Another engine's name on the failing line (`frost_script::guesses`, the one table
            // of them): the call that does it here, with a line that works. Where it speaks,
            // the sentence below names what was nil and leaves the "did you mean" to it.
            let guessed = match text {
                Some(text) if message.starts_with("attempt to") => {
                    crate::guesses::entity_hint(message).or_else(|| crate::guesses::luau_hint(text))
                }
                _ => None,
            };
            // Said in the author's words: the name that was nil, the function given a
            // value of the wrong kind.
            let converted = message.starts_with("bad argument");
            if let Some(nil) = fault.as_ref().and_then(|fault| fault.nil.as_ref()) {
                let local = code.as_deref().is_some_and(|code| declares_local(code, &nil.name));
                let meant = guessed.is_none();
                let said = crate::said::nil_said(message, nil, |owner| self.members(owner), local, meant);
                // E0302 is every runtime error: one that called what is no function leads
                // with that, in place of Luau's "attempt to call a nil value".
                match said.strip_prefix(": ").filter(|_| message.starts_with("attempt to call a nil value")) {
                    Some(plain) => *message = plain.to_owned(),
                    None => message.push_str(&said),
                }
            } else if let Some(plain) =
                crate::said::plain_conversion(message, text.and_then(|text| self.called(text)).as_deref())
                    .or_else(|| crate::said::plain_argument(message))
            {
                *message = plain;
            }
            // A call given its arguments in another order: its form, after the plain words.
            let form = text.filter(|_| converted);
            let hint = guessed.or_else(|| form.and_then(crate::guesses::form_hint));
            if let Some(hint) = hint {
                let joined = if message.ends_with('.') { " " } else { ": " };
                *message = format!("{message}{joined}{}", capital(&hint, joined == " "));
            }
        }
        if matches!(error, ScriptError::Memory { .. }) {
            // A failed collection leaves the limit in force; the next call reports it again.
            let _ = self.lua.gc_collect();
        }
        error
    }
}

/// A hint as a sentence of its own after one that ended, else as it is.
fn capital(hint: &str, sentence: bool) -> String {
    let mut letters = hint.chars();
    match (sentence, letters.next()) {
        (true, Some(first)) => first.to_uppercase().chain(letters).collect(),
        _ => hint.to_owned(),
    }
}

impl ScriptHost {
    /// The names a table of the scripts' globals holds: the globals themselves for
    /// `None`, else the table at that dotted path (`sound`). Empty for anything else.
    fn members(&self, owner: Option<&str>) -> Vec<String> {
        let mut value = LuaValue::Table(self.globals.clone());
        for part in owner.into_iter().flat_map(|owner| owner.split('.')) {
            let LuaValue::Table(table) = value else { return Vec::new() };
            value = table.raw_get(part.trim()).unwrap_or(LuaValue::Nil);
        }
        let LuaValue::Table(table) = value else { return Vec::new() };
        let keys = table.pairs::<LuaValue, LuaValue>().filter_map(Result::ok);
        keys.filter_map(|(key, _)| {
            key.as_string().and_then(|key| key.to_str().ok().map(|key| key.to_owned()))
        })
        .collect()
    }

    /// The first function of the scripts' own globals called on `line`: what a value
    /// of the wrong kind was most likely given to.
    fn called(&self, line: &str) -> Option<String> {
        let bytes = line.as_bytes();
        let word = |letter: u8| letter.is_ascii_alphanumeric() || letter == b'_' || letter == b'.';
        let mut at = 0;
        while at < bytes.len() {
            let start = at;
            while at < bytes.len() && word(bytes[at]) {
                at += 1;
            }
            let name = &line[start..at];
            let opens = line[at..].trim_start().starts_with('(');
            if at > start && opens && !name.starts_with(|first: char| first.is_ascii_digit()) {
                let global =
                    self.members(None).iter().any(|known| Some(known.as_str()) == name.split('.').next());
                if global && self.known(None, name) {
                    return Some(name.to_owned());
                }
            }
            at = at.max(start + 1);
        }
        None
    }

    /// Whether a callee written as a dotted name is something the scripts have, so not
    /// a nil: a global of the machine (`print`, `math.floor`, `get`), or a function the
    /// script's code defines by that name.
    pub(crate) fn known(&self, code: Option<&str>, dotted: &str) -> bool {
        let defined = code.is_some_and(|code| {
            code.match_indices("function").any(|(at, _)| {
                let after = code[at + 8..].trim_start().strip_prefix(dotted);
                after.is_some_and(|after| after.trim_start().starts_with('('))
            })
        });
        let mut value = LuaValue::Table(self.globals.clone());
        for part in dotted.split('.') {
            let LuaValue::Table(table) = value else { return defined };
            value = table.raw_get(part.trim()).unwrap_or(LuaValue::Nil);
        }
        defined || !value.is_nil()
    }
}

impl Default for ScriptHost {
    fn default() -> Self {
        Self::new()
    }
}

/// Builds the sandboxed machine and returns it with its read-only globals. `spent` counts
/// the loop turns and function calls of the running script; `finish` is the last to change
/// the globals.
fn machine(
    context: &Rc<RefCell<Context>>,
    net: &Rc<RefCell<crate::net::Asked>>,
    spent: &Rc<Cell<u64>>,
    finish: impl FnOnce(&Lua, &Table, &Rc<RefCell<Context>>) -> mlua::Result<()>,
) -> mlua::Result<(Lua, Table, crate::budget::Counted)> {
    let libraries = StdLib::TABLE
        | StdLib::STRING
        | StdLib::MATH
        | StdLib::BIT
        | StdLib::UTF8
        | StdLib::BUFFER
        | StdLib::VECTOR
        | StdLib::COROUTINE;
    let lua = Lua::new_with(libraries, LuaOptions::default())?;
    let globals = lua.globals();
    for name in REMOVED_GLOBALS {
        globals.raw_set(name, LuaValue::Nil)?;
    }
    api::install(&lua, &globals, context)?;
    crate::access::install(&lua, &globals, context, spent)?;
    crate::sound::install(&lua, &globals, context)?;
    crate::haptic::install(&lua, &globals, context)?;
    crate::net::install(&lua, &globals, net)?;
    #[cfg(feature = "page")]
    crate::page::install(&lua, &globals, context, net)?;
    crate::tween::install(&lua, &globals, context)?;
    crate::helpers::install(&lua, &globals, context)?;
    api::install_checksum(&lua, &globals, context)?;
    crate::emit::install(&lua, &globals, context)?;
    crate::place::install(&lua, &globals, context)?;
    crate::bones::install(&lua, &globals, context)?;
    crate::physics::install(&lua, &globals, context)?;
    crate::ground::install(&lua, &globals, context)?;
    crate::nav::install(&lua, &globals, context)?;
    crate::mesh::install(&lua, &globals, context)?;
    crate::stream::install(&lua, &globals, context)?;
    crate::save::install(&lua, &globals, context)?;
    crate::tuning::install(&lua, &globals, context)?;
    crate::ui::install(&lua, &globals, context)?;
    crate::math::install(&lua, &globals)?;
    finish(&lua, &globals, context)?;
    lua.sandbox(true)?;
    lua.set_compiler(crate::math::compiler(&globals)?);
    lua.set_memory_limit(MEMORY_LIMIT)?;
    // The interpreter counts every loop turn and function call into `spent`. Once the
    // budget is spent every further one raises, so the script unwinds however it is
    // nested and a `pcall` cannot go on past it.
    let counted = crate::budget::install(&lua, spent)?;
    Ok((lua, globals, counted))
}

/// Whether `code` declares `name` as a local anywhere: `local name`, `local a, name`,
/// `local function name`, a parameter `function f(a, name)` or a loop's `for name`.
/// Read from the text, so a nil there is not called an undefined global.
fn declares_local(code: &str, name: &str) -> bool {
    let is_word = |letter: char| letter.is_alphanumeric() || letter == '_';
    let words = |text: &str| text.split(|letter: char| !is_word(letter)).any(|word| word == name);
    code.lines().any(|line| {
        let line = line.split("--").next().unwrap_or_default();
        let declared =
            line.split("local ").skip(1).any(|after| words(after.split('=').next().unwrap_or_default()));
        let parameter = line.split("function").skip(1).any(|after| {
            after
                .split_once('(')
                .and_then(|(_, inside)| inside.split_once(')'))
                .is_some_and(|(inside, _)| words(inside))
        });
        let looped = line.trim_start().strip_prefix("for ").is_some_and(|after| {
            words(after.split(" in ").next().unwrap_or_default().split('=').next().unwrap_or_default())
        });
        declared || parameter || looped
    })
}
