//! `frost dap` for a game in C#: the person's own .NET debugger, netcoredbg, attached to the
//! engine, with the editor's requests handed to it as they come and its answers handed
//! back. It speaks the Debug Adapter Protocol itself (`--interpreter=vscode`), so the
//! adapter only starts it, attaches it to the engine's process (`debug.state`'s
//! `process`), and passes messages; it ships no debugger and installs none. The engine
//! names a C# script's symbols by the game's own file, so a breakpoint the editor sets
//! there binds.
//!
//! While netcoredbg holds the game stopped, the engine's step waits in the middle, and a
//! command of the engine's protocol waits for it: so the adapter asks the engine nothing
//! from the moment the relay starts, and a game the adapter steps is stepped on a thread
//! of its own, which waits as the game does.
//!
//! netcoredbg attaches when it is sent `configurationDone`, not when it answers `attach`,
//! and one that fails there ends without a word (3.2.0 on macOS does: `docs/csharp.md`). So
//! the requests it has not answered are kept, and when it ends by itself each is answered
//! for it ([`Relay::ended`]): the editor hears why at once, and waits for nothing.

use std::io::{BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::engine::Engine;
use super::{read_message, Heard};

/// How long netcoredbg has to answer `initialize` and `attach`.
const ANSWER: Duration = Duration::from_secs(30);

/// Where the person's netcoredbg is: `FROST_NETCOREDBG`, or `netcoredbg` on the path. A link
/// is followed to the file itself: netcoredbg loads its libraries from beside the path it was
/// started by, and a link on the path (as a package manager makes) has none beside it.
fn netcoredbg() -> Result<PathBuf, String> {
    let itself = |file: PathBuf| file.canonicalize().unwrap_or(file);
    if let Some(named) = std::env::var_os("FROST_NETCOREDBG").filter(|named| !named.is_empty()) {
        return Ok(itself(PathBuf::from(named)));
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let program = format!("netcoredbg{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(&path).map(|folder| folder.join(&program)).find(|file| file.is_file()).map(itself).ok_or_else(|| {
        "debugging a game in C# needs netcoredbg, the .NET debugger, on the path (or named by FROST_NETCOREDBG): frost starts the person's own and installs none. Get it from https://github.com/Samsung/netcoredbg/releases, or debug the game's Luau scripts.".to_owned()
    })
}

/// The relay: netcoredbg, attached to the engine.
pub(super) struct Relay {
    child: Child,
    input: ChildStdin,
    sent: u64,
    /// The editor's requests netcoredbg has not answered: the number and command of each.
    asked: Vec<(Value, String)>,
    /// The thread that steps the game, when the adapter does: told to stop by this.
    stop: Arc<AtomicBool>,
}

fn write(input: &mut ChildStdin, message: &Value) -> Result<(), String> {
    let body = message.to_string();
    write!(input, "Content-Length: {}\r\n\r\n{body}", body.len())
        .and_then(|()| input.flush())
        .map_err(|error| format!("netcoredbg is gone: {error}"))
}

impl Relay {
    /// Starts netcoredbg and attaches it to the process `process`. Its capabilities are
    /// returned, for the editor; from then on what it says reaches `heard`.
    pub(super) fn start(process: u64, heard: &Sender<Heard>) -> Result<(Self, Value), String> {
        let program = netcoredbg()?;
        let started = Command::new(&program)
            .arg("--interpreter=vscode")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let mut child = started
            .map_err(|error| format!("`{}` did not start: {error}", frost_platform::slashed(&program)))?;
        let (Some(mut input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return Err("netcoredbg has no standard streams".to_owned());
        };
        let mut output = BufReader::new(output);
        let mut ask =
            |input: &mut ChildStdin, seq: u64, command: &str, arguments: Value| -> Result<Value, String> {
                write(
                    input,
                    &json!({"seq": seq, "type": "request", "command": command, "arguments": arguments}),
                )?;
                let until = Instant::now() + ANSWER;
                while Instant::now() < until {
                    let Some(message) = read_message(&mut output) else { break };
                    if message["type"] == "response" && message["request_seq"] == seq {
                        return match message["success"] == true {
                            true => Ok(message["body"].clone()),
                            false => Err(format!(
                                "netcoredbg refused `{command}`: {}",
                                message["message"].as_str().unwrap_or("no reason given")
                            )),
                        };
                    }
                }
                Err(format!("netcoredbg did not answer `{command}`"))
            };
        let started = ask(&mut input, 1, "initialize", json!({"adapterID": "coreclr", "linesStartAt1": true, "columnsStartAt1": true, "pathFormat": "path"}))
            .and_then(|capabilities| ask(&mut input, 2, "attach", json!({"processId": process})).map(|_| capabilities));
        let capabilities = match started {
            Ok(capabilities) => capabilities,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        };
        let heard = heard.clone();
        thread::spawn(move || {
            while let Some(message) = read_message(&mut output) {
                if heard.send(Heard::Relayed(message)).is_err() {
                    return;
                }
            }
            let _ = heard.send(Heard::RelayEnded);
        });
        let stop = Arc::new(AtomicBool::new(false));
        Ok((Self { child, input, sent: 2, asked: Vec::new(), stop }, capabilities))
    }

    /// Hands one of the editor's requests on, as it is: its answer carries the editor's
    /// number for it.
    pub(super) fn pass(&mut self, message: &Value) -> Result<(), String> {
        self.asked.push((message["seq"].clone(), message["command"].as_str().unwrap_or_default().to_owned()));
        write(&mut self.input, message)
    }

    /// Notes a message of netcoredbg's: a request it answers is not waited for any more.
    pub(super) fn said(&mut self, message: &Value) {
        if message["type"] == "response" {
            self.asked.retain(|(seq, _)| *seq != message["request_seq"]);
        }
    }

    /// netcoredbg has ended by itself: why, in a sentence for the person, and the requests
    /// it left unanswered.
    pub(super) fn ended(&mut self) -> (String, Vec<(Value, String)>) {
        self.stop.store(true, Ordering::Relaxed);
        let how = self.child.wait().map_or_else(|error| error.to_string(), |status| status.to_string());
        let mut why = format!("netcoredbg ended by itself ({how})");
        if let Some((_, command)) = self.asked.first() {
            why.push_str(&format!(" before it answered `{command}`"));
        }
        if self.asked.iter().any(|(_, command)| command == "configurationDone") {
            why.push_str(", which is when it attaches to the game: the C# scripts are not debugged. netcoredbg 3.2.0 on macOS ends so once the engine has a graphics device, whose driver maps a file it cannot read (`frost reference csharp`, \"Saving, errors, the debugger\"); FROST_NETCOREDBG names another build of it");
        }
        why.push('.');
        (why, std::mem::take(&mut self.asked))
    }

    /// Steps the game on a thread of its own, through the adapter's connection, which it
    /// is handed (an engine serves one connection at a time): `every` apart, until
    /// `until` steps; `heard` is told when it ends.
    pub(super) fn drive(
        &self,
        mut engine: Engine,
        every: Duration,
        until: Option<u64>,
        heard: &Sender<Heard>,
    ) {
        let (stop, heard) = (self.stop.clone(), heard.clone());
        thread::spawn(move || {
            let mut at = 0;
            while !stop.load(Ordering::Relaxed) && until.is_none_or(|until| at < until) {
                match engine.call("game.step", &json!({"steps": 1})) {
                    Ok(stepped) => at = stepped["step"].as_u64().unwrap_or(at + 1),
                    Err(error) => {
                        let _ = heard.send(Heard::Line(error));
                        break;
                    }
                }
                thread::sleep(every);
            }
            if !stop.load(Ordering::Relaxed) {
                let _ = heard.send(Heard::Driven);
            }
        });
    }

    /// Detaches netcoredbg from the engine, leaving the engine running, and ends it.
    pub(super) fn end(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.sent += 1;
        let _ = write(
            &mut self.input,
            &json!({"seq": self.sent, "type": "request", "command": "disconnect", "arguments": {"terminateDebuggee": false}}),
        );
        // It detaches and leaves; one that does not is stopped.
        let until = Instant::now() + Duration::from_secs(3);
        while Instant::now() < until {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
