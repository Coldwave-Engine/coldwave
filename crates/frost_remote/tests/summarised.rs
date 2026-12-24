//! `profile.summary`, `profile.spikes` and `profile.watch`: what the profiler keeps,
//! answered for a reader, and a long poll for the next spike.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::time::{Duration, Instant};

use common::{auth, no_adapter, served};
use frost_remote::{Dialect, Listener, Server, Trust};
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

/// A step and a picture of it, `frames` times: each request one frame of the profiler.
fn drawn(frames: usize) -> Vec<(&'static str, Value)> {
    (0..frames).flat_map(|_| [("game.step", json!({"steps": 1})), ("frame.capture", json!({}))]).collect()
}

#[test]
fn a_summary_names_the_bound_ranks_the_costs_and_says_what_changed() {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    let empty = serve(&mut server, &[("profile.summary", json!({}))]);
    assert_eq!(empty[0]["result"]["frames"], 0, "{}", empty[0]);
    let replies = serve(&mut server, &drawn(40));
    if replies[1].get("error").is_some()
        && no_adapter("profile_summary", &replies[1]["error"]["data"]["code"])
    {
        return;
    }
    let asked = serve(&mut server, &[("profile.summary", json!({})), ("profile.summary", json!({}))]);
    let summary = &asked[0]["result"];
    assert!(summary["frames"].as_u64().unwrap() >= 80, "{summary}");
    let text = summary["text"].as_str().unwrap();
    assert!(text.starts_with("Frames "), "{text}");
    assert!(["cpu", "gpu", "vsync"].contains(&summary["bound"].as_str().unwrap()), "{summary}");
    let top = summary["top"].as_array().unwrap();
    assert!(!top.is_empty() && top.len() <= 8, "{summary}");
    let ranked: Vec<f64> = top.iter().map(|cost| cost["ms"].as_f64().unwrap()).collect();
    assert!(ranked.windows(2).all(|pair| pair[0] >= pair[1]), "largest first: {ranked:?}");
    assert!(top.iter().all(|cost| ["cpu", "gpu"].contains(&cost["kind"].as_str().unwrap())));
    assert!(summary["counters"]["draw_calls"].as_u64().unwrap() > 0, "{summary}");
    // The card's time is there, or why it is not: never a 0 in its place.
    match summary["frame"]["gpu_ms"].as_f64() {
        Some(gpu) => assert!(gpu > 0.0 && summary["gpu_unavailable"].is_null(), "{summary}"),
        None => assert!(summary["gpu_unavailable"].is_string(), "{summary}"),
    }
    assert!(
        summary.to_string().len() <= frost_remote::profiling::ANSWER_BYTES,
        "{} bytes",
        summary.to_string().len()
    );
    // A second summary says what changed since the first.
    assert!(
        asked[1]["result"]["text"].as_str().unwrap().contains("Since the summary before"),
        "{}",
        asked[1]
    );
}

#[test]
fn spikes_have_a_cause_and_a_reason_and_since_hears_only_what_is_new() {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    // Any frame over the median is a spike, so a run of ordinary frames has some.
    let set = serve(&mut server, &[("profile.watch", json!({"ratio": 1.0, "budget_ms": 0}))]);
    assert_eq!(set[0]["result"], json!({"ratio": 1.0, "budget_ms": 0.0, "held_to_ms": 0.0}));
    let replies = serve(&mut server, &drawn(80));
    if replies[1].get("error").is_some() && no_adapter("profile_spikes", &replies[1]["error"]["data"]["code"])
    {
        return;
    }
    // No frame is a spike from here on, so what is kept stays still while it is asked of: a
    // spike is over its budget, and none of these frames takes a million seconds. (A ratio
    // does not say so: a loaded machine holds a frame of 0.4 ms up for 500 ms, 1,200 times.)
    let asked = serve(
        &mut server,
        &[("profile.watch", json!({"budget_ms": 1e9})), ("profile.spikes", json!({"worst": 32}))],
    );
    let answer = &asked[1]["result"];
    let spikes = answer["spikes"].as_array().unwrap();
    assert!(!spikes.is_empty(), "{answer}");
    let causes = ["game_work", "gpu", "loading", "one_off", "cpu", "present", "outside"];
    for spike in spikes {
        assert!(causes.contains(&spike["cause"].as_str().unwrap()), "{spike}");
        assert!(!spike["why"].as_str().unwrap().is_empty(), "{spike}");
        assert!(spike["ratio"].as_f64().unwrap() >= 1.0, "{spike}");
    }
    // The default answer, three spikes, within the bytes an agent's answer is held to.
    let five = serve(&mut server, &[("profile.spikes", json!({}))]);
    let bytes = five[0]["result"].to_string().len();
    assert!(bytes <= frost_remote::profiling::ANSWER_BYTES, "{bytes} bytes: {}", five[0]);
    let latest = answer["latest"].as_u64().unwrap();
    let after = serve(&mut server, &[("profile.spikes", json!({"since": latest}))]);
    assert_eq!(after[0]["result"]["count"], 0, "{}", after[0]);
    assert!(after[0]["result"]["text"].as_str().unwrap().starts_with("No spike since"));
    let wrong = serve(
        &mut server,
        &[
            ("profile.watch", json!({"ratio": 0.5})),
            ("profile.watch", json!({"budget_ms": -1})),
            ("profile.spikes", json!({"worst": 33})),
        ],
    );
    for reply in &wrong {
        assert!(reply.get("error").is_some(), "{reply}");
    }
    // null puts back the display's budget.
    let back = serve(&mut server, &[("profile.watch", json!({"budget_ms": null}))]);
    assert_eq!(back[0]["result"]["budget_ms"], Value::Null);
}

