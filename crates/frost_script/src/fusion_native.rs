//! The door to a game's Fusion code compiled to machine code: the one file of the Fusion
//! host with `unsafe` in it, built only with the `fusion-native` feature. It opens the
//! game's own library and makes one call into it. Everything else (what the memory holds,
//! what the answer means) is safe code in `fusion_room.rs`.
//!
//! The library is what `frost export` made of the game's module: wasm2c's C of it and
//! `fusion/door.c`, compiled by the target's C compiler (docs/fusion-native.md). Its one
//! export is `int32_t frost_fusion_door(uint8_t* base, uint64_t size, uint32_t at, const
//! struct frost_fusion_host* host)`.
//!
//! Why each block is sound comes down to five facts:
//!
//! - **Library.** The library is opened once and never closed, so the function `dlsym`
//!   finds in it stays where it is for the life of the process. The symbol is turned into
//!   the one function type `door.c` declares for that name.
//! - **Memory.** The call hands C one buffer that safe code owns, with its true length:
//!   the bytes its owner gives when asked for them (`memory`), while [`Door::call`] holds
//!   the owner borrowed for writing until the call returns. For a step the owner is the
//!   world and the buffer its one arena, the columns of numbers among its bytes
//!   (`frost_core`'s `World::memory_mut`, safe code; `fusion_room.rs`): that buffer's
//!   address is the one pointer that crosses, and nothing else of the world does.
//!   `door.c` keeps nothing past the call (its state is on its own stack), reads the
//!   eight words at `at` only after checking they are inside `size`, and the game's code
//!   is compiled with a check against `size` before every load and store
//!   (`WASM_RT_MEMCHECK_BOUNDS_CHECK`), so C reads and writes inside the buffer only.
//! - **Return.** A trap in the game's code is a `longjmp` inside C to `door.c`'s own
//!   `setjmp`: it never unwinds through a Rust frame. Calls are counted and stop at a
//!   fixed depth, so the call returns instead of running off the stack.
//!
//! - **Host.** A game's code that asks the engine calls back, through `door.c`, the two
//!   functions of this file the call hands it (`Host`): on this thread, inside the call,
//!   and never after it (`door.c` keeps the host on its own stack). `context` is then the
//!   address of a `Lent` on [`Door::call`]'s own stack, alive for the whole call. While
//!   the callback runs C is waiting in it and touches nothing, so the buffer's owner,
//!   which the `Lent` holds as [`Door::call`] was lent it, is this side's again: the
//!   callback hands the owner to safe code for as long as it runs (`fusion_room.rs`),
//!   which answers with it, reaching the buffer only through the owner and checking
//!   every address the game's code gave against the buffer's length. Before C goes on,
//!   the owner is asked for its buffer again, and the process stops unless it is the
//!   address and the length C was told: C never runs over a buffer that moved or
//!   shrank (the world, for its part, refuses to move its arena while a step holds it,
//!   so this is never reached). The eight words are C's own array, alive for the
//!   callback. A panic in the answer never unwinds through C: it is caught, the call is
//!   refused (which stops the step inside C), and it is raised again once the door has
//!   returned.
//! - **Chunks.** A loop cut into chunks (`fusion/emit/wide/chunks.rs`) calls back the
//!   third function, `chunks`, inside the call, which runs C's `run(job, k, worker)` once for
//!   each chunk, on this thread and the program's pool of workers, and returns only once every
//!   one has run (`frost_platform::workers::each`); `job` is C's, on the stack of the C
//!   waiting in the callback. No two chunks race: each reads and writes only its own rows
//!   of the columns and arrays, the locals handed to them are written before the first is
//!   handed over (the pool's lock orders that write before every read) and only read
//!   after, the module's instance is only read, nothing allocates or grows the memory, and
//!   each thread's trap state is its own (`door.c` keeps one per chunk).
//!
//! What this cannot check is that a file with that export is one `frost export` made:
//! as for a script library compiled ahead of time (`dotnet.rs`), the game's own code is
//! trusted to be the game's.
#![allow(unsafe_code)]

