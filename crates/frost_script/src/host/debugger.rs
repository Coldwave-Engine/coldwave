//! The script debugger: breakpoints, single steps, the stack with its locals, and text
//! run where the script stopped. Built only with the `debug` feature, which a shipped
//! game never has.
//!
//! With a debugger attached, each script's `step` runs in a coroutine of its own. A
//! breakpoint or a step stops it by yielding that coroutine: [`ScriptHost::step`] then
//! returns as if the step were over, with the world handed back, and
//! [`ScriptHost::paused`] says where the script stands. [`ScriptHost::resume`] lets it
//! go on from there and runs the scripts after it. Nothing is stored or skipped in
//! between, so a step that was stopped ten times ends as one that never was.
//!
//! What does not stop: a script's top level and its `on_scene` (they run as without a
//! debugger); a coroutine the script made itself; and code under a function of the
//! standard library that calls back into the script (a comparator of `table.sort`),
//! which Luau cannot leave and come back to.
//!
//! An error stops the script where it was raised, before the functions on the stack are
//! left, so their locals can be read; going on then ends the step with that error. An
//! error the script catches with `pcall` does not stop it, and neither does running out
//! of the step budget or of memory.

use std::cell::RefCell;
use std::rc::Rc;

use frost_core::{Entity, World};
use mlua::thread::ThreadStatus;
use mlua::{Function, MultiValue, Table, Thread, Value as LuaValue};

use super::{Entry, ScriptHost, STEP_BUDGET};
use crate::debug::{self, Halt, Mode};
use crate::error::ScriptError;

/// The code compiled for one script, each piece under its file's name: the script's
/// own, then each library its top level took in.
pub(super) type Chunks = Vec<(String, Function)>;

/// How many entries of a table one [`ScriptHost::expand`] gives.
const ENTRIES: usize = 100;
/// How many tables can be referred to while a script stands still.
const REFERENCES: usize = 10_000;
/// How much of a string is shown.
const SHOWN: usize = 200;
/// What the code run by [`ScriptHost::evaluate`] is called in an error.
const EVALUATED: &str = "(evaluate)";

/// How far a step command lets the script run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    /// To the next line of the function it is in, running the functions that line calls.
    Over,
    /// To the next line, inside a function the line calls when it calls one.
    Into,
    /// Until the function it is in returns.
    Out,
}

/// Why a script stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    /// It reached a breakpoint.
    Breakpoint,
    /// A step command was carried out.
    Step,
    /// It raised an error nothing caught.
    Error,
    /// A pause was asked for.
    Pause,
}

/// Where a script stands while it is stopped.
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    /// Why it stopped.
    pub reason: StopReason,
    /// The file of the line: a script's name or a library's.
    pub file: String,
    /// The line it stands on, which has not run yet; for an error, the line that raised it.
    pub line: u32,
    /// The column (from 1, in UTF-16 code units) it stands at: the line's first code, as
    /// Luau stops at lines; for an error, where on the line it failed (see
    /// [`crate::fault`]).
    pub column: u32,
    /// For an error that indexed or called a nil: the name that was nil.
    pub nil: Option<crate::Nil>,
    /// The entity the script last read, wrote or removed in this step, with its name
    /// when it has one.
    pub entity: Option<(Entity, Option<String>)>,
    /// The error, when that is why it stopped.
    pub error: Option<ScriptError>,
}

/// One function on a stopped script's stack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebugFrame {
    /// The file the function is written in.
    pub file: String,
    /// The line it stands on.
    pub line: u32,
    /// The column on that line, from 1 in UTF-16 code units: for the innermost frame the
    /// stop's ([`Stop::column`]), for the others the line's first code, as Luau keeps no
    /// column of a call.
    pub column: u32,
    /// The function's name, when it has one.
    pub function: Option<String>,
}

/// One named value of a stopped script: a local, an upvalue, an entry of a table, or
/// what evaluated text gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebugVariable {
    /// Its name, or for an entry of a table its key.
    pub name: String,
    /// Its Luau type: `number`, `string`, `table` and so on.
    pub kind: String,
    /// The value as text. A string is quoted and cut at 200 characters.
    pub text: String,
    /// For a table, what to hand [`ScriptHost::expand`] to read its entries. Good until
    /// the script goes on.
    pub reference: Option<u32>,
    /// For a number that is the handle the scripts were given for an entity, the
    /// entity. A script holds an entity as a number, so a count that happens to equal
    /// a handle has one too; whether the entity still lives is for the world to say.
    pub entity: Option<Entity>,
}

