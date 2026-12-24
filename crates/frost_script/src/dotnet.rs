//! The calls into .NET: the one file of this crate's C# host with `unsafe` in it, built
//! with the `csharp` feature. With `dotnet` (a tool), what is here finds three functions in
//! the runtime's hosting library, starts the runtime once for the process, and asks it for
//! ten functions of the engine's own C# (`dotnet/Host.cs`). In a shipped game (`csharp`
//! alone) each script is a native library compiled ahead of time with `dotnet/Aot.cs`,
//! which has the same ten under its own names, opened here ([`Runtime::native`]). Either
//! way, what is here calls them. Everything it gives out is a number or text; the host itself (`csharp.rs`)
//! is safe code over these.
//!
//! Why each block is sound comes down to the same few facts, said once here and pointed
//! to from each block:
//!
//! - **Library.** The hosting library, and a script's native library, is opened once and never closed, so what `dlsym`
//!   finds in it stays where it is for the life of the process. Each symbol is turned
//!   into the function type its header (`hostfxr.h`, `coreclr_delegates.h`) declares.
//! - **Functions.** The ten functions the runtime hands back, or a native library
//!   exports, are C# methods marked `UnmanagedCallersOnly` in code that is never unloaded; their signatures in
//!   `Host.cs` are the types here, number for number. They catch what they throw.
//! - **Text.** Text goes in as a C string that lives until the call returns, and comes out
//!   into a buffer of ours, never past the length given; one longer is asked for again.
//! - **Columns.** What a step is lent (`lent.rs`: a component's columns, and the world's
//!   own lists of which thing is at which row) is taken from the world inside
//!   [`Runtime::step`], which holds the world borrowed for writing from before the
//!   pointers are taken until the call that uses them has returned, and touches it at
//!   no time between. So for the whole of the step: every column lent for writing is a
//!   list the world owns and nothing else reads; the three lists are other memory than
//!   any column, and C# has them as spans it cannot write through; nothing of the
//!   engine runs, so no list is grown, moved or freed (a script cannot make or remove a
//!   thing, having no way to call back); and every pointer crosses with its own count.
//!   C# has each only as a span inside a `ref struct`, which cannot be kept past the call.
//!   A true-or-false column is not the world's own memory but a copy of it, a byte a
//!   row, that `lent.rs` makes and reads back in safe code, so that no byte a script
//!   wrote is ever read as a truth of ours. A read while the step runs looks in the copy
//!   (`Lent::truth`), through a shared borrow of the loan put beside the world's below.
//! - **Routines.** The engine's own maths ([`routines`]), which C# calls while a
//!   step runs. Each maths entry is a function of this file
//!   with the C calling convention that takes and gives numbers and touches no memory,
//!   so nothing of the world is read or written through it while the step has it; such
//!   a function does not unwind. They are in the program itself, so they outlive every
//!   script. C# calls them as any function of C (measured: the shorter crossing .NET
//!   offers for such functions saved 0.3 ns of 5 a call, and asks for promises).
//!   ABI v2 adds typed reads through the same RUNNING borrow as Calls below. JIT
//!   uses the table; native scripts import the three exported C symbols directly.
//! - **Calls.** The other way there is also one function for the whole script API
//!   ([`call`]): while [`Runtime::step`] runs a script it puts the world and the game's
//!   [`Calls`] where this thread finds them, and takes them away again before it
//!   returns, so a call is answered only while the step that lends them runs, on its
//!   thread (C# calls back on the thread that called it). A call reads the world through
//!   a shared borrow made from the step's own, and writes nothing of it (`calls.rs`
//!   writes what changes the world down, to be done when the step returns): C# waits in
//!   the call while it is answered, so no column is written while it is read, and no
//!   list is grown, moved or freed. What crosses is numbers in a buffer of [`ROOM`] that
//!   C# owns, text as UTF-16 with its lengths, and text back into a buffer of C#'s with
//!   its room given, of which no more is filled. It catches no panic: it has none to
//!   catch, every number it is given being taken as a number.
//! - **State.** A script's state crosses as a slice of ours with one number for each
//!   field the script said it keeps ([`Runtime::keeps`]); the generated C# reads and
//!   writes exactly those, by index, and keeps no pointer to them.
#![allow(unsafe_code)]
// Beside a web player only the calls and the maths of this file are used.
#![cfg_attr(feature = "csweb", allow(dead_code, unused_imports))]

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::Path;

use frost_core::World;

#[cfg(not(feature = "csweb"))]
use crate::csharp::c_path;
use crate::csharp::calls::{Answer, Calls, ABI, ROOM};
use crate::csharp::{slashed, Thrown};
use crate::lent::{Lending, Lent, Written};

/// The calls into .NET beside a web player: a prototype. The game's C# scripts run in a
/// .NET runtime the page loads next to the player (`frost_platform`'s `web/csharp.js`), with
/// a memory of its own, so none of its functions can be called from here by address. Each
/// of the eleven functions of `dotnet/Aot.cs` is instead asked of the page, through one door
/// the program hands over ([`door`]): twelve words, the first which function, the last
/// its answer. The page copies what a call lends into the runtime's memory, calls the
/// runtime (`dotnet/Web.cs`), and copies back what the script may have written.
///
/// The other way, the page calls five functions of this file while a step runs: the
/// script API's one function ([`frost_cs_call`], which is `dotnet.rs`'s `call` with its
/// buffers copied into this program's memory by the page), the engine's maths
/// ([`frost_cs_math`]) and room for those buffers ([`frost_cs_room`]).
///
/// Why the blocks are sound is `dotnet.rs`'s **Columns** and **Calls**, with one more
/// fact: the page's functions are synchronous and keep no address past the call.
///
/// It is in this file, the one of the crate's C# host allowed `unsafe` and the symbols the
/// page calls, as `tests/layering.rs` holds.
#[cfg(feature = "csweb")]
#[allow(clippy::missing_const_for_thread_local)] // Its thread_locals are already `const { }`: clippy 1.99 flags them on Android.
pub(crate) mod page {
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::sync::OnceLock;

