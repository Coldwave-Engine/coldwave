//! The compiler warmed while a game is played under `frost dev`, so that the first save is
//! as fast as the tenth.
//!
//! A C# save is compiled by the SDK's compiler server, a .NET program of its own. A server
//! just started runs the compiler's code before .NET has optimised it: measured on C# Vigil,
//! the first saves after it started took 300 to 1,000 ms and only the sixth or seventh came
//! down to 110 to 150 ms. So once a game is on the screen ([`CsharpHost::warm_compiler`]),
//! a thread compiles the game's last compiled script again a few times, into a folder of the
//! cache that nothing reads, one compile at a time. A save stops it at once ([`stop`]): the
//! compile under way is ended (its own process, which the server's compile ends with), and
//! the save has the server to itself. Nothing of it is said unless it fails.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use super::sdk::{compiling, work};
use super::{server, slashed, CsharpHost, RUNTIME};

/// How many compiles warm the server: measured, the sixth save was the first at its speed.
const ROUNDS: usize = 6;

/// The last script compiled now: its copy, and what the compiler was told besides.
static LIKE: Mutex<Option<(PathBuf, Vec<String>)>> = Mutex::new(None);
/// Raised by every compile of a script: a warming that sees it changed stops.
static SAVES: AtomicU64 = AtomicU64::new(0);
/// Whether this process warmed the compiler already, or is warming it.
static WARMED: AtomicBool = AtomicBool::new(false);

/// A script was compiled now from `file`, the compiler told `extra` besides: what warming
/// compiles again.
pub(super) fn like(file: &std::path::Path, extra: Vec<String>) {
    *LIKE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((file.to_owned(), extra));
}

/// A script is being compiled: warming stops now.
pub(super) fn stop() {
    SAVES.fetch_add(1, Ordering::SeqCst);
}

impl CsharpHost {
    /// Warms the C# compiler for the saves to come, once for the process, on a thread of its
    /// own: see the module. Nothing where there is no server to warm (`server.rs`). For `frost dev`, `frost serve` and the editor, once the game is
    /// on the screen; nothing when no script was compiled now. A compile of it that fails
    /// for any other reason than a save is said on standard error, once.
    pub fn warm_compiler() {
        let Some(Ok(started)) = RUNTIME.get() else { return };
        let Some((file, extra)) = LIKE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
        else {
            return;
        };
        if server::none() || WARMED.swap(true, Ordering::SeqCst) {
            return;
        }
        let (dotnet, compiler, references) =
            (started.dotnet.clone(), started.compiler.clone(), started.references.clone());
        let from = SAVES.load(Ordering::SeqCst);
        std::thread::spawn(move || {
            // A folder of this process's, for the library is named as a save's is: what the
            // engine's keeps `internal` it shows an assembly `script` alone (`Generator.cs`).
            let folder = work().join(format!("warm/{}", std::process::id()));
            let out = folder.join("script.dll");
            if std::fs::create_dir_all(&folder).is_err() {
                return;
            }
            for _ in 0..ROUNDS {
                let saved = || SAVES.load(Ordering::SeqCst) != from;
                let Ok(mut command) = compiling(&dotnet, &compiler, &references, &out, &file, &extra) else {
                    return;
                };
                let Ok(mut child) = command.spawn() else { return };
                let status = loop {
                    if saved() {
                        let _ = child.kill();
                        let _ = child.wait();
                        return;
                    }
                    match child.try_wait() {
                        Ok(Some(status)) => break status,
                        Ok(None) => std::thread::sleep(Duration::from_millis(2)),
                        Err(_) => return,
                    }
                };
                // A save rewrites the copy as it is read: a compile that failed then is no news.
                if !status.success() && !saved() {
                    let printed = std::fs::read_to_string(out.with_extension("txt")).unwrap_or_default();
                    eprintln!(
                        "frost: warming the C# compiler with `{}` failed, so the first saves may be slower: {}",
                        slashed(&file),
                        printed.lines().next().unwrap_or("it said nothing")
                    );
                    return;
                }
            }
        });
    }
}