/// A script's step that stopped part way.
struct Suspended {
    /// Which script, by its place in the load order.
    index: usize,
    /// What its `step` was called with: the scripts after it are called with it too.
    argument: LuaValue,
    /// The coroutine the step stands in. `None` after an error: nothing is left to run.
    thread: Option<Thread>,
    stop: Stop,
    /// The stack, innermost first, as `debug::here` copied it.
    frames: Vec<Table>,
}

/// What a host keeps for its debugger.
#[derive(Default)]
pub(super) struct Debugger {
    /// The number the machine goes by in `debug`, while a debugger is attached.
    machine: Option<usize>,
    /// The lines asked for, by file.
    breakpoints: Vec<(String, Vec<u32>)>,
    suspended: RefCell<Option<Suspended>>,
    /// The stack as it was where an error was raised, until the run that raised it ends.
    caught: Rc<RefCell<Option<Table>>>,
    /// Whether an error a script raises goes by without a stop.
    passes: Rc<std::cell::Cell<bool>>,
    /// The standard library's `xpcall` and the function it is given: what a step runs under.
    runner: Option<(Function, Function)>,
    /// The tables handed out by reference since the script stopped.
    references: RefCell<Vec<Table>>,
}

impl Drop for Debugger {
    fn drop(&mut self) {
        if let Some(machine) = self.machine {
            debug::forget(machine);
        }
    }
}

impl ScriptHost {
    /// Attaches the debugger: from the next step on, breakpoints and step commands stop
    /// the scripts. A game runs the same with a debugger attached that stops nothing as
    /// with none: attaching runs no code and changes none that is loaded. Scripts
    /// loaded or reloaded while it is attached are compiled with the names of their
    /// locals ([`ScriptHost::named`]); without one, every script is compiled exactly
    /// as a shipped game compiles it.
    pub fn attach(&mut self) -> Result<(), ScriptError> {
        if self.attached() {
            return Ok(());
        }
        let refused = |error: mlua::Error| ScriptError::from_lua("the debugger", &error, super::MEMORY_LIMIT);
        let caught = Rc::clone(&self.debug.caught);
        let passes = Rc::clone(&self.debug.passes);
        let spent = Rc::clone(&self.spent);
        // Luau calls this where an error is raised that no `pcall` of the script
        // catches, with every function still on the stack.
        let handler = self.lua.create_function(move |lua, error: LuaValue| {
            let memory = matches!(&error, LuaValue::String(text) if text.as_bytes() == b"not enough memory");
            if !memory && !passes.get() && spent.get() <= STEP_BUDGET && caught.borrow().is_none() {
                let stack = debug::here(lua).ok();
                *caught.borrow_mut() = stack;
            }
            Ok(error)
        });
        let handler = handler.map_err(refused)?;
        let xpcall: Function = self.globals.raw_get("xpcall").map_err(refused)?;
        self.debug.machine = Some(debug::install(&self.lua).map_err(refused)?);
        self.debug.runner = Some((xpcall, handler));
        // What is compiled from now on has the names of its locals, for the debugger to
        // show. What is loaded already runs on as it is: see `recompile`.
        self.lua.set_compiler(crate::math::compiler(&self.globals).map_err(refused)?.set_debug_level(2));
        self.context.borrow_mut().compiled.clear();
        self.context.borrow_mut().bytecode = None;
        Ok(())
    }

    /// Detaches the debugger and forgets every breakpoint. A script that stands still
    /// stays so until [`ScriptHost::resume`], and then runs to the end of its step.
    pub fn detach(&mut self) {
        let Some(machine) = self.debug.machine.take() else { return };
        for (file, lines) in std::mem::take(&mut self.debug.breakpoints) {
            self.mark(&file, &lines, false);
        }
        debug::remove(&self.lua, machine);
        self.debug.runner = None;
        // Reading the globals only fails when memory runs out, and the next load says so.
        if let Ok(compiler) = crate::math::compiler(&self.globals) {
            self.lua.set_compiler(compiler);
            self.context.borrow_mut().compiled.clear();
        }
        // What the debugger held is let go of now, so the scripts' memory is theirs
        // alone again: a function of the host's is only freed by a second collection.
        let _ = self.lua.gc_collect();
        let _ = self.lua.gc_collect();
    }