    use frost_core::{FieldType, World};

    use super::{call, frost_get_bool, frost_get_number, frost_has, queued, Runtime};
    use crate::lent::Lending;

    /// The page's side: see the top of this file.
    pub type Door = fn(&mut [usize; 12]);

    static DOOR: OnceLock<Door> = OnceLock::new();
    static RUNTIME: OnceLock<Result<Runtime, String>> = OnceLock::new();

    std::thread_local! {
        /// What the step now running is lent, for the page: how many components, then for
        /// each how many fields and the bytes a row of each takes (0 for one not lent), and
        /// last each component's number as a handle has it (-1 for one no handle can name).
        static SHAPE: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
        /// Room for one call's buffers, in whole numbers of eight bytes so a number is aligned.
        static ROOM: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    }

    /// Says which function of the page answers: once, by the program that has the page.
    pub fn door(door: Door) {
        let _ = DOOR.set(door);
    }

    /// Asks the page for function `op` with up to ten words. -1 when there is no page to ask.
    fn ask(op: usize, given: &[usize]) -> i32 {
        let mut words = [0usize; 12];
        words[0] = op;
        words[1..=given.len()].copy_from_slice(given);
        words[11] = usize::MAX;
        if let Some(door) = DOOR.get() {
            door(&mut words);
        }
        words[11] as i32
    }

    /// Writes down what `components` lends, for the page to copy by.
    pub(super) fn shape(world: &World, components: &[Lending]) {
        SHAPE.with_borrow_mut(|shape| {
            shape.clear();
            shape.push(components.len() as i32);
            for (_, fields) in components {
                shape.push(fields.len() as i32);
                shape.extend(fields.iter().map(|(_, kind)| match kind {
                    FieldType::F32 | FieldType::I32 | FieldType::U32 => 4,
                    FieldType::F64 => 8,
                    FieldType::Bool => 1,
                    FieldType::Str => 0,
                }));
            }
            shape.extend(
                components
                    .iter()
                    .map(|(component, _)| world.component_key(*component).map_or(-1, |key| key as i32)),
            );
        });
    }

    extern "C" fn named(name: *const u8, length: i32) -> i32 {
        ask(1, &[name as usize, length as usize])
    }
    extern "C" fn stamp(script: i32, to: *mut u8, room: i32) -> i32 {
        ask(2, &[script as usize, to as usize, room as usize])
    }
    extern "C" fn wants(script: i32, to: *mut u8, room: i32) -> i32 {
        ask(3, &[script as usize, to as usize, room as usize])
    }
    extern "C" fn keeps(script: i32, to: *mut u8, room: i32) -> i32 {
        ask(4, &[script as usize, to as usize, room as usize])
    }
    extern "C" fn failure(to: *mut u8, room: i32) -> i32 {
        ask(5, &[0, to as usize, room as usize])
    }
    extern "C" fn fresh(script: i32, state: *mut f64) -> i32 {
        ask(6, &[script as usize, state as usize])
    }
    extern "C" fn step(
        script: i32,
        columns: *const *const *mut c_void,
        counts: *const i32,
        slots: i32,
        state: *mut f64,
        dt: f32,
    ) -> i32 {
        let shape = SHAPE.with_borrow(|shape| shape.as_ptr() as usize);
        let given = [
            script as usize,
            columns as usize,
            counts as usize,
            slots as usize,
            state as usize,
            dt.to_bits() as usize,
            shape,
        ];
        ask(7, &given)
    }
    extern "C" fn scene(script: i32, state: *mut f64, name: *const u16, length: i32) -> i32 {
        ask(8, &[script as usize, state as usize, name as usize, length as usize])
    }
    extern "C" fn restore(script: i32) -> i32 {
        ask(9, &[script as usize])
    }
    extern "C" fn drain(script: i32) -> i32 {
        ask(10, &[script as usize])
    }
    extern "C" fn unload(_: i32) -> i32 {
        0
    }

