//! The calls into Luau's debugging interface, which the binding does not wrap: the one
//! file of this crate with `unsafe` in it, built only with the `debug` feature. What is
//! here sets and clears breakpoints, turns single steps on and off, decides in two
//! callbacks whether the running script stops, and copies a stack into Luau tables.
//! Everything it gives out is a number, a [`Table`] or nothing; the debugger itself
//! (`host/debugger.rs`) is safe code over these.
//!
//! Why each block is sound comes down to the same few facts, said once here and pointed
//! to from each block:
//!
//! - **States.** A `lua_State` pointer is either the one the binding hands a closure of
//!   [`Lua::exec_raw`] or a callback (alive for that call), or [`Thread::state`] of a
//!   `Thread` that is borrowed for the length of the call, so the coroutine is alive and
//!   belongs to the same machine.
//! - **Protected.** Whatever can raise a Luau error (it allocates) is called inside
//!   `exec_raw`, which runs its closure under a protected call and returns the error.
//!   The calls made outside one (`lua_singlestep`, `lua_atbreakpoint`, `lua_stackdepth`,
//!   `lua_isyieldable`, `lua_mainthread`) read or write one field and raise nothing.
//! - **Stack.** Every block leaves the stacks as its comment says: what it pushes it
//!   pops, moves or returns, after asking for the room.
//! - **Threads.** A machine is used from one thread (the binding is built without
//!   `send`), which is why what the callbacks decide from is in a `thread_local`.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ffi::{c_int, CStr};

use mlua::{ffi, Function, Lua, Table, Thread};

/// Calls `then` with the file and the line of the Luau function nearest the top of the
/// running stack, past up to two of Luau's own (`pcall`): where an engine call a script
/// made was made. One `lua_getinfo` a frame, where the binding's `inspect_stack` makes
/// three and copies the names; profiling every such call is what it is for.
pub(crate) fn place<T>(lua: &Lua, then: impl FnOnce(&str, u32) -> T) -> Option<T> {
    lua.exec_raw_lua(|raw| {
        let l = raw.state();
        // SAFETY: states (the running state, during a callback), stack: `lua_getinfo`
        // with "sl" pushes nothing. The strings it points to belong to the function's
        // prototype, which its frame keeps alive; they are read before this returns.
        unsafe {
            let mut ar: ffi::lua_Debug = std::mem::zeroed();
            for level in 1..=3 {
                if ffi::lua_getinfo(l, level, c"sl".as_ptr(), &mut ar) == 0 {
                    return None;
                }
                if ar.source.is_null() || CStr::from_ptr(ar.what) == c"C" {
                    continue;
                }
                let file = std::str::from_utf8(CStr::from_ptr(ar.source).to_bytes()).ok()?;
                let line = u32::try_from(ar.currentline).ok()?;
                return Some(then(file.strip_prefix('=').unwrap_or(file), line));
            }
            None
        }
    })
}

/// A Luau function on the running stack, as [`callers`] hands it out.
pub(crate) struct Called<'a> {
    /// Its chunk's name as the interpreter holds it: where its bytes are and how many,
    /// when they are UTF-8.
    pub(crate) held: Option<(usize, usize)>,
    /// Its chunk's name as a message has it.
    pub(crate) short: Option<&'a CStr>,
    /// The line it is defined at, and the line it is at; 0 where the machine has none.
    pub(crate) defined: u32,
    pub(crate) line: u32,
}

