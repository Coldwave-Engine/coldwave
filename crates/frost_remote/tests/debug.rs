//! The script debugger over the protocol: sessions driven the way a client drives them,
//! by commands and by asking `debug.state`.
#![cfg(feature = "debug")]

mod common;

use std::path::Path;
use std::time::SystemTime;

use common::{no_adapter, send};
use frost_remote::{Changed, Dialect, Play, Server, Session, Trust};
use serde_json::{json, Value};

fn fixture(name: &str) -> Server {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name).join("game.toml");
    Server::new(Session::load(&path).unwrap(), Dialect::Protocol, Trust::Trusted)
}

/// A game of one entity, `probe`, and the scripts given, held in memory.
fn game(scripts: &[(&str, &str)]) -> Server {
    game_for(scripts, Trust::Trusted)
}

/// The same, served to a client that was granted `trust`.
fn game_for(scripts: &[(&str, &str)], trust: Trust) -> Server {
    let names: Vec<String> = scripts.iter().map(|(name, _)| format!("\"{name}\"")).collect();
    let project = format!(
        "scene = \"s.toml\"\nscripts = [{}]\n[components]\nProbe = {{ n = 0.0, m = 0.0 }}\n",
        names.join(", ")
    );
    let mut files =
        vec![("g.toml".to_owned(), project), ("s.toml".to_owned(), "[probe]\nProbe = {}\n".to_owned())];
    files.extend(scripts.iter().map(|(name, source)| ((*name).to_owned(), (*source).to_owned())));
    let session = Session::from_files(Path::new("g.toml"), files).unwrap();
    Server::new(session, Dialect::Protocol, trust)
}

/// Calls a command and returns its result, failing the test on an error reply.
fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply.get("error").is_none(), "{method} failed: {reply}");
    reply["result"].clone()
}