    impl Runtime {
        /// The runtime the page loaded beside the player, started once: its scripts are
        /// handed the engine's routines there (`Web.cs`, `Start`).
        pub(crate) fn page() -> Result<&'static Runtime, String> {
            let started = RUNTIME.get_or_init(|| {
                if ask(0, &[]) < 0 {
                    return Err("the page has no .NET runtime with this game's scripts beside the player: export the game again with `frost export web`".to_owned());
                }
                Ok(Runtime { stamp: Some((stamp, named)), wants, keeps, fresh, failure, step, scene, restore, drain, unload })
            });
            started.as_ref().map_err(Clone::clone)
        }
    }

    /// Called by the page while a step runs: the script API's one function, as `dotnet.rs`'s
    /// `call` takes it, with every address in this program's memory.
    #[no_mangle]
    pub extern "C" fn frost_cs_call(
        op: i32,
        numbers: *mut f64,
        texts: *const u16,
        lengths: *const i32,
        many: i32,
        out: *mut u16,
        room: i32,
        line: i32,
    ) -> i32 {
        call(op, numbers, texts, lengths, many, out, room, line)
    }

    /// Called by the page while a step runs: ABI v2's reads by a handle, `which` a number (0),
    /// a true or false (1) or whether the thing has the component (2, with no `out`).
    #[no_mangle]
    pub extern "C" fn frost_cs_read(which: i32, place: u32, uses: u32, handle: u32, out: *mut f64) -> i32 {
        match which {
            0 => frost_get_number(place, uses, handle, out),
            1 => frost_get_bool(place, uses, handle, out),
            _ => frost_has(place, uses, handle),
        }
    }

    /// Called by the page as a step's or a scene's queued writes end: the records and their
    /// text, copied into this program's memory ([`frost_cs_room`]), aligned for a number.
    #[no_mangle]
    pub extern "C" fn frost_cs_writes(records: *const u8, count: i32, text: *const u16, units: i32) -> i32 {
        queued(records.cast(), count, text, units)
    }

    /// Called by the page while a step runs: the engine's maths, by its place in `routines`.
    #[no_mangle]
    pub extern "C" fn frost_cs_math(which: i32, x: f64, y: f64) -> f64 {
        crate::csharp::maths(which, x, y)
    }

    /// Called by the page: room for one call's buffers, at least `bytes`, where a number is
    /// aligned. It stays where it is until more is asked for.
    #[no_mangle]
    pub extern "C" fn frost_cs_room(bytes: usize) -> *mut u8 {
        ROOM.with_borrow_mut(|room| {
            if room.len() * 8 < bytes {
                room.resize(bytes.div_ceil(8), 0);
            }
            room.as_mut_ptr().cast()
        })
    }
}

#[cfg(not(feature = "csweb"))]
extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    fn dlerror() -> *const c_char;
}

#[cfg(feature = "dotnet")]
type Initialize = unsafe extern "C" fn(*const c_char, *const c_void, *mut *mut c_void) -> i32;
#[cfg(feature = "dotnet")]
type GetDelegate = unsafe extern "C" fn(*mut c_void, c_int, *mut *mut c_void) -> i32;
#[cfg(feature = "dotnet")]
type Close = unsafe extern "C" fn(*mut c_void) -> i32;
#[cfg(feature = "dotnet")]
type Find = unsafe extern "C" fn(
    *const c_char,
    *const c_char,
    *const c_char,
    *const c_char,
    *const c_void,
    *mut *mut c_void,
) -> i32;

/// `hdt_load_assembly_and_get_function_pointer` of `hostfxr.h`.
#[cfg(feature = "dotnet")]
const LOAD_AND_GET: c_int = 5;
/// `RTLD_NOW` on the systems the runtime has a `dlopen` on.
#[cfg(not(feature = "csweb"))]
const NOW: c_int = 2;

// The ten methods of `Host.cs`, each as its signature there.
type Routines = unsafe extern "C" fn(*const *const c_void, i32, i32) -> i32;
#[cfg(feature = "dotnet")]
type Load = unsafe extern "C" fn(*const u8, i32, *const u8, i32, i32) -> i32;
type Wants = unsafe extern "C" fn(i32, *mut u8, i32) -> i32;
type Failure = unsafe extern "C" fn(*mut u8, i32) -> i32;
type Named = unsafe extern "C" fn(*const u8, i32) -> i32;
type Fresh = unsafe extern "C" fn(i32, *mut f64) -> i32;
type Step = unsafe extern "C" fn(i32, *const *const *mut c_void, *const i32, i32, *mut f64, f32) -> i32;
type Unload = unsafe extern "C" fn(i32) -> i32;
type Scene = unsafe extern "C" fn(i32, *mut f64, *const u16, i32) -> i32;
type Restore = unsafe extern "C" fn(i32) -> i32;

/// A function of one number, and of two, as C# calls it.
type One = extern "C" fn(f64) -> f64;
type Two = extern "C" fn(f64, f64) -> f64;

// The engine's own maths for C# (`dotnet/lib/Maths.cs`): the functions `math.rs` gives
// Luau's `math`, and the cube root, so a C# script and a Luau one get the same bits on
// every machine.
extern "C" fn sin(x: f64) -> f64 {
    libm::sin(x)
}
extern "C" fn cos(x: f64) -> f64 {
    libm::cos(x)
}
extern "C" fn tan(x: f64) -> f64 {
    libm::tan(x)
}
extern "C" fn asin(x: f64) -> f64 {
    libm::asin(x)
}
extern "C" fn acos(x: f64) -> f64 {
    libm::acos(x)
}
extern "C" fn atan(x: f64) -> f64 {
    libm::atan(x)
}
extern "C" fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}
extern "C" fn sinh(x: f64) -> f64 {
    libm::sinh(x)
}
extern "C" fn cosh(x: f64) -> f64 {
    libm::cosh(x)
}
extern "C" fn tanh(x: f64) -> f64 {
    libm::tanh(x)
}
extern "C" fn exp(x: f64) -> f64 {
    libm::exp(x)
}
extern "C" fn log(x: f64) -> f64 {
    libm::log(x)
}
extern "C" fn log2(x: f64) -> f64 {
    libm::log2(x)
}
extern "C" fn log10(x: f64) -> f64 {
    libm::log10(x)
}
extern "C" fn pow(x: f64, y: f64) -> f64 {
    libm::pow(x, y)
}
extern "C" fn cbrt(x: f64) -> f64 {
    libm::cbrt(x)
}