    /// Whether every loaded script was compiled with the names of its locals: while a
    /// debugger was attached. A script that was not shows no locals and no upvalues
    /// when it stops; everything else of the debugger works on it.
    pub fn named(&self) -> bool {
        self.scripts.iter().all(|script| script.source.1)
    }

    /// Compiles again every loaded script that is not compiled as scripts are now:
    /// with the names of its locals while a debugger is attached, as a shipped game
    /// compiles it otherwise. Each is a reload from the source the script has: it
    /// keeps its `state` and its top level runs again, so what it keeps in variables
    /// of its own starts over. That can change how the game goes on, which is why
    /// attaching and detaching do not do it by themselves. A script whose top level
    /// now fails keeps the code it had. What the top levels ask to be heard, or to be
    /// loaded as a scene, they asked once already and is dropped. Does nothing while a
    /// script is stopped.
    pub fn recompile(&mut self) {
        if self.paused().is_some() {
            return;
        }
        let named = self.attached();
        let asked = {
            let context = self.context.borrow();
            (context.sounds.len(), context.scene.clone(), self.net.borrow().asked.len())
        };
        for index in 0..self.scripts.len() {
            let (name, (source, as_is)) =
                (self.scripts[index].name.clone(), self.scripts[index].source.clone());
            if as_is != named {
                let _ = self.reload(&name, &source);
            }
        }
        {
            let mut context = self.context.borrow_mut();
            context.sounds.truncate(asked.0);
            context.scene = asked.1;
            self.net.borrow_mut().asked.truncate(asked.2);
        }
        // The code that was replaced is let go of now, not at the next reload.
        let _ = self.lua.gc_collect();
    }

    /// Whether a debugger is attached.
    pub fn attached(&self) -> bool {
        self.debug.machine.is_some()
    }

    /// Makes `lines` the breakpoints of `file` (a script's name or a library's), in place
    /// of those it had. Returns each line asked for with the line the breakpoint is on:
    /// the same, or the next line that has code when that one has none, or `None` when
    /// no such line follows or no loaded code is from that file. The lines are kept
    /// either way and set again whenever the file is loaded or reloaded.
    pub fn set_breakpoints(&mut self, file: &str, lines: &[u32]) -> Vec<(u32, Option<u32>)> {
        let before = self.debug.breakpoints.iter().position(|(known, _)| known == file);
        if let Some(before) = before {
            let (_, old) = self.debug.breakpoints.remove(before);
            self.mark(file, &old, false);
        }
        if !lines.is_empty() {
            self.debug.breakpoints.push((file.to_owned(), lines.to_vec()));
        }
        self.mark(file, lines, true)
    }

    /// Sets or clears `lines` in every piece of loaded code that is from `file`, and
    /// returns where each landed in the first.
    fn mark(&self, file: &str, lines: &[u32], on: bool) -> Vec<(u32, Option<u32>)> {
        let mut landed: Vec<(u32, Option<u32>)> = lines.iter().map(|line| (*line, None)).collect();
        let chunks = self.scripts.iter().flat_map(|script| &script.chunks);
        for (nth, (_, chunk)) in chunks.filter(|(known, _)| known == file).enumerate() {
            for (line, landed) in &mut landed {
                let at = debug::breakpoint(&self.lua, chunk, *line, on);
                if nth == 0 {
                    *landed = at;
                }
            }
        }
        landed
    }

    /// Sets the breakpoints that are asked for in code that was just loaded.
    pub(super) fn bind(&self, chunks: &Chunks) {
        for (file, chunk) in chunks {
            let lines = self.debug.breakpoints.iter().filter(|(known, _)| known == file);
            for line in lines.flat_map(|(_, lines)| lines) {
                debug::breakpoint(&self.lua, chunk, *line, true);
            }
        }
    }

    /// Asks the scripts to stop at the first line that runs next.
    pub fn pause(&mut self) {
        if let Some(machine) = self.debug.machine {
            debug::set_mode(machine, Mode::Next(Halt::Pause));
        }
    }