/// Calls a command that must be refused, and returns the stable code and the message.
fn refused(server: &mut Server, method: &str, params: Value) -> (String, String) {
    let request = json!({"jsonrpc": "2.0", "id": 8, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply.get("result").is_none(), "{method} was not refused: {reply}");
    let error = &reply["error"];
    (error["data"]["code"].as_str().unwrap().to_owned(), error["message"].as_str().unwrap().to_owned())
}

/// Sets one file's breakpoints and returns the lines they are on.
fn breakpoints(server: &mut Server, file: &str, lines: &[u32]) -> Vec<Value> {
    let set = call(server, "debug.breakpoints", json!({"file": file, "lines": lines}));
    set["breakpoints"].as_array().unwrap().iter().map(|point| point["line"].clone()).collect()
}

/// Where the game is: `(state, reason, file, line)`.
fn at(state: &Value) -> (&str, &str, &str, u64) {
    (
        state["state"].as_str().unwrap(),
        state["reason"].as_str().unwrap_or(""),
        state["file"].as_str().unwrap_or(""),
        state["line"].as_u64().unwrap_or(0),
    )
}

fn here(server: &mut Server) -> (String, String, String, u64) {
    let state = call(server, "debug.state", json!({}));
    let (state, reason, file, line) = at(&state);
    (state.to_owned(), reason.to_owned(), file.to_owned(), line)
}

fn paused(reason: &str, file: &str, line: u64) -> (String, String, String, u64) {
    ("paused".to_owned(), reason.to_owned(), file.to_owned(), line)
}

fn running() -> (String, String, String, u64) {
    ("running".to_owned(), String::new(), String::new(), 0)
}

/// The names and values of a list of variables.
fn shown(variables: &Value) -> Vec<(String, String)> {
    let pair = |variable: &Value| {
        (variable["name"].as_str().unwrap().to_owned(), variable["value"].as_str().unwrap().to_owned())
    };
    variables.as_array().unwrap().iter().map(pair).collect()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect()
}

#[test]
fn a_whole_session_stops_reads_steps_evaluates_and_ends_on_the_undebugged_checksum() {
    // The run nobody debugs: thirty steps.
    let mut plain = fixture("debug");
    let mut sums = Vec::new();
    for _ in 0..30 {
        sums.push(call(&mut plain, "game.step", json!({}))["checksum"].clone());
    }

    let mut server = fixture("debug");
    assert_eq!(call(&mut server, "debug.state", json!({}))["attached"], false);
    // Attached or not, it names the process the scripts run in: this one, in a test.
    assert_eq!(call(&mut server, "debug.state", json!({}))["process"], std::process::id());
    let attached = call(&mut server, "debug.attach", json!({}));
    assert_eq!((attached["attached"].as_bool(), at(&attached).0), (Some(true), "running"));
    // Line 5 is a comment above a statement, line 26 a statement, and the file ends at 30.
    assert_eq!(breakpoints(&mut server, "walk.luau", &[5, 26, 400]), [json!(6), json!(26), Value::Null]);
    assert_eq!(breakpoints(&mut server, "walk.luau", &[26]), [json!(26)]);

    // Thirty steps are asked for; the first stops at the breakpoint and the rest wait.
    let stepped = call(&mut server, "game.step", json!({"steps": 30}));
    assert_eq!(stepped["step"], 1);
    let state = call(&mut server, "debug.state", json!({}));
    assert_eq!(at(&state), ("paused", "breakpoint", "walk.luau", 26));
    assert_eq!(
        (&state["last_entity"], &state["error"]),
        (&Value::Null, &Value::Null),
        "nothing read or written yet"
    );
    let stack = call(&mut server, "debug.stack", json!({}));
    assert_eq!(
        stack["frames"],
        json!([{"frame": 0, "file": "walk.luau", "line": 26, "column": 5, "function": "step"}]),
        "the engine's own functions are not listed"
    );
    let scope = call(&mut server, "debug.scope", json!({}));
    let locals = shown(&scope["locals"]);
    assert_eq!(locals[0].0, "dt");
    assert_eq!(locals[1].0, "walker", "line 25 has run and line 26 has not: {locals:?}");
    assert_eq!(locals.len(), 2);

    // Over the call on line 26, and over the one on 27.
    let over = call(&mut server, "debug.step", json!({"kind": "over"}));
    assert_eq!(at(&over), ("paused", "step", "walk.luau", 27));
    let over = call(&mut server, "debug.step", json!({"kind": "over"}));
    assert_eq!(at(&over), ("paused", "step", "walk.luau", 28));
    assert_eq!(
        (&over["last_entity"], &over["last_entity_name"]),
        (&json!("e1.0"), &json!("walker")),
        "the entity it last touched"
    );
    let scope = call(&mut server, "debug.scope", json!({"frame": 0}));
    let locals = shown(&scope["locals"]);
    assert_eq!(locals[2..], pairs(&[("x", "136"), ("far", "56")]), "what lines 26 and 27 gave");

    let before = call(&mut server, "game.info", json!({}))["checksum"].clone();
    // Evaluated where it stands: a local, an upvalue of another function is not in
    // reach, the script's state is, and a table comes back by reference.
    let sum = call(&mut server, "debug.evaluate", json!({"text": "x + far"}));
    assert_eq!((&sum["type"], &sum["value"], &sum["ref"]), (&json!("number"), &json!("192"), &Value::Null));
    let seen = call(&mut server, "debug.evaluate", json!({"text": "state.seen", "frame": 0}));
    assert_eq!(seen["type"], "table");
    let opened = call(&mut server, "debug.expand", json!({"ref": seen["ref"]}));
    let mut entries = shown(&opened["entries"]);
    entries.sort();
    assert_eq!(entries, pairs(&[("far", "56"), ("steps", "0"), ("turns", "0")]));
    assert_eq!(opened["more"], false);
    assert_eq!(call(&mut server, "game.info", json!({}))["checksum"], before, "reading changed nothing");

    // On: the step finishes, the breakpoint it stood on is passed, and the next step
    // stops there again.
    let on = call(&mut server, "debug.continue", json!({}));
    assert_eq!((at(&on).0, on["step"].as_u64()), ("running", Some(1)));
    let stepped = call(&mut server, "game.step", json!({"steps": 29}));
    assert_eq!(
        (stepped["step"].as_u64(), here(&mut server)),
        (Some(2), paused("breakpoint", "walk.luau", 26))
    );
    assert_eq!(breakpoints(&mut server, "walk.luau", &[]), [] as [Value; 0]);
    assert_eq!(at(&call(&mut server, "debug.continue", json!({}))).0, "running");
    let end = call(&mut server, "game.step", json!({"steps": 28}));
    assert_eq!(
        (end["step"].as_u64(), &end["checksum"]),
        (Some(30), &sums[29]),
        "the undebugged run's checksum"
    );
}

/// Two functions, one called through `pcall` and once more plainly.
const CALLS: &str = "local function inner(n)
    local doubled = n * 2
    return doubled
end
function step(dt)
    local ok, got = pcall(inner, 4)
    local again = inner(got)
    set(find(\"probe\"), \"Probe\", \"n\", again)
end
";

#[test]
fn steps_go_by_the_depth_of_the_stack_and_a_stop_inside_pcall_goes_on_inside_it() {
    let mut plain = game(&[("a.luau", CALLS)]);
    let sum = call(&mut plain, "game.step", json!({}))["checksum"].clone();

    let mut server = game(&[("a.luau", CALLS)]);
    call(&mut server, "debug.attach", json!({}));
    assert_eq!(breakpoints(&mut server, "a.luau", &[2]), [json!(2)]);
    call(&mut server, "game.step", json!({}));
    // Stopped inside the function `pcall` called: `pcall` itself is not a frame.
    assert_eq!(here(&mut server), paused("breakpoint", "a.luau", 2));
    let stack = call(&mut server, "debug.stack", json!({}));
    let frames: Vec<(u64, &str)> = stack["frames"]
        .as_array()
        .unwrap()
        .iter()
        .map(|frame| (frame["line"].as_u64().unwrap(), frame["function"].as_str().unwrap()))
        .collect();
    assert_eq!(frames, [(2, "inner"), (6, "step")]);
    assert_eq!(shown(&call(&mut server, "debug.scope", json!({"frame": 0}))["locals"]), pairs(&[("n", "4")]));
    assert_eq!(shown(&call(&mut server, "debug.scope", json!({"frame": 1}))["locals"])[0].0, "dt");
    // Over stays in the function; out leaves it through `pcall`, to the caller's next
    // line, since nothing of line 6 is left to run.
    assert_eq!(
        at(&call(&mut server, "debug.step", json!({"kind": "over"}))),
        ("paused", "step", "a.luau", 3)
    );
    assert_eq!(at(&call(&mut server, "debug.step", json!({"kind": "out"}))), ("paused", "step", "a.luau", 7));
    let locals = shown(&call(&mut server, "debug.scope", json!({}))["locals"]);
    assert_eq!(locals[1..], pairs(&[("ok", "true"), ("got", "8")]), "what pcall returned");
    // Over a call that has a breakpoint in it stops at the breakpoint; into from the
    // line before it would have gone the same way.
    assert_eq!(
        at(&call(&mut server, "debug.step", json!({"kind": "over"}))),
        ("paused", "breakpoint", "a.luau", 2)
    );
    assert_eq!(at(&call(&mut server, "debug.step", json!({"kind": "out"}))), ("paused", "step", "a.luau", 8));
    // A step past the end of `step` finishes the game's step; the next one stops at
    // its first line.
    assert_eq!(
        at(&call(&mut server, "debug.step", json!({"kind": "over"}))),
        ("paused", "step", "a.luau", 9)
    );
    let over = call(&mut server, "debug.step", json!({"kind": "over"}));
    assert_eq!((at(&over).0, over["step"].as_u64()), ("running", Some(1)));
    assert_eq!(
        call(&mut server, "game.info", json!({}))["checksum"],
        sum,
        "one step, the same as undebugged"
    );
    breakpoints(&mut server, "a.luau", &[]);
    call(&mut server, "game.step", json!({}));
    assert_eq!(here(&mut server), paused("step", "a.luau", 6));
    assert_eq!(
        at(&call(&mut server, "debug.step", json!({"kind": "into"}))),
        ("paused", "step", "a.luau", 2)
    );
    assert_eq!(at(&call(&mut server, "debug.continue", json!({}))).0, "running");
}

/// A script that fails two functions deep, on its third step.
const FAILS: &str = "local function deep(count)
    local label = \"step \" .. count
    local missing = nil
    return missing.field
end
function step(dt)
    state.count = (state.count or 0) + 1
    set(find(\"probe\"), \"Probe\", \"n\", state.count)
    if state.count == 3 then
        deep(state.count)
    end
end
";

#[test]
fn an_error_stops_the_script_where_it_is_raised_with_its_stack_and_locals() {
    // Without a debugger the third step fails.
    let mut plain = game(&[("a.luau", FAILS)]);
    call(&mut plain, "game.step", json!({"steps": 2}));
    let (code, message) = refused(&mut plain, "game.step", json!({}));

    let mut server = game(&[("a.luau", FAILS)]);
    call(&mut server, "debug.attach", json!({}));
    // With one, the same step stops instead of failing, before the stack is unwound.
    let stepped = call(&mut server, "game.step", json!({"steps": 5}));
    assert_eq!(stepped["step"], 3);
    let state = call(&mut server, "debug.state", json!({}));
    assert_eq!(at(&state), ("paused", "error", "a.luau", 4));
    assert_eq!(state["error"], json!(message), "the error the step is about to fail with");
    assert_eq!((&state["last_entity"], &state["last_entity_name"]), (&json!("e0.0"), &json!("probe")));
    let stack = call(&mut server, "debug.stack", json!({}));
    assert_eq!(
        stack["frames"],
        json!([
            // Where it failed on its line (the nil indexed), and the call's line's first code.
            {"frame": 0, "file": "a.luau", "line": 4, "column": 12, "function": "deep"},
            {"frame": 1, "file": "a.luau", "line": 10, "column": 9, "function": "step"},
        ])
    );
    let locals = shown(&call(&mut server, "debug.scope", json!({}))["locals"]);
    assert_eq!(locals, pairs(&[("count", "3"), ("label", "\"step 3\""), ("missing", "nil")]));
    let count = call(&mut server, "debug.evaluate", json!({"text": "state.count * 2", "frame": 1}));
    assert_eq!(count["value"], "6");
    // Going on, the step fails as it would have.
    assert_eq!(refused(&mut server, "debug.continue", json!({})), (code, message));
    assert_eq!(here(&mut server), running());
    assert_eq!(call(&mut server, "game.info", json!({}))["step"], 3);
}

#[test]
fn while_a_script_is_stopped_the_game_does_not_advance_and_reads_are_answered() {
    let mut server = fixture("debug");
    call(&mut server, "debug.attach", json!({}));
    breakpoints(&mut server, "walk.luau", &[16]);
    let stepped = call(&mut server, "game.step", json!({"steps": 3}));
    assert_eq!(here(&mut server), paused("breakpoint", "walk.luau", 16));

    // Everything that would run a step between the halves of this one is refused.
    for (method, params) in [
        ("game.step", json!({})),
        ("game.seek", json!({"step": 9})),
        ("scene.load", json!({"name": "scene.toml"})),
        // A game inside a step is not a moment to keep, to go back from, or to try from.
        ("game.snapshot", json!({})),
        ("game.restore", json!({"id": 1})),
        ("game.try", json!({"inputs": [{"steps": 1}]})),
    ] {
        let (code, message) = refused(&mut server, method, params);
        assert_eq!(code, "E0441", "{method}: {message}");
        assert!(message.contains("walk.luau line 16"), "{message}");
    }
    // A clock runs no step.
    let session = server.session();
    let mut play = Play::new(session).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(60));
    assert_eq!(play.simulate(session, std::time::Instant::now()), None);
    assert!(session.stopped());

    // The game stands where it stood: the same step and the same checksum.
    let status = call(&mut server, "game.info", json!({}));
    assert_eq!((&status["step"], &status["checksum"]), (&stepped["step"], &stepped["checksum"]));
    // And it can be read: the world, as the script has left it so far, and the frame.
    let entities = call(&mut server, "world.entities", json!({}));
    assert_eq!(entities["entities"].as_array().unwrap().len(), 2);
    let walker = call(&mut server, "world.get", json!({"entity": "walker", "component": "Transform"}));
    assert_eq!(walker["components"]["Transform"]["x"], 130.0, "line 16 writes it and has not run");
    assert_eq!(call(&mut server, "script.state", json!({}))["states"]["walk.luau"]["seen"]["steps"], 0);
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}});
    let frame = send(&mut server, &request.to_string());
    let test = "while_a_script_is_stopped_the_game_does_not_advance_and_reads_are_answered";
    if frame.get("error").is_none() || !no_adapter(test, &frame["error"]["data"]["code"]) {
        assert_eq!(frame["result"]["width"], 160, "{frame}");
    }
    assert_eq!(here(&mut server), paused("breakpoint", "walk.luau", 16), "none of that moved it");

    // Once the step is over, what was refused is carried out.
    assert_eq!(at(&call(&mut server, "debug.continue", json!({}))).0, "running");
    let walker = call(&mut server, "world.get", json!({"entity": "walker", "component": "Transform"}));
    assert_eq!(walker["components"]["Transform"]["x"], 136.0);
    assert_eq!(call(&mut server, "game.step", json!({}))["step"], 2);
}

#[test]
fn a_reload_that_arrives_while_a_script_is_stopped_waits_for_the_step_to_end() {
    let first = "function step(dt)\n    local n = 1\n    set(find(\"probe\"), \"Probe\", \"n\", n)\nend\n";
    let second = "function step(dt)\n    local n = 2\n    set(find(\"probe\"), \"Probe\", \"n\", n)\nend\n";
    let other = "function step(dt)\n    set(find(\"probe\"), \"Probe\", \"m\", 1)\nend\n";
    let n = |server: &mut Server, field: &str| {
        call(server, "world.get", json!({"entity": "probe", "component": "Probe"}))["components"]["Probe"]
            [field]
            .clone()
    };
    let mut server = game(&[("a.luau", first), ("b.luau", other)]);
    call(&mut server, "debug.attach", json!({}));
    assert_eq!(breakpoints(&mut server, "a.luau", &[3]), [json!(3)]);
    call(&mut server, "game.step", json!({}));
    assert_eq!(here(&mut server), paused("breakpoint", "a.luau", 3));

    // New code by command, and a file saved (twice: the last save is the one that counts).
    let asked = call(&mut server, "script.reload", json!({"name": "a.luau", "source": second}));
    assert_eq!(asked["queued"], true);
    let session = server.session();
    let saved = session.path_of("b.luau");
    for m in [8, 9] {
        session.put_file("b.luau", other.replace("\"m\", 1", &format!("\"m\", {m}")));
        assert_eq!(session.file_changed(&saved, SystemTime::now()), Ok(Changed::Waiting("b.luau".into())));
    }
    let state = call(&mut server, "debug.state", json!({}));
    assert_eq!(state["pending_reload"], json!(["a.luau", "b.luau"]));
    assert_eq!(call(&mut server, "script.reloads", json!({}))["reloads"], json!([]), "none is made yet");

    // The stopped step runs to its end on the code it started with, both scripts of it.
    let on = call(&mut server, "debug.continue", json!({}));
    assert_eq!((at(&on).0, &on["pending_reload"]), ("running", &json!([])));
    assert_eq!((n(&mut server, "n"), n(&mut server, "m")), (json!(1.0), json!(1.0)));
    let made = call(&mut server, "script.reloads", json!({}))["reloads"].clone();
    let made: Vec<(&str, &str, bool)> = made
        .as_array()
        .unwrap()
        .iter()
        .map(|reload| {
            (reload["script"].as_str().unwrap(), reload["source"].as_str().unwrap(), reload["ok"] == true)
        })
        .collect();
    assert_eq!(made, [("a.luau", "command", true), ("b.luau", "file", true)]);
    // The next step runs the new code, and stops at the breakpoint set again in it.
    call(&mut server, "game.step", json!({}));
    assert_eq!(here(&mut server), paused("breakpoint", "a.luau", 3));
    call(&mut server, "debug.continue", json!({}));
    assert_eq!((n(&mut server, "n"), n(&mut server, "m")), (json!(2.0), json!(9.0)));
    // With nothing stopped a reload is made at once.
    let asked = call(&mut server, "script.reload", json!({"name": "a.luau", "source": first}));
    assert_eq!(asked["queued"], false);
    assert!(server.session().reloads().iter().take(2).all(|reload| reload.waited));
    assert!(!server.session().reloads()[2].waited);

    // One that waited and does not load is marked, for `frost dev` to say so: whoever
    // sent it was answered "queued" and nothing else.
    call(&mut server, "game.step", json!({}));
    assert_eq!(here(&mut server), paused("breakpoint", "a.luau", 3));
    call(&mut server, "script.reload", json!({"name": "a.luau", "source": "function step("}));
    call(&mut server, "debug.continue", json!({}));
    let refused = server.session().reloads().last().unwrap();
    assert!(refused.waited && refused.error.as_deref().is_some_and(|error| error.starts_with("E0301")));
}

/// The fixtures a run is compared on, and how many steps of each.
const GAMES: [(&str, u64); 6] =
    [("debug", 30), ("2d", 360), ("scenes", 90), ("anim", 120), ("physics", 120), ("pong", 300)];

/// The checksum after every step of a fixture's recording, what its sounds and its
/// input history came to, and its last frame, or `None` on a machine that draws nothing.
fn run(
    name: &str,
    steps: u64,
    mut each: impl FnMut(&mut Server),
) -> (Vec<u64>, Value, Value, Option<String>) {
    let mut server = fixture(name);
    each(&mut server);
    let mut sums = Vec::new();
    for _ in 0..steps {
        server.session().step_recorded().unwrap();
        each(&mut server);
        sums.push(server.session().checksum());
    }
    let sounds = call(&mut server, "audio.requests", json!({}));
    let history = call(&mut server, "input.history", json!({}));
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}});
    let frame = send(&mut server, &request.to_string());
    (sums, sounds, history, frame["result"]["png"].as_str().map(str::to_owned))
}