std::thread_local! {
    /// The world, the calls and the loan of the step running on this thread, or nulls between
    /// steps. The loan is null too where nothing is lent (a scene's start).
    #[allow(clippy::missing_const_for_thread_local)] // Already `const { }`: clippy 1.99 flags it on Android.
    static RUNNING: std::cell::Cell<(*const World, *mut Calls, *const Lent)> =
        const { std::cell::Cell::new((std::ptr::null(), std::ptr::null_mut(), std::ptr::null())) };
}

/// Runs `step`, one step of a script Fusion compiled, which the page runs beside a web
/// player: what its module asks of the engine meanwhile comes back through the page to
/// [`page::frost_cs_call`], which answers for whoever is running. So the world, the calls
/// and the step's loan are said here for as long as it runs, as for a script .NET steps
/// (**Calls**): the caller holds the world borrowed for writing, took every column's
/// address before this, and touches none of it until this returns.
#[cfg(all(feature = "csweb", feature = "fusion"))]
pub(crate) fn fused<R>(world: &World, calls: &mut Calls, lent: &Lent, step: impl FnOnce() -> R) -> R {
    RUNNING.set((world, calls, lent));
    let answer = step();
    RUNNING.set((std::ptr::null(), std::ptr::null_mut(), std::ptr::null()));
    answer
}

/// The one function of the script API: `op` is a number of `calls::OPS`, `numbers` a
/// buffer of [`ROOM`] numbers in and out, `texts` the texts given one after another with
/// `lengths` their lengths, `out` a buffer for text back of `room` units, and `line` the
/// script's line that called. Returns 0, or the length of the text the answer is (more
/// than `room` when it did not fit: ask again with more), or -1 when it failed (`Why`
/// says why), or -2 outside a step.
extern "C" fn call(
    op: i32,
    numbers: *mut f64,
    texts: *const u16,
    lengths: *const i32,
    many: i32,
    out: *mut u16,
    room: i32,
    line: i32,
) -> i32 {
    let (world, calls, lent) = RUNNING.get();
    if world.is_null() || calls.is_null() || numbers.is_null() {
        return -2;
    }
    // SAFETY: Calls. All were put here by the step that runs, from borrows it holds for
    // as long as they are here; nothing else on this thread touches them meanwhile. The
    // loan is null or the step's own, whose copies C# does not write while it waits here.
    let (world, calls, lent) = unsafe { (&*world, &mut *calls, lent.as_ref()) };
    // SAFETY: Calls. C# gives a buffer of `ROOM` numbers, and the lengths and the texts
    // as many as it says, alive for the call.
    let (numbers, lengths) = unsafe {
        let lengths = if many > 0 && !lengths.is_null() {
            std::slice::from_raw_parts(lengths, many as usize)
        } else {
            &[]
        };
        (std::slice::from_raw_parts_mut(numbers, ROOM), lengths)
    };
    let total: usize = lengths.iter().map(|length| (*length).max(0) as usize).sum();
    // SAFETY: Calls, as above: `total` units, the lengths added up.
    let units =
        if total > 0 && !texts.is_null() { unsafe { std::slice::from_raw_parts(texts, total) } } else { &[] };
    // A page's module Fusion compiled says its call's site (`csharp/calls/sites.rs`).
    let op = calls.sited(op);
    let Some(given) = calls.given_at(op, units, lengths) else { return -1 };
    if op != 0 || calls.pending.on {
        if let Err(message) = calls.numbered(numbers[14]) {
            calls.failure = message;
            return -1;
        }
        calls.coming = numbers[15] as u32;
    }
    let answer = calls.answer(world, lent, op, numbers, &given, line.max(0) as u32);
    numbers[15] = f64::from(calls.coming);
    match answer {
        Ok(Answer::Numbers) => 0,
        Ok(Answer::Text(text)) => {
            let units: Vec<u16> = text.encode_utf16().collect();
            let fits = units.len().min(room.max(0) as usize);
            if fits > 0 && !out.is_null() {
                // SAFETY: Calls. `out` has `room` units, and no more than that is written.
                unsafe { std::slice::from_raw_parts_mut(out, fits) }.copy_from_slice(&units[..fits]);
            }
            units.len() as i32
        }
        Err(message) => {
            calls.failure = message;
            -1
        }
    }
}

/// A managed write arena, pinned until this call returns. No pointer is retained.
extern "C" fn queued(
    records: *const crate::csharp::calls::queue::Record,
    count: i32,
    text: *const u16,
    units: i32,
) -> i32 {
    let (world, calls, _) = RUNNING.get();
    if world.is_null()
        || calls.is_null()
        || records.is_null()
        || count < 0
        || units < 0
        || (units > 0 && text.is_null())
    {
        return -2;
    }
    // SAFETY: Calls. Entry pins the arrays for their declared lengths; RUNNING is
    // installed by Runtime::step/scene through Runtime::finished, after Step/Scene returns.
    // Draining records changes only Calls, never the columns the script is lent.
    unsafe {
        let records = std::slice::from_raw_parts(records, count as usize);
        let text = if units == 0 { &[] } else { std::slice::from_raw_parts(text, units as usize) };
        (&mut *calls).drain(&*world, records, text)
    }
}

type Queued = extern "C" fn(*const crate::csharp::calls::queue::Record, i32, *const u16, i32) -> i32;

/// The C# signature of [`call`].
type Call = extern "C" fn(i32, *mut f64, *const u16, *const i32, i32, *mut u16, i32, i32) -> i32;

