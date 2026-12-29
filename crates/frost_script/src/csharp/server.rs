//! The compiler's server: a compile asked of it from this process, and doing without it
//! where it cannot be reached.
//!
//! `csc -shared` asks the SDK's server, and starts one where none runs. Where neither can
//! be done (an agent's sandbox, whose sockets are closed) it waits some twenty seconds for
//! the server it started and then compiles alone, and so does the next, after it: minutes
//! for a game of thirty scripts. So a compile here is told of the server only while there
//! may be one. This process does without it from the moment it knows better:
//!
//! - before its first client, where it may open no socket in the folder the server's is in:
//!   a server it started could not either ([`may_listen`]);
//! - after its first client, which leaves a server running, if that one waited ([`WAITED`])
//!   and none answers still. It goes alone, whatever else is compiled at once: the others
//!   then ask the server it started, or know that there is none;
//! - when a second server that runs does not answer, or one that works has not in minutes
//!   ([`gave_up`]). The first that stands still is ended (`Host.cs`'s `Stands`; after
//!   `FROST_CSHARP_QUIET` seconds, 10 when it is not set), and a client starts another, for
//!   this game and the next. Either is said in one line, with its process.
//!
//! Without a server a compile starts the compiler, a second or two each and as many at once
//! as its caller asks. It is never asked again: a server that comes later is the next
//! `frost`'s to find.
//!
//! WHAT ENDS A SERVER, for everybody who shares it. One of its clients leaves in the middle of
//! a compile: it logs "Error handling client connection", finishes what it has, refuses the
//! rest, and the next one starts cold. Measured with eight games at once, some ended by hand:
//! 36 servers in 150 seconds, none for another reason. And whoever ends the process group it
//! was started in, a `frost`'s, ends it too. So nothing here ends a client that is at work
//! ([`super::warm`]), a client has a group of its own, which its server is in (`sdk::compile`),
//! and a game whose server ended loses that compile and does not wait.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use super::sdk::{arguments, compile, telling, Started, COMPILING};

/// A client that took this long waited for a server in vain: it gives one it started twenty
/// seconds. One that did not wait has cost nothing by asking, and is asked again: a server
/// this process looks for under another name than the client does is no reason to lose it.
const WAITED: Duration = Duration::from_secs(15);

/// The longest a client this process started (`csc -shared`) is waited for. It has no limit of
/// its own, and which server it asks is its own affair, so this one is a clock and generous.
pub(super) const MOST: Duration = Duration::from_secs(180);

/// What is said, once, when the first client leaves no server that answers: it could not be
/// started, or ended at its first connection. Nothing said so, and every game was slow.
const LOST: &str = "the C# compiler's server ended as soon as it was started, or cannot be reached";

/// Raised once no server can be reached from this process.
static NONE: AtomicBool = AtomicBool::new(false);
/// Whether a client of this process has run, held while the first does.
static RAN: Mutex<bool> = Mutex::new(false);

/// Whether this process compiles without a server.
pub(super) fn none() -> bool {
    NONE.load(Ordering::Relaxed)
}

/// This process does without the server from now on, because of what is `wrong`: said once,
/// with what gives the next one a server again.
pub(super) fn gave_up(wrong: &str) {
    if !NONE.swap(true, Ordering::Relaxed) {
        eprintln!("frost: {wrong}: C# is compiled without it from here on, a second or two a script. End that process and the next `frost` starts another");
    }
}

/// A server that runs did not answer, `why` as `Host.cs`'s `Stands` says it, to each compile
/// that waited for it. The first it ended is made up for by the next client; no other is.
fn stood(why: &str) {
    static ENDED: Mutex<Option<String>> = Mutex::new(None);
    let mut ended = ENDED.lock().unwrap_or_else(PoisonError::into_inner);
    match ended.as_deref() {
        Some(known) if known == why => {}
        None if why.ends_with("and was ended") => {
            eprintln!("frost: {why}: the next compile starts another");
            *ended = Some(why.to_owned());
        }
        _ => gave_up(why),
    }
}

/// What a client is told of the server: nothing where there can be none.
pub(super) fn shared() -> Option<String> {
    if none() || !may_listen() {
        return None;
    }
    Some(named().map_or_else(|| "-shared".to_owned(), |named| format!("-shared:{named}")))
}

/// The person's own compiler server, or the one a test named for itself (`csharp.rs`):
/// None for the one the compiler names for this person and its folder.
pub(super) fn named() -> Option<String> {
    std::env::var("FROST_CSHARP_SERVER").ok().filter(|named| !named.is_empty()).map(able)
}