#[test]
fn a_game_runs_the_same_with_a_debugger_attached_that_stops_nothing() {
    for (name, steps) in GAMES {
        let plain = run(name, steps, |_| {});
        let mut attached = false;
        let idle = run(name, steps, |server| {
            if !std::mem::replace(&mut attached, true) {
                call(server, "debug.attach", json!({}));
                // A breakpoint that is never reached stops nothing either.
                call(server, "debug.breakpoints", json!({"file": "nothing.luau", "lines": [1]}));
            }
        });
        assert!(plain.0 == idle.0, "fixtures/{name}: the checksum of some step differs");
        assert_eq!((&plain.1, &plain.2), (&idle.1, &idle.2), "fixtures/{name}: sounds and input");
        assert!(plain.3 == idle.3, "fixtures/{name}: the last frame differs");
        if plain.3.is_none() {
            println!("SKIPPED the frames of fixtures/{name}: this machine has no graphics adapter");
        }
    }
}

#[test]
fn a_debugger_that_comes_and_goes_mid_run_leaves_the_run_as_it_was() {
    // Neither attaching nor detaching runs or replaces any code: what the scripts keep
    // in variables of their own goes on (the next test holds that on a script that counts).
    for (name, steps) in GAMES {
        let plain = run(name, steps, |_| {});
        let mut step = 0;
        let visited = run(name, steps, |server| {
            if step == steps / 3 {
                let attached = call(server, "debug.attach", json!({}));
                assert_eq!(attached["named"], false, "the code that runs is the code that ran");
            }
            if step == steps / 3 * 2 {
                call(server, "debug.detach", json!({}));
            }
            step += 1;
        });
        assert!(plain.0 == visited.0, "fixtures/{name}: the checksum of some step differs");
        assert_eq!((&plain.1, &plain.2), (&visited.1, &visited.2), "fixtures/{name}: sounds and input");
    }
}

