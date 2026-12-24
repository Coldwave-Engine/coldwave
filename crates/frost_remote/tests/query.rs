//! `world.query`, `profile.frames` and `profile.steps`: one call for a question about
//! many entities, for what a range of frames took, and for what each step took.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

fn server() -> Server {
    let project = "scene = \"scene.toml\"\nscripts = [\"play.luau\"]\n\n[components]\nFoe = { health = 3, boss = false, kind = \"\" }\nDead = {}\n";
    let scene = "[ant]\nTransform = { x = 10 }\nFoe = { health = 1, kind = \"ant\" }\n\n\
                 [bee]\nTransform = { x = 20 }\nFoe = { health = 2, kind = \"bee\" }\nDead = {}\n\n\
                 [cat]\nTransform = { x = 30.5 }\nFoe = { health = 9, boss = true, kind = \"cat\" }\n\n\
                 [door]\nTransform = { x = 40 }\n";
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("scene.toml".to_owned(), scene.as_bytes().to_vec()),
        ("play.luau".to_owned(), b"function step(dt) end\n".to_vec()),
    ];
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, Trust::Write)
}

fn found(reply: &Value) -> Vec<&str> {
    reply["result"]["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| entity["name"].as_str().unwrap())
        .collect()
}

#[test]
fn a_query_finds_entities_by_components_and_values_and_reads_what_was_asked() {
    let mut server = server();
    let foes = call(&mut server, "world.query", json!({"with": ["Foe"]}));
    assert_eq!((found(&foes), &foes["result"]["total"]), (vec!["ant", "bee", "cat"], &json!(3)));
    // Left out, `fields` is every field of the `with` components, as world.get gives them.
    assert_eq!(
        foes["result"]["entities"][0],
        json!({"id": "e0.0", "name": "ant", "components": {"Foe": {"health": 1, "boss": false, "kind": "ant"}}})
    );

    let alive = call(&mut server, "world.query", json!({"with": ["Foe"], "without": ["Dead"]}));
    assert_eq!(found(&alive), ["ant", "cat"]);

    let conditions = [
        (json!([{"field": "Foe.health", "op": ">=", "value": 2}]), vec!["bee", "cat"]),
        (json!([{"field": "Foe.health", "op": "<", "value": 2}]), vec!["ant"]),
        (json!([{"field": "Foe.health", "value": 2}]), vec!["bee"]),
        (json!([{"field": "Foe.kind", "op": "!=", "value": "bee"}]), vec!["ant", "cat"]),
        (json!([{"field": "Foe.boss", "value": true}]), vec!["cat"]),
        (json!([{"field": "Transform.x", "op": ">", "value": 30}]), vec!["cat", "door"]),
        (
            json!([{"field": "Transform.x", "op": "<=", "value": 30.5}, {"field": "Foe.health", "op": ">", "value": 1}]),
            vec!["bee", "cat"],
        ),
    ];
    for (conditions, expected) in conditions {
        let reply = call(&mut server, "world.query", json!({"where": conditions}));
        assert_eq!(found(&reply), expected, "{conditions}");
    }

    // Only the fields named, and only of components the entity has.
    let read = call(
        &mut server,
        "world.query",
        json!({"with": ["Transform"], "fields": ["Transform.x", "Foe.kind"], "where": [{"field": "Transform.x", "op": ">", "value": 25}]}),
    );
    assert_eq!(
        read["result"]["entities"],
        json!([
            {"id": "e2.0", "name": "cat", "components": {"Transform": {"x": 30.5}, "Foe": {"kind": "cat"}}},
            {"id": "e3.0", "name": "door", "components": {"Transform": {"x": 40.0}}},
        ])
    );

    // `limit` cuts the list, not the count.
    let some = call(&mut server, "world.query", json!({"limit": 2, "fields": []}));
    assert_eq!((found(&some).len(), &some["result"]["total"]), (2, &json!(4)));
    assert_eq!(some["result"]["entities"][0]["components"], json!({}));
}

#[test]
fn a_query_that_cannot_be_answered_says_what_to_send() {
    let mut server = server();
    let cases = [
        (json!({"with": ["Fo"]}), "E0415"),
        (
            json!({"where": [{"field": "Foe.heal", "value": 1}]}),
            "`Foe` has no field \"heal\". Its fields: boss, health, kind.",
        ),
        (json!({"where": [{"field": "Foe", "value": 1}]}), "the `where` on \"Foe\" names no field."),
        (json!({"where": [{"value": 1}]}), "a `where` has no \"field\"."),
        (json!({"where": [{"field": "Foe.health"}]}), "the `where` on \"Foe.health\" has no \"value\"."),
        (
            json!({"where": [{"field": "Foe.health", "op": "~", "value": 1}]}),
            "has an \"op\" that is not one.",
        ),
        (
            json!({"where": [{"field": "Foe.kind", "op": "<", "value": "b"}]}),
            "\"Foe.kind\" cannot be compared with `< \"b\"`.",
        ),
        (
            json!({"where": [{"field": "Foe.health", "value": "2"}]}),
            "\"Foe.health\" cannot be compared with `= \"2\"`.",
        ),
        (json!({"fields": ["Foe.heal"]}), "`Foe` has no field \"heal\"."),
    ];
    for (params, expected) in cases {
        let reply = call(&mut server, "world.query", params.clone());
        let message =
            reply["error"]["message"].as_str().unwrap_or_else(|| panic!("{params} was answered: {reply}"));
        assert!(message.contains(expected), "{params}: {message}");
        assert!(message.starts_with("E0413: world.query: ") || message.starts_with("E0415"), "{message}");
    }
}

#[test]
fn a_range_of_frames_is_summed_up_per_span() {
    // Without a window a frame is one request: five steps are frames 2 to 6, and the
    // script runs in each of them and in no other.
    let mut requests = vec![json!({"jsonrpc": "2.0", "id": 0, "method": "profile.frames"})];
    requests.extend((1..=5).map(|id| json!({"jsonrpc": "2.0", "id": id, "method": "game.step"})));
    requests.push(json!({"jsonrpc": "2.0", "id": 6, "method": "profile.frames"}));
    requests.push(
        json!({"jsonrpc": "2.0", "id": 7, "method": "profile.frames", "params": {"from": 5, "to": 99}}),
    );
    requests
        .push(json!({"jsonrpc": "2.0", "id": 8, "method": "profile.frames", "params": {"from": 1, "to": 1}}));
    let input: String = requests.iter().map(|request| format!("{request}\n")).collect();
    let mut output = Vec::new();
    server().serve(input.as_bytes(), &mut output).unwrap();
    let replies: Vec<Value> =
        String::from_utf8(output).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();

    let none = json!({
        "from": 0, "to": 0, "kept": 3600, "median_ms": 0.0, "max_ms": 0.0, "spans": [],
        "gpu": null, "present": null, "missed": 0, "passes": [],
        "next": [{"tool": "game_step", "args": {"steps": 600}, "why": "No measurements are kept in this range. Play ten seconds, then ask for the recent range."}],
    });
    assert_eq!(replies[0]["result"], none, "no frame has finished");
    let script = |reply: &Value| {
        let spans = reply["result"]["spans"].as_array().unwrap();
        spans.iter().find(|span| span["name"] == "script play.luau").cloned()
    };
    let all = &replies[6]["result"];
    assert_eq!((&all["from"], &all["to"]), (&json!(1), &json!(6)));
    let stepped = script(&replies[6]).unwrap();
    assert_eq!(stepped["frames"], 5);
    assert!(stepped["median_ms"].as_f64().unwrap() <= stepped["max_ms"].as_f64().unwrap(), "{stepped}");
    assert!(all["median_ms"].as_f64().unwrap() <= all["max_ms"].as_f64().unwrap(), "{all}");

    // Frames 5 to 7 (the range is cut to those there are): steps in 5 and 6, a read in 7.
    let part = &replies[7]["result"];
    assert_eq!(
        (&part["from"], &part["to"], &script(&replies[7]).unwrap()["frames"]),
        (&json!(5), &json!(7), &json!(2))
    );
    assert_eq!(script(&replies[8]), None, "frame 1 was the first read: no script ran");
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = call(server, method, params);
    assert!(reply["error"].is_null(), "{method}: {reply}");
    reply["result"].clone()
}

/// The steps an answer of `profile.steps` lists.
fn listed(answer: &Value) -> Vec<u64> {
    answer["steps"].as_array().unwrap().iter().map(|step| step["step"].as_u64().unwrap()).collect()
}

/// One span of a step's record.
fn span<'a>(record: &'a Value, name: &str) -> Option<&'a Value> {
    record["spans"].as_array().unwrap().iter().find(|span| span["name"] == name)
}