/// Calls `each` with every function on the running stack from the one that called the
/// engine outwards, at most `most` of them and `None` for one that is not Luau's, until
/// it answers false. One `lua_getinfo` a frame and nothing copied, as [`place`]: what a
/// world that keeps its writers asks at every write a script makes.
pub(crate) fn callers(lua: &Lua, most: usize, mut each: impl FnMut(Option<Called<'_>>) -> bool) {
    lua.exec_raw_lua(|raw| {
        let l = raw.state();
        // SAFETY: states (the running state, during a callback), stack: `lua_getinfo`
        // with "sl" pushes nothing. The strings it points to belong to the function's
        // prototype and to `ar`, which its frame and this block keep alive; `each` reads
        // them before the next frame is asked.
        unsafe {
            let mut ar: ffi::lua_Debug = std::mem::zeroed();
            for level in 1..=most as c_int {
                if ffi::lua_getinfo(l, level, c"sl".as_ptr(), &mut ar) == 0 {
                    return;
                }
                let luau = ar.what.is_null() || CStr::from_ptr(ar.what) != c"C";
                let called = luau.then(|| {
                    let source = (!ar.source.is_null()).then(|| CStr::from_ptr(ar.source).to_bytes());
                    let held = source.filter(|name| std::str::from_utf8(name).is_ok());
                    Called {
                        held: held.map(|name| (name.as_ptr() as usize, name.len())),
                        short: (!ar.short_src.is_null()).then(|| CStr::from_ptr(ar.short_src)),
                        defined: u32::try_from(ar.linedefined).unwrap_or(0),
                        line: u32::try_from(ar.currentline).unwrap_or(0),
                    }
                });
                if !each(called) {
                    return;
                }
            }
        }
    })
}

/// How many frames of a stack are copied, innermost first.
const FRAMES: ffi::lua_Integer = 64;
/// Where in the machine's registry a callback leaves the stack it copied.
const KEPT: &CStr = c"frost.debug.stack";

/// Why a script stopped where a callback decided it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Halt {
    /// It reached a breakpoint.
    Breakpoint,
    /// A step command was carried out.
    Step,
    /// A pause was asked for.
    Pause,
}

/// What the script is let run to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The next breakpoint.
    Run,
    /// The first line that runs, whatever it is, for this reason.
    Next(Halt),
    /// The next line, in this function or one it calls.
    Into,
    /// The next line of this function, or of its caller once it returns.
    Over,
    /// The line its caller goes on with.
    Out,
}

/// What the callbacks of one machine decide from.
struct Control {
    /// The machine's main state, as a number: what tells the machines of one thread apart.
    machine: usize,
    /// The coroutine a script's step is running in, as a number; 0 between runs. Nothing
    /// stops anywhere else: not a script's top level, not a coroutine a script made.
    run: usize,
    mode: Mode,
    /// Where the run last stopped: its stack depth and its line. A step is told from here.
    depth: c_int,
    line: c_int,
    /// The run stands on a breakpoint it already stopped for: let it pass once.
    skip: bool,
    /// The run was just stopped, for this reason, on this line.
    stopped: Option<(Halt, c_int)>,
}

thread_local! {
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    static CONTROLS: RefCell<Vec<Control>> = const { RefCell::new(Vec::new()) };
}

fn with<T>(machine: usize, change: impl FnOnce(&mut Control) -> T) -> Option<T> {
    CONTROLS.with_borrow_mut(|controls| {
        controls.iter_mut().find(|control| control.machine == machine).map(change)
    })
}

/// Makes the machine call this file at breakpoints and single steps, and returns the
/// number the machine goes by in every other call here.
pub(crate) fn install(lua: &Lua) -> mlua::Result<usize> {
    let mut machine = 0;
    // SAFETY: states, protected. The callbacks record is the machine's own and lives as
    // long as it; the two functions stored in it are below and have the type it names.
    // The stack is not touched.
    unsafe {
        lua.exec_raw::<()>((), |l| {
            machine = ffi::lua_mainthread(l) as usize;
            let callbacks = ffi::lua_callbacks(l);
            (*callbacks).debugbreak = Some(on_break);
            (*callbacks).debugstep = Some(on_step);
        })?;
    }
    CONTROLS.with_borrow_mut(|controls| {
        controls.retain(|control| control.machine != machine);
        controls.push(Control {
            machine,
            run: 0,
            mode: Mode::Run,
            depth: 0,
            line: 0,
            skip: false,
            stopped: None,
        });
    });
    Ok(machine)
}