#[test]
fn a_script_s_own_variable_goes_on_across_a_debugger_that_comes_and_goes() {
    // No fixture keeps anything in a `local` of a script (a snapshot would not hold it),
    // so the claim above is held here: were attaching or detaching to build the scripts
    // anew, the count would start again and the probe would say so.
    let counts =
        "local n = 0\nfunction step(dt)\n    n = n + 1\n    set(find(\"probe\"), \"Probe\", \"n\", n)\nend\n";
    let mut server = game(&[("a.luau", counts)]);
    let n = |server: &mut Server| {
        call(server, "world.get", json!({"entity": "probe"}))["components"]["Probe"]["n"].as_f64()
    };
    call(&mut server, "game.step", json!({"steps": 5}));
    call(&mut server, "debug.attach", json!({}));
    call(&mut server, "game.step", json!({"steps": 5}));
    assert_eq!(n(&mut server), Some(10.0), "attached: the count went on");
    call(&mut server, "debug.detach", json!({}));
    call(&mut server, "game.step", json!({"steps": 5}));
    assert_eq!(n(&mut server), Some(15.0), "detached: the count went on");
}

#[test]
fn a_step_stopped_in_its_scripts_runs_every_stage_once() {
    // Every step of the run is stopped at its first line and gone on with, so every
    // step is split in two around the scripts. Were a stage run twice or left out
    // (input taken again, physics or animation stepped again, a sound asked for or a
    // scene loaded twice), the checksums, the sounds or the input history would differ.
    for (name, steps) in GAMES {
        let plain = run(name, steps, |_| {});
        let (mut attached, mut stops) = (false, 0);
        let split = run(name, steps, |server| {
            if !std::mem::replace(&mut attached, true) {
                call(server, "debug.attach", json!({}));
            }
            while at(&call(server, "debug.state", json!({}))).0 == "paused" {
                stops += 1;
                call(server, "debug.continue", json!({}));
            }
            call(server, "debug.pause", json!({}));
        });
        assert!(stops >= steps, "fixtures/{name}: {stops} stops in {steps} steps");
        assert!(plain.0 == split.0, "fixtures/{name}: the checksum of some step differs");
        assert_eq!((&plain.1, &plain.2), (&split.1, &split.2), "fixtures/{name}: sounds and input");
        assert!(plain.3 == split.3, "fixtures/{name}: the last frame differs");
    }
}