use std::ffi::{c_char, c_int, c_void, CString};
use std::path::Path;
use std::sync::Arc;

extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// `RTLD_NOW` on the systems that have a `dlopen`.
const NOW: c_int = 2;

/// `frost_fusion_door` as `door.c` declares it.
type Call = unsafe extern "C" fn(*mut u8, u64, u32, *const Host) -> i32;

/// `struct frost_fusion_host` of `door.c`: who answers what the game's code asks.
#[repr(C)]
struct Host {
    asked: unsafe extern "C" fn(*mut c_void, *const i32) -> i32,
    maths: extern "C" fn(i32, f64, f64) -> f64,
    context: *mut c_void,
    chunks: unsafe extern "C" fn(*mut c_void, Run, *mut c_void, u32),
}

/// `run` of `door.c`'s `chunks`: one chunk of a loop's rows, `run(job, k, worker)`.
type Run = unsafe extern "C" fn(*mut c_void, u32, u32);

/// How many chunks of rows fill one more thread: a loop runs on one thread more for each
/// this many (as `frost_physics`'s steps share theirs, `pooled.rs`), so a loop of fewer
/// than twice this many runs on the calling thread alone, and the pool is not woken for it:
/// waking it costs more than such a loop's rows take on one (docs/fusion-native.md,
/// "Threads", measured).
const PER_THREAD: u32 = 32;

/// The module's `env.chunks`, as `door.c` hands it on: `run(job, k)` for each chunk, on
/// the program's pool of workers and this thread.
unsafe extern "C" fn chunks<O>(context: *mut c_void, run: Run, job: *mut c_void, count: u32) {
    // The one number of threads a script's loops run on (`frost_script::script_threads`).
    let threads = ((count / PER_THREAD) as usize).clamp(1, crate::csharp::threads::given());
    if threads == 1 {
        for k in 0..count {
            // SAFETY: Chunks, on this thread.
            unsafe { run(job, k, 0) };
        }
        return;
    }
    // SAFETY: Host. `context` is the `Lent` of the call that is waiting in C right now,
    // which nothing else reaches meanwhile.
    let lent = unsafe { &mut *context.cast::<Lent<O>>() };
    // The pool is woken once a call, by its first loop handed over, and held awake until
    // the call returns, so its other loops find the workers looking for work, not parked;
    // a later loop whose rows fill more threads wakes those too.
    if lent.awake.as_ref().is_none_or(|(held, _)| *held < threads) {
        lent.awake = Some((threads, frost_platform::workers::awake(threads - 1)));
    }
    // `door.c`'s job, as a number: it is on the stack of the C that waits in this call.
    let job = job as usize;
    // SAFETY: Chunks. `run` is `door.c`'s `chunk` and `job` its record of the loop, alive
    // until this call returns, and `each` returns only once every chunk has run.
    let each = move |worker: u32, k: u32| unsafe { run(job as *mut c_void, k, worker) };
    frost_platform::workers::each(threads, count, Arc::new(each));
}

/// What the game's code asks of the engine while a step runs: the buffer's owner, which
/// is the answerer's for as long as it answers, and the eight words of the module's
/// `engine.call` (`fusion/emit/engine.rs`). Its answer is the call's: 0 or more, or below
/// 0 to refuse, which stops the step.
pub(crate) type Answerer<'a, O> = &'a mut dyn FnMut(&mut O, [i32; 8]) -> i32;

/// The buffer of an owner: the one C is handed, each time it is asked for.
pub(crate) type Memory<O> = fn(&mut O) -> &mut [u8];

/// What a call lends its callbacks: the owner of the buffer handed to C and how its
/// buffer is asked for, the address and length C was told, who answers, and a panic of
/// the answerer's, kept until C has returned.
struct Lent<'a, O> {
    owner: *mut O,
    memory: Memory<O>,
    base: *mut u8,
    size: usize,
    answerer: Answerer<'a, O>,
    panicked: Option<Box<dyn std::any::Any + Send>>,
    /// The pool held awake for the call, and for how many threads, the calling one among
    /// them: from its first loop handed over until it returns.
    awake: Option<(usize, frost_platform::workers::Awake)>,
}

