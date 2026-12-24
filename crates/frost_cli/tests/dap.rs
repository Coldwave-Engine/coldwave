//! `frost dap` as a real process, driven by a scripted Debug Adapter Protocol client: an
//! editor's side of a session, request by request.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use serde_json::{json, Value};

/// How long the adapter has to say the next thing. Far longer than it takes: a test
/// that waits this long has failed.
const PATIENCE: Duration = Duration::from_secs(60);

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/debug/game.toml").canonicalize().unwrap()
}

/// An editor: it sends requests and reads what comes back.
struct Editor {
    adapter: Child,
    input: ChildStdin,
    heard: Receiver<Value>,
    sent: u64,
    /// The events that arrived while a response was waited for, in order.
    events: Vec<Value>,
}

impl Editor {
    fn start() -> Self {
        Self::start_with(None)
    }

    /// As [`Editor::start`], with the program that is netcoredbg to the adapter named.
    fn start_with(netcoredbg: Option<&Path>) -> Self {
        let mut adapter = Command::new(env!("CARGO_BIN_EXE_frost"));
        if let Some(netcoredbg) = netcoredbg {
            adapter.env("FROST_NETCOREDBG", netcoredbg);
        }
        let mut adapter = adapter
            .arg("dap")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let input = adapter.stdin.take().unwrap();
        let mut output = BufReader::new(adapter.stdout.take().unwrap());
        let (messages, heard) = mpsc::channel();
        std::thread::spawn(move || loop {
            let mut length = None;
            loop {
                let mut header = String::new();
                if output.read_line(&mut header).unwrap_or(0) == 0 {
                    return;
                }
                assert!(header.ends_with("\r\n"), "a header ends with CR LF: {header:?}");
                match header.trim_end().split_once(": ") {
                    Some(("Content-Length", value)) => length = value.parse::<usize>().ok(),
                    Some(other) => panic!("an unknown header: {other:?}"),
                    None => break,
                }
            }
            let mut body = vec![0; length.expect("a length before the body")];
            output.read_exact(&mut body).unwrap();
            if messages.send(serde_json::from_slice(&body).expect("a body of JSON")).is_err() {
                return;
            }
        });
        let mut editor = Self { adapter, input, heard, sent: 0, events: Vec::new() };
        let able = editor.request("initialize", json!({"adapterID": "frost", "linesStartAt1": true}));
        assert_eq!(able["supportsConfigurationDoneRequest"], true);
        assert_eq!(able["exceptionBreakpointFilters"][0]["filter"], "errors");
        editor
    }

    fn next(&mut self) -> Value {
        self.heard.recv_timeout(PATIENCE).expect("the adapter says something")
    }