/// ABI v2's numeric read. The caller owns `out`, one writable f64 for this call.
/// Returns 0 on success, -1 for the ordinary slow/error path, -2 outside a script.
#[no_mangle]
pub extern "C" fn frost_get_number(place: u32, uses: u32, handle: u32, out: *mut f64) -> i32 {
    let (world, _, lent) = RUNNING.get();
    if world.is_null() || out.is_null() {
        return -2;
    }
    // SAFETY: Calls. RUNNING's world and loan are held by the current step. C# is paused
    // in this call, so its lent columns cannot be written while we read them.
    let (world, lent) = unsafe { (&*world, lent.as_ref()) };
    let Some(entity) = place.checked_sub(1).and_then(|slot| world.entity_at(slot)) else { return -1 };
    if entity.generation() != uses {
        return -1;
    }
    let Some(mut value) = world.number_at_key(entity, handle) else { return -1 };
    // A true or false the step is lent is in the step's copy, not in the world's column.
    if handle >> 29 == 4 {
        let staged = world.field_at_key(handle).zip(lent).and_then(|((component, _), lent)| {
            lent.truth(world, entity, component, ((handle >> 16) & 0x1fff) as usize)
        });
        value = staged.map_or(value, |on| f64::from(u8::from(on)));
    }
    // SAFETY: the generated wrapper lends one local f64 for the call, never a
    // managed reference. No pointer is retained and exactly one value is written.
    unsafe { *out = value };
    0
}

/// ABI v2's true-or-false read, preserving GetBool's numeric != 0 semantics.
#[no_mangle]
pub extern "C" fn frost_get_bool(place: u32, uses: u32, handle: u32, out: *mut f64) -> i32 {
    frost_get_number(place, uses, handle, out)
}

/// ABI v2's presence test. No allocation, text, callback or blocking operation.
#[no_mangle]
pub extern "C" fn frost_has(place: u32, uses: u32, component: u32) -> i32 {
    let (world, _, _) = RUNNING.get();
    if world.is_null() {
        return -2;
    }
    // A thing made this step uses a negative signed Place; preserve its refusal.
    if place > i32::MAX as u32 || component >= 1 << 16 {
        return -1;
    }
    // SAFETY: Calls, as in frost_get_number. Only this call reads the borrowed world.
    let world = unsafe { &*world };
    let Some(entity) = place.checked_sub(1).and_then(|slot| world.entity_at(slot)) else { return 0 };
    i32::from(entity.generation() == uses && world.has_key(entity, component))
}

type GetNumber = extern "C" fn(u32, u32, u32, *mut f64) -> i32;
type Has = extern "C" fn(u32, u32, u32) -> i32;

#[cfg(not(feature = "csweb"))]
/// The ABI v2 table: 17 entries, 3 reads, writes, chunks; JIT-only typed calls, as NativeAOT binds symbols.
fn routines() -> [*const c_void; 22] {
    [
        sin as One as *const c_void,
        cos as One as *const c_void,
        tan as One as *const c_void,
        asin as One as *const c_void,
        acos as One as *const c_void,
        atan as One as *const c_void,
        atan2 as Two as *const c_void,
        sinh as One as *const c_void,
        cosh as One as *const c_void,
        tanh as One as *const c_void,
        exp as One as *const c_void,
        log as One as *const c_void,
        log2 as One as *const c_void,
        log10 as One as *const c_void,
        pow as Two as *const c_void,
        cbrt as One as *const c_void,
        call as Call as *const c_void,
        frost_get_number as GetNumber as *const c_void,
        frost_has as Has as *const c_void,
        frost_get_bool as GetNumber as *const c_void,
        queued as Queued as *const c_void,
        crate::csharp::threads::chunks as crate::csharp::threads::Chunks as *const c_void,
    ]
}

/// The engine's C# functions, once the runtime has started.
pub(crate) struct Runtime {
    /// None for a script compiled ahead of time, which is in its library; and `Host.cs`'s `Compile`.
    #[cfg(feature = "dotnet")]
    load: Option<(Load, Named)>,
    /// What each script of a library compiled ahead of time was compiled from (see
    /// `csharp::stamp`), and the number the library has a script by under its name.
    stamp: Option<(Wants, Named)>,
    wants: Wants,
    keeps: Wants,
    fresh: Fresh,
    failure: Failure,
    step: Step,
    scene: Scene,
    restore: Restore,
    drain: Restore,
    unload: Unload,
}

/// A script's state as the numbers that cross to C#. Only [`Runtime::fresh`] makes one,
/// so it has one number for each field its script keeps, and stays that long.
pub(crate) struct Kept {
    script: i32,
    numbers: Vec<f64>,
}

impl Kept {
    /// The numbers, a field each, in the order of [`Runtime::keeps`].
    pub(crate) fn numbers(&mut self) -> &mut [f64] {
        &mut self.numbers
    }
}

