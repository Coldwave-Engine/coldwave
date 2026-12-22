//! `frost dap`: the Debug Adapter Protocol on standard streams, for an editor that has a
//! DAP client. It is a bridge and holds no game: every request becomes commands of the
//! engine's own protocol (`debug.`, `log.since`, `game.step`), sent to a `frost dev` or a
//! `frost serve` on a local port, and it asks `debug.state` again and again to tell the
//! editor when a script stops.
//!
//! The editor says what to debug in its first request after `initialize`:
//!
//! - `attach` with `{"port": N, "token": "..."}`: an engine that runs already, as
//!   `frost dev` prints its address. `"scripts": "reload"` compiles its scripts again so
//!   their locals have names (see `debug.attach`). `"drive": true` when nothing steps
//!   that engine (a `frost serve`): the adapter then steps it.
//! - `launch` with `{"game": "path/game.toml"}`: starts `frost serve` and steps the game
//!   itself, with no window, sixty steps a second (`"stepsPerSecond"`, 0 for as fast as
//!   it goes; `"steps": N` ends the session after N). `"window": true` starts `frost dev`
//!   in its place: a window, which runs by itself, loaded again once the debugger is
//!   attached and held at its first step until the editor has sent its breakpoints.
//!   `"stopOnEntry": true` stops at the first line that runs.
//!
//! There is one thread, the scripts. Source paths are the game's files: a script's name
//! in the engine is its path below the project file's folder.

mod csharp;
mod engine;

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::run::RunError;
use engine::Engine;

const USAGE: &str = "Usage: frost dap";

/// What `frost dap --help` prints: what an editor is told to make it debug a game.
pub(crate) const HELP: &str = "\
frost dap: debug a game's scripts from an editor: Luau, or C# through netcoredbg.

`frost dap` speaks the Debug Adapter Protocol (DAP) on standard input and output. An
editor with a DAP client starts it; it needs no extension. Tell the editor:

  the adapter      command `frost`, argument `dap`, over standard streams
  to start a game  a `launch` request with
                     game            the game's project file (required)
                     window          true: in a window, as `frost dev` runs it.
                                     Left out: no window, stepped by the adapter
                     stopOnEntry     true: stop at the first line that runs
                     stepsPerSecond  with no window, how fast to step. Left out: 60.
                                     0: as fast as it goes
                     steps           with no window, end after this many steps
  to join a game   an `attach` request with
                     port, token     what `frost dev GAME.toml` printed as
                                     `listening on 127.0.0.1:PORT token TOKEN`
                     scripts         \"reload\": load every script again now, so that
                                     its locals have names. Left out: the scripts
                                     run on as they are, and a local is shown by
                                     name only in a script loaded after this
                     drive           true when nothing steps that engine (`frost
                                     serve`): the adapter steps it
                     root            the folder the game's files are in, when the
                                     editor names it otherwise than the engine does
                   A program that runs the engine on standard streams starts it as
                   `frost serve GAME.toml --port 0 --stdio`, reads the address from
                   its standard error, and stays the one that steps the game:
                   `game.info` tells it `stopped` while a script is held

A game in C# (built with `--features dotnet`) is debugged by the person's own
netcoredbg (on the path, or named by FROST_NETCOREDBG), which `frost dap` attaches to the
engine and hands the editor's requests to: breakpoints go in the game's .cs files, and
a stop shows .NET's threads, stack and locals. A game in both languages is refused.

Breakpoints go in the game's own .luau files, scripts and libraries. There is one
thread, `scripts`. A stop shows the stack, each function's locals and upvalues, and
tables to open; the debug console runs Luau where the script stands. What scripts
print arrives as output with the file and line of the `print`. One exception filter,
`errors` (on by default), stops a script where it raises an error.

With nvim-dap:

  local dap = require('dap')
  dap.adapters.frost = { type = 'executable', command = 'frost', args = { 'dap' } }
  dap.configurations.luau = {
    { type = 'frost', request = 'launch', name = 'Debug the game',
      game = '${workspaceFolder}/game.toml', window = true },
  }

The same over the engine's own protocol: `frost protocol debug.attach`.";

