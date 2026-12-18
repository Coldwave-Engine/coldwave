//! The threads a C# script's `Parallel` loops run on (`dotnet/lib/Parallel.cs`): the
//! engine's routine `Chunks`, which `dotnet.rs` hands every script with the others, runs a
//! loop's chunks on this thread and the program's one pool of workers
//! (`frost_platform::workers`), never on .NET's scheduler.
//!
//! Why it is sound: `run` is `Parallel.cs`'s `Chunk`, which C# marks callable from any
//! thread and which catches whatever a chunk throws, so nothing unwinds through Rust; `job`
//! is the handle of the loop, which the C# waiting in this call holds until every chunk has
//! run (`each` returns only then). No two chunks race: every script is held as it compiles
//! to each iteration writing only its own row or slot (CW111, `Scripts.Threads.cs`), and an
//! engine call from a worker finds no world on its thread and is refused.
//!
//! The number of threads is one setting for every loop a script runs on threads: Fusion's
//! machine code's chunks of rows (`fusion_native.rs`) read it here too (`given`).

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// The most threads a script's loops run on: `Parallel`'s chunks and Fusion's chunks of rows.
pub const MOST_SCRIPT_THREADS: usize = 8;

/// How many threads they run on: 0 until said, which is the machine's cores, up to
/// [`MOST_SCRIPT_THREADS`].
static THREADS: AtomicUsize = AtomicUsize::new(0);

/// Makes every script's `Parallel` loops, and the chunks of rows of every step Fusion
/// compiled to machine code (`fusion_native.rs`), from now on run on `count` threads, the
/// calling one among them (1 to [`MOST_SCRIPT_THREADS`]). The results are the same bits on
/// any number (`dotnet/lib/Parallel.cs`, `fusion/emit/wide/chunks.rs`); left unsaid, the
/// machine's cores.
pub fn script_threads(count: usize) {
    THREADS.store(count.clamp(1, MOST_SCRIPT_THREADS), Ordering::Relaxed);
}

/// How many threads a loop may run on: the number said, else the machine's cores, up to
/// [`MOST_SCRIPT_THREADS`].
pub(crate) fn given() -> usize {
    match THREADS.load(Ordering::Relaxed) {
        0 => std::thread::available_parallelism().map_or(1, usize::from).min(MOST_SCRIPT_THREADS),
        said => said,
    }
}

/// One chunk of a loop, `run(job, k)`: `Parallel.cs`'s `Chunk`.
pub(crate) type Run = extern "C" fn(*mut c_void, u32);

/// `Chunks` as the routines' table holds it.
pub(crate) type Chunks = extern "C" fn(u32, Run, *mut c_void);

/// `Parallel`'s routine: `run(job, k)` once for each chunk `k` below `count`, on this thread
/// and the program's pool of workers, returning when every one has run.
pub(crate) extern "C" fn chunks(count: u32, run: Run, job: *mut c_void) {
    let threads = given().min(count as usize);
    // The loop's handle, as a number: C# holds it until this returns.
    let job = job as usize;
    if threads <= 1 {
        (0..count).for_each(|k| run(job as *mut c_void, k));
        return;
    }
    frost_platform::workers::each(threads, count, Arc::new(move |_, k| run(job as *mut c_void, k)));
}