    /// Sends a request and returns its response, whole.
    fn respond(&mut self, command: &str, arguments: Value) -> Value {
        self.sent += 1;
        let body = json!({"seq": self.sent, "type": "request", "command": command, "arguments": arguments});
        let body = body.to_string();
        write!(self.input, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        self.input.flush().unwrap();
        loop {
            let message = self.next();
            if message["type"] == "response" {
                assert_eq!(
                    (&message["request_seq"], &message["command"]),
                    (&json!(self.sent), &json!(command))
                );
                return message;
            }
            self.events.push(message);
        }
    }

    /// Sends a request that must succeed and returns its body.
    fn request(&mut self, command: &str, arguments: Value) -> Value {
        let response = self.respond(command, arguments);
        assert_eq!(response["success"], true, "{command}: {response}");
        response["body"].clone()
    }

    /// The body of the next event of this name; the events before it are dropped.
    fn event(&mut self, name: &str) -> Value {
        let started = std::time::Instant::now();
        loop {
            assert!(started.elapsed() < PATIENCE, "no `{name}` event came");
            let message = match self.events.is_empty() {
                true => self.next(),
                false => self.events.remove(0),
            };
            assert_eq!(message["type"], "event", "{message}");
            if message["event"] == name {
                return message["body"].clone();
            }
        }
    }

    /// The output events up to one whose text is `last`, as (category, text, file name, line).
    fn output_until(&mut self, last: &str) -> Vec<(String, String, Value, Value)> {
        let mut lines = Vec::new();
        loop {
            let body = self.event("output");
            let text = body["output"].as_str().unwrap().to_owned();
            lines.push((
                body["category"].as_str().unwrap().to_owned(),
                text.clone(),
                body["source"]["name"].clone(),
                body["line"].clone(),
            ));
            if text == last {
                return lines;
            }
        }
    }

    /// Where the stopped script stands: the innermost function's name, file path and line.
    fn top(&mut self) -> (String, String, u64) {
        let stack = self.request("stackTrace", json!({"threadId": 1}));
        let top = &stack["stackFrames"][0];
        (
            top["name"].as_str().unwrap().to_owned(),
            top["source"]["path"].as_str().unwrap().to_owned(),
            top["line"].as_u64().unwrap(),
        )
    }

    /// The variables under a reference, as (name, value).
    fn variables(&mut self, reference: &Value) -> Vec<(String, String)> {
        let listed = self.request("variables", json!({"variablesReference": reference}));
        let variables = listed["variables"].as_array().unwrap().iter();
        variables
            .map(|variable| {
                (
                    variable["name"].as_str().unwrap().to_owned(),
                    variable["value"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    }

    /// Ends the session and returns the adapter's exit code.
    fn disconnect(mut self) -> Option<i32> {
        self.request("disconnect", json!({}));
        self.adapter.wait().unwrap().code()
    }
}

fn pairs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect()
}

#[test]
fn an_editor_launches_a_game_with_no_window_and_debugs_it() {
    let game = fixture();
    let walk = frost_platform::slashed(&game.with_file_name("walk.luau"));
    let mut editor = Editor::start();
    editor.request("launch", json!({"game": game.to_str().unwrap(), "stepsPerSecond": 0}));
    editor.event("initialized");
    let set = editor.request(
        "setBreakpoints",
        json!({"source": {"path": walk}, "breakpoints": [{"line": 25}, {"line": 4}, {"line": 99}]}),
    );
    let set: Vec<(bool, u64)> = set["breakpoints"]
        .as_array()
        .unwrap()
        .iter()
        .map(|set| (set["verified"] == true, set["line"].as_u64().unwrap()))
        .collect();
    assert_eq!(set, [(true, 25), (true, 6), (false, 99)], "a line with no code moves to the next that has");
    editor.request("setBreakpoints", json!({"source": {"path": walk}, "breakpoints": [{"line": 26}]}));
    editor.request("setExceptionBreakpoints", json!({"filters": ["errors"]}));
    assert_eq!(editor.request("threads", json!({}))["threads"], json!([{"id": 1, "name": "scripts"}]));
    editor.request("configurationDone", json!({}));

    // The first step stops at the breakpoint, with the game's own files as the source.
    let stopped = editor.event("stopped");
    assert_eq!((&stopped["reason"], &stopped["threadId"]), (&json!("breakpoint"), &json!(1)));
    assert_eq!(editor.top(), ("step".to_owned(), walk.clone(), 26));
    let scopes = editor.request("scopes", json!({"frameId": 0}))["scopes"].clone();
    assert_eq!((&scopes[0]["name"], &scopes[1]["name"]), (&json!("Locals"), &json!("Upvalues")));
    let locals = editor.variables(&scopes[0]["variablesReference"]);
    assert_eq!(locals[0].0, "dt");
    assert_eq!(locals[1], ("walker".to_owned(), "1".to_owned()));
    let listed = editor.request("variables", json!({"variablesReference": scopes[0]["variablesReference"]}));
    assert_eq!(listed["variables"][1]["type"], "number; as an entity, e1.0 walker");

    // Into the call, where there is an upvalue, and a table of the script's to open.
    editor.request("stepIn", json!({"threadId": 1}));
    assert_eq!(editor.event("stopped")["reason"], "step");
    assert_eq!(editor.top(), ("advance".to_owned(), walk.clone(), 9));
    let scopes = editor.request("scopes", json!({"frameId": 0}))["scopes"].clone();
    assert_eq!(
        editor.variables(&scopes[1]["variablesReference"]),
        pairs(&[("tally", "table"), ("heading", "1")])
    );
    let seen =
        editor.request("evaluate", json!({"expression": "state.seen", "frameId": 0, "context": "watch"}));
    assert_eq!((&seen["result"], &seen["type"]), (&json!("table"), &json!("table")));
    let mut inside = editor.variables(&seen["variablesReference"]);
    inside.sort();
    assert_eq!(inside, pairs(&[("steps", "0"), ("turns", "0")]));
    let sum = editor.request("evaluate", json!({"expression": "heading + 41", "frameId": 0}));
    assert_eq!(sum["result"], "42");
    let wrong = editor.respond("evaluate", json!({"expression": "heading +", "frameId": 0}));
    assert_eq!(wrong["success"], false);
    assert!(wrong["message"].as_str().unwrap().starts_with("E0301"), "{wrong}");

    // Over a line, out to the caller, and on: the same breakpoint, a step of the game later.
    editor.request("next", json!({"threadId": 1}));
    assert_eq!(editor.event("stopped")["reason"], "step");
    assert_eq!(editor.top().2, 10);
    editor.request("stepOut", json!({"threadId": 1}));
    editor.event("stopped");
    assert_eq!(editor.top(), ("step".to_owned(), walk.clone(), 27));
    editor.request("continue", json!({"threadId": 1}));
    assert_eq!(editor.event("stopped")["reason"], "breakpoint");
    assert_eq!(editor.top().2, 26);
    let seen = editor.request("evaluate", json!({"expression": "state.seen.steps", "frameId": 0}));
    assert_eq!(seen["result"], "1", "one whole step of the game ran between the two stops");

    // With its breakpoints gone it runs, a pause stops it again, and a request that
    // needs a stopped script says so while none is.
    editor.request("setBreakpoints", json!({"source": {"path": walk}, "breakpoints": []}));
    editor.request("continue", json!({"threadId": 1}));
    let refused = editor.respond("stackTrace", json!({"threadId": 1}));
    assert_eq!(refused["success"], false);
    assert!(refused["message"].as_str().unwrap().starts_with("E0442"), "{refused}");
    editor.request("pause", json!({"threadId": 1}));
    assert_eq!(editor.event("stopped")["reason"], "pause");
    assert_eq!(editor.top().2, 25);
    assert_eq!(editor.respond("restart", json!({}))["success"], false);
    assert_eq!(editor.disconnect(), Some(0));
}

/// A game in a folder of its own: one script, which prints, counts, and at the fourth
/// step raises an error inside a function, part way along its line.
fn failing(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("game.toml"), "scene = \"scene.toml\"\nscripts = [\"count.luau\"]\n").unwrap();
    fs::write(folder.join("scene.toml"), "").unwrap();
    let script = "print(\"loaded\")\nlocal function check(n)\n    if n == 4 then\n        local why = error(\"four is too many\")\n    end\nend\nfunction step(dt)\n    state.n = (state.n or 0) + 1\n    print(\"step\", state.n)\n    check(state.n)\nend\n";
    fs::write(folder.join("count.luau"), script).unwrap();
    folder.join("game.toml").canonicalize().unwrap()
}

#[test]
fn prints_are_shown_with_their_place_and_an_error_stops_where_it_is_raised() {
    let game = failing("dap_error");
    let mut editor = Editor::start();
    editor.request("launch", json!({"game": game.to_str().unwrap(), "stepsPerSecond": 0}));
    editor.event("initialized");
    editor.request("setExceptionBreakpoints", json!({"filters": ["errors"]}));
    editor.request("configurationDone", json!({}));

    let stopped = editor.event("stopped");
    assert_eq!(stopped["reason"], "exception");
    assert!(stopped["text"].as_str().unwrap().contains("four is too many"), "{stopped}");
    assert_eq!(editor.top().0, "check");
    let stack = editor.request("stackTrace", json!({"threadId": 1}));
    let lines: Vec<&Value> =
        stack["stackFrames"].as_array().unwrap().iter().map(|frame| &frame["line"]).collect();
    assert_eq!(lines, [&json!(4), &json!(10)]);
    // Where on each line: the call that raised it, and the call that came there.
    let columns: Vec<&Value> =
        stack["stackFrames"].as_array().unwrap().iter().map(|frame| &frame["column"]).collect();
    assert_eq!(columns, [&json!(21), &json!(5)], "{stack}");
    let scopes = editor.request("scopes", json!({"frameId": 0}))["scopes"].clone();
    assert_eq!(editor.variables(&scopes[0]["variablesReference"]), pairs(&[("n", "4")]));

    // Going on, the step fails as it would have: the error is shown and the session ends.
    editor.request("continue", json!({"threadId": 1}));
    let output = editor.output_until("step\t4\n");
    let script = json!("count.luau");
    let expected = [("loaded\n", 1), ("step\t1\n", 9), ("step\t2\n", 9), ("step\t3\n", 9), ("step\t4\n", 9)]
        .map(|(text, line)| ("stdout".to_owned(), text.to_owned(), script.clone(), json!(line)));
    assert_eq!(output, expected);
    let (category, text, ..) = editor.output_until_category("stderr");
    assert!(category == "stderr" && text.contains("E0302") && text.contains("four is too many"), "{text}");
    editor.event("terminated");
    assert_eq!(editor.disconnect(), Some(0));

    // Told not to stop at errors, the same game ends the same way with no stop.
    let mut editor = Editor::start();
    editor.request("launch", json!({"game": game.to_str().unwrap(), "stepsPerSecond": 0}));
    editor.event("initialized");
    editor.request("setExceptionBreakpoints", json!({"filters": []}));
    editor.request("configurationDone", json!({}));
    let (_, text, ..) = editor.output_until_category("stderr");
    assert!(text.contains("four is too many"), "{text}");
    assert!(editor.events.iter().all(|event| event["event"] != "stopped"));
    editor.event("terminated");
    assert_eq!(editor.disconnect(), Some(0));

    // A game that does not load is the launch request's failure, in the engine's words.
    let mut editor = Editor::start();
    let missing = game.with_file_name("none.toml");
    let refused = editor.respond("launch", json!({"game": missing.to_str().unwrap()}));
    assert_eq!(refused["success"], false);
    assert!(refused["message"].as_str().unwrap().contains("E0"), "{refused}");
    assert_eq!(editor.respond("threads", json!({}))["success"], true);
    assert_eq!(editor.respond("pause", json!({}))["success"], false, "nothing is being debugged");
    assert_eq!(editor.disconnect(), Some(0));
}

impl Editor {
    /// The first output event of a category, as (category, text, file name, line).
    fn output_until_category(&mut self, category: &str) -> (String, String, Value, Value) {
        loop {
            let body = self.event("output");
            if body["category"] == category {
                let text = body["output"].as_str().unwrap().to_owned();
                return (category.to_owned(), text, body["source"]["name"].clone(), body["line"].clone());
            }
        }
    }
}

#[test]
fn a_launched_game_steps_sixty_times_a_second_unless_told_otherwise() {
    let game = failing("dap_pace");
    let mut editor = Editor::start();
    editor.request("launch", json!({"game": game.to_str().unwrap(), "steps": 3, "stopOnEntry": true}));
    editor.event("initialized");
    editor.request("configurationDone", json!({}));
    assert_eq!(editor.event("stopped")["reason"], "pause");
    assert_eq!(
        editor.top(),
        ("step".to_owned(), frost_platform::slashed(&game.with_file_name("count.luau")), 8)
    );
    // A person looks at the stop a while: the time stopped is not time the game is behind.
    std::thread::sleep(Duration::from_millis(100));
    let started = std::time::Instant::now();
    editor.request("continue", json!({"threadId": 1}));
    let output = editor.output_until("step\t3\n");
    assert_eq!(output.len(), 4, "{output:?}");
    editor.event("terminated");
    // Two more steps must not run at once. Transport patience guards a missing reply;
    // scheduling delays are not a failure of pacing.
    let took = started.elapsed();
    assert!(took >= Duration::from_millis(12), "{took:?}");
    assert_eq!(editor.disconnect(), Some(0));
}

/// Opens a window, so it runs only when asked: see `tests/dev.rs`.
#[test]
fn an_editor_launches_a_game_in_a_window_and_debugs_it() {
    if std::env::var_os("FROST_WINDOW_TESTS").is_none_or(|value| value != "1") {
        println!("SKIPPED an_editor_launches_a_game_in_a_window_and_debugs_it: it opens a window; set FROST_WINDOW_TESTS=1 to run it");
        return;
    }
    let game = fixture();
    let walk = frost_platform::slashed(&game.with_file_name("walk.luau"));
    let mut editor = Editor::start();
    editor.request("launch", json!({"game": game.to_str().unwrap(), "window": true}));
    editor.event("initialized");
    // The window's clock runs, and still the game waits for the breakpoints.
    std::thread::sleep(Duration::from_millis(300));
    editor.request("setBreakpoints", json!({"source": {"path": walk}, "breakpoints": [{"line": 28}]}));
    editor.request("configurationDone", json!({}));
    assert_eq!(editor.event("stopped")["reason"], "breakpoint", "the pause that held it is not shown");
    assert_eq!(editor.top(), ("step".to_owned(), walk.clone(), 28));
    let scopes = editor.request("scopes", json!({"frameId": 0}))["scopes"].clone();
    let locals = editor.variables(&scopes[0]["variablesReference"]);
    assert_eq!(locals[1].0, "walker", "loaded with the debugger attached, so locals have names");
    let seen = editor.request("evaluate", json!({"expression": "state.seen.steps", "frameId": 0}));
    assert_eq!(seen["result"], "0", "it stopped in the first step");
    // The window steps the game by itself: the next stop needs no request but `continue`.
    editor.request("continue", json!({"threadId": 1}));
    assert_eq!(editor.event("stopped")["reason"], "breakpoint");
    let seen = editor.request("evaluate", json!({"expression": "state.seen.steps", "frameId": 0}));
    assert_eq!(seen["result"], "1");
    assert_eq!(editor.disconnect(), Some(0));
}

/// One line to a protocol server and its reply's result.
fn ask(stream: &TcpStream, reader: &mut impl BufRead, method: &str, params: Value) -> Value {
    let mut stream = stream;
    writeln!(stream, "{}", json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})).unwrap();
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let reply: Value = serde_json::from_str(&line).unwrap();
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

#[test]
fn an_editor_attaches_to_an_engine_that_runs_already_and_leaves_it_running() {
    let game = fixture();
    let mut engine = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["serve", game.to_str().unwrap(), "--port", "0"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(engine.stdout.take().unwrap()).read_line(&mut line).unwrap();
    let words: Vec<&str> = line.split_whitespace().collect();
    let (port, token) = (words[2].rsplit(':').next().unwrap().parse::<u16>().unwrap(), words[4]);

    let refused = Editor::start().respond("attach", json!({"port": port, "token": "not the token"}));
    assert_eq!(refused["success"], false);
    assert!(refused["message"].as_str().unwrap().starts_with("E0424"), "{refused}");

    // Nothing steps a `frost serve`, so the adapter is asked to: six steps, and then the end.
    let mut editor = Editor::start();
    let how = json!({"port": port, "token": token, "drive": true, "stepsPerSecond": 0, "steps": 6});
    editor.request("attach", how);
    editor.event("initialized");
    let walk = frost_platform::slashed(&game.with_file_name("walk.luau"));
    let library = frost_platform::slashed(&game.with_file_name("tally.luau"));
    editor.request("setBreakpoints", json!({"source": {"path": library}, "breakpoints": [{"line": 13}]}));
    editor.request("configurationDone", json!({}));
    assert_eq!(editor.event("stopped")["reason"], "breakpoint");
    let (_, path, _) = editor.top();
    assert_eq!(path, library, "a stop in a library");
    let stack = editor.request("stackTrace", json!({"threadId": 1}));
    assert_eq!(stack["stackFrames"].as_array().unwrap().last().unwrap()["source"]["path"], json!(walk));
    editor.request("setBreakpoints", json!({"source": {"path": library}, "breakpoints": []}));
    editor.request("continue", json!({"threadId": 1}));
    editor.event("terminated");
    assert_eq!(editor.disconnect(), Some(0));

    // The engine is still there, six steps on, with no debugger.
    let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    ask(&stream, &mut reader, "auth", json!({"token": token}));
    let state = ask(&stream, &mut reader, "debug.state", json!({}));
    assert_eq!(
        (&state["attached"], &state["state"], &state["step"]),
        (&json!(false), &json!("running"), &json!(6))
    );
    drop((stream, reader));
    engine.kill().unwrap();
    engine.wait().unwrap();
}

#[test]
fn the_help_says_what_an_editor_is_told_and_arguments_are_refused() {
    let frost = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_frost")).args(args).stdin(Stdio::null()).output().unwrap()
    };
    let help = String::from_utf8(frost(&["dap", "--help"]).stdout).unwrap();
    for said in ["`launch` request", "`attach` request", "stopOnEntry", "stepsPerSecond", "token", "nvim-dap"]
    {
        assert!(help.contains(said), "{said}: {help}");
    }
    assert!(String::from_utf8(frost(&["help", "--all"]).stdout).unwrap().contains("  frost dap  "));
    let wrong = frost(&["dap", "game.toml"]);
    assert_eq!(wrong.status.code(), Some(2));
    assert!(String::from_utf8(wrong.stderr)
        .unwrap()
        .starts_with("frost dap: E0501: `frost dap` takes no arguments"));
}

#[test]
fn an_editor_joins_a_game_another_program_runs_on_standard_streams() {
    // The other program, a studio: it started the engine, talks to it on its streams,
    // and is the only one that steps the game.
    let game = fixture();
    let mut engine = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["serve", game.to_str().unwrap(), "--port", "0", "--stdio"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = engine.stdin.take().unwrap();
    let mut output = BufReader::new(engine.stdout.take().unwrap());
    let mut line = String::new();
    BufReader::new(engine.stderr.take().unwrap()).read_line(&mut line).unwrap();
    let words: Vec<&str> = line.split_whitespace().collect();
    let (port, token) = (words[2].rsplit(':').next().unwrap().parse::<u16>().unwrap(), words[4]);
    let mut studio = |method: &str, params: Value| -> Value {
        writeln!(input, "{}", json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}))
            .unwrap();
        let mut reply = String::new();
        output.read_line(&mut reply).unwrap();
        serde_json::from_str(&reply).unwrap()
    };
    assert_eq!(studio("game.info", json!({}))["result"]["stopped"], Value::Null);

    // The editor's adapter joins by the port and steps nothing.
    let walk = frost_platform::slashed(&game.with_file_name("walk.luau"));
    let mut editor = Editor::start();
    editor.request("attach", json!({"port": port, "token": token}));
    editor.event("initialized");
    editor.request("setBreakpoints", json!({"source": {"path": walk}, "breakpoints": [{"line": 26}]}));
    editor.request("configurationDone", json!({}));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(studio("game.info", json!({}))["result"]["step"], 0, "the adapter does not step the game");

    // The studio steps into the breakpoint: its request returns, with the step part way.
    assert_eq!(studio("game.step", json!({"steps": 3}))["result"]["step"], 1);
    assert_eq!(editor.event("stopped")["reason"], "breakpoint");
    assert_eq!(editor.top(), ("step".to_owned(), walk.clone(), 26));
    let scopes = editor.request("scopes", json!({"frameId": 0}))["scopes"].clone();
    assert_eq!(editor.variables(&scopes[0]["variablesReference"])[1].0, "walker", "joined at step 0: named");

    // What the studio is answered meanwhile: where it stopped, a fast refusal to step,
    // and everything that reads. New code waits, and says so.
    let info = studio("game.info", json!({}));
    assert_eq!(info["result"]["stopped"], json!({"file": "walk.luau", "line": 26, "reason": "breakpoint"}));
    let refused = studio("game.step", json!({}));
    assert_eq!(refused["error"]["data"]["code"], "E0441", "{refused}");
    assert_eq!(
        studio("game.info", json!({}))["result"]["stopped"],
        info["result"]["stopped"],
        "the refusal returns without resuming the stopped step"
    );
    let walker = studio("world.get", json!({"entity": "walker", "component": "Transform"}));
    assert_eq!(walker["result"]["components"]["Transform"]["x"], 130.0);
    let source = fs::read_to_string(game.with_file_name("walk.luau")).unwrap();
    let reloaded = studio("script.reload", json!({"name": "walk.luau", "source": source}));
    assert_eq!(reloaded["result"]["queued"], true);
    assert_eq!(studio("debug.state", json!({}))["result"]["pending_reload"], json!(["walk.luau"]));

    // The editor lets it go on: the stopped step finishes, and the studio's next step runs.
    editor.request("setBreakpoints", json!({"source": {"path": walk}, "breakpoints": []}));
    editor.request("continue", json!({"threadId": 1}));
    let info = studio("game.info", json!({}));
    assert_eq!((&info["result"]["stopped"], &info["result"]["step"]), (&Value::Null, &json!(1)));
    assert_eq!(studio("debug.state", json!({}))["result"]["pending_reload"], json!([]));
    assert_eq!(studio("game.step", json!({"steps": 2}))["result"]["step"], 3);

    // The editor leaves; the game is the studio's as before, and ends with its input.
    assert_eq!(editor.disconnect(), Some(0));
    assert_eq!(studio("debug.state", json!({}))["result"]["attached"], false);
    assert_eq!(studio("game.step", json!({}))["result"]["step"], 4);
    drop(input);
    assert_eq!(engine.wait().unwrap().code(), Some(0));
}

/// Whether this machine has netcoredbg, which `frost dap` starts for a game in C#.
#[cfg(feature = "dotnet")]
fn netcoredbg() -> bool {
    std::env::var_os("FROST_NETCOREDBG").is_some()
        || std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .any(|folder| folder.join(format!("netcoredbg{}", std::env::consts::EXE_SUFFIX)).is_file())
}

#[cfg(feature = "dotnet")]
#[test]
fn an_editor_debugs_a_game_in_csharp_through_the_persons_own_netcoredbg() {
    if !netcoredbg() {
        eprintln!("skipped: no netcoredbg on the path");
        return;
    }
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_dap_csharp");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("game.toml"), "scene = \"s.toml\"\nscripts = [\"count.cs\"]\n").unwrap();
    fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
    let script = "using Coldwave;\n\n[State]\npublic struct Kept\n{\n    public int Steps;\n}\n\npublic static class Counter\n{\n    public static void Step(float dt, ref Kept kept)\n    {\n        int before = kept.Steps;\n        kept.Steps = before + 1;\n    }\n}\n";
    fs::write(folder.join("count.cs"), script).unwrap();
    let script = folder.join("count.cs").canonicalize().unwrap();
    let mut editor = Editor::start();
    editor.request("launch", json!({"game": folder.join("game.toml"), "stepsPerSecond": 0, "steps": 100000}));
    editor.event("initialized");
    let set =
        editor.request("setBreakpoints", json!({"source": {"path": script}, "breakpoints": [{"line": 14}]}));
    assert_eq!(set["breakpoints"][0]["line"], 14, "{set}");
    editor.request("configurationDone", json!({}));
    let stopped = editor.event("stopped");
    assert_eq!(stopped["reason"], "breakpoint", "{stopped}");
    let thread = stopped["threadId"].clone();
    let stack = editor.request("stackTrace", json!({"threadId": thread}));
    let top = &stack["stackFrames"][0];
    assert!(top["name"].as_str().unwrap().contains("Counter.Step"), "{top}");
    assert_eq!((top["source"]["path"].as_str(), top["line"].as_u64()), (script.to_str(), Some(14)), "{top}");
    // The locals of the step: `before` is the struct's count, read on the line above, and
    // the struct taken by `ref` opens to the same count. The game stepped on while the
    // breakpoint was bound, so the count is whatever step it is.
    let scopes = editor.request("scopes", json!({"frameId": top["id"]}));
    let locals = editor.variables(&scopes["scopes"][0]["variablesReference"]);
    let names: Vec<&str> = locals.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["dt", "kept", "before"], "{locals:?}");
    let before = locals[2].1.clone();
    assert!(before.parse::<u64>().is_ok(), "{locals:?}");
    let listed =
        editor.request("variables", json!({"variablesReference": scopes["scopes"][0]["variablesReference"]}));
    let kept = &listed["variables"][1]["variablesReference"];
    assert_eq!(editor.variables(kept), pairs(&[("Steps", &before)]));
    // And an expression of C# is worked out where the script stands: what `print v.T`
    // asks netcoredbg's own command line, which waits for ever there, is answered here.
    let worked = editor.request(
        "evaluate",
        json!({"expression": "kept.Steps + 1", "frameId": top["id"], "context": "repl"}),
    );
    assert_eq!(
        worked["result"].as_str().and_then(|said| said.parse::<u64>().ok()),
        before.parse::<u64>().ok().map(|before| before + 1),
        "{worked}"
    );
    editor.request("continue", json!({"threadId": thread}));
    assert_eq!(editor.disconnect(), Some(0));
}