impl Runtime {
    #[cfg(feature = "dotnet")]
    /// Starts the runtime from its hosting library `fxr`, with the settings in `config`,
    /// and finds the engine's functions in the assembly `host`.
    pub(crate) fn start(fxr: &Path, config: &Path, host: &Path) -> Result<Self, String> {
        let _span = frost_profile::span("csharp.runtime.start");
        let (fxr_c, config_c, host_c) = (c_path(fxr)?, c_path(config)?, c_path(host)?);
        let symbol = |library: *mut c_void, name: &str| {
            let name_c = CString::new(name).expect("a symbol's name has no zero byte");
            // SAFETY: Library. `library` is what `dlopen` returned, checked not null.
            let found = unsafe { dlsym(library, name_c.as_ptr()) };
            if found.is_null() {
                return Err(format!("`{}` has no `{name}`", slashed(fxr)));
            }
            Ok(found)
        };
        // SAFETY: Library and Text. The path is a C string alive for the call.
        let library = unsafe { dlopen(fxr_c.as_ptr(), NOW) };
        if library.is_null() {
            return Err(format!("`{}` could not be opened", slashed(fxr)));
        }
        // SAFETY: Library. The three types are the three declarations in `hostfxr.h`.
        let (initialize, get_delegate, close) = unsafe {
            (
                std::mem::transmute::<*mut c_void, Initialize>(symbol(
                    library,
                    "hostfxr_initialize_for_runtime_config",
                )?),
                std::mem::transmute::<*mut c_void, GetDelegate>(symbol(
                    library,
                    "hostfxr_get_runtime_delegate",
                )?),
                std::mem::transmute::<*mut c_void, Close>(symbol(library, "hostfxr_close")?),
            )
        };
        let mut handle = std::ptr::null_mut();
        // SAFETY: Library and Text. `handle` is ours to be written to.
        let code = unsafe { initialize(config_c.as_ptr(), std::ptr::null(), &mut handle) };
        if code < 0 || handle.is_null() {
            return Err(format!("the .NET runtime refused `{}` (0x{code:08x})", slashed(config)));
        }
        let mut find = std::ptr::null_mut();
        // SAFETY: Library. `handle` is the one just made; it is closed once, here.
        let code = unsafe {
            let code = get_delegate(handle, LOAD_AND_GET, &mut find);
            close(handle);
            code
        };
        if code < 0 || find.is_null() {
            return Err(format!("the .NET runtime did not start (0x{code:08x})"));
        }
        // SAFETY: Functions. What the runtime wrote is the function `coreclr_delegates.h`
        // declares for this number.
        let find = unsafe { std::mem::transmute::<*mut c_void, Find>(find) };
        let function = |name: &str| {
            let name_c = CString::new(name).expect("a method's name has no zero byte");
            let mut found = std::ptr::null_mut();
            // The header's `UNMANAGEDCALLERSONLY_METHOD`: the method is called as it is.
            let as_it_is = usize::MAX as *const c_char;
            // SAFETY: Functions and Text.
            let code = unsafe {
                find(
                    host_c.as_ptr(),
                    c"Coldwave.Hosting.Host, Coldwave.Host".as_ptr(),
                    name_c.as_ptr(),
                    as_it_is,
                    std::ptr::null(),
                    &mut found,
                )
            };
            if code < 0 || found.is_null() {
                return Err(format!("`{}` has no `{name}` (0x{code:08x})", slashed(host)));
            }
            Ok(found)
        };
        let table = routines();
        // SAFETY: Functions and Routines. The type is the method's signature in `Host.cs`;
        // the table is alive for the call, and C# copies it.
        let taken = unsafe {
            std::mem::transmute::<*mut c_void, Routines>(function("Routines")?)(
                table.as_ptr(),
                table.len() as i32,
                ABI,
            )
        };
        if taken != 0 {
            return Err("the engine's own C# did not take the engine's routines".to_owned());
        }
        // SAFETY: Functions. Each type is its method's signature in `Host.cs`.
        unsafe {
            let compile = std::mem::transmute::<*mut c_void, Named>(function("Compile")?);
            Ok(Self {
                load: Some((std::mem::transmute::<*mut c_void, Load>(function("Load")?), compile)),
                stamp: None,
                wants: std::mem::transmute::<*mut c_void, Wants>(function("Wants")?),
                keeps: std::mem::transmute::<*mut c_void, Wants>(function("Keeps")?),
                fresh: std::mem::transmute::<*mut c_void, Fresh>(function("Fresh")?),
                failure: std::mem::transmute::<*mut c_void, Failure>(function("Failure")?),
                step: std::mem::transmute::<*mut c_void, Step>(function("Step")?),
                scene: std::mem::transmute::<*mut c_void, Scene>(function("Scene")?),
                restore: std::mem::transmute::<*mut c_void, Restore>(function("Restore")?),
                drain: std::mem::transmute::<*mut c_void, Restore>(function("Drain")?),
                unload: std::mem::transmute::<*mut c_void, Unload>(function("Unload")?),
            })
        }
    }

