//! The step budget's counter: a bare interrupt callback, the second file of this crate
//! with `unsafe` in it and the only one every build has. Luau calls an interrupt at every
//! loop turn and every function call; the binding's own (`Lua::set_interrupt`) goes
//! through its general callback wrapper each time, which cost a trivial loop turn about
//! 40 % of its time (12.4 ns where this costs 9.0). What is here counts the same calls,
//! at the same points, on every machine and in the browser, and raises the same way once
//! the budget is spent, so the count and where a script is stopped are unchanged.
//!
//! The count is the host's own `Rc<Cell<u64>>` (the debugger reads and puts it back too),
//! found from the running `lua_State` by its machine (`lua_mainthread`), the same key
//! `debug.rs` uses: a machine's code only runs on the thread that made it, and a thread
//! may hold several machines (a test, an editor with two games).
//!
//! Why the two blocks are sound:
//!
//! - **States.** `l` is the state Luau hands the callback, alive for the call, or the one
//!   the binding hands a closure of [`Lua::exec_raw`].
//! - **Raising.** Past the budget the callback raises with `lua_error`, which leaves by
//!   a C++ exception natively and a wasm exception in the browser (Luau is built with
//!   exceptions, not `longjmp`, and `extern "C-unwind"` lets one cross this frame). The
//!   frame holds nothing that needs dropping when it does: the counter is updated and
//!   every borrow ended before the raise.
//! - **Stack.** The callback may run with no free stack slot (luau-lang/luau#446), so it asks
//!   for one with `lua_rawcheckstack` before it pushes the message.
//! - **No panic.** No panic leaves `on_interrupt`: a Rust unwind out of it would skip
//!   `lua_error` and leave the machine unwound wrong, so its every lookup is fallible.
//! - **Samples.** Every `frost_profile::sample_every()`th count, while anybody keeps a
//!   profile, the stack is read with `lua_getinfo` "sl", which pushes nothing; the
//!   strings it points to belong to prototypes the stack's frames keep alive, and are
//!   handed on before this returns. The sample is by count, so it is the same on every
//!   machine: where the scripts' work goes, with no noise (`frost_profile/src/samples.rs`).
//! - **The collector.** Luau calls the interrupt as each step of its collector begins and
//!   again as it ends, with `gc` 0 or more. What lies between is the collector's, not the
//!   function's it interrupted, and is told so while anybody keeps a profile.
#![allow(unsafe_code)]

use std::cell::{Cell, RefCell};
use std::ffi::c_int;
use std::rc::Rc;
use std::time::Instant;

use mlua::{ffi, Lua};

use crate::host::STEP_BUDGET;

/// A machine's main state's address, its step's counter, its count since it was made, and,
/// while a profile is kept, when the step of its collector that runs now began.
type Counts = (usize, Rc<Cell<u64>>, Cell<u64>, Cell<Option<Instant>>);

thread_local! {
    /// Each machine's counter on this thread, by its main state's address, and its count
    /// since it was made, never put back: what a sample is taken by, so that a game whose
    /// every call does less work than a sample's is sampled too, the same in every run.
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    static COUNTS: RefCell<Vec<Counts>> = const { RefCell::new(Vec::new()) };
}

/// A machine whose loop turns and calls are counted; its counter is let go of when this
/// is dropped, with the host that holds both.
pub(crate) struct Counted(usize);

impl Drop for Counted {
    fn drop(&mut self) {
        let _ = COUNTS.try_with(|counts| counts.borrow_mut().retain(|(kept, ..)| *kept != self.0));
    }
}

/// Makes `lua` count its loop turns and calls into `spent`, and raise once more than
/// [`STEP_BUDGET`] were made.
pub(crate) fn install(lua: &Lua, spent: &Rc<Cell<u64>>) -> mlua::Result<Counted> {
    let mut machine = 0;
    // SAFETY: states. The callbacks record is the machine's own and lives as long as it;
    // the function stored in it is below and has the type the field names. The stack is
    // not touched.
    unsafe {
        lua.exec_raw::<()>((), |l| {
            machine = ffi::lua_mainthread(l) as usize;
            (*ffi::lua_callbacks(l)).interrupt = Some(on_interrupt);
        })?;
    }
    COUNTS.with_borrow_mut(|counts| {
        // A machine that is gone may have left its address to this one.
        counts.retain(|(kept, ..)| *kept != machine);
        counts.push((machine, Rc::clone(spent), Cell::new(0), Cell::new(None)));
    });
    Ok(Counted(machine))
}