#[test]
fn breakpoints_outlive_a_reload_and_a_reset_and_detaching_lets_a_stopped_step_finish() {
    let first = "function step(dt)\n    local n = 1\n    set(find(\"probe\"), \"Probe\", \"n\", n)\nend\n";
    let second = "-- moved down\nfunction step(dt)\n\n    local n = 2\n    set(find(\"probe\"), \"Probe\", \"n\", n)\nend\n";
    let mut server = game(&[("a.luau", first)]);
    call(&mut server, "debug.attach", json!({}));
    assert_eq!(breakpoints(&mut server, "a.luau", &[3]), [json!(3)]);
    call(&mut server, "game.step", json!({}));
    assert_eq!(here(&mut server), paused("breakpoint", "a.luau", 3));
    call(&mut server, "debug.continue", json!({}));

    // New code in the file: line 3 is blank now, so the breakpoint is on line 4.
    call(&mut server, "script.reload", json!({"name": "a.luau", "source": second}));
    call(&mut server, "game.step", json!({}));
    assert_eq!(here(&mut server), paused("breakpoint", "a.luau", 4));
    let locals = shown(&call(&mut server, "debug.scope", json!({}))["locals"]);
    assert_eq!((locals.len(), locals[0].0.as_str()), (1, "dt"), "`n` is not made yet");
    // A reset drops the stopped step and builds the scripts anew, from the files: the
    // debugger and the breakpoint are there again.
    let reset = call(&mut server, "game.reset", json!({}));
    assert_eq!((reset["step"].as_u64(), here(&mut server)), (Some(0), running()));
    call(&mut server, "game.step", json!({}));
    assert_eq!(here(&mut server), paused("breakpoint", "a.luau", 3), "the file's code again");

    // Detached while stopped: the step finishes, and nothing stops after it.
    let detached = call(&mut server, "debug.detach", json!({}));
    assert_eq!(
        (detached["attached"].as_bool(), at(&detached).0, detached["step"].as_u64()),
        (Some(false), "running", Some(1))
    );
    let probe = call(&mut server, "world.get", json!({"entity": "probe", "component": "Probe"}));
    assert_eq!(probe["components"]["Probe"]["n"], 1.0, "line 3 ran");
    assert_eq!(call(&mut server, "game.step", json!({"steps": 3}))["step"], 4);
    assert_eq!(here(&mut server), running());
}

#[test]
fn commands_out_of_place_are_refused_with_their_own_codes() {
    let mut server = game(&[("a.luau", "function step(dt)\n    local n = 1\nend\n")]);
    for method in ["debug.pause", "debug.continue", "debug.stack"] {
        assert_eq!(refused(&mut server, method, json!({})).0, "E0440", "{method} with no debugger");
    }
    assert_eq!(refused(&mut server, "debug.breakpoints", json!({"file": "a.luau", "lines": [1]})).0, "E0440");
    call(&mut server, "debug.attach", json!({}));
    for (method, params) in [
        ("debug.continue", json!({})),
        ("debug.step", json!({"kind": "over"})),
        ("debug.stack", json!({})),
        ("debug.scope", json!({})),
        ("debug.expand", json!({"ref": 1})),
        ("debug.evaluate", json!({"text": "1"})),
    ] {
        assert_eq!(refused(&mut server, method, params).0, "E0442", "{method} with nothing stopped");
    }
    assert_eq!(refused(&mut server, "debug.step", json!({"kind": "sideways"})).0, "E0413");
    assert_eq!(refused(&mut server, "debug.breakpoints", json!({"file": "a.luau", "lines": [0]})).0, "E0413");
    assert_eq!(
        refused(&mut server, "debug.breakpoints", json!({"file": "a.luau", "lines": ["2"]})).0,
        "E0413"
    );

    // A pause stops the next step at its first line.
    assert_eq!(at(&call(&mut server, "debug.pause", json!({}))).0, "running");
    call(&mut server, "game.step", json!({}));
    assert_eq!(here(&mut server), paused("pause", "a.luau", 2));
    assert_eq!(refused(&mut server, "debug.scope", json!({"frame": 1})).0, "E0443");
    assert_eq!(refused(&mut server, "debug.expand", json!({"ref": 9})).0, "E0443");
    assert_eq!(refused(&mut server, "debug.evaluate", json!({"text": "1", "frame": 3})).0, "E0443");
    // Text that does not compile, or fails, is a script's error and stops nothing more.
    assert_eq!(refused(&mut server, "debug.evaluate", json!({"text": "1 +"})).0, "E0301");
    assert_eq!(refused(&mut server, "debug.evaluate", json!({"text": "error(\"no\")"})).0, "E0302");
    assert_eq!(here(&mut server), paused("pause", "a.luau", 2));
    // What it writes to the game is written.
    call(&mut server, "debug.evaluate", json!({"text": "set(find(\"probe\"), \"Probe\", \"m\", 5)"}));
    let probe = call(&mut server, "world.get", json!({"entity": "probe", "component": "Probe"}));
    assert_eq!(probe["components"]["Probe"]["m"], 5.0);

    // A client that may only read may ask where the game is, and nothing else.
    let session = Session::from_files(
        Path::new("g.toml"),
        [("g.toml".to_owned(), "scene = \"s.toml\"\n"), ("s.toml".to_owned(), "")],
    );
    let mut reader = Server::new(session.unwrap(), Dialect::Protocol, Trust::Read);
    assert_eq!(call(&mut reader, "debug.state", json!({}))["state"], "running");
    assert_eq!(refused(&mut reader, "debug.attach", json!({})).0, "E0417");
    assert_eq!(refused(&mut reader, "debug.evaluate", json!({"text": "1"})).0, "E0417");
    // One that may change the game may debug it, but not run text of its own in it:
    // that takes what swapping a script's code takes.
    let mut writer = game_for(&[("a.luau", "function step(dt)\n    local n = 1\nend\n")], Trust::Write);
    call(&mut writer, "debug.attach", json!({}));
    call(&mut writer, "debug.pause", json!({}));
    call(&mut writer, "game.step", json!({}));
    assert_eq!(call(&mut writer, "debug.stack", json!({}))["frames"].as_array().unwrap().len(), 1);
    assert_eq!(refused(&mut writer, "debug.evaluate", json!({"text": "1"})).0, "E0417");
}