#[test]
fn each_step_is_told_with_what_it_took_and_the_slowest_with_where_the_time_went() {
    let mut server = server();
    // What is kept is said apart from what was asked; it grows as steps run. The
    // machine's load, and a note when it is busy, are the machine's, not the game's.
    let asked = |server: &mut Server, params: Value| {
        let mut answer = ask(server, "profile.steps", params);
        let fields = answer.as_object_mut().unwrap();
        assert!(fields.remove("load").is_some_and(|load| load["cores"].as_u64() >= Some(1)));
        let note = fields.remove("note");
        assert!(note.is_some_and(|note| note.is_null() || note.is_string()));
        answer.as_object_mut().unwrap().remove("kept").map(|_| answer).unwrap()
    };
    let none = json!({"step": 0, "from": 0, "to": 0, "steps": [], "buckets": null, "worst": [], "totals": null,
        "next": [{"tool": "game_step", "args": {"steps": 600}, "why": "No measurements are kept in this range. Play ten seconds, then ask for the recent range."}]});
    assert_eq!(asked(&mut server, json!({})), none, "no step has run");

    ask(&mut server, "game.step", json!({"steps": 5}));
    let all = ask(&mut server, "profile.steps", json!({}));
    assert_eq!(
        (listed(&all), &all["from"], &all["to"], &all["step"]),
        (vec![1, 2, 3, 4, 5], &json!(1), &json!(5), &json!(5))
    );
    // A step of the list is its number, its time and how it ran, and nothing more.
    assert_eq!(all["steps"][0].as_object().unwrap().keys().collect::<Vec<_>>(), ["ms", "replayed", "step"]);
    // The slowest first, each with its stages and its script.
    let worst = all["worst"].as_array().unwrap();
    let times: Vec<f64> = worst.iter().map(|step| step["ms"].as_f64().unwrap()).collect();
    assert!(worst.len() == 5 && times.windows(2).all(|pair| pair[0] >= pair[1]), "{times:?}");
    for record in worst {
        for name in ["step", "input", "ui", "physics", "scripts", "animation", "events", "script play.luau"] {
            assert_eq!(span(record, name).map(|span| &span["count"]), Some(&json!(1)), "{name}: {record}");
        }
        let (whole, scripts) =
            (&span(record, "step").unwrap()["ms"], &span(record, "scripts").unwrap()["ms"]);
        assert_eq!(&record["ms"], whole, "a step's time is the time inside it");
        assert!(scripts.as_f64() <= whole.as_f64(), "{record}");
        assert_eq!(
            (&record["stopped"], &record["replayed"], &record["counters"]),
            (&json!(false), &json!(false), &json!({"script_work": 1, "script_work play.luau": 1})),
            "a step() with nothing in it is one unit of work: the call"
        );
    }

    // A range is cut to the steps there are; asked to, each step of it has its spans.
    let part = ask(&mut server, "profile.steps", json!({"from": 4, "to": 99, "worst": 1}));
    assert_eq!((listed(&part), part["worst"].as_array().unwrap().len()), (vec![4, 5], 1));
    let whole = ask(&mut server, "profile.steps", json!({"from": 2, "to": 3, "worst": 0, "spans": true}));
    assert_eq!((listed(&whole), &whole["worst"]), (vec![2, 3], &json!([])));
    assert!(span(&whole["steps"][0], "script play.luau").is_some(), "{whole}");
    // What is done of a step after it ran is the step's: here the frame, asked what
    // is drawn at a pixel, is built once.
    ask(&mut server, "frame.at", json!({"x": 1, "y": 1}));
    let last = ask(&mut server, "profile.steps", json!({"from": 5, "spans": true}));
    assert_eq!(span(&last["steps"][0], "render.build").map(|span| &span["count"]), Some(&json!(1)), "{last}");
    assert_eq!(span(&whole["steps"][1], "render.build"), None);

    // A game sought back to step 3 is played again to it, and what was played stands:
    // the steps of the replay hide none of it. The steps after where the game is are
    // told when asked for.
    ask(&mut server, "game.seek", json!({"step": 3}));
    let sought = ask(&mut server, "profile.steps", json!({"spans": true}));
    assert_eq!(listed(&sought), [1, 2, 3]);
    assert!(sought["steps"].as_array().unwrap().iter().all(|step| step["replayed"] == false), "{sought}");
    assert_eq!(span(&sought["steps"][2], "render.build"), None, "step 3 as it was played");
    assert_eq!(listed(&ask(&mut server, "profile.steps", json!({"to": 9}))), [1, 2, 3, 4, 5]);
    ask(&mut server, "game.reset", json!({}));
    assert_eq!(asked(&mut server, json!({})), none, "a game put back to its start has run no step");
    ask(&mut server, "game.step", json!({"steps": 2}));
    let again = ask(&mut server, "profile.steps", json!({"spans": true}));
    assert_eq!(listed(&again), [1, 2]);
    assert!(again["steps"].as_array().unwrap().iter().all(|step| step["replayed"] == false), "{again}");

    // The spans of a long range are refused, with what to ask for; its list is not.
    // Left out, the range is the last two seconds: 120 steps, spans and all.
    ask(&mut server, "game.step", json!({"steps": 130}));
    let long = call(&mut server, "profile.steps", json!({"from": 1, "spans": true}));
    assert_eq!(long["error"]["data"]["code"], "E0413", "{long}");
    assert!(
        long["error"]["message"].as_str().unwrap().contains("132 steps, but the spans of at most 120"),
        "{long}"
    );
    assert_eq!(listed(&ask(&mut server, "profile.steps", json!({"from": 1}))).len(), 132);
    let default = ask(&mut server, "profile.steps", json!({}));
    assert_eq!((listed(&default).len(), &default["from"], &default["to"]), (120, &json!(13), &json!(132)));
    assert_eq!(listed(&ask(&mut server, "profile.steps", json!({"spans": true}))).len(), 120);
    assert_eq!(listed(&ask(&mut server, "profile.steps", json!({"from": 13, "spans": true}))).len(), 120);
    for params in [json!({"worst": 61}), json!({"spans": "yes"})] {
        let refused = call(&mut server, "profile.steps", params);
        assert_eq!(refused["error"]["data"]["code"], "E0413", "{refused}");
    }
}