    /// Where a script stands, while one is stopped.
    pub fn paused(&self) -> Option<Stop> {
        self.debug.suspended.borrow().as_ref().map(|suspended| suspended.stop.clone())
    }

    /// The script whose step is stopped, by the name it was loaded under: the stop's
    /// file is a library's when it stands in one.
    pub fn paused_script(&self) -> Option<String> {
        let suspended = self.debug.suspended.borrow();
        suspended.as_ref().map(|suspended| self.scripts[suspended.index].name.clone())
    }

    /// Lets the stopped script go on: to the next breakpoint, or as far as `step` says.
    /// It runs until it stops again ([`ScriptHost::paused`] then says where) or its step
    /// ends, and then the scripts after it run, as [`ScriptHost::step`] would have run
    /// them. `world` is the world that step was given. Returns what the step returns:
    /// the first error, once it is over. Does nothing when no script is stopped.
    pub fn resume(&mut self, world: &mut World, step: Option<StepKind>) -> Result<(), ScriptError> {
        let Some(suspended) = self.debug.suspended.borrow_mut().take() else { return Ok(()) };
        self.debug.references.borrow_mut().clear();
        let mode = match step {
            None => Mode::Run,
            Some(StepKind::Over) => Mode::Over,
            Some(StepKind::Into) => Mode::Into,
            Some(StepKind::Out) => Mode::Out,
        };
        let machine = self.debug.machine.unwrap_or_default();
        self.context.borrow_mut().world = Some(std::mem::take(world));
        let result = match (suspended.thread, suspended.stop.error) {
            // The step ended where the error was raised; a step command from there
            // stops at the first line that runs next.
            (_, Some(error)) => {
                debug::set_mode(machine, if step.is_some() { Mode::Next(Halt::Step) } else { Mode::Run });
                Err(error)
            }
            (None, None) => Ok(()),
            (Some(thread), None) => {
                debug::go_on(machine, &thread, mode);
                let outcome = thread.resume::<MultiValue>(());
                match self.after(suspended.index, &suspended.argument, thread, outcome) {
                    Ok(true) => self.run_from(suspended.index + 1, Entry::Step, &suspended.argument),
                    Ok(false) => Ok(()),
                    Err(error) => Err(error),
                }
            }
        };
        self.settle(world, result)
    }

    /// Runs one script's `step` under the debugger. `true` when it ran to its end,
    /// `false` when it stopped.
    pub(super) fn debugged(
        &self,
        index: usize,
        function: &Function,
        argument: &LuaValue,
    ) -> Result<bool, ScriptError> {
        let name = &self.scripts[index].name;
        let (Some(machine), Some((xpcall, handler))) = (self.debug.machine, &self.debug.runner) else {
            return self.guarded(name, || function.call::<()>(argument.clone())).map(|()| true);
        };
        self.spent.set(0);
        self.context.borrow().last.set(None);
        self.debug.caught.borrow_mut().take();
        let thread = self.lua.create_thread(xpcall.clone()).map_err(|error| self.error(name, &error))?;
        debug::begin(machine, &thread);
        let outcome = thread.resume::<MultiValue>((function.clone(), handler.clone(), argument.clone()));
        self.after(index, argument, thread, outcome)
    }