#[test]
fn scripts_have_local_names_only_while_a_debugger_is_attached() {
    let source = "local turns = 0\nfunction step(dt)\n    turns += 1\n    set(find(\"probe\"), \"Probe\", \"n\", turns)\nend\n";
    let n = |server: &mut Server| {
        call(server, "world.get", json!({"entity": "probe", "component": "Probe"}))["components"]["Probe"]
            ["n"]
            .clone()
    };
    // Attached before anything ran: the game is loaded with the debugger, names and all.
    let mut early = game(&[("a.luau", source)]);
    let attached = call(&mut early, "debug.attach", json!({}));
    assert_eq!((&attached["named"], &attached["step"]), (&json!(true), &json!(0)));
    // What a client holds before it attaches is still held after.
    let run = |attach: bool| {
        let mut server = fixture("2d");
        call(&mut server, "input.set", json!({"player": 0, "action": "move_x", "value": 1}));
        if attach {
            call(&mut server, "debug.attach", json!({}));
        }
        call(&mut server, "game.step", json!({"steps": 20}))["checksum"].clone()
    };
    assert_eq!(run(true), run(false));

    // Attached to a game that has run: its code is left alone, so the count goes on
    // and a stop shows no names.
    let mut late = game(&[("a.luau", source)]);
    call(&mut late, "game.step", json!({"steps": 2}));
    assert_eq!(call(&mut late, "debug.attach", json!({}))["named"], false);
    breakpoints(&mut late, "a.luau", &[4]);
    call(&mut late, "game.step", json!({}));
    assert_eq!(here(&mut late), paused("breakpoint", "a.luau", 4));
    assert_eq!(call(&mut late, "debug.scope", json!({}))["locals"], json!([]));
    call(&mut late, "debug.continue", json!({}));
    assert_eq!(n(&mut late), 3.0);
    // Asked to, it compiles them again: a reload, so the script's own count starts over.
    assert_eq!(call(&mut late, "debug.attach", json!({"scripts": "reload"}))["named"], true);
    call(&mut late, "game.step", json!({}));
    assert_eq!(shown(&call(&mut late, "debug.scope", json!({}))["upvalues"]), pairs(&[("turns", "1")]));
    call(&mut late, "debug.continue", json!({}));
    assert_eq!(n(&mut late), 1.0);
    // Detached, the code stays until it is loaded again; a reset loads it as a
    // shipped game's.
    assert_eq!(call(&mut late, "debug.detach", json!({}))["named"], false);
    assert_eq!(refused(&mut late, "debug.attach", json!({"scripts": "again"})).0, "E0413");
}

#[test]
fn a_client_that_polls_counts_stops_pages_tables_and_chooses_whether_errors_stop() {
    let source = "function step(dt)\n    local big = {}\n    for i = 1, 150 do big[i] = i end\n    local none = nil\n    return none.x\nend\n";
    let mut server = game(&[("a.luau", source)]);
    let attached = call(&mut server, "debug.attach", json!({}));
    assert_eq!((&attached["stops"], &attached["errors"]), (&json!(0), &json!("stop")));
    breakpoints(&mut server, "a.luau", &[4]);
    call(&mut server, "game.step", json!({}));
    let first = call(&mut server, "debug.state", json!({}));
    assert_eq!((at(&first).0, &first["stops"]), ("paused", &json!(1)));

    // A table is read a hundred entries at a time, from where the last answer ended.
    let locals = call(&mut server, "debug.scope", json!({}))["locals"].clone();
    let big = locals.as_array().unwrap().iter().find(|local| local["name"] == "big").unwrap()["ref"].clone();
    let page = call(&mut server, "debug.expand", json!({"ref": big}));
    assert_eq!(
        (&page["from"], page["entries"].as_array().unwrap().len(), &page["more"]),
        (&json!(0), 100, &json!(true))
    );
    let page = call(&mut server, "debug.expand", json!({"ref": big, "from": 100}));
    assert_eq!((page["entries"].as_array().unwrap().len(), &page["more"]), (50, &json!(false)));
    assert_eq!(page["entries"][49]["name"], "[150]");

    // Going on stops at the error: another stop, though the state was "paused" before too.
    let second = call(&mut server, "debug.continue", json!({}));
    assert_eq!((second["reason"].as_str(), &second["stops"]), (Some("error"), &json!(2)));
    assert_eq!(refused(&mut server, "debug.continue", json!({})).0, "E0302");
    // Told to let errors pass, the step fails as it does with no debugger, and nothing stops.
    breakpoints(&mut server, "a.luau", &[]);
    let passing = call(&mut server, "debug.attach", json!({"errors": "pass"}));
    assert_eq!((&passing["errors"], &passing["stops"]), (&json!("pass"), &json!(2)));
    assert_eq!(refused(&mut server, "game.step", json!({})).0, "E0302");
    assert_eq!(call(&mut server, "debug.state", json!({}))["stops"], 2);
    // It is kept across a reset, and attaching anew starts from "stop".
    call(&mut server, "game.reset", json!({}));
    assert_eq!(call(&mut server, "debug.state", json!({}))["errors"], "pass");
    assert_eq!(refused(&mut server, "game.step", json!({})).0, "E0302");
    call(&mut server, "debug.detach", json!({}));
    assert_eq!(call(&mut server, "debug.state", json!({}))["errors"], json!(null));
    assert_eq!(call(&mut server, "debug.attach", json!({}))["errors"], "stop");
    assert_eq!(refused(&mut server, "debug.attach", json!({"errors": "maybe"})).0, "E0413");
}