#[test]
fn a_seek_past_what_was_played_says_replayed_a_try_aside_keeps_nothing_and_the_answer_says_what_is_held() {
    let mut server = server();
    ask(&mut server, "game.step", json!({"steps": 4}));
    // On past what was played, the steps the engine plays on the way are kept, and say so.
    ask(&mut server, "game.seek", json!({"step": 7}));
    let sought = ask(&mut server, "profile.steps", json!({"worst": 7}));
    let how: Vec<(u64, bool)> = sought["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| (step["step"].as_u64().unwrap(), step["replayed"].as_bool().unwrap()))
        .collect();
    assert_eq!(how, [(1, false), (2, false), (3, false), (4, false), (5, true), (6, true), (7, true)]);
    assert!(sought["worst"].as_array().unwrap().iter().all(|step| step["spans"].is_array()), "{sought}");

    // A try from a kept moment is a search's: none of its steps is kept, and the game's
    // own steps stand. A try from where the game is plays the game on.
    let id = ask(&mut server, "game.snapshot", json!({}))["id"].clone();
    ask(&mut server, "game.step", json!({"steps": 3}));
    let before = ask(&mut server, "profile.steps", json!({"spans": true}));
    ask(&mut server, "game.try", json!({"from": id, "inputs": [{"steps": 2}]}));
    assert_eq!(ask(&mut server, "game.info", json!({}))["step"], 9);
    assert_eq!(ask(&mut server, "profile.steps", json!({"spans": true, "to": 10}))["steps"], before["steps"]);
    ask(&mut server, "game.try", json!({"inputs": [{"steps": 3}]}));
    assert_eq!(listed(&ask(&mut server, "profile.steps", json!({}))), (1..=12).collect::<Vec<u64>>());

    // What is kept and what it holds: a minute of records and an hour of rows, each grown
    // only as far as it is used.
    let kept = &sought["kept"];
    assert_eq!(
        (&kept["spans"], &kept["steps"], &kept["bytes_per_span"], &kept["bytes_per_hour"]),
        (&json!(3600), &json!(216000), &json!(57600), &json!(3456000))
    );
    let bytes = kept["bytes"].as_u64().unwrap();
    assert!(bytes > 57600 && bytes < 3456000, "{kept}");

    // Past a minute, a step keeps its time and no more, but for the 16 slowest of the run,
    // which keep their spans; which those are is the machine's clock's to say, so the step
    // looked at is one that is not. The list is of the last minute, and a list of more than
    // a minute is refused, with what to ask for.
    ask(&mut server, "game.step", json!({"steps": 3_700}));
    let old = ask(&mut server, "profile.steps", json!({"from": 13, "to": 112, "spans": true}));
    assert_eq!(listed(&old), (13..=112).collect::<Vec<u64>>());
    let steps = old["steps"].as_array().unwrap();
    let slowest = steps.iter().filter(|step| step["spans"].is_array()).count();
    assert!(slowest <= 16, "{slowest} old steps kept their spans, and only the 16 slowest do");
    let aged = steps.iter().find(|step| step["spans"].is_null()).unwrap();
    assert!(aged["ms"].is_number() && aged["replayed"] == false, "{aged}");
    assert_eq!(
        (&aged["spans"], &aged["counters"], &aged["stopped"]),
        (&Value::Null, &Value::Null, &Value::Null)
    );
    assert!(ask(&mut server, "profile.steps", json!({"from": 113, "to": 113, "spans": true}))["steps"][0]
        ["spans"]
        .is_array());
    // A minute is asked for; left out, the range is the last two seconds.
    let minute = ask(&mut server, "profile.steps", json!({"from": 113}));
    let two = ask(&mut server, "profile.steps", json!({}));
    assert_eq!((&two["from"], two["steps"].as_array().unwrap().len()), (&json!(3593), 120));
    assert_eq!(
        (&minute["from"], &minute["to"], minute["steps"].as_array().unwrap().len()),
        (&json!(113), &json!(3712), 3600)
    );
    let long = call(&mut server, "profile.steps", json!({"from": 1}));
    assert_eq!(long["error"]["data"]["code"], "E0413", "{long}");
    assert!(
        long["error"]["message"].as_str().unwrap().contains("holds 3712 steps, but at most 3600"),
        "{long}"
    );
}

#[test]
fn a_step_played_more_than_a_minute_ago_and_sought_to_again_has_its_spans_from_the_replay() {
    let mut server = server();
    ask(&mut server, "game.step", json!({"steps": 4_000}));
    ask(&mut server, "game.seek", json!({"step": 100}));
    // Step 100's spans had given way to step 3,700's; the replay gives them back.
    let spanned =
        ask(&mut server, "profile.steps", json!({"from": 100, "to": 100, "spans": true, "worst": 0}));
    let record = &spanned["steps"][0];
    assert_eq!((&record["step"], &record["replayed"]), (&json!(100), &json!(true)), "{record}");
    assert!(span(record, "script play.luau").is_some(), "{record}");
    // The list still tells the time it was played.
    let row = ask(&mut server, "profile.steps", json!({"from": 100, "to": 100}));
    assert_eq!(
        (&row["steps"][0]["step"], &row["steps"][0]["replayed"]),
        (&json!(100), &json!(false)),
        "{row}"
    );
    // Steps 3,601 to 3,700 gave their places to the replay's 1 to 100: each keeps its time
    // as played, and its spans only if it is one of the run's 16 slowest, which is the
    // machine's clock's to say. So no step of them is named: at most 16 keep theirs, and
    // the rest are told by their time alone.
    let later = ask(&mut server, "profile.steps", json!({"from": 3_601, "to": 3_700, "spans": true}));
    let later = later["steps"].as_array().unwrap();
    assert_eq!(later.len(), 100);
    assert!(later.iter().all(|step| step["ms"].is_number() && step["replayed"] == false), "{later:?}");
    let aged = later.iter().filter(|step| step["spans"].is_null()).count();
    assert!(
        aged >= 100 - 16,
        "{} of steps 3,601 to 3,700 kept their spans, and only the 16 slowest do",
        100 - aged
    );
    // Step 99 was played within the minute's places too, and is the replay's now as well.
    let near = ask(&mut server, "profile.steps", json!({"from": 99, "to": 99, "spans": true}));
    assert_eq!(near["steps"][0]["replayed"], true, "{near}");
}

#[test]
fn a_long_run_is_cut_into_stretches_each_with_its_slowest_step() {
    let mut server = server();
    ask(&mut server, "game.step", json!({"steps": 3_712}));
    // Four stretches of the whole run, each with the step a list of it names the slowest.
    let cut = ask(&mut server, "profile.steps", json!({"buckets": 4, "worst": 2}));
    assert_eq!((&cut["from"], &cut["to"], &cut["steps"]), (&json!(1), &json!(3712), &Value::Null));
    assert_eq!(cut["worst"].as_array().unwrap().len(), 2);
    let buckets = cut["buckets"].as_array().unwrap();
    let bounds: Vec<(u64, u64)> = buckets
        .iter()
        .map(|bucket| (bucket["from"].as_u64().unwrap(), bucket["to"].as_u64().unwrap()))
        .collect();
    assert_eq!(bounds, [(1, 928), (929, 1856), (1857, 2784), (2785, 3712)]);
    for bucket in buckets {
        let slowest = ask(
            &mut server,
            "profile.steps",
            json!({"from": bucket["from"], "to": bucket["to"], "worst": 1}),
        );
        let named = &slowest["worst"][0];
        assert_eq!((&bucket["step"], &bucket["ms"]), (&named["step"], &named["ms"]), "{bucket}");
    }
    // No more stretches than steps; none where no step is kept; a count out of bounds is refused.
    let few = ask(&mut server, "profile.steps", json!({"buckets": 2_000, "from": 3_700}));
    assert_eq!(few["buckets"].as_array().unwrap().len(), 13);
    let empty = ask(&mut server, "profile.steps", json!({"buckets": 3, "from": 5_000, "to": 6_000}));
    assert_eq!((&empty["from"], &empty["buckets"], &empty["worst"]), (&json!(0), &json!([]), &json!([])));
    for count in [0, 2_001] {
        let refused = call(&mut server, "profile.steps", json!({"buckets": count}));
        assert_eq!(refused["error"]["data"]["code"], "E0413", "{refused}");
    }
    // A list too long to give says to ask for stretches instead.
    let long = call(&mut server, "profile.steps", json!({"from": 1}));
    assert!(long["error"]["message"].as_str().unwrap().contains("or for \"buckets\""), "{long}");
}

#[test]
fn a_step_s_spans_are_a_tree_down_to_the_engine_calls_a_script_made_and_a_range_adds_up() {
    let project = "scene = \"scene.toml\"\nscripts = [\"look.luau\"]\n\n[components]\nFoe = {}\n";
    let scene = "[ant]\nTransform = {}\nFoe = {}\n\n[bee]\nTransform = {}\nFoe = {}\n";
    let script = "local function count()\n  return #each(\"Foe\")\nend\n\nfunction step(dt)\n  for _ = 1, 3 do\n    count()\n  end\n  local ant = find(\"ant\")\n  state.seen = pcall(find, \"bee\")\nend\n";
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("scene.toml".to_owned(), scene.as_bytes().to_vec()),
        ("look.luau".to_owned(), script.as_bytes().to_vec()),
    ];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    ask(&mut server, "game.step", json!({"steps": 4}));

    let answer = ask(&mut server, "profile.steps", json!({"from": 2, "to": 2, "spans": true, "worst": 0}));
    let spans = answer["steps"][0]["spans"].as_array().unwrap();
    let index = |name: &str| spans.iter().position(|span| span["name"] == name).unwrap();
    let parent =
        |name: &str| spans[index(name)]["parent"].as_u64().map(|at| spans[at as usize]["name"].clone());
    assert_eq!(parent("step"), None);
    assert_eq!(parent("scripts"), Some(json!("step")));
    assert_eq!(parent("script look.luau"), Some(json!("scripts")));
    assert_eq!(parent("step()"), Some(json!("script look.luau")));
    let callback = &spans[index("step()")];
    assert_eq!((&callback["at"], &callback["count"]), (&json!("look.luau:5"), &json!(1)));
    // Each engine call, summed per line that called it: three `each` from one line, a
    // `find` from another, and one through `pcall` at the line that handed it over.
    let calls: Vec<(Value, Value, Value)> = spans
        .iter()
        .filter(|span| span["parent"] == json!(index("step()")))
        .map(|span| (span["name"].clone(), span["at"].clone(), span["count"].clone()))
        .collect();
    assert_eq!(
        calls,
        [
            (json!("each"), json!("look.luau:2"), json!(3)),
            (json!("find"), json!("look.luau:9"), json!(1)),
            (json!("find"), json!("look.luau:10"), json!(1)),
        ]
    );
    for (at, span) in spans.iter().enumerate() {
        let above = span["parent"].as_u64().map(|parent| parent as usize);
        assert!(above.is_none_or(|above| above < at), "a parent comes first: {span}");
        assert!(span["at"].is_null() || span["at"].as_str().unwrap().starts_with("look.luau:"));
    }

    // A range adds up per place, and says which steps it holds.
    let summed = ask(&mut server, "profile.steps", json!({"from": 2, "to": 3, "totals": true, "worst": 0}));
    let totals = &summed["totals"];
    assert_eq!((&totals["from"], &totals["to"], &totals["steps"]), (&json!(2), &json!(3), &json!(2)));
    let each = totals["spans"].as_array().unwrap().iter().find(|span| span["name"] == "each").unwrap();
    assert_eq!((&each["count"], &each["at"]), (&json!(6), &json!("look.luau:2")));
    let stepped = totals["spans"].as_array().unwrap().iter().find(|span| span["name"] == "step").unwrap();
    assert_eq!(stepped["count"], json!(2));
    let wide = ask(&mut server, "profile.steps", json!({"buckets": 2, "totals": true}));
    assert_eq!(
        (&wide["totals"]["from"], &wide["totals"]["to"], &wide["totals"]["steps"]),
        (&json!(1), &json!(4), &json!(4))
    );
    assert_eq!(ask(&mut server, "profile.steps", json!({}))["totals"], Value::Null);
    let refused = call(&mut server, "profile.steps", json!({"totals": 1}));
    assert_eq!(refused["error"]["data"]["code"], "E0413", "{refused}");
}