/// A step of the collector of the machine at `machine` begins, or ends: told in turns.
fn collecting(machine: usize) {
    let _ = COUNTS.try_with(|counts| {
        let Ok(counts) = counts.try_borrow() else { return };
        let Some((.., began)) = counts.iter().find(|(kept, ..)| *kept == machine) else { return };
        match began.take() {
            None => began.set(Some(Instant::now())),
            Some(began) => frost_profile::collected(began.elapsed().as_nanos() as u64),
        }
    });
}

/// Counts one loop turn or call; raises past the budget. `gc` is 0 or more when Luau
/// calls this for its collector, which is not counted (as the binding did not).
extern "C-unwind" fn on_interrupt(l: *mut ffi::lua_State, gc: c_int) {
    if gc >= 0 && !frost_profile::keeping() {
        return;
    }
    // SAFETY: states; `lua_mainthread` reads one field and raises nothing.
    let machine = unsafe { ffi::lua_mainthread(l) } as usize;
    if gc >= 0 {
        return collecting(machine);
    }
    // No panic leaves this function: it runs between Luau's C++ frames, so a lookup that
    // cannot be made (the thread ending, or the list borrowed by a host made or dropped
    // from inside a script's call) is a call not counted, as for a machine with none.
    let spent = COUNTS
        .try_with(|counts| {
            let counts = counts.try_borrow().ok()?;
            let (_, spent, all, _) = counts.iter().find(|(kept, ..)| *kept == machine)?;
            spent.set(spent.get() + 1);
            all.set(all.get() + 1);
            Some((spent.get(), all.get()))
        })
        .ok()
        .flatten();
    // The unit before a sampled one, or one sampled.
    if spent.is_some_and(|(_, all)| (all + 1) % frost_profile::sample_every() <= 1)
        && frost_profile::keeping()
    {
        match spent.is_some_and(|(_, all)| all % frost_profile::sample_every() == 0) {
            true => sample(l, Instant::now()),
            false => frost_profile::stretch(),
        }
    }
    // A machine with no counter here is one being dropped; it is not stopped.
    if spent.is_some_and(|(spent, _)| spent > STEP_BUDGET) {
        // SAFETY: states, raising, stack (see the top of the file).
        unsafe {
            ffi::lua_rawcheckstack(l, 1);
            ffi::lua_pushstring(l, c"the step budget is spent".as_ptr());
            ffi::lua_error(l);
        }
    }
}

/// Hands `frost_profile` the stack of `l`: each Luau frame's file, the line its function
/// begins on and the line it is at, innermost first. A frame of C (`pcall`) is left out.
fn sample(l: *mut ffi::lua_State, now: Instant) {
    let mut frames: [(&str, u32, u32); frost_profile::SAMPLE_DEPTH] =
        [("", 0, 0); frost_profile::SAMPLE_DEPTH];
    let mut taken = 0;
    // SAFETY: states, samples (see the top of the file).
    unsafe {
        let mut ar: ffi::lua_Debug = std::mem::zeroed();
        let mut level = 0;
        while taken < frames.len() && level < 64 && ffi::lua_getinfo(l, level, c"sl".as_ptr(), &mut ar) != 0 {
            level += 1;
            if ar.source.is_null() || ar.what.is_null() || std::ffi::CStr::from_ptr(ar.what) == c"C" {
                continue;
            }
            let Ok(file) = std::str::from_utf8(std::ffi::CStr::from_ptr(ar.source).to_bytes()) else {
                continue;
            };
            let line = |n: c_int| u32::try_from(n).unwrap_or(0);
            frames[taken] =
                (file.strip_prefix('=').unwrap_or(file), line(ar.linedefined), line(ar.currentline));
            taken += 1;
        }
    }
    if taken > 0 {
        frost_profile::sampled(&frames[..taken], now);
    }
}
