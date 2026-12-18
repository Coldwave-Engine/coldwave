//! A script that stops says the column as well as the line, and for a nil it indexed,
//! called or gave to an operator, the name that was nil and, for a field of `state`,
//! since which step and the line that last wrote it.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const SCRIPT: &str = "function step(dt)
    state.n = (state.n or 0) + 1
    if state.n < 4 then state.boss = { hp = 3 } end
    if state.n == 4 then state.boss = nil end
    if state.n == 7 then
        print(state.boss.hp)
    end
    if state.n == 9 then
        local t = {}
        t.go()
    end
end
";

fn game() -> Server {
    let project = "scene = \"s.toml\"\nscripts = [\"go.luau\"]\n";
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), b"[ball]\nTransform = { x = 0, y = 0 }\n".to_vec()),
        ("go.luau".to_owned(), SCRIPT.as_bytes().to_vec()),
    ];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    Server::new(session, Dialect::Protocol, Trust::Write)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
}

#[test]
fn a_failed_step_says_the_column_and_the_nil_and_since_when_for_state() {
    let mut server = game();
    call(&mut server, "game.step", json!({"steps": 6}));
    let failed = call(&mut server, "game.step", json!({}));
    let data = &failed["error"]["data"];
    assert_eq!(
        (&data["code"], &data["line"], &data["column"]),
        (&json!("E0302"), &json!(6), &json!(15)),
        "{failed}"
    );
    // state.boss was nil from step 4 (line 4 let it go); the engine played the game's
    // own input again to say so.
    assert_eq!(
        data["nil"],
        json!({
            "name": "state.boss", "how": "index", "key": "hp", "op": null, "also": [], "since": 4,
            "last_written": {"file": "go.luau", "line": 4, "step": 4},
        }),
        "{failed}"
    );
    // A local that was nil is named, and since when is not known.
    call(&mut server, "game.step", json!({}));
    let failed = call(&mut server, "game.step", json!({}));
    let data = &failed["error"]["data"];
    assert_eq!((&data["line"], &data["column"]), (&json!(10), &json!(9)), "{failed}");
    assert_eq!(
        data["nil"],
        json!({
            "name": "t.go", "how": "call", "key": null, "op": null, "also": [], "since": null,
            "last_written": null,
        })
    );
}

/// The issue's game: a lever lets the speed go at one step, and the hero multiplies by it
/// at a later one. The lever's line is in a library the script calls.
fn lever_game(script: &str) -> Server {
    let project = "scene = \"s.toml\"\nscripts = [\"hero.luau\"]\nlibraries = [\"lever.luau\"]\n";
    let lever = "local lever = {}\nfunction lever.pull(kept)\n    kept.speed = nil\nend\nreturn lever\n";
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), b"[ball]\nTransform = { x = 0, y = 0 }\n".to_vec()),
        ("hero.luau".to_owned(), script.as_bytes().to_vec()),
        ("lever.luau".to_owned(), lever.as_bytes().to_vec()),
    ];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    Server::new(session, Dialect::Protocol, Trust::Write)
}

#[test]
fn arithmetic_on_a_nil_names_the_operand_since_when_and_the_line_that_last_wrote_it() {
    let script = "local lever = library(\"lever.luau\")
function step(dt)
    state.n = (state.n or 0) + 1
    if state.n == 1 then state.speed = 4 end
    if state.n == 5 then lever.pull(state) end
    local move = 2
    if state.n == 9 then
        local vx = move * state.speed
    end
end
";
    let mut server = lever_game(script);
    call(&mut server, "game.step", json!({"steps": 8}));
    let checksum = call(&mut server, "game.info", json!({}))["result"]["checksum"].clone();
    let failed = call(&mut server, "game.step", json!({}));
    let error = &failed["error"];
    assert_eq!(
        error["message"],
        "E0302 hero.luau line 8: attempt to perform arithmetic (mul) on number and nil: `state.speed` is nil.",
        "{failed}"
    );
    let data = &error["data"];
    assert_eq!((&data["line"], &data["column"]), (&json!(8), &json!(27)), "{failed}");
    // Which of `move` and `state.speed`: the message says the right side. It went at
    // step 5, in the library's line the script called.
    assert_eq!(
        data["nil"],
        json!({
            "name": "state.speed", "how": "arithmetic", "key": null, "op": "mul", "also": [],
            "since": 5, "last_written": {"file": "lever.luau", "line": 3, "step": 5},
        }),
        "{failed}"
    );
    // Asking changed nothing of the game: it stands where the eight good steps left it,
    // one failed step on.
    let info = call(&mut server, "game.info", json!({}))["result"].clone();
    assert_eq!((&info["step"], &info["failed_step"]), (&json!(9), &json!(9)), "{info}");
    call(&mut server, "game.seek", json!({"step": 8}));
    assert_eq!(call(&mut server, "game.info", json!({}))["result"]["checksum"], checksum);
}

#[test]
fn a_comparison_and_a_concatenation_name_their_nil_and_a_field_never_written_has_no_writer() {
    let script = "function step(dt)
    state.n = (state.n or 0) + 1
    if state.n == 2 then state.hp = 3 end
    if state.n == 3 then state.hp = nil end
    if state.n == 4 and state.hp > 0 then print(1) end
end
";
    let mut server = lever_game(script);
    call(&mut server, "game.step", json!({"steps": 3}));
    let failed = call(&mut server, "game.step", json!({}));
    assert_eq!(
        failed["error"]["data"]["nil"],
        json!({
            "name": "state.hp", "how": "compare", "key": null, "op": ">", "also": [], "since": 3,
            "last_written": {"file": "hero.luau", "line": 4, "step": 3},
        }),
        "{failed}"
    );
    // state.best never had a value: nil since step 0, and no line wrote it.
    let script = "function step(dt)
    state.n = (state.n or 0) + 1
    if state.n == 5 then print(\"best: \" .. state.best) end
end
";
    let mut server = lever_game(script);
    call(&mut server, "game.step", json!({"steps": 4}));
    let failed = call(&mut server, "game.step", json!({}));
    assert_eq!(
        failed["error"]["data"]["nil"],
        json!({
            "name": "state.best", "how": "concatenate", "key": null, "op": "..", "also": [], "since": 0,
            "last_written": null,
        }),
        "{failed}"
    );
}

#[test]
fn a_stopped_script_says_its_column() {
    let mut server = game();
    call(&mut server, "debug.attach", json!({}));
    // An error stops where it is raised, at the name that was nil.
    call(&mut server, "game.step", json!({"steps": 7}));
    let state = call(&mut server, "debug.state", json!({}))["result"].clone();
    assert_eq!(
        (&state["reason"], &state["line"], &state["column"]),
        (&json!("error"), &json!(6), &json!(15)),
        "{state}"
    );
    assert_eq!(state["nil"]["name"], "state.boss", "{state}");
    call(&mut server, "debug.continue", json!({}));
    // A breakpoint stands at its line's first code.
    call(&mut server, "debug.breakpoints", json!({"file": "go.luau", "lines": [3]}));
    call(&mut server, "game.step", json!({}));
    let state = call(&mut server, "debug.state", json!({}))["result"].clone();
    assert_eq!(
        (&state["reason"], &state["line"], &state["column"], &state["nil"]),
        (&json!("breakpoint"), &json!(3), &json!(5), &Value::Null),
        "{state}"
    );
}