/// How often the engine is asked where the game stands.
const POLL: Duration = Duration::from_millis(30);
/// Scopes are handed out under references from here up, two a frame; a table's
/// reference is the engine's own, which is far smaller.
const SCOPES: u64 = 1 << 24;
/// The most pages of a table one `variables` request reads.
const PAGES: usize = 20;

/// What reaches the adapter's one loop.
enum Heard {
    /// A message from the editor.
    Message(Value),
    /// A line an engine started here printed.
    Line(String),
    /// The editor closed its end.
    End,
    /// A message of netcoredbg's, for a game in C# (`dap/csharp.rs`).
    Relayed(Value),
    /// netcoredbg has ended.
    RelayEnded,
    /// The thread that steps a game in C# has stepped it as far as it was asked.
    Driven,
}

/// `frost dap`.
pub(crate) fn dap(args: &[String]) -> Result<(), RunError> {
    if let [flag] = args {
        if flag == "--help" || flag == "help" {
            println!("{HELP}");
            return Ok(());
        }
    }
    if !args.is_empty() {
        return Err(RunError::Usage(
            "`frost dap` takes no arguments: the editor's `launch` or `attach` request says what to debug. `frost dap --help` says how to set an editor up."
                .into(),
            USAGE,
        ));
    }
    let (heard, queue) = mpsc::channel();
    let editor = heard.clone();
    thread::spawn(move || {
        let mut input = BufReader::new(std::io::stdin().lock());
        while let Some(message) = read_message(&mut input) {
            if editor.send(Heard::Message(message)).is_err() {
                return;
            }
        }
        let _ = editor.send(Heard::End);
    });
    let mut adapter = Adapter::new(std::io::stdout(), heard);
    while !adapter.done {
        match queue.recv_timeout(adapter.wait()) {
            Ok(Heard::Message(message)) => adapter.request(&message),
            Ok(Heard::Line(line)) => adapter.output("console", &line, None),
            Ok(Heard::Relayed(message)) => adapter.relayed(message),
            Ok(Heard::RelayEnded) => adapter.relay_ended(),
            Ok(Heard::Driven) => adapter.close(false),
            Ok(Heard::End) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
        adapter.tick();
    }
    adapter.close(true);
    Ok(())
}

/// Reads one message: headers, a blank line, and `Content-Length` bytes of JSON. `None`
/// when the input ends or is not that.
fn read_message(input: &mut impl BufRead) -> Option<Value> {
    let mut length = None;
    loop {
        let mut header = String::new();
        if input.read_line(&mut header).ok()? == 0 {
            return None;
        }
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse::<usize>().ok();
            }
        }
    }
    let mut body = vec![0; length?];
    input.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

/// The adapter stepping the game itself, when nothing else does.
struct Drive {
    /// The time between steps; zero for no pause at all.
    every: Duration,
    due: Instant,
    /// The step count that ends the session, and the count now.
    until: Option<u64>,
    at: u64,
}

struct Adapter<W: Write> {
    out: W,
    heard: Sender<Heard>,
    sent: u64,
    engine: Option<Engine>,
    /// The engine, when it was started here.
    child: Option<Child>,
    /// The folder the game's files are named from.
    root: PathBuf,
    drive: Option<Drive>,
    /// Whether the editor has sent its breakpoints: nothing is stepped before.
    configured: bool,
    /// What the editor was last told: running, or stopped.
    running: bool,
    /// The engine's count of stops when the editor was last told of one.
    stops: u64,
    /// How many of the engine's log lines the editor has.
    made: u64,
    polled: Instant,
    /// Where the game stood after the request that is being answered let a script go
    /// on: the editor is told once it has the response.
    stood: Option<Value>,
    /// A game in a window was asked to pause so that it waits for the editor's
    /// breakpoints: that stop is not the editor's, and the game goes on from it.
    held: bool,
    /// A step of a game the adapter steps has failed: the session ends at the next look.
    failed: bool,
    done: bool,
    /// For a game in C#: netcoredbg, to which the editor's requests go.
    relay: Option<csharp::Relay>,
}

impl<W: Write> Adapter<W> {
    fn new(out: W, heard: Sender<Heard>) -> Self {
        Self {
            out,
            heard,
            sent: 0,
            engine: None,
            child: None,
            root: PathBuf::new(),
            drive: None,
            configured: false,
            running: true,
            stops: 0,
            made: 0,
            polled: Instant::now(),
            stood: None,
            held: false,
            failed: false,
            done: false,
            relay: None,
        }
    }