#[test]
fn what_scripts_print_is_read_with_its_step_file_and_line() {
    frost_script::hold_prints();
    let source = "print(\"loaded\")\nfunction step(dt)\n    print(\"before\", state.n)\n    state.n = (state.n or 0) + 1\n    print(\"after\")\nend\n";
    let texts = |answer: &serde_json::Value| -> Vec<(u64, u64, String)> {
        let lines = answer["lines"].as_array().unwrap().iter();
        lines
            .map(|line| {
                assert_eq!((&line["kind"], &line["file"]), (&json!("print"), &json!("a.luau")));
                (
                    line["step"].as_u64().unwrap(),
                    line["line"].as_u64().unwrap(),
                    line["text"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    };
    // No debugger is needed, and one that may only read may read it.
    let mut server = game_for(&[("a.luau", source)], Trust::Read);
    let all = call(&mut server, "log.since", json!({}));
    assert_eq!(texts(&all), [(0, 1, "loaded".to_owned())], "the top level is of step 0");
    assert_eq!(call(&mut server, "log.since", json!({"step": 0}))["lines"], json!([]));
    let mut server = game(&[("a.luau", source)]);
    call(&mut server, "game.step", json!({"steps": 2}));
    let all = call(&mut server, "log.since", json!({"step": 0}));
    assert_eq!((&all["step"], &all["from"], &all["made"]), (&json!(2), &json!(0), &json!(5)));
    let after = [(1, 3, "before\tnil"), (1, 5, "after"), (2, 3, "before\t1"), (2, 5, "after")];
    assert_eq!(texts(&all), after.map(|(step, line, text)| (step, line, text.to_owned())));
    assert_eq!(texts(&call(&mut server, "log.since", json!({"step": 1}))).len(), 2);

    // A stopped script's lines are there as they are printed: `after` reads each once.
    call(&mut server, "debug.attach", json!({}));
    breakpoints(&mut server, "a.luau", &[4]);
    call(&mut server, "game.step", json!({}));
    let half = call(&mut server, "log.since", json!({"after": 5}));
    assert_eq!(texts(&half), [(3, 3, "before\t2".to_owned())]);
    call(&mut server, "debug.continue", json!({}));
    let rest = call(&mut server, "log.since", json!({"after": half["made"]}));
    assert_eq!(texts(&rest), [(3, 5, "after".to_owned())]);
    // A reset starts the log again; `made` going down tells a client so.
    call(&mut server, "game.reset", json!({}));
    assert_eq!(call(&mut server, "log.since", json!({"step": 0}))["made"], 1);
    frost_script::hold_prints();
}

#[test]
fn a_warning_is_logged_once_when_it_first_appears() {
    let mut server = game(&[("a.luau", "function step(dt) end\n"), ("idle.luau", "local x = 1\n")]);
    let lines = call(&mut server, "log.since", json!({}))["lines"].clone();
    let lines = lines.as_array().unwrap();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(
        (&lines[0]["kind"], &lines[0]["file"], &lines[0]["line"]),
        (&json!("warning"), &json!(null), &json!(null))
    );
    assert!(lines[0]["text"].as_str().unwrap().starts_with("W0308 idle.luau"));
    call(&mut server, "game.step", json!({}));
    assert_eq!(call(&mut server, "log.since", json!({"step": 0}))["made"], 1);
}

#[test]
fn blame_names_the_same_lines_with_no_debugger_an_idle_one_and_one_that_steps() {
    // With a debugger a script's `step` runs in a coroutine under `xpcall`; the line
    // blame reads is still the one that called the engine.
    let blamed = |mode: u8| {
        let mut server = fixture("debug");
        if mode > 0 {
            call(&mut server, "debug.attach", json!({}));
        }
        assert_eq!(call(&mut server, "blame.on", json!({}))["whole"], true);
        if mode == 2 {
            breakpoints(&mut server, "walk.luau", &[16]);
        }
        let mut stops = 0;
        loop {
            if call(&mut server, "debug.state", json!({}))["state"] == "paused" {
                stops += 1;
                assert_eq!(at(&call(&mut server, "debug.step", json!({"kind": "over"}))).0, "paused");
                call(&mut server, "debug.continue", json!({}));
                continue;
            }
            let step = call(&mut server, "game.info", json!({}))["step"].as_u64().unwrap();
            if step >= 5 {
                break;
            }
            call(&mut server, "game.step", json!({"steps": 5 - step}));
        }
        assert_eq!(stops, if mode == 2 { 5 } else { 0 });
        let why = |server: &mut Server, component: &str, field: &str| {
            let asked = json!({"entity": "walker", "component": component, "field": field, "history": 8});
            call(server, "blame.value", asked)
        };
        let checksum = call(&mut server, "game.info", json!({}))["checksum"].clone();
        (
            why(&mut server, "Transform", "x"),
            why(&mut server, "Walker", "turns"),
            why(&mut server, "Walker", "far"),
            checksum,
        )
    };
    let plain = blamed(0);
    assert_eq!(plain.0["writer"]["line"], 16, "{}", plain.0);
    assert_eq!(plain.1["writer"]["line"], 14, "{}", plain.1);
    assert_eq!(blamed(1), plain, "a debugger that stops nothing");
    assert_eq!(blamed(2), plain, "a debugger that stops and steps at every write");
}

#[test]
fn a_replay_to_a_step_stops_at_no_breakpoint_and_the_breakpoints_are_there_after_it() {
    let plain = {
        let mut server = fixture("debug");
        call(&mut server, "game.seek", json!({"step": 20}))["checksum"].clone()
    };
    let mut server = fixture("debug");
    call(&mut server, "debug.attach", json!({}));
    breakpoints(&mut server, "walk.luau", &[16]);
    // Forward from where it is, and back through a load of the game: neither stops.
    for step in [12, 20, 8, 20] {
        let sought = call(&mut server, "game.seek", json!({"step": step}));
        assert_eq!(sought["step"], step);
        let state = call(&mut server, "debug.state", json!({}));
        assert_eq!((at(&state).0, &state["stops"]), ("running", &json!(0)), "seeking to {step}");
    }
    assert_eq!(call(&mut server, "game.info", json!({}))["checksum"], plain);
    // The replay blame makes of a game that has only played its recording is the same.
    let on = call(&mut server, "blame.on", json!({}));
    assert_eq!((&on["whole"], &on["step"]), (&json!(true), &json!(20)));
    assert_eq!(call(&mut server, "debug.state", json!({}))["stops"], 0);
    let why = json!({"entity": "walker", "component": "Transform", "field": "x"});
    assert_eq!(call(&mut server, "blame.value", why)["writer"]["line"], 16);
    // And the next step of the user's stops where it was asked to.
    call(&mut server, "game.step", json!({}));
    assert_eq!(here(&mut server), paused("breakpoint", "walk.luau", 16));
    call(&mut server, "debug.continue", json!({}));

    // An error on the way ends the replay as it does with no debugger: no stop.
    let source = "function step(dt)\n    state.n = (state.n or 0) + 1\n    if state.n == 3 then error(\"three\") end\nend\n";
    let mut failing = game(&[("a.luau", source)]);
    call(&mut failing, "debug.attach", json!({}));
    assert_eq!(refused(&mut failing, "game.seek", json!({"step": 5})).0, "E0302");
    assert_eq!(call(&mut failing, "debug.state", json!({}))["stops"], 0);
    // The same error in a step of the user's stops where it is raised.
    call(&mut failing, "game.reset", json!({}));
    call(&mut failing, "game.step", json!({"steps": 5}));
    assert_eq!(call(&mut failing, "debug.state", json!({}))["reason"], "error");
}

#[test]
fn a_stop_says_when_locals_have_no_names_which_numbers_are_entities_and_that_the_step_stopped() {
    let source = "local turns = 0\nfunction step(dt)\n    local probe = find(\"probe\")\n    local count = 7\n    turns += 1\n    set(probe, \"Probe\", \"n\", turns)\nend\n";
    let unnamed = "Scripts were loaded before the debugger attached, so locals have no names: attach before the first step, or attach with scripts: \"reload\".";

    // Attached after a step: every answer a person looks at says why there are no names.
    let mut late = game(&[("a.luau", source)]);
    call(&mut late, "game.step", json!({}));
    assert_eq!(call(&mut late, "debug.attach", json!({}))["note"], unnamed);
    breakpoints(&mut late, "a.luau", &[6]);
    // The step that stops says so itself, and runs none of the steps left.
    let stepped = call(&mut late, "game.step", json!({"steps": 40}));
    assert_eq!(stepped["step"], 2, "the step it stopped in, of the 40 asked for");
    assert_eq!(stepped["stopped"], json!({"file": "a.luau", "line": 6, "reason": "breakpoint"}));
    assert_eq!(call(&mut late, "debug.stack", json!({}))["note"], unnamed);
    let scope = call(&mut late, "debug.scope", json!({}));
    assert_eq!((&scope["locals"], &scope["note"]), (&json!([]), &json!(unnamed)));
    // Text that names a local fails with the sentence, not only with what nil did.
    let (code, message) = refused(&mut late, "debug.evaluate", json!({"text": "count + 1"}));
    assert_eq!(code, "E0444");
    assert!(message.contains(unnamed) && message.contains("nil"), "{message}");
    // Text that needs no local works, and says the same beside its value.
    let two = call(&mut late, "debug.evaluate", json!({"text": "1 + 1"}));
    assert_eq!((&two["value"], &two["note"]), (&json!("2"), &json!(unnamed)));
    call(&mut late, "debug.continue", json!({}));

    // Attached before the first step: names, and no note anywhere. A scene loaded
    // after that compiles nothing again, so the names are still there.
    let mut early = game(&[("a.luau", source)]);
    assert_eq!(call(&mut early, "debug.attach", json!({}))["note"], Value::Null);
    call(&mut early, "scene.load", json!({"name": "s.toml"}));
    breakpoints(&mut early, "a.luau", &[6]);
    call(&mut early, "game.step", json!({"steps": 3}));
    assert_eq!(call(&mut early, "debug.stack", json!({}))["note"], Value::Null);
    let scope = call(&mut early, "debug.scope", json!({}));
    assert_eq!(scope["note"], Value::Null);
    assert_eq!(
        shown(&scope["locals"]),
        pairs(&[("dt", "0.01666666753590107"), ("probe", "4294967296"), ("count", "7")])
    );
    // A number the scripts were given for an entity says which (the scene was loaded
    // a second time, so this is the slot's second entity); any other does not.
    let hints: Vec<_> = scope["locals"].as_array().unwrap().iter().map(|local| &local["entity"]).collect();
    assert_eq!(hints, [&Value::Null, &json!("e0.1"), &Value::Null]);
    assert_eq!(scope["locals"][1]["entity_name"], "probe");
    assert_eq!(scope["upvalues"][0]["entity"], Value::Null, "turns is 1, and no entity was handed out as 1");
    let found = call(&mut early, "debug.evaluate", json!({"text": "find(\"probe\")"}));
    assert_eq!(
        (&found["entity"], &found["entity_name"], &found["note"]),
        (&json!("e0.1"), &json!("probe"), &Value::Null)
    );
    assert_eq!(call(&mut early, "debug.evaluate", json!({"text": "count + 1"}))["value"], "8");
    // A step that stops nothing says that too.
    call(&mut early, "debug.breakpoints", json!({"file": "a.luau", "lines": []}));
    call(&mut early, "debug.continue", json!({}));
    assert_eq!(call(&mut early, "game.step", json!({}))["stopped"], Value::Null);
}

#[test]
fn a_step_a_script_was_stopped_in_says_so_in_a_profile_and_its_time_is_not_the_wait() {
    let mut server = game(&[(
        "a.luau",
        "function step(dt)\n    local n = 1\n    set(find(\"probe\"), \"Probe\", \"n\", n)\nend\n",
    )]);
    call(&mut server, "debug.attach", json!({}));
    breakpoints(&mut server, "a.luau", &[3]);
    call(&mut server, "game.step", json!({}));
    assert_eq!(here(&mut server), paused("breakpoint", "a.luau", 3));
    // No engine span may stay open while somebody looks at the stopped script.
    // A probe would be its child if a step/script span still covered this wait.
    drop(frost_profile::span("paused_probe"));
    let held_spans = frost_profile::step_times(1).unwrap();
    let probe = held_spans.spans.iter().find(|span| span.name == "paused_probe").unwrap();
    assert_eq!(probe.parent, None, "the debugger's wait is outside every engine span");
    let record = |server: &mut Server| {
        call(server, "profile.steps", json!({"from": 1, "to": 1, "spans": true}))["steps"][0].clone()
    };
    let held = record(&mut server);
    assert_eq!((&held["step"], &held["stopped"]), (&json!(1), &json!(true)), "{held}");
    call(&mut server, "debug.continue", json!({}));
    let done = record(&mut server);
    assert_eq!(done["stopped"], true, "{done}");
    // The stages after the scripts ran once, when the script went on.
    let count = |name: &str| {
        done["spans"]
            .as_array()
            .unwrap()
            .iter()
            .find(|span| span["name"] == name)
            .map(|span| span["count"].clone())
    };
    assert_eq!((count("animation"), count("physics")), (Some(json!(1)), Some(json!(1))), "{done}");
    // The step after it was stopped in by nobody.
    call(&mut server, "debug.breakpoints", json!({"file": "a.luau", "lines": []}));
    call(&mut server, "game.step", json!({}));
    let next = call(&mut server, "profile.steps", json!({"from": 2, "spans": true}));
    assert_eq!(next["steps"][0]["stopped"], false, "{next}");
}