#[test]
fn a_slow_step_played_again_is_told_the_game_s_and_a_frame_held_up_beside_it_the_machine_s() {
    use frost_profile::Whose;
    // Step 70 sorts a long table: one call, so no more work is counted for the time it takes.
    let script = "function step(dt)\n    state.n = (state.n or 0) + 1\n    if state.n == 70 then\n        local list = table.create(1500, 0)\n        for i = 1, 1500 do list[i] = string.rep(\"x\", 20000) .. (i * 7919) % 1511 end\n        table.sort(list)\n    end\nend\n";
    let files = vec![
        ("game.toml".to_owned(), b"scene = \"scene.toml\"\nscripts = [\"a.luau\"]\n".to_vec()),
        ("scene.toml".to_owned(), b"[ant]\nTransform = { x = 10 }\n".to_vec()),
        ("a.luau".to_owned(), script.as_bytes().to_vec()),
    ];
    let mut session = frost_remote::Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
    frost_profile::spike_rule(frost_profile::Rule { ratio: 2.0, budget_ns: Some(3_000_000) });
    for step in 1..=100 {
        session.step_recorded().unwrap();
        if let Err(error) = session.draw_as_played() {
            assert!(no_adapter("play_again", &json!(error.code())), "{error}");
            return;
        }
        session.wait_for_device();
        if step == 85 {
            std::thread::sleep(Duration::from_millis(200));
        }
        frost_profile::end_frame();
    }
    let before = frost_profile::step_times(99).unwrap();
    let whose = |session: &mut frost_remote::Session, step: u64| {
        let spikes = frost_profile::spikes();
        let spike = spikes.into_iter().find(|spike| spike.row.steps == Some((step, step)));
        frost_remote::profiling::play_again(session, spike.expect("a spike")).unwrap()
    };
    assert_eq!(whose(&mut session, 85), Some(Whose::Machine));
    assert_eq!(whose(&mut session, 70), Some(Whose::Game));
    let told = frost_remote::profiling::spikes_answer(0, 3);
    assert_eq!(
        (&told["spikes"][0]["whose"], &told["spikes"][0]["steps"]),
        (&json!("game"), &json!([70, 70]))
    );
    assert!(told["spikes"][0]["again_ms"].as_f64().unwrap() > 0.0, "{told}");
    // What was played again is nowhere in the profile.
    assert_eq!(frost_profile::step_times(99).unwrap(), before);
}

#[test]
fn a_spike_request_that_may_wait_is_answered_at_once_on_its_own_streams() {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    let started = Instant::now();
    let replies = serve(&mut server, &[("profile.spikes", json!({"since": 1_000_000, "wait_ms": 60_000}))]);
    assert_eq!(replies[0]["result"]["count"], 0);
    // At once, not after the minute it may wait: half of it is no measure of the machine.
    assert!(started.elapsed() < Duration::from_secs(30), "nothing runs the game between requests here");
}

#[test]
fn a_spike_request_that_may_wait_waits_beside_a_running_game_until_its_time_is_up() {
    let listener = Listener::bind(0).unwrap();
    let (port, token) = (listener.port().unwrap(), listener.token().to_owned());
    let inbox = listener.into_inbox();
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    let client = std::thread::spawn(move || {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        auth(&mut stream, &mut reader, &token);
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": "profile.spikes", "params": {"since": 1_000_000, "wait_ms": 300}});
        let sent = Instant::now();
        stream.write_all(format!("{request}\n").as_bytes()).unwrap();
        let mut reply = String::new();
        reader.read_line(&mut reply).unwrap();
        (sent.elapsed(), serde_json::from_str::<Value>(&reply).unwrap())
    });
    // The window's loop: each turn answers what has come and wakes what waited.
    while !client.is_finished() {
        inbox.answer(&mut server, Duration::from_millis(2));
        std::thread::sleep(Duration::from_millis(5));
    }
    let (took, reply) = client.join().unwrap();
    assert_eq!(reply["result"]["count"], 0, "{reply}");
    assert!(took >= Duration::from_millis(250), "it waited: {took:?}");
    assert!(took < Duration::from_secs(5), "and no longer than asked: {took:?}");
}