#[test]
fn a_range_tells_a_function_its_own_time_and_the_collector_its_own() {
    let script = "local function heavy()\n    local n = 0\n    for i = 1, 20000 do n += i % 7 end\n    return n\nend\nlocal function calls()\n    for i = 1, 500 do local made = {i, i} end\n    return heavy()\nend\nfunction step(dt)\n    calls()\nend\n";
    let files = vec![
        ("game.toml".to_owned(), b"scene = \"scene.toml\"\nscripts = [\"a.luau\"]\n".to_vec()),
        ("scene.toml".to_owned(), b"[ant]\nTransform = { x = 10 }\n".to_vec()),
        ("a.luau".to_owned(), script.as_bytes().to_vec()),
    ];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    ask(&mut server, "game.step", json!({"steps": 60}));
    let answer = ask(&mut server, "profile.steps", json!({"from": 1, "to": 60, "totals": true, "worst": 0}));
    let spans = answer["totals"]["spans"].as_array().unwrap();
    let ms = |name: &str, at: Value| {
        spans
            .iter()
            .find(|span| span["name"] == name && span["at"] == at)
            .map_or(0.0, |s| s["ms"].as_f64().unwrap())
    };
    let (heavy, calls) = (ms("function", json!("a.luau:1")), ms("function", json!("a.luau:6")));
    assert!(heavy > 2.0 * calls && heavy > 0.0, "heavy {heavy} ms, calls {calls} ms: {answer}");
    assert!(ms("collect", Value::Null) > 0.0, "{answer}");
    frost_profile::end_frame();
    let summary = ask(&mut server, "profile.summary", json!({}));
    assert_eq!(summary["scripts"]["functions"][0]["at"], "a.luau:1", "{summary}");
}