/// A netcoredbg that ends as it attaches leaves a request unanswered, and an editor
/// waiting for it: the adapter answers for it, with why, and ends the session. The
/// netcoredbg here is a script that answers as the real one does and ends where 3.2.0
/// ends on macOS: at `configurationDone`, with no word.
#[cfg(all(feature = "dotnet", unix))]
#[test]
fn a_netcoredbg_that_ends_as_it_attaches_is_answered_for_at_once() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_dap_csharp_ended");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("game.toml"), "scene = \"s.toml\"\nscripts = [\"count.cs\"]\n").unwrap();
    fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
    let script = "using Coldwave;\n\npublic static class Counter\n{\n    public static void Step(float dt)\n    {\n    }\n}\n";
    fs::write(folder.join("count.cs"), script).unwrap();
    // Each message is a `Content-Length` line, a blank one and that many bytes.
    let fake = r#"#!/bin/sh
say() { printf 'Content-Length: %s\r\n\r\n%s' "${#1}" "$1"; }
answer() { say "{\"type\":\"response\",\"request_seq\":$1,\"command\":\"$2\",\"success\":true,\"body\":{}}"; }
while read -r header; do
    read -r blank
    body=$(dd bs=1 count="$(printf %s "$header" | tr -dc 0-9)" 2>/dev/null)
    seq=$(printf %s "$body" | sed 's/.*"seq":\([0-9]*\).*/\1/')
    case $body in
        *'"command":"initialize"'*) answer "$seq" initialize ;;
        *'"command":"attach"'*) answer "$seq" attach ;;
        *'"command":"setBreakpoints"'*) answer "$seq" setBreakpoints ;;
        *'"command":"configurationDone"'*) exit 3 ;;
    esac
done
"#;
    let netcoredbg = folder.join("netcoredbg");
    fs::write(&netcoredbg, fake).unwrap();
    fs::set_permissions(&netcoredbg, fs::Permissions::from_mode(0o755)).unwrap();
    let started = std::time::Instant::now();
    let mut editor = Editor::start_with(Some(&netcoredbg));
    editor.request("launch", json!({"game": folder.join("game.toml"), "stepsPerSecond": 0}));
    editor.event("initialized");
    editor.request("setBreakpoints", json!({"source": {"path": folder.join("count.cs")}, "breakpoints": []}));
    let refused = editor.respond("configurationDone", json!({}));
    assert_eq!(refused["success"], false, "{refused}");
    let why = refused["message"].as_str().unwrap();
    assert!(
        why.starts_with("netcoredbg ended by itself (exit status: 3) before it answered `configurationDone`, which is when it attaches to the game"),
        "{why}"
    );
    editor.event("terminated");
    assert!(started.elapsed() < PATIENCE / 2, "the editor waited {:?}", started.elapsed());
    assert_eq!(editor.disconnect(), Some(0));
}