    /// Reads what a script's coroutine did when it last ran: stopped (`false`), ended
    /// (`true`) or failed.
    fn after(
        &self,
        index: usize,
        argument: &LuaValue,
        thread: Thread,
        outcome: mlua::Result<MultiValue>,
    ) -> Result<bool, ScriptError> {
        let name = &self.scripts[index].name;
        let machine = self.debug.machine.unwrap_or_default();
        let yielded = thread.status() == ThreadStatus::Resumable;
        if let (Some((halt, line)), true) = (debug::stopped(machine), yielded) {
            let reason = match halt {
                Halt::Breakpoint => StopReason::Breakpoint,
                Halt::Step => StopReason::Step,
                Halt::Pause => StopReason::Pause,
            };
            let frames = debug::stack(&self.lua).map(listed).unwrap_or_default();
            let stop = self.stop(reason, (name, line), &frames, None);
            let suspended =
                Suspended { index, argument: argument.clone(), thread: Some(thread), stop, frames };
            self.debug.suspended.replace(Some(suspended));
            return Ok(false);
        }
        debug::end(machine);
        // The count decides, not the error, as without a debugger.
        if self.spent.get() > STEP_BUDGET {
            return Err(ScriptError::StepBudget { script: name.clone(), budget: STEP_BUDGET });
        }
        let finished = match outcome {
            Err(error) => Err(error),
            // The script yielded by itself, outside any coroutine of its own: what
            // Luau says of that without a debugger.
            Ok(_) if yielded => {
                Err(mlua::Error::runtime("attempt to yield across metamethod/C-call boundary"))
            }
            Ok(returned) => verdict(returned),
        };
        let Err(error) = finished else { return Ok(true) };
        let error = self.error(name, &error);
        let caught = self.debug.caught.borrow_mut().take();
        let (Some(stack), ScriptError::Runtime { line, .. }) = (caught, &error) else { return Err(error) };
        let frames = listed(stack);
        let line = line.and_then(|line| u32::try_from(line).ok()).unwrap_or(0);
        let stop = self.stop(StopReason::Error, (name, line), &frames, Some(error));
        self.debug.suspended.replace(Some(Suspended {
            index,
            argument: argument.clone(),
            thread: None,
            stop,
            frames,
        }));
        Ok(false)
    }

    /// Where the script stands: the innermost function of `frames`, or `fallback` (a
    /// file and a line) when the stack has no Luau function.
    fn stop(
        &self,
        reason: StopReason,
        fallback: (&str, u32),
        frames: &[Table],
        error: Option<ScriptError>,
    ) -> Stop {
        let top = frames.first().map(frame);
        let (file, line) = top.map_or((fallback.0.to_owned(), fallback.1), |top| (top.file, top.line));
        let context = self.context.borrow();
        let name =
            |touched| context.world.as_ref().and_then(|world| world.name_of(touched)).map(str::to_owned);
        let entity = context.last.get().map(|touched| (touched, name(touched)));
        // The column on the line it stands on: for an error, where on it it failed.
        let code = context.code_of(&file);
        let text = code.as_deref().and_then(|code| code.lines().nth((line as usize).checked_sub(1)?));
        let message = match &error {
            Some(ScriptError::Runtime { message, .. }) => Some(message.as_str()),
            _ => None,
        };
        let fault = text
            .zip(message)
            .map(|(text, message)| crate::fault(text, message, |dotted| self.known(code.as_deref(), dotted)));
        let column = fault.as_ref().map_or_else(|| text.map_or(1, crate::first_column), |fault| fault.column);
        let nil = fault.and_then(|fault| fault.nil);
        Stop { reason, file, line, column, nil, entity, error }
    }

    /// The stopped script's stack, innermost function first: at most 64 frames, with the
    /// engine's own functions left out. Empty when no script is stopped.
    pub fn stack(&self) -> Vec<DebugFrame> {
        let suspended = self.debug.suspended.borrow();
        let Some(suspended) = suspended.as_ref() else { return Vec::new() };
        let context = self.context.borrow();
        let first = |frame: &DebugFrame| {
            let code = context.code_of(&frame.file);
            let text =
                code.as_deref().and_then(|code| code.lines().nth((frame.line as usize).checked_sub(1)?));
            text.map_or(1, crate::first_column)
        };
        let mut frames: Vec<DebugFrame> = suspended.frames.iter().map(frame).collect();
        for (at, one) in frames.iter_mut().enumerate() {
            one.column = match at {
                0 if (one.file.as_str(), one.line) == (suspended.stop.file.as_str(), suspended.stop.line) => {
                    suspended.stop.column
                }
                _ => first(one),
            };
        }
        frames
    }

    /// The locals in scope and the upvalues of one function on the stack, numbered as
    /// [`ScriptHost::stack`] lists them, from 0. Locals come as Luau keeps them: those of
    /// the innermost block first. `None` when there is no such frame.
    pub fn scope(&self, frame: usize) -> Option<(Vec<DebugVariable>, Vec<DebugVariable>)> {
        let suspended = self.debug.suspended.borrow();
        let frame = suspended.as_ref()?.frames.get(frame)?;
        let show = |named: Vec<(String, LuaValue)>| {
            named.into_iter().map(|(name, value)| self.variable(name, &value)).collect()
        };
        // Code compiled without names still says what a function's upvalues hold.
        let mut upvalues = named(frame, "upnames", "upvalues", "upcount");
        for (at, (name, _)) in upvalues.iter_mut().enumerate().filter(|(_, (name, _))| name.is_empty()) {
            *name = format!("(upvalue {})", at + 1);
        }
        Some((show(named(frame, "names", "values", "count")), show(upvalues)))
    }

