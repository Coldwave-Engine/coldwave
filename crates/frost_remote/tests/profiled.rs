//! What `profile.frame` answers: the last frame that drew a picture, whatever was read
//! since (ask 41), and a step's parts as it was played, however long ago when it is one
//! of the run's slowest (ask 44).

mod common;

use common::{no_adapter, served};
use frost_remote::{Dialect, Server, Trust};
use serde_json::{json, Value};

/// Serves `requests` as a client's lines, one frame each, and returns the replies.
fn serve(server: &mut Server, requests: &[(&str, Value)]) -> Vec<Value> {
    let lines: Vec<String> = requests
        .iter()
        .enumerate()
        .map(|(id, (method, params))| {
            json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
        })
        .collect();
    let mut output = Vec::new();
    server.serve(lines.join("\n").as_bytes(), &mut output).unwrap();
    String::from_utf8(output).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect()
}

#[test]
fn the_frame_told_is_the_last_that_drew_and_reads_do_not_move_it() {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    let before = serve(&mut server, &[("profile.frame", json!({}))]);
    assert_eq!((&before[0]["result"]["frame"], &before[0]["result"]["step"]), (&json!(0), &Value::Null));
    let replies = serve(
        &mut server,
        &[
            ("game.step", json!({"steps": 5})),
            ("frame.capture", json!({})),
            ("game.info", json!({})),
            ("profile.frame", json!({})),
        ],
    );
    if replies[1].get("error").is_some()
        && no_adapter("profile_frame_drawn", &replies[1]["error"]["data"]["code"])
    {
        return;
    }
    let drawn = &replies[3]["result"];
    assert_eq!(drawn["step"], 5, "{drawn}");
    let names: Vec<&str> =
        drawn["spans"].as_array().unwrap().iter().filter_map(|span| span["name"].as_str()).collect();
    assert!(names.contains(&"render.build"), "the drawing is in it: {names:?}");
    let counted = drawn["counters"].as_array().unwrap().iter().any(|counter| counter["name"] == "draw_calls");
    assert!(counted, "{drawn}");
    // Steps and reads that draw nothing leave it as it was.
    let later = serve(
        &mut server,
        &[("game.step", json!({"steps": 3})), ("game.info", json!({})), ("profile.frame", json!({}))],
    );
    assert_eq!(&later[2]["result"], drawn);
    let wrong =
        serve(&mut server, &[("profile.frame", json!({"step": 0})), ("profile.frame", json!({"step": "x"}))]);
    for reply in &wrong {
        assert!(reply["error"].to_string().contains("1 or more"), "{reply}");
    }
}

#[test]
fn the_slowest_step_keeps_its_parts_as_played_past_the_minute() {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    // More than a minute of steps, so the first are older than the records kept.
    let replies = serve(
        &mut server,
        &[
            ("game.step", json!({"steps": 3_700})),
            ("profile.steps", json!({"from": 1, "buckets": 1})),
            ("profile.steps", json!({"from": 1, "to": 100, "worst": 60})),
        ],
    );
    let slowest = &replies[1]["result"]["buckets"][0];
    let step = slowest["step"].as_u64().unwrap();
    let asked = serve(&mut server, &[("profile.frame", json!({"step": step}))]);
    let told = &asked[0]["result"];
    assert_eq!(
        (&told["step"], &told["recorded"], &told["ms"]),
        (&json!(step), &json!(true), &slowest["ms"]),
        "{told}"
    );
    assert!(told["spans"].as_array().is_some_and(|spans| spans[0]["name"] == "step"), "{told}");
    // Of the first hundred, older than the minute, only those among the run's sixteen
    // slowest keep their parts; each is told the same by profile.frame.
    let old = replies[2]["result"]["worst"].as_array().unwrap();
    let kept: Vec<&Value> = old.iter().filter(|detail| !detail["spans"].is_null()).collect();
    assert!(kept.len() <= frost_profile::WORST, "{} kept", kept.len());
    for detail in kept {
        let asked = serve(&mut server, &[("profile.frame", json!({"step": detail["step"]}))]);
        assert_eq!(
            (&asked[0]["result"]["spans"], &asked[0]["result"]["recorded"]),
            (&detail["spans"], &json!(true))
        );
    }
}