/// Undoes [`install`]: the machine calls nothing of this file any more.
pub(crate) fn remove(lua: &Lua, machine: usize) {
    // SAFETY: as in `install`; the fields are set back to what a new machine has.
    let cleared = unsafe {
        lua.exec_raw::<()>((), |l| {
            let callbacks = ffi::lua_callbacks(l);
            (*callbacks).debugbreak = None;
            (*callbacks).debugstep = None;
        })
    };
    // Only a full stack refuses the call, and then the callbacks find no control below.
    let _ = cleared;
    forget(machine);
}

/// Drops what is kept for a machine that is gone or no longer debugged.
pub(crate) fn forget(machine: usize) {
    CONTROLS.with_borrow_mut(|controls| controls.retain(|control| control.machine != machine));
}

/// Sets (`on`) or clears a breakpoint in the code `chunk` was compiled from, the
/// functions inside it included, on `line` or on the next line after it that has code.
/// Returns that line, or `None` when no line from `line` on has any.
pub(crate) fn breakpoint(lua: &Lua, chunk: &Function, line: u32, on: bool) -> Option<u32> {
    let line = c_int::try_from(line).ok()?;
    // SAFETY: states, protected, stack. The one argument is `chunk`, a Luau function
    // (never a C one: it comes from compiling source), which is what `lua_breakpoint`
    // requires at the index given; it is replaced by the number returned.
    let landed = unsafe {
        lua.exec_raw::<ffi::lua_Integer>(chunk, |l| {
            let landed = ffi::lua_breakpoint(l, -1, line, c_int::from(on));
            ffi::lua_pop(l, 1);
            ffi::lua_pushinteger(l, ffi::lua_Integer::from(landed));
        })
    };
    landed.ok().and_then(|landed| u32::try_from(landed).ok())
}

fn single_step(thread: &Thread, on: bool) {
    // SAFETY: states. Sets one flag of a live coroutine.
    unsafe { ffi::lua_singlestep(thread.state(), c_int::from(on)) }
}

/// A script's step is about to start in `thread`: stops count from here.
pub(crate) fn begin(machine: usize, thread: &Thread) {
    let mode = with(machine, |control| {
        control.run = thread.state() as usize;
        control.skip = false;
        control.stopped = None;
        control.mode
    });
    single_step(thread, mode.is_some_and(|mode| mode != Mode::Run));
}

/// The run that stopped in `thread` is about to go on, to `mode`.
pub(crate) fn go_on(machine: usize, thread: &Thread, mode: Mode) {
    // SAFETY: states. Reads whether the instruction the coroutine stands on is a
    // breakpoint: it runs that instruction again when resumed.
    let standing = unsafe { ffi::lua_atbreakpoint(thread.state()) } != 0;
    with(machine, |control| {
        control.mode = mode;
        control.skip = standing;
        control.stopped = None;
    });
    single_step(thread, mode != Mode::Run);
}

/// Why and on which line the run just stopped, when a callback stopped it. Asked once.
pub(crate) fn stopped(machine: usize) -> Option<(Halt, u32)> {
    let (halt, line) = with(machine, |control| control.stopped.take())??;
    Some((halt, u32::try_from(line).unwrap_or(0)))
}

/// The run is over. A step command that ran off the end of the script stops at the
/// first line of whichever script runs next.
pub(crate) fn end(machine: usize) {
    with(machine, |control| {
        control.run = 0;
        if matches!(control.mode, Mode::Into | Mode::Over | Mode::Out) {
            control.mode = Mode::Next(Halt::Step);
        }
    });
}

/// Sets what the next run goes to, between runs.
pub(crate) fn set_mode(machine: usize, mode: Mode) {
    with(machine, |control| control.mode = mode);
}