/// Ballast, served, played `steps` steps; and its flame graph of them.
fn flame_of(steps: u64, params: Value) -> Value {
    let game = common::fixtures().join("../ballast/game.toml");
    let session = frost_remote::Session::load(&game).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    let replies = serve(&mut server, &[("game.step", json!({"steps": steps})), ("profile.flame", params)]);
    replies[1]["result"].clone()
}

#[test]
fn the_work_flame_graph_is_the_same_every_run_and_a_diff_of_one_stretch_with_itself_is_nothing() {
    let first = std::thread::spawn(|| flame_of(300, json!({"from": 1, "to": 300}))).join().unwrap();
    let again = std::thread::spawn(|| flame_of(300, json!({"from": 1, "to": 300}))).join().unwrap();
    let work = first["work"].as_array().unwrap();
    assert!(!work.is_empty(), "{first}");
    assert_eq!(first["work"], again["work"], "sampled by work, not by a clock");
    assert!(work.iter().all(|node| node["name"].as_str().unwrap().contains(".luau:")), "{first}");
    assert!(first["time"].as_array().unwrap().iter().any(|node| node["name"] == "step"), "{first}");
    let same = flame_of(300, json!({"from": 1, "to": 150, "against": {"from": 1, "to": 150}}));
    assert!(same["text"].as_str().unwrap().contains("the same, line for line"), "{same}");
    assert!(same["work"].as_array().unwrap().iter().all(|node| node["was"] == node["total"]), "{same}");
}

/// A ball moved a unit a step; from step `from` on, also adds up 1 to 400 in a local,
/// which changes nothing of the world.
fn worker(from: u32) -> String {
    format!(
        "function step(dt)\n    local ball = find(\"ball\")\n    state.n = (state.n or 0) + 1\n    if state.n >= {from} then local s = 0 for i = 1, 400 do s += i end end\n    set(ball, \"Transform\", \"x\", get(ball, \"Transform\", \"x\") + 1)\nend\n"
    )
}

#[test]
fn a_b_compares_two_versions_on_the_same_steps_work_exactly_and_time_as_pairs() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_profile_ab");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("more")).unwrap();
    let game = folder.join("game.toml");
    std::fs::write(&game, "scene = \"s.toml\"\nscripts = [\"go.luau\"]\n").unwrap();
    std::fs::write(folder.join("s.toml"), "[ball]\nTransform = { x = 0, y = 0 }\n").unwrap();
    std::fs::write(folder.join("go.luau"), worker(100_000)).unwrap();
    std::fs::write(folder.join("more/go.luau"), worker(50)).unwrap();
    let mut server =
        Server::new(frost_remote::Session::load(&game).unwrap(), Dialect::Protocol, Trust::Trusted);
    let more = folder.join("more").to_string_lossy().into_owned();
    let replies = serve(
        &mut server,
        &[
            ("profile.ab", json!({"steps": 200, "rounds": 1})),
            ("profile.ab", json!({"b": {"folder": more}, "steps": 200, "rounds": 2})),
            ("profile.ab", json!({"b": {"copy": 3}})),
        ],
    );
    let same = &replies[0]["result"];
    assert_eq!((&same["identical"], &same["exact"]["first_step"]), (&json!(true), &Value::Null), "{same}");
    assert_eq!(same["exact"]["work"][0], same["exact"]["work"][1]);
    let more = &replies[1]["result"];
    assert_eq!(more["identical"], true, "the loop changes no world: {more}");
    assert_eq!(more["exact"]["first_step"], 50, "{more}");
    let work = more["exact"]["work"].as_array().unwrap();
    assert!(work[1].as_u64().unwrap() > work[0].as_u64().unwrap() + 100 * 400, "{more}");
    assert!(
        more["exact"]["lines"].as_array().unwrap().iter().any(|line| line["at"] == "go.luau:4"),
        "{more}"
    );
    assert!(
        more["text"].as_str().unwrap().contains("play the same world at every one of 200 steps"),
        "{more}"
    );
    assert!(replies[2].get("error").is_some(), "{}", replies[2]);
}
