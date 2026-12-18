//! `world.series`: one field's value over a stretch of the recording, played again aside,
//! and nothing of the game it is asked of changed.

mod common;

use std::path::{Path, PathBuf};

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

/// The hero's field as world.series is asked for it, with `more` beside.
fn hero(field: &str, more: Value) -> Value {
    let mut asked = json!({"entity": "hero", "component": "Transform", "field": field});
    asked.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    asked
}

/// The hero's x as world.get reads it after a seek to each of `steps`, in a game that
/// only ever goes forward.
fn walked(steps: impl Iterator<Item = u64>) -> Vec<Value> {
    let mut fresh = server();
    let get = json!({"entity": "hero", "component": "Transform"});
    steps
        .map(|step| {
            ask(&mut fresh, "game.seek", json!({"step": step}));
            ask(&mut fresh, "world.get", get.clone())["components"]["Transform"]["x"].clone()
        })
        .collect()
}

#[test]
fn a_field_s_value_at_each_step_is_what_a_seek_there_reads() {
    let mut server = server();
    // The game stands at step 0; the stretch to step 240 is played aside.
    let answer = ask(&mut server, "world.series", hero("x", json!({"to": 240})));
    assert_eq!(
        (&answer["step"], &answer["from"], &answer["to"], &answer["played_from"]),
        (&json!(0), &json!(0), &json!(240), &json!(0))
    );
    let values = answer["values"].as_array().unwrap();
    assert!(values.iter().enumerate().all(|(at, one)| one["step"] == at as u64) && values.len() == 241);
    let told: Vec<Value> = values.iter().map(|one| one["value"].clone()).collect();
    assert_eq!(told, walked(0..=240), "each step's value is the one a seek there reads");
    assert!(told.windows(2).any(|pair| pair[0] != pair[1]), "the hero moves: {told:?}");
    assert!(answer["buckets"].is_null());
    // By its id the same, and where the entity is not, null.
    let id = ask(&mut server, "world.get", json!({"entity": "hero"}))["entity"].clone();
    let by_id = ask(
        &mut server,
        "world.series",
        json!({"entity": id, "component": "Transform", "field": "x", "from": 230, "to": 240}),
    );
    assert_eq!(by_id["values"].as_array().unwrap()[..], values[230..]);
    let gone = json!({"entity": "e4000.0", "component": "Transform", "field": "x", "to": 2});
    let nothing = ask(&mut server, "world.series", gone);
    assert!(nothing["values"].as_array().unwrap().iter().all(|one| one["value"].is_null()), "{nothing}");
}

#[test]
fn a_long_stretch_is_cut_into_buckets_of_the_least_the_most_and_the_last() {
    let mut server = server();
    let cut = ask(&mut server, "world.series", hero("x", json!({"to": 600, "buckets": 4})));
    assert!(cut["values"].is_null());
    let buckets = cut["buckets"].as_array().unwrap();
    let bounds: Vec<(u64, u64)> =
        buckets.iter().map(|one| (one["from"].as_u64().unwrap(), one["to"].as_u64().unwrap())).collect();
    assert_eq!(bounds, [(0, 150), (151, 300), (301, 450), (451, 600)]);
    // Each is what the values of its steps come to.
    for bucket in buckets {
        let stretch = json!({"from": bucket["from"], "to": bucket["to"]});
        let values = ask(&mut server, "world.series", hero("x", stretch))["values"].clone();
        let numbers: Vec<f64> =
            values.as_array().unwrap().iter().map(|one| one["value"].as_f64().unwrap()).collect();
        let least = numbers.iter().copied().fold(f64::INFINITY, f64::min);
        let most = numbers.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert_eq!((bucket["min"].as_f64(), bucket["max"].as_f64()), (Some(least), Some(most)), "{bucket}");
        assert_eq!(bucket["last"].as_f64(), numbers.last().copied(), "{bucket}");
        // Each with the step it was at: the first such step for the least and the most.
        let step_of = |value: f64| {
            values
                .as_array()
                .unwrap()
                .iter()
                .find(|one| one["value"].as_f64() == Some(value))
                .map(|one| one["step"].clone())
        };
        assert_eq!(Some(bucket["min_step"].clone()), step_of(least), "{bucket}");
        assert_eq!(Some(bucket["max_step"].clone()), step_of(most), "{bucket}");
        assert_eq!(bucket["last_step"], bucket["to"], "{bucket}");
    }
    // No more buckets than steps; a list of more than 3,600 steps, a stretch that is
    // none, a count out of bounds and a field the component lacks are refused.
    let few = ask(&mut server, "world.series", hero("x", json!({"from": 10, "to": 12, "buckets": 2000})));
    assert_eq!(few["buckets"].as_array().unwrap().len(), 3);
    for (asked, code, says) in [
        (hero("x", json!({"to": 3600})), "E0413", "at most 3600 values"),
        (hero("x", json!({"from": 9, "to": 8})), "E0413", "no stretch"),
        (hero("x", json!({"to": 36001, "buckets": 10})), "E0413", "no stretch"),
        (hero("x", json!({"buckets": 0})), "E0413", "from 1 to 2000"),
        (hero("height", json!({})), "E0004", ""),
    ] {
        let refused = call(&mut server, "world.series", asked);
        assert_eq!(refused["error"]["data"]["code"], code, "{refused}");
        assert!(refused["error"]["message"].as_str().unwrap().contains(says), "{refused}");
    }
}