/// Stops the coroutine `l` when `decide` says so and it can be stopped here, after
/// copying its stack to where [`stack`] finds it.
///
/// # Safety
///
/// `l` is the state Luau handed a debug callback.
unsafe fn stop_if(
    l: *mut ffi::lua_State,
    line: c_int,
    decide: impl FnOnce(&mut Control, c_int) -> Option<Halt>,
) {
    // SAFETY: states. Each call reads one field of the live state the callback was given.
    let (machine, depth, yieldable) =
        unsafe { (ffi::lua_mainthread(l) as usize, ffi::lua_stackdepth(l), ffi::lua_isyieldable(l) != 0) };
    let stop = with(machine, |control| {
        if control.run != l as usize {
            return false;
        }
        let Some(halt) = decide(control, depth) else { return false };
        // Under a C function that cannot be left and come back to (a comparator of
        // `table.sort`), the script cannot stop: it runs on.
        if !yieldable {
            return false;
        }
        control.stopped = Some((halt, line));
        control.depth = depth;
        control.line = line;
        true
    });
    if stop == Some(true) {
        // SAFETY: states, stack. The stack is copied here, inside the callback, because
        // only here does Luau count the instruction the script stands on as the one
        // that runs next, which is what decides the line and which locals are in scope.
        // Luau gives a callback room for twenty values; the copy holds seven at most
        // and leaves none. If memory runs out the copy raises, which a callback may:
        // the script then ends with that error, and no value of this function that
        // needs dropping is alive (nothing is borrowed here). `lua_yield` raises only
        // where the coroutine cannot yield, which was just asked; with no results it
        // changes nothing but the coroutine's status, and the interpreter leaves the
        // callback's caller as soon as it sees that.
        unsafe {
            copy_stack(l);
            ffi::lua_setfield(l, ffi::LUA_REGISTRYINDEX, KEPT.as_ptr());
            ffi::lua_yield(l, 0);
        }
    }
}

/// Luau calls this where a breakpoint was set, before the line's first instruction.
unsafe extern "C-unwind" fn on_break(l: *mut ffi::lua_State, ar: *mut ffi::lua_Debug) {
    // SAFETY: Luau passes a state and a record it filled, both alive for this call.
    unsafe {
        stop_if(l, (*ar).currentline, |control, _| match std::mem::take(&mut control.skip) {
            true => None,
            false => Some(Halt::Breakpoint),
        });
    }
}

/// Luau calls this before every instruction of a coroutine that single-steps.
unsafe extern "C-unwind" fn on_step(l: *mut ffi::lua_State, ar: *mut ffi::lua_Debug) {
    // SAFETY: as in `on_break`.
    unsafe {
        let line = (*ar).currentline;
        stop_if(l, line, |control, depth| {
            let moved = depth != control.depth || line != control.line;
            match control.mode {
                Mode::Run => None,
                Mode::Next(halt) => Some(halt),
                Mode::Into => moved.then_some(Halt::Step),
                Mode::Over => {
                    (depth < control.depth || (depth == control.depth && moved)).then_some(Halt::Step)
                }
                Mode::Out => (depth < control.depth).then_some(Halt::Step),
            }
        });
    }
}

/// The stack a callback copied when it last stopped a script: see [`here`] for its
/// shape. Taken once.
pub(crate) fn stack(lua: &Lua) -> mlua::Result<Table> {
    // SAFETY: states, protected, stack. Reads one field of the registry, which is left
    // on the stack as the result, and clears the field.
    unsafe {
        lua.exec_raw::<Table>((), |l| {
            ffi::lua_getfield(l, ffi::LUA_REGISTRYINDEX, KEPT.as_ptr());
            ffi::lua_pushnil(l);
            ffi::lua_setfield(l, ffi::LUA_REGISTRYINDEX, KEPT.as_ptr());
        })
    }
}