/// A name a server can have, `named` itself where it is one. Its socket is `/tmp/NAME`. By a
/// name of under 8 letters the server of .NET 11 on macOS ends at its first connection
/// ("Destination is too short": it keeps as much room for the client's address, 16 bytes, as
/// its own takes), so that each script started a compiler alone, 4 to 10 seconds on a busy
/// machine; by one of over 98 it cannot listen. Measured name by name.
fn able(named: String) -> String {
    let plain = named.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
    if plain && (8..=98).contains(&named.len()) {
        return named;
    }
    format!("coldwave-{}", super::compiled::compile_key(&[named.as_bytes()]))
}

/// Whether a program this one starts may open a socket where .NET puts the server's
/// (`Host.cs`: `/tmp`, whatever `TMPDIR` says): asked of the system once, by opening one.
/// Only a refusal counts; anything else in the way is left for the first client to meet.
fn may_listen() -> bool {
    static MAY: OnceLock<bool> = OnceLock::new();
    #[cfg(unix)]
    let asked = || {
        let at = Path::new("/tmp").join(format!("frost-may-listen-{}", std::process::id()));
        let _ = fs::remove_file(&at);
        let opened = std::os::unix::net::UnixListener::bind(&at);
        let _ = fs::remove_file(&at);
        !opened.is_err_and(|error| error.kind() == std::io::ErrorKind::PermissionDenied)
    };
    #[cfg(not(unix))]
    let asked = || true;
    *MAY.get_or_init(asked)
}

/// A compile of `told` asked of the server from this process: its exit code and what it
/// printed is in `said`, or why the server did not compile it.
fn asked(started: &Started, said: &Path, told: Vec<String>) -> Result<i32, String> {
    // The compiler's folder with no link in it: .NET follows them before the client names the
    // server by it, and Homebrew's `DOTNET_ROOT` is one.
    let compiler = fs::canonicalize(&started.compiler).map_err(|error| error.to_string())?;
    let folder = compiler.parent().unwrap_or(Path::new("")).to_string_lossy().into_owned();
    let mut request = vec![named().unwrap_or_default(), folder];
    request.extend([started.commit.clone(), said.to_string_lossy().into_owned()]);
    request.extend(told);
    if started.commit.is_empty() || request.iter().any(|line| line.contains('\n')) {
        return Err("not a request the server takes".to_owned());
    }
    started.runtime.compile(&request.join("\n")).inspect_err(|why| {
        if why.starts_with("the C# compiler's server") {
            stood(why);
        }
    })
}

/// Whether no server can be reached (`Host.cs`'s two ways to say so), as against one that
/// answers, whatever it says: asked its version. A machine that is busy gets three tries.
fn unreached(started: &Started) -> bool {
    (0..3).all(|_| {
        asked(started, Path::new("/dev/null"), vec!["-version".to_owned()])
            .is_err_and(|why| why.starts_with("no compiler's server"))
    })
}

/// [`compile`] by the compiler's server, asked from this process (`Runtime::compile`): the
/// same arguments, the same server, the same bytes and the same printed text as the
/// compiler's own client, without starting one for each compile (measured: about 50 ms,
/// the whole of a compile of nothing). When the server is not asked or does not compile it
/// (none is running yet, it is of another version, it refused), the client is started,
/// which starts a server for the next; and where no server can be reached, the compiler
/// alone (the module's doc). One that takes long is said ([`telling`]).
pub(super) fn served(
    started: &Started,
    out: &Path,
    source: &Path,
    extra: &[String],
) -> Result<String, String> {
    let file = source.file_name().unwrap_or_default().to_string_lossy();
    let doing = || {
        format!("compiling the game's C# (`{file}` now). What is compiled is kept: the next start finds it")
    };
    telling(&COMPILING, doing, || by_server(started, out, source, extra))
}

fn by_server(started: &Started, out: &Path, source: &Path, extra: &[String]) -> Result<String, String> {
    let said = out.with_extension("txt");
    let ask = || {
        if none() {
            return None;
        }
        let code = asked(started, &said, arguments(&started.references, out, source, extra)).ok()?;
        let printed = fs::read_to_string(&said).unwrap_or_default();
        Some(if code == 0 { Ok(printed) } else { Err(printed) })
    };
    let client = || compile(&started.dotnet, &started.compiler, &started.references, out, source, extra);
    if let Some(done) = ask() {
        return done;
    }
    if none() {
        return client();
    }
    {
        let mut ran = RAN.lock().unwrap_or_else(PoisonError::into_inner);
        if !*ran {
            *ran = true;
            if may_listen() {
                let since = Instant::now();
                let done = client();
                let waited = since.elapsed() > WAITED;
                // The one it started answers at once, or it ended.
                if unreached(started) {
                    eprintln!("frost: {LOST}: each script starts a compiler of its own, a second or two each and far more on a busy machine. The system's crash reports say why, if it crashed (VBCSCompiler)");
                    NONE.store(waited, Ordering::Relaxed);
                }
                return done;
            }
            NONE.store(true, Ordering::Relaxed);
        }
    }
    // The server the first client started, for one that waited for it here.
    ask().unwrap_or_else(client)
}