/// The counters of the picture in step `step`'s record, as profile.steps tells them.
fn drawn_counters(server: &mut Server, step: u64) -> Vec<(String, u64)> {
    let told = serve(server, &[("profile.steps", json!({"from": step, "to": step, "spans": true}))]);
    let counters = told[0]["result"]["steps"][0]["counters"].as_object().cloned().unwrap_or_default();
    let mut drawn: Vec<(String, u64)> = counters
        .into_iter()
        .filter(|(name, _)| ["draw_calls", "quads", "instance_bytes"].contains(&name.as_str()))
        .map(|(name, value)| (name, value.as_u64().unwrap()))
        .collect();
    drawn.sort();
    drawn
}

#[test]
fn a_paused_step_drawn_three_times_tells_one_pictures_counters_and_each_step_its_own() {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    let first = serve(&mut server, &[("game.step", json!({"steps": 5})), ("frame.capture", json!({}))]);
    if first[1].get("error").is_some()
        && no_adapter("paused_step_counters", &first[1]["error"]["data"]["code"])
    {
        return;
    }
    let once = drawn_counters(&mut server, 5);
    assert_eq!(once.len(), 3, "draw_calls, quads and instance_bytes are counted: {once:?}");
    // The first picture is drawn twice to be read back; its frame counts it once, as the step does.
    let frame = serve(&mut server, &[("profile.frame", json!({}))]);
    let draws = frame[0]["result"]["counters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "draw_calls")
        .cloned();
    let step_draws = once.iter().find(|(name, _)| name == "draw_calls").map(|(_, n)| *n);
    assert_eq!(draws.and_then(|c| c["value"].as_u64()), step_draws, "{frame:?}");
    for _ in 0..2 {
        serve(&mut server, &[("frame.capture", json!({}))]);
        assert_eq!(drawn_counters(&mut server, 5), once, "drawn again, the step still tells one picture");
    }
    // And one picture's time: its building ran once, as the step tells it.
    let told = serve(&mut server, &[("profile.steps", json!({"from": 5, "to": 5, "spans": true}))]);
    let spans = told[0]["result"]["steps"][0]["spans"].as_array().unwrap().clone();
    let built: Vec<&Value> = spans.iter().filter(|span| span["name"] == "render.build").collect();
    assert!(built.iter().all(|span| span["count"] == 1) && !built.is_empty(), "{spans:?}");
    // The next step keeps its own picture's, and step 5 keeps what it had.
    serve(
        &mut server,
        &[("game.step", json!({"steps": 1})), ("frame.capture", json!({})), ("frame.capture", json!({}))],
    );
    let next = drawn_counters(&mut server, 6);
    assert_eq!(next.len(), 3, "{next:?}");
    assert_eq!(drawn_counters(&mut server, 5), once);
}

#[test]
fn an_answer_with_nothing_in_it_says_why_and_a_replayed_step_says_its_time_is_not_wall_time() {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    let replies = serve(
        &mut server,
        &[
            ("game.step", json!({"steps": 20})),
            ("profile.frame", json!({})),
            ("profile.frame", json!({"step": 500})),
            ("game.seek", json!({"step": 5})),
            ("game.seek", json!({"step": 15})),
            ("profile.frame", json!({"step": 12})),
            ("profile.steps", json!({"from": 1, "to": 15})),
        ],
    );
    let undrawn = &replies[1]["result"];
    assert!(undrawn["why"].as_str().unwrap().starts_with("no frame drew a picture"), "{undrawn}");
    let unplayed = &replies[2]["result"];
    assert!(unplayed["why"].as_str().unwrap().contains("has not been played"), "{unplayed}");
    let replayed = &replies[5]["result"];
    if replayed["replayed"] == true {
        assert!(replayed["note"].as_str().unwrap().contains("not wall time"), "{replayed}");
    }
    let steps = &replies[6]["result"];
    assert!(steps["load"]["cores"].as_u64().unwrap() >= 1, "{steps}");
    let replays = steps["steps"].as_array().unwrap().iter().filter(|row| row["replayed"] == true).count();
    match replays {
        0 => {}
        _ => assert!(steps["note"].as_str().unwrap().contains("replayed"), "{steps}"),
    }
}

#[test]
fn empty_profile_ranges_name_a_call_that_creates_measurements() {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    let replies = serve(
        &mut server,
        &[
            ("profile.frames", json!({"from": 10000000})),
            ("profile.steps", json!({"from": 10000000})),
            ("profile.steps", json!({"from": 10000000, "buckets": 5})),
            ("profile.summary", json!({"from": 10000000})),
        ],
    );
    for reply in replies {
        let result = &reply["result"];
        assert_eq!(result["next"][0]["tool"], "game_step", "{reply}");
        assert_eq!(result["next"][0]["args"]["steps"], 600, "{reply}");
        assert!(result["next"][0]["why"].as_str().unwrap().contains("No measurements"));
    }
}