    /// Whether a script stops where it raises an error nothing catches (the default),
    /// or the error ends the step as it does with no debugger.
    pub fn stop_on_errors(&mut self, stop: bool) {
        self.debug.passes.set(!stop);
    }

    /// Whether a script stops where it raises an error.
    pub fn stops_on_errors(&self) -> bool {
        !self.debug.passes.get()
    }

    /// The entries of a table that was handed out by reference since the script stopped:
    /// a hundred of them after the first `from`, in the order Luau walks the table, and
    /// whether there are more. `None` when the reference is not one of them.
    pub fn expand(&self, reference: u32, from: usize) -> Option<(Vec<DebugVariable>, bool)> {
        let at = usize::try_from(reference).ok()?.checked_sub(1)?;
        let table = self.debug.references.borrow().get(at)?.clone();
        let mut entries = Vec::new();
        for pair in table.pairs::<LuaValue, LuaValue>().skip(from) {
            let Ok((key, value)) = pair else { break };
            if entries.len() == ENTRIES {
                return Some((entries, true));
            }
            let name = match &key {
                LuaValue::String(key) => key.to_string_lossy(),
                other => format!("[{}]", shown(other).1),
            };
            entries.push(self.variable(name, &value));
        }
        Some((entries, false))
    }

    /// Runs `text` as Luau where the script stands: as an expression, or when it is
    /// none, as statements. It sees the locals and upvalues of `frame` and what the
    /// frame's script sees, calls the script API against `world`, and may change the
    /// game. Assigning to a local changes a copy, not the script's local. Returns the
    /// first value it gives; the name of the result is `text`.
    pub fn evaluate(
        &mut self,
        world: &mut World,
        frame: usize,
        text: &str,
    ) -> Result<DebugVariable, ScriptError> {
        let refused = |error: mlua::Error| self.error(EVALUATED, &error);
        let (visible, environment) = {
            let suspended = self.debug.suspended.borrow();
            let copied = suspended.as_ref().and_then(|suspended| suspended.frames.get(frame));
            let Some(frame) = copied else {
                return Err(refused(mlua::Error::runtime(format!("there is no frame {frame} on the stack"))));
            };
            // Luau lists the locals of the innermost block first, so the first of a name
            // is the one the script would read; and a local hides an upvalue.
            let mut visible = named(frame, "names", "values", "count");
            visible.extend(named(frame, "upnames", "upvalues", "upcount"));
            let function = frame.raw_get::<Function>("func").ok();
            (
                visible,
                function.and_then(|function| function.environment()).unwrap_or_else(|| self.globals.clone()),
            )
        };
        let find = self.lua.create_function(move |_, (_, key): (LuaValue, LuaValue)| {
            if let LuaValue::String(name) = &key {
                let name = name.to_string_lossy();
                if let Some((_, value)) = visible.iter().find(|(known, _)| *known == name) {
                    return Ok(value.clone());
                }
            }
            environment.get::<LuaValue>(key)
        });
        let scope = self.lua.create_table().map_err(refused)?;
        let fallback = self.lua.create_table().map_err(refused)?;
        fallback.raw_set("__index", find.map_err(refused)?).map_err(refused)?;
        scope.set_metatable(Some(fallback)).map_err(refused)?;
        let compile = |source: &str| {
            let chunk = self.lua.load(source).set_name(format!("={EVALUATED}"));
            chunk.set_environment(scope.clone()).into_function()
        };
        let chunk = compile(&format!("return {text}")).or_else(|_| compile(text)).map_err(refused)?;

        // The stopped step's count and its last entity are its own.
        let (spent, last) = (self.spent.get(), self.context.borrow().last.get());
        self.context.borrow_mut().world = Some(std::mem::take(world));
        let result = self.guarded(EVALUATED, || chunk.call::<LuaValue>(()));
        *world = self.context.borrow_mut().world.take().expect("the world was lent in above");
        self.spent.set(spent);
        self.context.borrow().last.set(last);
        result.map(|value| self.variable(text.to_owned(), &value))
    }