    fn send(&mut self, mut message: Value) {
        self.sent += 1;
        message["seq"] = json!(self.sent);
        let body = message.to_string();
        let _ = write!(self.out, "Content-Length: {}\r\n\r\n{body}", body.len());
        let _ = self.out.flush();
    }

    fn event(&mut self, event: &str, body: Value) {
        self.send(json!({"type": "event", "event": event, "body": body}));
    }

    fn output(&mut self, category: &str, text: &str, place: Option<(&str, u64)>) {
        let mut body = json!({"category": category, "output": format!("{text}\n")});
        if let Some((file, line)) = place {
            body["source"] = self.source(file);
            body["line"] = json!(line);
        }
        self.event("output", body);
    }

    /// A file of the game as the editor names it.
    fn source(&self, file: &str) -> Value {
        json!({"name": file, "path": frost_platform::slashed(&self.root.join(file))})
    }

    /// A path of the editor's as the engine names the file: below the game's folder.
    fn file(&self, path: &str) -> String {
        let path = Path::new(path);
        // The editor may name the folder another way than the engine was given it.
        let real = || {
            let (path, root) = (path.canonicalize().ok()?, self.root.canonicalize().ok()?);
            path.strip_prefix(root).ok().map(Path::to_owned)
        };
        let below = path.strip_prefix(&self.root).ok().map(Path::to_owned).or_else(real);
        frost_platform::slashed(&below.unwrap_or_else(|| path.to_owned()))
    }

    /// How long the loop may wait for the editor before the engine is looked at again.
    fn wait(&self) -> Duration {
        let poll = (self.polled + POLL).saturating_duration_since(Instant::now());
        match &self.drive {
            Some(drive) if self.stepping() => poll.min(drive.due.saturating_duration_since(Instant::now())),
            _ => poll,
        }
    }