/// The module's `engine.call`, as `door.c` hands it on.
unsafe extern "C" fn asked<O>(context: *mut c_void, words: *const i32) -> i32 {
    // SAFETY: Host. `context` is the `Lent` of the call that is waiting in C right now,
    // which nothing else reaches meanwhile; `words` is eight words of C's; and the owner
    // is the one `Door::call` holds borrowed for writing, which C, waiting in this
    // callback, touches nothing of.
    let (lent, words, owner) = unsafe {
        let lent = &mut *context.cast::<Lent<O>>();
        let owner = &mut *lent.owner;
        (lent, *words.cast::<[i32; 8]>(), owner)
    };
    let answerer = &mut lent.answerer;
    let answer = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| answerer(owner, words))) {
        Ok(answer) => answer,
        Err(panic) => {
            lent.panicked = Some(panic);
            -1
        }
    };
    // Memory: C goes on only over the buffer it was told. Safe code that moved it, or
    // made it shorter, has broken what this file promises C, and nothing may run after.
    let now = (lent.memory)(owner);
    if now.as_mut_ptr() != lent.base || now.len() != lent.size {
        eprintln!(
            "Fusion's memory moved while a step's code was running over it: this is a fault of the engine's"
        );
        std::process::abort();
    }
    answer
}

/// The module's `engine.math`: the engine's own maths, the same bits on every machine.
extern "C" fn maths(which: i32, x: f64, y: f64) -> f64 {
    crate::csharp::maths(which, x, y)
}

/// The game's compiled code, opened.
#[derive(Clone, Copy)]
pub(crate) struct Door(Call);

impl Door {
    /// Opens the library at `library`, or by a name the system's loader knows, and finds
    /// the door in it. The library is never closed.
    pub(crate) fn open(library: &Path) -> Result<Self, String> {
        let shown = library.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/");
        let path = CString::new(shown.as_bytes()).map_err(|_| format!("`{shown}` has a zero byte in it"))?;
        // SAFETY: Library. The path is a C string alive for the call.
        let handle = unsafe { dlopen(path.as_ptr(), NOW) };
        if handle.is_null() {
            return Err(format!("`{shown}` could not be opened as a native library"));
        }
        // SAFETY: Library. `handle` is what `dlopen` returned, checked not null, and the
        // name is a C string alive for the call.
        let found = unsafe { dlsym(handle, c"frost_fusion_door".as_ptr()) };
        if found.is_null() {
            return Err(format!(
                "`{shown}` has no `frost_fusion_door`: it is not a game's code compiled by `frost export`"
            ));
        }
        // SAFETY: Library. `found` is not null, and the type is the function's in `door.c`.
        Ok(Self(unsafe { std::mem::transmute::<*mut c_void, Call>(found) }))
    }

    /// One call: `memory` of `owner` is the module's whole memory and `at` where the
    /// loan's eight words are in it; `answerer` answers what the game's code asks of the
    /// engine meanwhile, with the owner. False when the door refused the place (it then
    /// touched nothing).
    pub(crate) fn call<O>(self, owner: &mut O, memory: Memory<O>, at: u32, answerer: Answerer<O>) -> bool {
        let (base, size) = {
            let memory = memory(owner);
            (memory.as_mut_ptr(), memory.len())
        };
        let owner = std::ptr::from_mut(owner);
        let mut lent = Lent { owner, memory, base, size, answerer, panicked: None, awake: None };
        let host = Host {
            asked: asked::<O>,
            maths,
            context: std::ptr::from_mut(&mut lent).cast(),
            chunks: chunks::<O>,
        };
        // SAFETY: Memory, Return and Host. The owner is borrowed for writing for the whole
        // call, the buffer is its own and its length is the size C is told; `host` and
        // `lent` outlive the call.
        let answered = unsafe { (self.0)(base, size as u64, at, &host) == 0 };
        if let Some(panic) = lent.panicked.take() {
            std::panic::resume_unwind(panic);
        }
        answered
    }
}