    /// A value as the debugger shows it. A table is remembered, to be expanded.
    fn variable(&self, name: String, value: &LuaValue) -> DebugVariable {
        let (kind, text) = shown(value);
        let reference = match value {
            LuaValue::Table(table) => {
                let mut references = self.debug.references.borrow_mut();
                (references.len() < REFERENCES).then(|| {
                    references.push(table.clone());
                    references.len() as u32
                })
            }
            _ => None,
        };
        let entity = match value {
            LuaValue::Number(number) => self.context.borrow().handed(*number),
            LuaValue::Integer(number) => self.context.borrow().handed(*number as f64),
            _ => None,
        };
        DebugVariable { name, kind: kind.to_owned(), text, reference, entity }
    }
}

/// What `xpcall` returned: nothing wrong, or the error it caught.
fn verdict(returned: MultiValue) -> mlua::Result<()> {
    let mut returned = returned.into_iter();
    match (returned.next(), returned.next()) {
        (Some(LuaValue::Boolean(true)), _) => Ok(()),
        (_, Some(LuaValue::Error(error))) => Err(*error),
        (_, Some(LuaValue::String(text))) if text.as_bytes() == b"not enough memory" => {
            Err(mlua::Error::MemoryError(text.to_string_lossy()))
        }
        (_, Some(LuaValue::String(text))) => Err(mlua::Error::RuntimeError(text.to_string_lossy())),
        (_, other) => {
            let other = other.unwrap_or(LuaValue::Nil);
            Err(mlua::Error::RuntimeError(other.to_string().unwrap_or_else(|_| other.type_name().to_owned())))
        }
    }
}

/// The frames of a copied stack, innermost first.
fn listed(stack: Table) -> Vec<Table> {
    stack.sequence_values::<Table>().map_while(Result::ok).collect()
}

fn frame(copied: &Table) -> DebugFrame {
    let source: String = copied.raw_get("source").unwrap_or_default();
    DebugFrame {
        // A chunk's name is written with a mark before it that says it is a name.
        file: source.strip_prefix(['=', '@']).unwrap_or(&source).to_owned(),
        line: copied.raw_get("line").unwrap_or(0),
        column: 1,
        function: copied.raw_get("name").ok(),
    }
}

/// The names and values a copied frame keeps under three keys: see `debug::here`.
fn named(copied: &Table, names: &str, values: &str, count: &str) -> Vec<(String, LuaValue)> {
    let (Ok(names), Ok(values)) = (copied.raw_get::<Table>(names), copied.raw_get::<Table>(values)) else {
        return Vec::new();
    };
    let count: usize = copied.raw_get(count).unwrap_or(0);
    let pair = |at: usize| Some((names.raw_get::<String>(at).ok()?, values.raw_get::<LuaValue>(at).ok()?));
    (1..=count).filter_map(pair).collect()
}

/// A value's type and its text.
fn shown(value: &LuaValue) -> (&'static str, String) {
    match value {
        LuaValue::Nil => ("nil", "nil".to_owned()),
        LuaValue::Boolean(value) => ("boolean", value.to_string()),
        LuaValue::Integer(value) => ("number", value.to_string()),
        LuaValue::Number(value) if value.fract() == 0.0 && value.abs() < 1e15 => {
            ("number", format!("{value:.0}"))
        }
        LuaValue::Number(value) => ("number", value.to_string()),
        LuaValue::String(value) => {
            let value = value.to_string_lossy();
            let cut = value.char_indices().nth(SHOWN).map_or(value.len(), |(at, _)| at);
            let more = if cut < value.len() { "..." } else { "" };
            ("string", format!("{:?}{more}", &value[..cut]))
        }
        LuaValue::Vector(value) => ("vector", format!("{}, {}, {}", value.x(), value.y(), value.z())),
        LuaValue::Table(_) => ("table", "table".to_owned()),
        LuaValue::Function(_) => ("function", "function".to_owned()),
        other => (other.type_name(), other.type_name().to_owned()),
    }
}