    /// Opens a game's scripts compiled ahead of time into one native library (`dotnet/Aot.cs`
    /// compiled with them), hands it the engine's routines and finds its functions: the
    /// same ten as `Host.cs`'s, each taking a script's number, which [`Runtime::numbered`]
    /// finds by its name. The library is never closed.
    #[cfg(not(feature = "csweb"))]
    pub(crate) fn native(library: &Path) -> Result<Self, String> {
        let _span = frost_profile::span("csharp.runtime.native");
        let library_c = c_path(library)?;
        // SAFETY: Library and Text. The path is a C string alive for the call.
        let handle = unsafe { dlopen(library_c.as_ptr(), NOW) };
        if handle.is_null() {
            // SAFETY: Text. `dlerror` names why the `dlopen` before failed, or gives null.
            let why =
                unsafe { dlerror().as_ref().map(|why| CStr::from_ptr(why).to_string_lossy().into_owned()) };
            let why = why.map_or(String::new(), |why| format!(": {why}"));
            return Err(format!("`{}` could not be opened as a native library{why}", slashed(library)));
        }
        let symbol = |name: &str| {
            let name_c = CString::new(name).expect("a symbol's name has no zero byte");
            // SAFETY: Library. `handle` is what `dlopen` returned, checked not null.
            let found = unsafe { dlsym(handle, name_c.as_ptr()) };
            match found.is_null() {
                true => Err(format!(
                    "`{}` has no `{name}`: it is not a script compiled by `frost export`",
                    slashed(library)
                )),
                false => Ok(found),
            }
        };
        let table = routines();
        // SAFETY: Functions and Routines. The library's exports are `Aot.cs`'s methods
        // marked `UnmanagedCallersOnly`, each of the signature its type here says; the
        // table is alive for the call, and C# copies it.
        unsafe {
            let routines = std::mem::transmute::<*mut c_void, Routines>(symbol("frost_routines")?);
            if routines(table.as_ptr(), table.len() as i32, ABI) != 0 {
                return Err(format!(
                    "`{}` did not take the engine's routines: it was compiled for another engine",
                    slashed(library)
                ));
            }
            Ok(Self {
                #[cfg(feature = "dotnet")]
                load: None,
                stamp: Some((
                    std::mem::transmute::<*mut c_void, Wants>(symbol("frost_stamp")?),
                    std::mem::transmute::<*mut c_void, Named>(symbol("frost_script")?),
                )),
                wants: std::mem::transmute::<*mut c_void, Wants>(symbol("frost_wants")?),
                keeps: std::mem::transmute::<*mut c_void, Wants>(symbol("frost_keeps")?),
                fresh: std::mem::transmute::<*mut c_void, Fresh>(symbol("frost_fresh")?),
                failure: std::mem::transmute::<*mut c_void, Failure>(symbol("frost_failure")?),
                step: std::mem::transmute::<*mut c_void, Step>(symbol("frost_step")?),
                scene: std::mem::transmute::<*mut c_void, Scene>(symbol("frost_scene")?),
                restore: std::mem::transmute::<*mut c_void, Restore>(symbol("frost_restore")?),
                drain: std::mem::transmute::<*mut c_void, Restore>(symbol("frost_drain")?),
                unload: std::mem::transmute::<*mut c_void, Unload>(symbol("frost_unload")?),
            })
        }
    }

    /// The number a library compiled ahead of time has the script `name` by, if it has it.
    pub(crate) fn numbered(&self, name: &str) -> Option<i32> {
        let (_, named) = self.stamp?;
        // SAFETY: Functions and Text. The name is alive for the call, and C# copies it.
        let number = unsafe { named(name.as_ptr(), name.len() as i32) };
        (number >= 0).then_some(number)
    }

    /// What a library compiled ahead of time says its script `script` was compiled from;
    /// None for a script the runtime loads.
    pub(crate) fn stamp(&self, script: i32) -> Option<String> {
        let (stamp, _) = self.stamp?;
        // SAFETY: Functions and Text.
        Some(self.text(|to, room| unsafe { stamp(script, to, room) }))
    }

    fn text(&self, fill: impl Fn(*mut u8, i32) -> i32) -> String {
        let mut bytes = vec![0u8; 4096];
        loop {
            let whole = fill(bytes.as_mut_ptr(), bytes.len() as i32).max(0) as usize;
            if whole <= bytes.len() {
                return String::from_utf8_lossy(&bytes[..whole]).into_owned();
            }
            bytes.resize(whole, 0);
        }
    }

    /// Why the last call failed.
    pub(crate) fn failure(&self) -> String {
        // SAFETY: Functions and Text.
        self.text(|to, room| unsafe { (self.failure)(to, room) })
    }

    /// Loads a compiled script against the unit `unit` (-1: none; `Host.cs`'s `Unit` loads a
    /// unit, whose number is below -2), and returns its number, which [`Runtime::unload`] takes.
    #[cfg(feature = "dotnet")]
    pub(crate) fn load(&self, assembly: &[u8], symbols: &[u8], unit: i32) -> Result<i32, String> {
        let _span = frost_profile::span("csharp.runtime.load");
        // SAFETY: Functions. Both slices are alive for the call, and C# copies them.
        let (load, _) = self.load.ok_or("a script compiled ahead of time is loaded with its library")?;
        let script = unsafe {
            load(assembly.as_ptr(), assembly.len() as i32, symbols.as_ptr(), symbols.len() as i32, unit)
        };
        if script == -1 {
            return Err(self.failure());
        }
        Ok(script)
    }

    /// The compiler server's exit code for `request` (`Host.cs`'s `Compile`), or why it did not compile.
    #[cfg(feature = "dotnet")]
    pub(crate) fn compile(&self, request: &str) -> Result<i32, String> {
        let (_, compile) = self.load.ok_or("a script compiled ahead of time is not compiled")?;
        // SAFETY: Functions and Text. The request is alive for the call, and C# copies it.
        let code = unsafe { compile(request.as_ptr(), request.len() as i32) };
        (code >= 0).then_some(code).ok_or_else(|| self.failure())
    }

    /// The names of the components a script's step takes, in order, and of each the
    /// fields the script may write (`dotnet/Written.cs`), when its compiler said.
    pub(crate) fn wants(&self, script: i32) -> Vec<(String, Option<Vec<String>>)> {
        // SAFETY: Functions and Text.
        let names = self.text(|to, room| unsafe { (self.wants)(script, to, room) });
        let one = |line: &str| {
            let (name, all) = line.split_once("\twrites").map_or((line, None), |(name, it)| (name, Some(it)));
            (name.to_owned(), all.map(|all| all.split_whitespace().map(str::to_owned).collect()))
        };
        names.lines().filter(|name| !name.is_empty()).map(one).collect()
    }

    /// The fields of the struct a script keeps between steps, each as `Name:kind`, in the
    /// order their numbers cross.
    pub(crate) fn keeps(&self, script: i32) -> Vec<String> {
        // SAFETY: Functions and Text.
        let fields = self.text(|to, room| unsafe { (self.keeps)(script, to, room) });
        fields.lines().filter(|field| !field.is_empty()).map(str::to_owned).collect()
    }