    fn stepping(&self) -> bool {
        self.engine.is_some() && self.configured && self.running
    }

    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let engine =
            self.engine.as_mut().ok_or("nothing is being debugged yet: send `launch` or `attach` first")?;
        let result = engine.call(method, &params);
        if result.as_ref().is_err_and(|error| error.starts_with("the engine is gone")) {
            self.engine = None;
            self.event("terminated", json!({}));
        }
        result
    }

    /// Steps the game when that is the adapter's to do, and tells the editor what
    /// changed: a stop, a script going on, lines printed.
    fn tick(&mut self) {
        // While netcoredbg may hold the game, the engine is not asked: see `dap/csharp.rs`.
        if self.engine.is_none() || !self.configured || self.relay.is_some() {
            return;
        }
        let now = Instant::now();
        if self.failed {
            self.follow();
            return self.close(false);
        }
        if self.stepping() && self.drive.as_ref().is_some_and(|drive| drive.due <= now) {
            let Some(drive) = &mut self.drive else { return };
            // Without a pause between steps, a second of the game at a time.
            let most = if drive.every.is_zero() { 60 } else { 1 };
            let steps = drive.until.map_or(most, |until| until.saturating_sub(drive.at).clamp(1, most));
            // Never more than a step behind: a machine that cannot keep up runs slow.
            drive.due = (drive.due + drive.every).max(now);
            let until = drive.until;
            match self.call("game.step", json!({"steps": steps})) {
                Ok(stepped) => {
                    let at = stepped["step"].as_u64().unwrap_or(0);
                    if let Some(drive) = &mut self.drive {
                        drive.at = at;
                    }
                    // A script that stopped holds the last step open: the end waits for it.
                    self.follow();
                    if self.running && until.is_some_and(|until| at >= until) {
                        return self.close(false);
                    }
                }
                // A step that fails is the end of a game nothing else can mend.
                Err(error) => {
                    self.follow();
                    self.output("stderr", &error, None);
                    return self.close(false);
                }
            }
        }
        if self.polled + POLL <= now {
            self.follow();
        }
    }

    /// Asks the engine where the game stands and what it said.
    fn follow(&mut self) {
        self.polled = Instant::now();
        if let Ok(state) = self.call("debug.state", json!({})) {
            self.stand(&state);
        }
        let Ok(log) = self.call("log.since", json!({"after": self.made})) else { return };
        let made = log["made"].as_u64().unwrap_or(0);
        if made < self.made {
            // The game was loaded again: its log starts over.
            self.made = 0;
            return;
        }
        self.made = made;
        for line in log["lines"].as_array().into_iter().flatten() {
            let category = if line["kind"] == "warning" { "console" } else { "stdout" };
            let place = line["file"].as_str().zip(line["line"].as_u64());
            self.output(category, line["text"].as_str().unwrap_or_default(), place);
        }
    }

    /// Tells the editor of a stop it has not heard of, or that the scripts run again.
    fn stand(&mut self, state: &Value) {
        let (paused, stops) = (state["state"] == "paused", state["stops"].as_u64().unwrap_or(0));
        if paused && stops != self.stops && std::mem::take(&mut self.held) && state["reason"] == "pause" {
            self.stops = stops;
            if let Ok(state) = self.call("debug.continue", json!({})) {
                self.stand(&state);
            }
            return;
        }
        if paused && stops != self.stops {
            let reason = match state["reason"].as_str() {
                Some("error") => "exception",
                Some(reason) => reason,
                None => "pause",
            };
            let mut body = json!({"reason": reason, "threadId": 1, "allThreadsStopped": true});
            if let Some(error) = state["error"].as_str() {
                body["description"] = json!("A script raised an error");
                body["text"] = json!(error);
            }
            self.event("stopped", body);
        } else if !paused && !self.running {
            self.event("continued", json!({"threadId": 1, "allThreadsContinued": true}));
        }
        self.stops = stops;
        self.running = !paused;
    }

    /// Ends the session: the engine started here is stopped, another is left running
    /// with the debugger detached. `quiet` when the editor asked, or is gone.
    fn close(&mut self, quiet: bool) {
        // netcoredbg lets the game go before the engine is stopped or left running.
        if let Some(relay) = self.relay.take() {
            relay.end();
        }
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
            self.engine = None;
        }
        if let Some(mut engine) = self.engine.take() {
            let _ = engine.call("debug.detach", &json!({}));
        }
        if !quiet {
            self.event("terminated", json!({}));
        }
        self.done |= quiet;
        self.configured = false;
        self.failed = false;
    }

    /// A message of netcoredbg's: on to the editor, numbered as this adapter numbers its
    /// own. Its `initialized` is not: the editor had this adapter's.
    fn relayed(&mut self, message: Value) {
        let Some(relay) = &mut self.relay else { return };
        relay.said(&message);
        if message["type"] == "event" && message["event"] == "initialized" {
            return;
        }
        self.send(message);
    }

    /// netcoredbg is gone while the session goes on: every request it left is answered
    /// with why, and the session ends. One the adapter ended itself is not heard of here.
    fn relay_ended(&mut self) {
        let Some(mut relay) = self.relay.take() else { return };
        let (why, asked) = relay.ended();
        for (seq, command) in asked {
            self.respond(&seq, &command, Err(why.clone()));
        }
        self.output("stderr", &why, None);
        self.close(false);
    }

    fn request(&mut self, message: &Value) {
        let command = message["command"].as_str().unwrap_or_default().to_owned();
        // For a game in C#, all but the session's own requests are netcoredbg's to answer.
        let own = ["initialize", "launch", "attach", "disconnect", "terminate"];
        if self.relay.is_some() && !own.contains(&command.as_str()) {
            if command == "configurationDone" {
                self.configured = true;
                if let (Some(relay), Some(drive)) = (&self.relay, &self.drive) {
                    if let Some(engine) = self.engine.take() {
                        relay.drive(engine, drive.every, drive.until, &self.heard);
                    }
                }
            }
            if self.relay.as_mut().is_some_and(|relay| relay.pass(message).is_err()) {
                self.relay_ended();
            }
            return;
        }
        let result = self.answer(&command, &message["arguments"]);
        self.respond(&message["seq"], &command, result);
        if let Some(state) = self.stood.take() {
            self.stand(&state);
        }
        match command.as_str() {
            // The editor sends its breakpoints when it hears this, then `configurationDone`.
            "launch" | "attach" if self.engine.is_some() => self.event("initialized", json!({})),
            "disconnect" | "terminate" => self.done = true,
            _ => {}
        }
    }

    /// Answers the editor's request `seq`.
    fn respond(&mut self, seq: &Value, command: &str, result: Result<Value, String>) {
        let mut response = json!({"type": "response", "request_seq": seq, "command": command});
        match result {
            Ok(body) => {
                response["success"] = json!(true);
                response["body"] = body;
            }
            Err(error) => {
                response["success"] = json!(false);
                response["message"] = json!(error);
                response["body"] = json!({"error": {"id": 1, "format": error, "showUser": true}});
            }
        }
        self.send(response);
    }

    fn answer(&mut self, command: &str, arguments: &Value) -> Result<Value, String> {
        let frame = arguments["frameId"].as_u64().unwrap_or(0);
        match command {
            "initialize" => Ok(json!({
                "supportsConfigurationDoneRequest": true,
                "supportsTerminateRequest": true,
                "exceptionBreakpointFilters": [{
                    "filter": "errors",
                    "label": "Script errors",
                    "description": "Stop where a script raises an error that no pcall of its own catches.",
                    "default": true,
                }],
            })),
            "launch" => self.launch(arguments),
            "attach" => {
                let port = arguments["port"].as_u64().and_then(|port| u16::try_from(port).ok());
                let (Some(port), Some(token)) = (port, arguments["token"].as_str()) else {
                    return Err("`attach` needs \"port\" and \"token\": the address `frost dev` prints as `listening on 127.0.0.1:PORT token TOKEN`.".into());
                };
                self.attach(port, token, arguments)?;
                if arguments["drive"] == true {
                    self.driven(arguments);
                }
                Ok(json!({}))
            }
            "setBreakpoints" => {
                let path = arguments["source"]["path"]
                    .as_str()
                    .ok_or("`setBreakpoints` needs the path of a file.")?;
                let file = self.file(path);
                let asked = arguments["breakpoints"].as_array().map(Vec::as_slice).unwrap_or_default();
                let lines: Vec<&Value> = asked.iter().map(|breakpoint| &breakpoint["line"]).collect();
                let set = self.call("debug.breakpoints", json!({"file": file, "lines": lines}))?;
                let source = self.source(&file);
                let set = set["breakpoints"].as_array().into_iter().flatten().map(|set| match set["line"].as_u64() {
                    Some(line) => json!({"verified": true, "line": line, "source": source}),
                    None => json!({
                        "verified": false,
                        "line": set["asked"],
                        "message": "No code is loaded from this line on: the file is not a script of the game, or nothing follows the line.",
                    }),
                });
                Ok(json!({"breakpoints": set.collect::<Vec<Value>>()}))
            }
            "setExceptionBreakpoints" => {
                let stop = arguments["filters"]
                    .as_array()
                    .is_some_and(|filters| filters.iter().any(|filter| filter == "errors"));
                self.call("debug.attach", json!({"errors": if stop { "stop" } else { "pass" }}))?;
                Ok(json!({}))
            }
            "configurationDone" => {
                self.configured = true;
                Ok(json!({}))
            }
            "threads" => Ok(json!({"threads": [{"id": 1, "name": "scripts"}]})),
            "stackTrace" => {
                let stack = self.call("debug.stack", json!({}))?;
                let frames: Vec<Value> = stack["frames"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|frame| {
                        json!({
                            "id": frame["frame"],
                            "name": frame["function"].as_str().unwrap_or("(the script)"),
                            "source": self.source(frame["file"].as_str().unwrap_or_default()),
                            "line": frame["line"],
                            "column": frame["column"].as_u64().unwrap_or(1),
                        })
                    })
                    .collect();
                Ok(json!({"totalFrames": frames.len(), "stackFrames": frames}))
            }
            "scopes" => Ok(json!({"scopes": [
                {"name": "Locals", "presentationHint": "locals", "variablesReference": SCOPES + frame * 2, "expensive": false},
                {"name": "Upvalues", "variablesReference": SCOPES + frame * 2 + 1, "expensive": false},
            ]})),
            "variables" => self.variables(arguments).map(|variables| json!({"variables": variables})),
            "continue" => self.go("debug.continue", json!({})).map(|()| json!({"allThreadsContinued": true})),
            "next" => self.go("debug.step", json!({"kind": "over"})).map(|()| json!({})),
            "stepIn" => self.go("debug.step", json!({"kind": "into"})).map(|()| json!({})),
            "stepOut" => self.go("debug.step", json!({"kind": "out"})).map(|()| json!({})),
            "pause" => self.call("debug.pause", json!({})).map(|_| json!({})),
            "evaluate" => {
                let text = arguments["expression"].as_str().unwrap_or_default();
                let value = self.call("debug.evaluate", json!({"text": text, "frame": frame}))?;
                Ok(json!({
                    "result": value["value"],
                    "type": kind(&value),
                    "variablesReference": value["ref"].as_u64().unwrap_or(0),
                }))
            }
            // An engine that was running before goes on running, with no debugger.
            "disconnect" | "terminate" => {
                self.close(true);
                Ok(json!({}))
            }
            other => Err(format!("this adapter has no `{other}` request.")),
        }
    }

    /// Lets the stopped script go on. What the step it finishes fails with is shown,
    /// and is not the request's failure: the script did go on.
    fn go(&mut self, method: &str, params: Value) -> Result<(), String> {
        if self.running {
            return Err("no script is stopped.".into());
        }
        self.running = true;
        // The time it was stopped is not time the game is behind: its next step is a step from now.
        if let Some(drive) = &mut self.drive {
            drive.due = Instant::now() + drive.every;
        }
        match self.call(method, params) {
            // It may have stopped again already: a step to the next line has.
            Ok(state) => self.stood = Some(state),
            Err(error) => {
                self.output("stderr", &error, None);
                // A step that fails is the end of a game nothing else can mend.
                self.failed = self.drive.is_some();
            }
        }
        Ok(())
    }

    fn variables(&mut self, arguments: &Value) -> Result<Vec<Value>, String> {
        let reference = arguments["variablesReference"].as_u64().unwrap_or(0);
        let shown = |entry: &Value| {
            json!({
                "name": entry["name"],
                "value": entry["value"],
                "type": kind(entry),
                "variablesReference": entry["ref"].as_u64().unwrap_or(0),
            })
        };
        if reference >= SCOPES {
            let scope = self.call("debug.scope", json!({"frame": (reference - SCOPES) / 2}))?;
            let which = if (reference - SCOPES).is_multiple_of(2) { "locals" } else { "upvalues" };
            return Ok(scope[which].as_array().into_iter().flatten().map(shown).collect());
        }
        let mut from = arguments["start"].as_u64().unwrap_or(0);
        let wanted =
            arguments["count"].as_u64().filter(|count| *count > 0).map_or(usize::MAX, |count| count as usize);
        let mut variables = Vec::new();
        for _ in 0..PAGES {
            let page = self.call("debug.expand", json!({"ref": reference, "from": from}))?;
            let entries = page["entries"].as_array().map(Vec::as_slice).unwrap_or_default();
            variables.extend(entries.iter().map(shown));
            from += entries.len() as u64;
            if page["more"] != true || variables.len() >= wanted {
                variables.truncate(wanted);
                return Ok(variables);
            }
        }
        variables.push(json!({"name": "...", "value": "the table has more entries than are shown", "variablesReference": 0}));
        Ok(variables)
    }

    /// Connects to an engine, attaches the debugger and learns where its files are.
    fn attach(&mut self, port: u16, token: &str, arguments: &Value) -> Result<(), String> {
        let mut engine = Engine::connect(port, token)?;
        let info = engine.call("game.info", &json!({}))?;
        let mut asked = json!({});
        if let Some(scripts) = arguments["scripts"].as_str() {
            asked["scripts"] = json!(scripts);
        }
        let state = engine.call("debug.attach", &asked)?;
        // Scripts that were loaded before now show no local names: the person is told why.
        if let Some(note) = state["note"].as_str() {
            self.output("console", note, None);
        }
        // What the game said before now is not this session's.
        let said = engine.call("log.since", &json!({"after": u32::MAX}))?;
        self.made = if self.child.is_some() { 0 } else { said["made"].as_u64().unwrap_or(0) };
        self.root = match arguments["root"].as_str() {
            Some(root) => PathBuf::from(root),
            None => {
                let project = PathBuf::from(info["project"].as_str().unwrap_or_default());
                let folder = project.parent().unwrap_or(Path::new("")).to_owned();
                std::path::absolute(&folder).unwrap_or(folder)
            }
        };
        // A game in C# is debugged by the person's own netcoredbg, attached to the engine.
        let scripts: Vec<&str> =
            info["scripts"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if scripts.iter().any(|script| script.ends_with(".cs")) {
            if let Some(luau) = scripts.iter().find(|script| !script.ends_with(".cs")) {
                return Err(format!("this game has scripts in Luau ({luau}) and in C#, and `frost dap` debugs a game in one of them: take the C# scripts out of the project to debug the Luau ones, or the Luau ones to debug the C#."));
            }
            let process = state["process"].as_u64().ok_or("the engine did not say its process")?;
            let (relay, capabilities) = csharp::Relay::start(process, &self.heard)?;
            self.relay = Some(relay);
            self.event("capabilities", json!({"capabilities": capabilities}));
        }
        // A script that is stopped already is a stop the editor has not heard of.
        let stops = state["stops"].as_u64().unwrap_or(0);
        self.stops = if state["state"] == "paused" { stops.wrapping_sub(1) } else { stops };
        self.running = true;
        self.engine = Some(engine);
        Ok(())
    }

    /// Makes the adapter the one that steps the game.
    fn driven(&mut self, arguments: &Value) {
        let rate = arguments["stepsPerSecond"].as_f64().unwrap_or(60.0);
        let every = if rate > 0.0 { Duration::from_secs_f64(1.0 / rate) } else { Duration::ZERO };
        self.drive = Some(Drive { every, due: Instant::now(), until: arguments["steps"].as_u64(), at: 0 });
    }

    fn launch(&mut self, arguments: &Value) -> Result<Value, String> {
        let game = arguments["game"]
            .as_str()
            .ok_or("`launch` needs \"game\": the path of the game's project file.")?;
        let game = std::path::absolute(game).map_err(|error| format!("{game} is not a path: {error}"))?;
        let window = arguments["window"] == true;
        let (mut child, port, token, printed) = engine::start(&game, window)?;
        // What the engine prints from here on is shown; its scripts' prints come by
        // `log.since` with their places, so of its errors only its own lines are.
        let errors = child.stderr.take();
        self.child = Some(child);
        let heard = self.heard.clone();
        thread::spawn(move || forward(printed, &heard, |_| true));
        if let Some(errors) = errors {
            let heard = self.heard.clone();
            thread::spawn(move || {
                forward(BufReader::new(errors), &heard, |line| {
                    line.starts_with("frost ") || line.starts_with("  ")
                })
            });
        }
        let mut asked = arguments.clone();
        asked["root"] = json!(game.parent().unwrap_or(Path::new("")));
        if let Err(error) = self.attach(port, &token, &asked) {
            self.close(true);
            self.done = false;
            return Err(error);
        }
        if window && self.relay.is_some() {
            // A window runs by itself; netcoredbg holds it where a breakpoint is.
        } else if window {
            // It has run since it opened: from the start again, with names for the
            // locals, and no further than its first line until the editor is ready.
            self.call("game.reset", json!({}))?;
            self.made = 0;
            self.held = arguments["stopOnEntry"] != true;
            self.call("debug.pause", json!({}))?;
        } else {
            self.driven(arguments);
            if arguments["stopOnEntry"] == true {
                self.call("debug.pause", json!({}))?;
            }
        }
        Ok(json!({}))
    }
}

/// Hands on the lines an engine started here prints, those that `wanted` says.
fn forward(from: impl Read, heard: &Sender<Heard>, wanted: impl Fn(&str) -> bool) {
    for line in BufReader::new(from).lines().map_while(Result::ok) {
        if wanted(&line) && heard.send(Heard::Line(line)).is_err() {
            return;
        }
    }
}

/// A value's type as the editor shows it. A number that is an entity's handle says
/// which here and not in the value: a count may equal a handle by chance.
fn kind(value: &Value) -> Value {
    let kind = value["type"].as_str().unwrap_or_default();
    match (value["entity"].as_str(), value["entity_name"].as_str()) {
        (Some(entity), Some(name)) => json!(format!("{kind}; as an entity, {entity} {name}")),
        (Some(entity), None) => json!(format!("{kind}; as an entity, {entity}")),
        (None, _) => value["type"].clone(),
    }
}
