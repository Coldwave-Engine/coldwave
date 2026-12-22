//! `next`: the ask to make after an answer of the loop an agent works in (change a game,
//! test it, land it), as `{tool, args, why}`, at most three, the likeliest first. `tool`
//! is the MCP tool's name, with `args` ready to send; `tool` null is a step outside the
//! protocol (a file to edit, a command line), said in `why`. Every command that answers
//! one declares the field ([`NEXT`]); `change.prove` and `game.playtest` make their own.
//! Worked out from the command's parameters and its answer alone, here, so each command's
//! own code is as it was. An agent made 43 calls in three tasks and three of the answers
//! named a next one.

use serde_json::{json, Map, Value};

use crate::catalogue::{Field, Kind};

/// The commands that answer `next`, besides `change.prove` and `game.playtest`.
pub(crate) const NEXT_OF: &[&str] = &[
    "change.test",
    "game.check",
    "game.try",
    "input.history",
    "copy.make",
    "copy.land",
    "blame.value",
    "blame.input",
    "profile.frame",
    "profile.frames",
    "profile.steps",
    "profile.summary",
];

/// The field each of [`NEXT_OF`] declares.
pub(crate) const NEXT: Field = crate::catalogue::field(
    "next",
    Kind::Records,
    "The asks to make after this one, the likeliest first, at most three: each {tool, args, why}, tool an MCP tool's name with args ready to send, or null for a step outside the protocol that why says.",
);

pub(crate) fn ask(tool: &str, args: Value, why: &str) -> Value {
    json!({"tool": tool, "args": args, "why": why})
}

pub(crate) fn step(why: String) -> Value {
    json!({"tool": null, "args": null, "why": why})
}

/// `result` with its `next`, for a command of [`NEXT_OF`]; as it was for another.
pub(crate) fn added(command: &str, params: &Map<String, Value>, mut result: Value) -> Value {
    if !NEXT_OF.contains(&command) || !result.is_object() {
        return result;
    }
    let mut next = of(command, params, &result);
    next.truncate(3);
    result["next"] = json!(next);
    result
}

fn of(command: &str, params: &Map<String, Value>, result: &Value) -> Vec<Value> {
    let given = |name: &str| params.get(name).cloned().unwrap_or(Value::Null);
    match command {
        "profile.frame" if result["frame"] == 0 => vec![ask("frame_capture", json!({}), "Draw a frame before asking for its costs.")],
        "profile.frames" | "profile.steps" | "profile.summary" if result["from"] == 0 => vec![ask("game_step", json!({"steps": 600}), "No measurements are kept in this range. Play ten seconds, then ask for the recent range.")],
        "change.test" => {
            let mut next = Vec::new();
            if result["behind"].is_object() {
                next.push(ask("copy_rebase", json!({"copy": given("copy")}), "the copy is behind a landing on a file it changed: rebase it, then test it again"));
            }
            match result["passes"] == json!(true) {
                true if !params.get("copy").is_none_or(Value::is_null) => next.push(ask(
                    "copy_land",
                    json!({"copy": given("copy"), "says": given("says")}),
                    "it holds: land it (the landing reuses this test)",
                )),
                true => next.push(step("it holds: `frost test --write` keeps the run it now comes to".into())),
                false => {
                    let mut asked = params.clone();
                    asked.remove("against");
                    next.push(ask("change_prove", Value::Object(asked), "every part the change moved, not only the first, and how the run's ending changed"));
                    let differs = &result["differs"];
                    if differs["component"].is_string() && differs["field"].is_string() {
                        next.push(ask(
                            "blame_value",
                            json!({"entity": differs["entity"], "component": differs["component"], "field": differs["field"], "step": differs["step"]}),
                            "who wrote the first value that differs, and what it was before",
                        ));
                    }
                }
            }
            next
        }
        "game.check" => {
            let problems = result["problems"].as_array().cloned().unwrap_or_default();
            match problems.iter().find(|problem| problem["severity"] == "error") {
                Some(problem) => vec![step(format!(
                    "fix {}{}: {}, then game_check again",
                    problem["file"].as_str().unwrap_or("the project"),
                    problem["line"].as_u64().map(|line| format!(":{line}")).unwrap_or_default(),
                    problem["message"].as_str().unwrap_or_default()
                ))],
                None => vec![
                    step("it loads and plays its first second: change_prove {says, edits} plays a change to the end of the recording and says how its ending changed".into()),
                    ask("game_playtest", json!({}), "whether the game can still be won: its pilot plays it from the start"),
                ],
            }
        }
        "game.try" => match result["reached"] == json!(true) {
            true => vec![ask("input_history", json!({}), "the input that got there, as a recording to keep")],
            false if params.get("until").is_some() => vec![step(format!(
                "the goal was not met in this try: it stood at {} at step {}. Hold the input longer or another way, or ask from a snapshot nearer it (game_snapshot, then game_try {{from}})",
                result["at_end"], result["step"]
            ))],
            false => vec![ask("input_history", json!({}), "the input played, as a recording to keep")],
        },
        "input.history" => vec![step(format!(
            "to keep it: put its `recording` under [input] in the project file and set `replay = {{ steps = {}, checksum = \"0000000000000000\" }}`, then `frost test --write`",
            result["step"]
        ))],
        "copy.make" => vec![step(format!(
            "change the game's files in {}, then change_test {{copy: \"{}\", says}} (or change_prove {{copy, says}}) holds the change to what it says",
            result["folder"].as_str().unwrap_or("its folder"),
            result["copy"].as_str().unwrap_or_default()
        ))],
        "copy.land" => match (result["landed"] == json!(true), result["waits"].is_string()) {
            (true, _) => vec![step("landed: project_undo takes it back; `frost test` holds the game to its run".into())],
            (false, true) => vec![step("the test passes and the change waits for the person to land it".into())],
            (false, false) => vec![ask(
                "change_prove",
                json!({"copy": given("copy"), "says": given("says")}),
                "every part the change moved, and how the run's ending changed",
            )],
        },
        "blame.value" => {
            let mut next = Vec::new();
            if let (Some(file), Some(line)) = (result["writer"]["file"].as_str(), result["writer"]["line"].as_u64()) {
                next.push(step(format!("read {file}:{line}, the line that wrote it")));
            }
            next.push(ask(
                "world_series",
                json!({"entity": given("entity"), "component": given("component"), "field": given("field"), "to": result["step"], "buckets": 20}),
                "how it went over the run up to this step",
            ));
            next
        }
        "blame.input" => result["inputs"].as_array().into_iter().flatten().map(went_next).take(1).collect(),
        _ => Vec::new(),
    }
}

/// The ask after `blame.input`, for the first input it answered.
fn went_next(input: &Value) -> Value {
    match input["went"].as_str().unwrap_or_default() {
        "interface" => ask(
            "ui_tree",
            json!({}),
            "the interface as laid out: the node that took the press, and what it is",
        ),
        "paused" => {
            ask("game_time", json!({"rate": 1}), "the clock is paused: play it, or game_step steps it once")
        }
        "next" => ask("game_step", json!({"steps": 1}), "no step has read it yet"),
        "capture" => ask(
            "input_capture",
            json!({"player": input["player"], "granted": false}),
            "let the pointer go, so its place moves again",
        ),
        "unbound" => step(format!(
            "bind {} to an action under [input.keys] in the project file (input_keys lists what is bound)",
            input["key"].as_str().unwrap_or("the key")
        )),
        _ => ask(
            "graph_uses",
            json!({"kind": "action", "name": input["action"]}),
            "every script line that reads the action",
        ),
    }
}