/// A game whose script loops `state.n` times a step, one more each step.
fn looping() -> Server {
    let files = vec![
        ("game.toml".to_owned(), b"scene = \"scene.toml\"\nscripts = [\"a.luau\", \"b.luau\"]\n".to_vec()),
        ("scene.toml".to_owned(), b"[ant]\nTransform = { x = 10 }\n".to_vec()),
        (
            "a.luau".to_owned(),
            b"function step(dt)\n    state.n = (state.n or 0) + 1\n    for i = 1, state.n do end\nend\n"
                .to_vec(),
        ),
        ("b.luau".to_owned(), b"function step(dt) end\n".to_vec()),
    ];
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, Trust::Write)
}

#[test]
fn a_step_s_script_work_is_a_count_that_is_the_same_every_run_and_grows_with_the_work() {
    let work = |server: &mut Server| -> Vec<(u64, u64, u64)> {
        ask(server, "game.step", json!({"steps": 20}));
        let steps = ask(server, "profile.steps", json!({"from": 1, "to": 20, "worst": 0, "spans": true}))
            ["steps"]
            .clone();
        let of = |step: &Value, name: &str| step["counters"][name].as_u64().unwrap_or(0);
        steps
            .as_array()
            .unwrap()
            .iter()
            .map(|step| {
                (of(step, "script_work"), of(step, "script_work a.luau"), of(step, "script_work b.luau"))
            })
            .collect()
    };
    let (one, other) = (work(&mut looping()), work(&mut looping()));
    assert_eq!(one, other, "two runs, one count");
    // Each script's part adds up to the step's, and the loop's grows by one a step.
    assert!(one.iter().all(|(all, a, b)| all == &(a + b) && *b == 1), "{one:?}");
    let grows: Vec<u64> = one.windows(2).map(|pair| pair[1].1 - pair[0].1).collect();
    assert!(grows.iter().all(|more| *more == 1), "{one:?}");
}
