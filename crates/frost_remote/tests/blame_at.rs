//! `blame.value {step}`: who wrote a value as it stood at another step than the one the
//! game stands at, from the moments the session kept and the recording, with the game
//! that is served left where it was.

mod common;

use std::path::{Path, PathBuf};
use std::time::Instant;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn ballast() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ballast/game.toml")
}

fn server() -> Server {
    Server::new(Session::load(&ballast()).unwrap(), Dialect::Protocol, Trust::Write)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = call(server, method, params);
    assert!(reply["error"].is_null(), "{method}: {reply}");
    reply["result"].clone()
}

/// The hero's field as blame.value is asked for it, with `more` beside.
fn hero(field: &str, more: Value) -> Value {
    let mut asked = json!({"entity": "hero", "component": "Transform", "field": field, "history": 8});
    asked.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    asked
}

/// Where the served game stands: its step and its checksum.
fn standing(server: &mut Server) -> (Value, Value) {
    let info = ask(server, "game.info", json!({}));
    let sum = ask(server, "world.checksum", json!({}));
    (info["step"].clone(), sum["checksum"].clone())
}

/// What blame.value says at `step` in a game that went there with blame on: the answer
/// an answer at another step is held to, without what only an answer at a step says.
fn there(step: u64, field: &str) -> Value {
    let mut fresh = server();
    ask(&mut fresh, "blame.on", json!({}));
    ask(&mut fresh, "game.seek", json!({"step": step}));
    ask(&mut fresh, "blame.value", hero(field, json!({})))
}

fn without_where(mut answer: Value) -> Value {
    let said = answer.as_object_mut().unwrap();
    said.remove("played_from");
    said.remove("recording");
    answer
}

#[test]
fn a_value_at_a_kept_step_is_what_blame_says_standing_there_and_the_game_stays() {
    let mut server = server();
    ask(&mut server, "blame.on", json!({}));
    ask(&mut server, "game.seek", json!({"step": 1500}));
    let before = standing(&mut server);
    // Hero is a thing of room 2 at step 1500 and of room 1 at step 640: another entity,
    // found by its name at the step asked.
    for (step, field) in [(640, "x"), (1234, "y"), (1499, "x")] {
        let answer = ask(&mut server, "blame.value", hero(field, json!({"step": step})));
        assert_eq!(answer["step"], json!(step), "{answer}");
        assert_eq!(answer["recording"], json!(true), "{answer}");
        assert!(answer["played_from"].as_u64().unwrap() <= step, "{answer}");
        assert_eq!(without_where(answer), there(step, field));
        assert_eq!(standing(&mut server), before, "the served game did not move");
    }
    // The step the game stands at is the game as it stands, played from nowhere.
    let now = ask(&mut server, "blame.value", hero("x", json!({"step": 1500})));
    assert_eq!(now["played_from"], Value::Null, "{now}");
    assert_eq!(without_where(now), without_where(ask(&mut server, "blame.value", hero("x", json!({})))));
}

#[test]
fn a_value_at_a_step_needs_no_blame_on_and_is_whole() {
    let mut server = server();
    ask(&mut server, "game.seek", json!({"step": 700}));
    let before = standing(&mut server);
    // Without blame on there is nothing kept to start from: the recording is played
    // from its files, every write kept from the first.
    let answer = ask(&mut server, "blame.value", hero("x", json!({"step": 300})));
    assert_eq!(answer["played_from"], json!(0), "{answer}");
    assert_eq!(answer["since"], json!(0), "{answer}");
    assert_eq!(without_where(answer), there(300, "x"));
    assert_eq!(standing(&mut server), before);
    // Blame is as it was: off.
    let refused = call(&mut server, "blame.value", hero("x", json!({})));
    assert_eq!(refused["error"]["data"]["code"], "E0432", "{refused}");
    // A step past what the protocol plays is refused.
    let far = call(&mut server, "blame.value", hero("x", json!({"step": 10_000_000_000u64})));
    assert_eq!(far["error"]["data"]["code"], "E0413", "{far}");
    // A name no thing has at that step is said so, as at the step the game stands at.
    let none = call(
        &mut server,
        "blame.value",
        json!({"entity": "nobody", "component": "Transform", "field": "x", "step": 5}),
    );
    assert!(none["error"].is_object(), "{none}");
    assert_eq!(standing(&mut server), before);
}

/// Under 50 ms for every selected step within the kept window: best of at most
/// thirty asks per step, stopping on the first passing sample.
#[test]
#[ignore]
fn a_value_at_a_kept_step_of_ballast_is_answered_within_its_budget() {
    let mut server = server();
    ask(&mut server, "blame.on", json!({}));
    ask(&mut server, "game.seek", json!({"step": 2009}));
    // The first answer proves the moment it starts from; the rest are timed.
    ask(&mut server, "blame.value", hero("x", json!({"step": 1})));
    let mut took = Vec::new();
    for step in (5..2009).step_by(97) {
        let mut best = f64::INFINITY;
        for _ in 0..30 {
            let started = Instant::now();
            let answer = ask(&mut server, "blame.value", hero("x", json!({"step": step})));
            best = best.min(started.elapsed().as_secs_f64() * 1000.0);
            assert!(answer["played_from"].as_u64().unwrap() <= step, "{answer}");
            if best < 50.0 {
                break;
            }
        }
        println!("kept step {step}, best of at most 30: {best:.1} ms");
        took.push(best);
    }
    took.sort_by(f64::total_cmp);
    let (median, worst) = (took[took.len() / 2], took[took.len() - 1]);
    println!(
        "blame.value at a kept step of Ballast: {} asks (each best of at most 30), median {median:.1} ms, worst {worst:.1} ms",
        took.len()
    );
    assert!(worst < 50.0, "the worst took {worst:.1} ms");
}