    /// What the script's struct is before any step, as numbers: one for each field of
    /// [`Runtime::keeps`].
    pub(crate) fn fresh(&self, script: i32) -> Result<Kept, String> {
        let mut numbers = vec![0.0; self.keeps(script).len()];
        // SAFETY: Functions and State. There is a number for each field, just counted.
        if unsafe { (self.fresh)(script, numbers.as_mut_ptr()) } == 0 {
            return Ok(Kept { script, numbers });
        }
        let failure = self.failure();
        Err(failure.split_once('\n').map_or(failure.as_str(), |(_, message)| message).to_owned())
    }

    /// Lets a script's code go: how many collections it took, or -1 when it is still held.
    pub(crate) fn unload(&self, script: i32) -> i32 {
        // SAFETY: Functions.
        unsafe { (self.unload)(script) }
    }

    /// Runs one step of a script over the columns of `components`: each field that is a
    /// number or a truth lent for writing, text not at all, and the world's own lists of
    /// which thing is at which row for reading. `state` is the script's own struct as
    /// numbers, read before the step and written after it. An error is the script's line,
    /// when known, and what it threw.
    pub(crate) fn step(
        &self,
        script: i32,
        world: &mut World,
        (components, written): (&[Lending], &Written),
        lent: &mut Lent,
        (state, calls): (&mut Kept, &mut Calls),
        dt: f32,
    ) -> Result<(), Thrown> {
        if state.script != script {
            return Err(Thrown {
                line: None,
                column: None,
                file: None,
                message: "the state is another script's".to_owned(),
            });
        }
        lent.fill(world, components);
        // The page copies the columns into the runtime's own memory: it is told their sizes.
        #[cfg(feature = "csweb")]
        page::shape(world, components);
        // SAFETY: Functions, Columns, Calls and State. `world` is borrowed for writing from
        // the line above, where every pointer was taken, until this function returns, and
        // nothing here touches it in between but the calls, which read it through the
        // shared borrow made here, after the last pointer was taken. The state is this
        // script's, checked above, so it is as long as the script's fields are many.
        let code = unsafe {
            let lent: &Lent = lent;
            RUNNING.set((&*world, calls, lent));
            let code = (self.step)(
                script,
                lent.columns(),
                lent.counts(),
                lent.slots(),
                state.numbers.as_mut_ptr(),
                dt,
            );
            let result = self.finished(script, code);
            RUNNING.set((std::ptr::null(), std::ptr::null_mut(), std::ptr::null()));
            result
        };
        // What the step wrote stays, whether or not it then stopped.
        lent.give_back(world, components, written);
        code.map(|_| ())
    }

    /// Calls the script's `OnScene(string scene, ...)` with the scene's name, with the
    /// calls as a step has them and no columns. `Ok(false)` when the script has none.
    pub(crate) fn scene(
        &self,
        script: i32,
        world: &World,
        (state, calls): (&mut Kept, &mut Calls),
        name: &str,
    ) -> Result<bool, Thrown> {
        if state.script != script {
            return Err(Thrown {
                line: None,
                column: None,
                file: None,
                message: "the state is another script's".to_owned(),
            });
        }
        let units: Vec<u16> = name.encode_utf16().collect();
        // SAFETY: Functions, Calls and State, as for a step, with no columns lent.
        let code = unsafe {
            RUNNING.set((world, calls, std::ptr::null()));
            let code = (self.scene)(script, state.numbers.as_mut_ptr(), units.as_ptr(), units.len() as i32);
            let result = self.finished(script, code);
            RUNNING.set((std::ptr::null(), std::ptr::null_mut(), std::ptr::null()));
            result
        };
        code.map(|code| code != 3)
    }

    /// The managed arena outlives Step/Scene and is pinned only for its drain. Preserve
    /// the original exception unless an earlier queued write itself failed.
    fn finished(&self, script: i32, code: i32) -> Result<i32, Thrown> {
        let thrown = (!matches!(code, 0 | 3)).then(|| self.thrown());
        // SAFETY: Functions and Calls. Called before RUNNING is cleared, with the
        // same script and world as Step/Scene; Drain only records deferred changes.
        if unsafe { (self.drain)(script) } != 0 {
            return Err(self.thrown());
        }
        match thrown {
            Some(thrown) => Err(thrown),
            None => Ok(code),
        }
    }

    /// Calls the script's `OnRestore()`, with no calls of the engine's to answer: it empties
    /// the script's own statics and changes nothing of the game. `Ok(false)` when the
    /// script has none.
    pub(crate) fn restore(&self, script: i32) -> Result<bool, Thrown> {
        // SAFETY: Functions.
        match unsafe { (self.restore)(script) } {
            0 => Ok(true),
            3 => Ok(false),
            _ => Err(self.thrown()),
        }
    }

    /// What the script threw, as `Host.Threw` says it: `line:column` and, where it knows,
    /// `:file`; a line break; the message.
    fn thrown(&self) -> Thrown {
        let failure = self.failure();
        let (place, message) = failure.split_once('\n').unwrap_or(("0", &failure));
        let mut place = place.splitn(3, ':');
        let (line, column) = (place.next().unwrap_or("0"), place.next().unwrap_or("0"));
        Thrown {
            line: line.parse().ok().filter(|line| *line > 0),
            column: column.parse().ok().filter(|column| *column > 0),
            file: place.next().map(str::to_owned),
            message: message.to_owned(),
        }
    }
}