/// Copies the stack of the code that is running now into tables. Asked from inside a
/// function a script called (the function Luau calls where an error is raised): a list
/// of frames, innermost first, C functions left out, [`FRAMES`] at most. A frame is
/// `{source, line, name, func, names, values, count, upnames, upvalues, upcount}`: the
/// locals in scope are `names[i]` and `values[i]` for `i` from 1 to `count` (a nil value
/// is a hole), the function's upvalues the same under the `up` keys.
pub(crate) fn here(lua: &Lua) -> mlua::Result<Table> {
    // SAFETY: states, protected, stack: the list `copy_stack` leaves is the result.
    unsafe { lua.exec_raw::<Table>((), |l| copy_stack(l)) }
}

/// Pushes the list [`here`] describes, read from the call frames of `l` itself.
///
/// # Safety
///
/// `l` is a live state with room for seven more values, and a Luau error raised here
/// (memory) must be one the caller can let pass.
unsafe fn copy_stack(l: *mut ffi::lua_State) {
    // SAFETY: stack. Levels count call frames, which nothing here adds or removes.
    // `lua_getlocal`, `lua_getupvalue` and `lua_getinfo` with "f" push one value each;
    // every `lua_setfield` and `lua_rawseti` pops what it stores, into the table at the
    // index its comment gives. The names are C strings owned by the function's
    // prototype, which its frame keeps alive. One table, the list, is left.
    unsafe {
        ffi::lua_createtable(l, 0, 0);
        let (mut level, mut kept) = (0, 0);
        let mut ar: ffi::lua_Debug = std::mem::zeroed();
        while kept < FRAMES && ffi::lua_getinfo(l, level, c"sln".as_ptr(), &mut ar) != 0 {
            let this = level;
            level += 1;
            if CStr::from_ptr(ar.what) == c"C" {
                continue;
            }
            // list, frame
            ffi::lua_createtable(l, 0, 10);
            ffi::lua_pushstring(l, ar.source);
            ffi::lua_setfield(l, -2, c"source".as_ptr());
            ffi::lua_pushinteger(l, ffi::lua_Integer::from(ar.currentline));
            ffi::lua_setfield(l, -2, c"line".as_ptr());
            if !ar.name.is_null() {
                ffi::lua_pushstring(l, ar.name);
                ffi::lua_setfield(l, -2, c"name".as_ptr());
            }
            // list, frame, names, values
            ffi::lua_createtable(l, 0, 0);
            ffi::lua_createtable(l, 0, 0);
            let mut count = 0;
            loop {
                let name = ffi::lua_getlocal(l, this, count + 1);
                if name.is_null() {
                    break;
                }
                count += 1;
                ffi::lua_rawseti(l, -2, ffi::lua_Integer::from(count));
                ffi::lua_pushstring(l, name);
                ffi::lua_rawseti(l, -3, ffi::lua_Integer::from(count));
            }
            ffi::lua_setfield(l, -3, c"values".as_ptr());
            ffi::lua_setfield(l, -2, c"names".as_ptr());
            ffi::lua_pushinteger(l, ffi::lua_Integer::from(count));
            ffi::lua_setfield(l, -2, c"count".as_ptr());
            // list, frame, func, upnames, upvalues
            ffi::lua_getinfo(l, this, c"f".as_ptr(), &mut ar);
            ffi::lua_createtable(l, 0, 0);
            ffi::lua_createtable(l, 0, 0);
            let mut count = 0;
            loop {
                let name = ffi::lua_getupvalue(l, -3, count + 1);
                if name.is_null() {
                    break;
                }
                count += 1;
                ffi::lua_rawseti(l, -2, ffi::lua_Integer::from(count));
                ffi::lua_pushstring(l, name);
                ffi::lua_rawseti(l, -3, ffi::lua_Integer::from(count));
            }
            ffi::lua_setfield(l, -4, c"upvalues".as_ptr());
            ffi::lua_setfield(l, -3, c"upnames".as_ptr());
            ffi::lua_pushinteger(l, ffi::lua_Integer::from(count));
            ffi::lua_setfield(l, -3, c"upcount".as_ptr());
            ffi::lua_setfield(l, -2, c"func".as_ptr());
            kept += 1;
            ffi::lua_rawseti(l, -2, kept);
        }
    }
}