#[test]
fn a_series_changes_nothing_of_the_game_it_is_asked_of_and_starts_from_a_proven_keyframe() {
    let mut server = server();
    ask(&mut server, "game.seek", json!({"step": 700}));
    let snapshot = ask(&mut server, "game.snapshot", json!({}))["id"].clone();
    let look = |server: &mut Server| {
        let mut seen = vec![
            ask(server, "game.info", json!({})),
            ask(server, "input.history", json!({})),
            ask(server, "log.since", json!({})),
            ask(server, "audio.requests", json!({})),
            ask(server, "events.since", json!({})),
            ask(server, "world.entities", json!({})),
            ask(server, "profile.steps", json!({"from": 0, "to": 2000, "worst": 0, "buckets": 10})),
            // A seek to where the game is moves nothing, and says what keyframes it keeps.
            ask(server, "game.seek", json!({"step": 700})),
        ];
        // What the profile holds grows with what was measured since; its steps do not.
        seen[6].as_object_mut().unwrap().remove("kept");
        // How long a seek took is the clock's, not the game's.
        seen[7].as_object_mut().unwrap().remove("ms");
        seen
    };
    let before = look(&mut server);
    // No keyframe is proven before a seek back has used one: from step 0.
    let first = ask(&mut server, "world.series", hero("y", json!({"from": 1500, "to": 1600})));
    assert_eq!(first["played_from"], 0);
    assert_eq!(look(&mut server), before, "the game, its log, sound, events, steps and keyframes");

    // Once one is: from the keyframe at or before the stretch, to the same values.
    ask(&mut server, "game.seek", json!({"step": 1800}));
    ask(&mut server, "game.seek", json!({"step": 700}));
    let before = look(&mut server);
    let again = ask(&mut server, "world.series", hero("y", json!({"from": 1500, "to": 1600})));
    assert_eq!((&again["played_from"], &again["values"]), (&json!(1500), &first["values"]));
    assert_eq!(look(&mut server), before);
    // The snapshot taken before is there to go back to.
    ask(&mut server, "game.restore", json!({"id": snapshot}));
}

#[test]
fn in_every_kind_of_game_a_series_from_a_keyframe_is_the_one_from_step_0_and_the_game_goes_on_as_its_twin() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    for name in ["ballast", "platformer", "arena", "breaker", "physics", "shooter"] {
        let game = root.join(name).join("game.toml");
        let open = || Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Write);
        let (mut server, mut twin, mut cold) = (open(), open(), open());
        for server in [&mut server, &mut twin] {
            ask(server, "game.seek", json!({"step": 1000}));
            ask(server, "game.seek", json!({"step": 400}));
        }
        // The thing made last that has a place: what a lane would watch.
        let things = ask(&mut server, "world.entities", json!({"with": ["Transform"]}));
        let last = things["entities"].as_array().unwrap().last().unwrap().clone();
        let thing = if last["name"].is_string() { last["name"].clone() } else { last["id"].clone() };
        let asked = json!({"entity": thing, "component": "Transform", "field": "x", "from": 640, "to": 700});
        let warm = ask(&mut server, "world.series", asked.clone());
        let from_0 = ask(&mut cold, "world.series", asked);
        assert_eq!((&warm["played_from"], &from_0["played_from"]), (&json!(600), &json!(0)), "{name}");
        assert_eq!(warm["values"], from_0["values"], "{name}");
        // The game asked of goes on as one that was never asked, step for step.
        for _ in 0..3 {
            let (one, other) = (
                ask(&mut server, "game.step", json!({"steps": 40})),
                ask(&mut twin, "game.step", json!({"steps": 40})),
            );
            assert_eq!(one["checksum"], other["checksum"], "{name}");
        }
    }
}
