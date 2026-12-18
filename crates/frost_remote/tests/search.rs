//! What a search over a game's futures asks of a served game: keep a moment, try from
//! it, go back.

mod common;

use common::{fixtures, send};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn served(game: &str) -> Server {
    let session = Session::load(&fixtures().join("..").join(game).join("game.toml")).unwrap();
    Server::new(session, Dialect::Protocol, Trust::Write)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

fn ok(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = call(server, method, params);
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

/// Holds `action` for player 0 and steps, returning the checksum after each step.
fn play(server: &mut Server, action: &str, value: f64, steps: u64) -> Vec<Value> {
    ok(server, "input.set", json!({"player": 0, "action": action, "value": value}));
    (0..steps).map(|_| ok(server, "game.step", json!({}))["checksum"].clone()).collect()
}

#[test]
fn a_snapshot_is_taken_restored_and_forgotten_over_the_protocol() {
    // Ballast has physics: the bodies' places are in the world, Box2D's memory is not.
    let mut server = served("ballast");
    play(&mut server, "jump", 1.0, 2);
    play(&mut server, "jump", 0.0, 1);
    play(&mut server, "move", 1.0, 117);
    let taken = ok(&mut server, "game.snapshot", json!({}));
    assert_eq!((taken["id"].as_u64(), taken["step"].as_u64()), (Some(1), Some(120)), "{taken}");
    assert!(taken["bytes"].as_u64().unwrap() > 1000, "{taken}");
    let right = play(&mut server, "move", 1.0, 200);
    assert!(right.last() != Some(&taken["checksum"]), "the game moved");

    let back = ok(&mut server, "game.restore", json!({"id": 1}));
    assert_eq!((&back["step"], &back["checksum"]), (&taken["step"], &taken["checksum"]));
    let left = play(&mut server, "move", -1.0, 200);
    assert!(left.last() != right.last(), "another input from the same moment is another future");
    ok(&mut server, "game.restore", json!({"id": 1}));
    assert!(play(&mut server, "move", 1.0, 200) == right, "the same input: the same 200 worlds");

    // The input of every step so far is the snapshot's and what was played since: a
    // game put back and played on can still be saved as a recording.
    let history = ok(&mut server, "input.history", json!({}));
    assert_eq!(history["step"], 320);

    assert_eq!(ok(&mut server, "game.snapshot", json!({}))["id"], 2);
    let left = ok(&mut server, "game.forget", json!({"id": 1}));
    assert_eq!((left["kept"].as_u64(), left["bytes"].as_u64() > Some(0)), (Some(1), true), "{left}");
    let gone = call(&mut server, "game.restore", json!({"id": 1}));
    assert_eq!(gone["error"]["data"]["code"], "E0433", "{gone}");
    assert_eq!(ok(&mut server, "game.forget", json!({})), json!({"kept": 0, "bytes": 0}));

    // Loading the game again forgets them: the files may be another game by now.
    ok(&mut server, "game.snapshot", json!({}));
    ok(&mut server, "game.reset", json!({}));
    let gone = call(&mut server, "game.restore", json!({"id": 3}));
    assert!(gone["error"]["message"].as_str().unwrap().contains("game.reset"), "{gone}");
}

/// A project's `recording` as the `inputs` of `game.try`: the same stretches, as JSON.
fn recording(file: &str) -> (Value, u64) {
    let text = std::fs::read_to_string(fixtures().join("..").join(file)).unwrap();
    let list = text.split_once("recording = [").unwrap().1.split_once("\n]").unwrap().0;
    let mut stretches = Vec::new();
    for line in list.lines().map(str::trim).filter(|line| line.starts_with('{')) {
        let inside = line.trim_start_matches('{').split('}').next().unwrap();
        let pairs = inside.split(',').map(|pair| pair.split_once('=').unwrap());
        let stretch: serde_json::Map<String, Value> = pairs
            .map(|(key, value)| (key.trim().to_owned(), json!(value.trim().parse::<f64>().unwrap())))
            .collect();
        stretches.push(Value::Object(stretch));
    }
    let of_first = stretches.iter().filter(|stretch| stretch.get("player").is_none());
    let steps = of_first.map(|stretch| stretch["steps"].as_f64().unwrap() as u64).sum();
    // Whole numbers where the project writes whole numbers.
    for stretch in &mut stretches {
        for key in ["steps", "player"] {
            if let Some(whole) = stretch.get(key).and_then(Value::as_f64) {
                stretch[key] = json!(whole as u64);
            }
        }
    }
    (Value::Array(stretches), steps)
}

#[test]
fn a_try_plays_a_recording_s_stretches_exactly_as_the_project_s_recording_is_played() {
    // Pong has two players, whose stretches run side by side.
    for (game, file) in [("pong", "pong/game.toml"), ("ballast", "ballast/run.toml")] {
        let mut server = served(game);
        let (inputs, steps) = recording(file);
        let tried = ok(&mut server, "game.try", json!({"inputs": inputs}));
        assert_eq!(tried["step"], steps, "{game}");
        // No snapshot was asked for, so the answer names none.
        assert_eq!((&tried["reached"], tried.get("id"), &tried["reads"]), (&json!(false), None, &json!([])));
        let sought = ok(&mut server, "game.seek", json!({"step": steps}));
        assert_eq!(tried["checksum"], sought["checksum"], "{game}: the same input, the same world");
    }
}

#[test]
fn a_try_starts_from_a_snapshot_stops_at_its_goal_reads_and_keeps() {
    let mut server = served("ballast");
    let (inputs, _) = recording("ballast/run.toml");
    assert_eq!(ok(&mut server, "game.info", json!({}))["scene"], "room1.toml");
    let start = ok(&mut server, "game.snapshot", json!({}));

    // To the second room, by the scene's name; what is read is read where the try ends.
    let read =
        json!([{"command": "game.info"}, {"command": "script.state", "params": {"name": "main.luau"}}]);
    let params =
        json!({"from": 1, "inputs": inputs, "until": {"scene": "room2.toml"}, "read": read, "keep": true});
    let door = ok(&mut server, "game.try", params.clone());
    assert_eq!((&door["reached"], &door["id"]), (&json!(true), &json!(2)), "{door}");
    let at = door["step"].as_u64().unwrap();
    assert!(at > 100 && at < 2000, "{door}");
    assert_eq!(door["reads"][0]["command"], "game.info");
    assert_eq!(door["reads"][0]["result"]["scene"], "room2.toml");
    assert_eq!(door["reads"][0]["result"]["step"], at);
    assert_eq!(door["reads"][1]["result"]["states"]["main.luau"]["room"], 2);
    // A seek loads the game again and so forgets snapshots: another server says it.
    assert_eq!(ok(&mut served("ballast"), "game.seek", json!({"step": at}))["checksum"], door["checksum"]);

    // The same try again is the same answer, but for the snapshot it keeps.
    let again = ok(&mut server, "game.try", params);
    assert_eq!(
        (&again["step"], &again["checksum"], &again["id"]),
        (&door["step"], &door["checksum"], &json!(3))
    );

    // The same moment, as a key of a script's state says it; and one step short of it.
    let by_state = json!({"from": 1, "inputs": inputs, "until": {"state": "room", "op": ">=", "value": 2}});
    assert_eq!(ok(&mut server, "game.try", by_state)["step"], at);
    let short = json!({"from": 1, "inputs": [{"steps": 40}], "until": {"scene": "room2.toml"}});
    let short = ok(&mut server, "game.try", short);
    assert_eq!((&short["reached"], &short["step"]), (&json!(false), &json!(40)));

    // An event, in the step that sent it: the log has it at that step and none before.
    let heard = json!({"from": 1, "inputs": inputs, "until": {"event": "sensor_enter"}});
    let heard = ok(&mut server, "game.try", heard);
    assert_eq!(heard["reached"], true, "{heard}");
    let since = ok(&mut server, "events.since", json!({"step": 0, "name": "sensor_enter"}));
    assert_eq!(since["from"], 0, "the log starts at the snapshot's step");
    assert_eq!(since["events"][0]["step"], heard["step"], "{since}");
    let all = ok(&mut server, "events.since", json!({"step": 0}));
    assert!(all["events"].as_array().unwrap().len() >= since["events"].as_array().unwrap().len());
    // Each event has a number on this line of time, and `after` asks for those past one.
    let (made, list) = (all["made"].as_u64().unwrap(), all["events"].as_array().unwrap());
    assert_eq!((&list[0]["n"], &list[list.len() - 1]["n"]), (&json!(1), &json!(made)), "{all}");
    let newest = ok(&mut server, "events.since", json!({"after": made - 1}));
    assert_eq!(newest["events"], json!([list[list.len() - 1]]), "{newest}");
    assert_eq!(ok(&mut server, "events.since", json!({"after": made}))["events"], json!([]));
    let late = ok(&mut server, "events.since", json!({"step": heard["step"]}));
    assert_eq!(late["events"], json!([]), "nothing since the last step");

    // A field of an entity, from the snapshot the first try kept: the hero goes right.
    let x = |server: &mut Server| {
        let hero = ok(server, "world.get", json!({"entity": "hero"}));
        hero["components"]["Transform"]["x"].as_f64().unwrap()
    };
    ok(&mut server, "game.restore", json!({"id": 2}));
    let from = x(&mut server);
    let until = json!({"field": "Transform.x", "op": ">", "value": from + 20.0, "entity": "hero"});
    let right = json!({"from": 2, "inputs": [{"steps": 300, "move": 1}], "until": until});
    let right = ok(&mut server, "game.try", right);
    assert_eq!(right["reached"], true, "{right}");
    assert!(right["step"].as_u64().unwrap() < at + 300 && x(&mut server) > from + 20.0);
    let since = ok(&mut server, "events.since", json!({"step": 0}));
    assert_eq!(since["from"], at, "a restore starts the log again at the snapshot's step");

    // Refused before the game is touched, or with the game at the snapshot.
    let step = ok(&mut server, "game.info", json!({}))["step"].clone();
    for (params, says) in [
        (json!({"inputs": [{"steps": 1, "fly": 1}]}), "fly"),
        (json!({"inputs": [{"move": 1}]}), "has no \"steps\""),
        (json!({"inputs": [{"steps": 1, "move": 2}]}), "from -1 to 1"),
        (json!({"inputs": [{"steps": 1, "player": 1}]}), "players are 0 to 0"),
        (json!({"inputs": [{"steps": 36001}]}), "at most 36000"),
        (json!({"inputs": [], "read": [{"command": "game.step"}]}), "changes the game"),
        (json!({"inputs": [], "read": [{"command": "world.get"}]}), "\"entity\" is missing"),
        (json!({"inputs": [], "read": [{"name": "game.info"}]}), "Each read is"),
        (json!({"inputs": [], "keep": 1}), "true or false"),
        (json!({"inputs": [], "until": {"scene": "room9.toml"}}), "E0423"),
        (json!({"inputs": [], "until": {"scene": "room2.toml", "event": "x"}}), "not a goal"),
        (json!({"inputs": [], "until": {"field": "Transform.z", "value": 1}}), "no field \"z\""),
        (json!({"inputs": [], "until": {"field": "Transform.x", "value": 1, "entity": "nobody"}}), "nobody"),
        (json!({"inputs": [], "until": {"state": "room", "op": "<", "value": "two"}}), "cannot compare"),
        (json!({"inputs": [], "until": {"state": "room", "value": 2, "script": "no.luau"}}), "no.luau"),
        (json!({"inputs": [], "from": 99}), "E0433"),
    ] {
        let reply = call(&mut server, "game.try", params.clone());
        let message = reply["error"]["message"].as_str().unwrap_or_else(|| panic!("{params}: {reply}"));
        assert!(message.contains(says), "{params}: {message}");
        assert_eq!(ok(&mut server, "game.info", json!({}))["step"], step, "{params}: nothing ran");
    }
    assert!(start["bytes"].as_u64().unwrap() > 0);
}

#[test]
fn a_step_of_many_steps_stops_at_its_goal() {
    let mut server = served("ballast");
    // A goal that holds already is reached by the first step that leaves it holding.
    let first =
        ok(&mut server, "game.step", json!({"steps": 50, "until": {"state": "mode", "value": "title"}}));
    assert_eq!((&first["step"], &first["reached"]), (&json!(1), &json!(true)));
    // The title goes at a press of jump, some steps on: the goal says which.
    ok(&mut server, "input.set", json!({"player": 0, "action": "jump", "value": 1}));
    let played = ok(
        &mut server,
        "game.step",
        json!({"steps": 50, "until": {"state": "mode", "op": "!=", "value": "title"}}),
    );
    assert_eq!(played["reached"], true, "{played}");
    assert!(played["step"].as_u64().unwrap() < 20, "{played}");
    let on = ok(&mut server, "game.step", json!({"steps": 5}));
    assert_eq!(
        (on["step"].as_u64(), &on["reached"]),
        (played["step"].as_u64().map(|step| step + 5), &json!(false))
    );
    // A key that no script's state has meets no goal, not even "is not".
    let never = ok(
        &mut server,
        "game.step",
        json!({"steps": 3, "until": {"state": "nothing.here", "op": "!=", "value": 1}}),
    );
    assert_eq!(never["reached"], false);
    let bad = call(&mut server, "game.step", json!({"until": {"when": "soon"}}));
    assert!(bad["error"]["message"].as_str().unwrap().contains("not a goal"), "{bad}");
}

#[test]
fn a_checksum_of_named_parts_tells_a_place_from_a_moment() {
    let mut server = served("ballast");
    let sum = |server: &mut Server, params: Value| ok(server, "world.checksum", params)["checksum"].clone();
    // On the title the crates settle, the script counts the hero's time and the lamps
    // swell and gutter (the look's own count and the things' Opacity): no more.
    ok(&mut server, "game.step", json!({"steps": 5}));
    let whole = ok(&mut server, "game.info", json!({}))["checksum"].clone();
    assert_eq!(sum(&mut server, json!({})), whole, "no parts named: the checksum");
    let timeless = json!({
        "without": ["state:main.luau:hero", "state:main.luau:look", "Transform", "Rotation", "Body", "Opacity"]
    });
    let place = sum(&mut server, timeless.clone());
    assert!(place != whole);
    let narrow = json!({
        "only": ["Sprite", "Collider.w", "state:main.luau"],
        "without": ["state:main.luau:hero", "state:main.luau:look"]
    });
    let narrow_at = sum(&mut server, narrow.clone());
    ok(&mut server, "game.step", json!({"steps": 5}));
    assert!(ok(&mut server, "game.info", json!({}))["checksum"] != whole, "the game moved on");
    assert_eq!(sum(&mut server, timeless), place, "and is in the same place");
    assert_eq!(sum(&mut server, narrow), narrow_at);
    let moved = json!({"only": ["Transform"]});
    let settling = sum(&mut server, moved.clone());
    ok(&mut server, "game.step", json!({}));
    assert!(sum(&mut server, moved) != settling, "a part that moved says so");
    assert!(sum(&mut server, json!({"only": ["random"]})) != sum(&mut server, json!({"only": ["names"]})));

    for (params, says) in [
        (json!({"only": ["Transfrom"]}), "Transfrom"),
        (json!({"without": ["Transform.z"]}), "no field \"z\""),
        (json!({"without": ["state:other.luau"]}), "other.luau"),
    ] {
        let reply = call(&mut server, "world.checksum", params.clone());
        assert!(reply["error"]["message"].as_str().unwrap().contains(says), "{params}: {reply}");
    }
}

#[test]
fn a_game_put_back_with_blame_on_goes_on_the_same_and_knows_its_writers_as_it_did() {
    let mut server = served("ballast");
    let on = ok(&mut server, "blame.on", json!({}));
    assert_eq!((&on["whole"], &on["step"]), (&json!(true), &json!(0)), "{on}");
    play(&mut server, "move", 1.0, 150);
    let hero = json!({"entity": "hero", "component": "Transform", "field": "x", "history": 8});
    let (taken, then) =
        (ok(&mut server, "game.snapshot", json!({})), ok(&mut server, "blame.value", hero.clone()));
    assert!(then["writer"]["kind"] != "default" && then["since"] == 0, "{then}");
    let id = taken["id"].clone();

    let first = play(&mut server, "move", -1.0, 200);
    let later = ok(&mut server, "blame.value", hero.clone());
    assert!(later != then, "200 steps on, the hero was written again");
    ok(&mut server, "game.restore", json!({"id": id}));
    assert_eq!(ok(&mut server, "blame.value", hero.clone()), then, "the writers are the snapshot's");
    assert!(play(&mut server, "move", -1.0, 200) == first, "and the game goes on the same");
    assert_eq!(ok(&mut server, "blame.value", hero.clone()), later, "to the same writers");

    // What who-wrote-what costs is counted in a snapshot's bytes.
    let with = ok(&mut server, "game.snapshot", json!({}))["bytes"].as_u64().unwrap();
    ok(&mut server, "blame.on", json!({"on": false}));
    let without = ok(&mut server, "game.snapshot", json!({}))["bytes"].as_u64().unwrap();
    assert!(with > without + 1000, "{with} bytes with the writers kept, {without} without");
}

#[test]
fn turning_blame_on_keeps_the_snapshots_and_says_what_it_then_knows() {
    // A game only its recording has moved is played again by `blame.on`, to know every
    // write from the first. Not while snapshots are kept: they would be forgotten.
    let mut server = served("ballast");
    ok(&mut server, "game.seek", json!({"step": 90}));
    let taken = ok(&mut server, "game.snapshot", json!({}));
    ok(&mut server, "game.seek", json!({"step": 120}));
    let on = ok(&mut server, "blame.on", json!({}));
    assert_eq!((&on["whole"], &on["since"], &on["step"]), (&json!(false), &json!(120), &json!(120)), "{on}");
    // The snapshot is still there, from before anything was kept: put back, the game
    // is at its step with blame still on, knowing its writes from there on.
    let back = ok(&mut server, "game.restore", json!({"id": taken["id"]}));
    assert_eq!((&back["step"], &back["checksum"]), (&taken["step"], &taken["checksum"]));
    let hero = json!({"entity": "hero", "component": "Transform", "field": "x"});
    let asked = ok(&mut server, "blame.value", hero);
    assert_eq!((&asked["since"], &asked["writer"]["kind"]), (&json!(90), &json!("unknown")), "{asked}");

    // With none kept, a game on its recording is played again and the answer is whole.
    ok(&mut server, "blame.on", json!({"on": false}));
    ok(&mut server, "game.reset", json!({}));
    ok(&mut server, "game.seek", json!({"step": 50}));
    let on = ok(&mut server, "blame.on", json!({}));
    assert_eq!((&on["whole"], &on["since"], &on["step"]), (&json!(true), &json!(0), &json!(50)), "{on}");
}

#[test]
fn a_restore_says_which_edits_it_does_not_make_again_and_which_code_stays() {
    let game = fixtures().join("../physics/game.toml");
    let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Trusted);
    let moved = json!({"entity": "cart", "component": "Transform", "field": "x", "value": 77.5});
    ok(&mut server, "game.step", json!({"steps": 100}));
    let before = ok(&mut server, "game.snapshot", json!({}));
    ok(&mut server, "world.set", moved.clone());
    let after = ok(&mut server, "game.snapshot", json!({}));
    ok(&mut server, "game.step", json!({"steps": 50}));
    ok(&mut server, "world.set", moved);
    let file = fixtures().join("../physics/main.luau");
    let source = std::fs::read_to_string(file).unwrap();
    ok(&mut server, "script.reload", json!({"name": "main.luau", "source": source}));
    let last = ok(&mut server, "game.snapshot", json!({}));
    assert_eq!(ok(&mut server, "input.history", json!({}))["edits"], json!([100, 150]));

    let told = |back: &Value| (back["edits_after"].clone(), back["code_changed"].clone());
    let back = ok(&mut server, "game.restore", json!({"id": last["id"]}));
    assert_eq!(told(&back), (json!([]), json!([])));
    let back = ok(&mut server, "game.restore", json!({"id": after["id"]}));
    assert_eq!(told(&back), (json!([150]), json!(["main.luau"])));
    // The edits are of the line of time the game is on: the one at 150 is not on it.
    assert_eq!(ok(&mut server, "input.history", json!({}))["edits"], json!([100]));
    let back = ok(&mut server, "game.restore", json!({"id": before["id"]}));
    assert_eq!(told(&back), (json!([100]), json!(["main.luau"])));
    assert_eq!(ok(&mut server, "input.history", json!({}))["edits"], json!([]));
    // And the newest again: its edits are made in it, none after.
    let back = ok(&mut server, "game.restore", json!({"id": last["id"]}));
    assert_eq!(told(&back), (json!([]), json!([])));

    // A world.series played in the game's own session, from a keyframe, keeps the
    // game's edits; a game loaded again has made none.
    ok(&mut server, "game.seek", json!({"step": 700}));
    ok(&mut server, "game.seek", json!({"step": 100}));
    let cart = |x: f64| json!({"entity": "cart", "component": "Transform", "field": "x", "value": x});
    ok(&mut server, "world.set", cart(70.0));
    let edits = ok(&mut server, "input.history", json!({}))["edits"].clone();
    assert_eq!(edits, json!([100]));
    let asked = json!({"entity": "cart", "component": "Transform", "field": "x", "from": 400, "to": 420});
    assert_eq!(ok(&mut server, "world.series", asked)["played_from"], 300);
    assert_eq!(ok(&mut server, "input.history", json!({}))["edits"], edits);
    ok(&mut server, "game.reset", json!({}));
    assert_eq!(ok(&mut server, "input.history", json!({}))["edits"], json!([]));
}

#[test]
fn a_restore_with_again_makes_the_changes_after_it_again_as_their_hand_made_them() {
    let game = fixtures().join("../physics/game.toml");
    let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Write);
    ok(&mut server, "session.hello", json!({"who": "Ana", "kind": "person"}));
    ok(&mut server, "game.step", json!({"steps": 100}));
    let taken = ok(&mut server, "game.snapshot", json!({}));
    let cart = |x: f64| json!({"entity": "cart", "component": "Transform", "field": "x", "value": x});
    ok(&mut server, "world.set", cart(77.5));
    ok(&mut server, "game.step", json!({"steps": 20}));
    let made = json!({"components": {"Transform": {"x": 5, "y": 6}}});
    let spawned = ok(&mut server, "world.spawn", made)["entity"].clone();
    let at = json!({"entity": spawned, "component": "Transform", "field": "x", "value": 9});
    ok(&mut server, "world.set", at);
    // A write that is refused changes nothing, and is not made again.
    let nobody = json!({"entity": "nobody", "component": "Transform", "field": "x", "value": 1});
    assert!(call(&mut server, "world.set", nobody).get("error").is_some());

    let back = ok(&mut server, "game.restore", json!({"id": taken["id"], "again": true}));
    assert_eq!((&back["step"], &back["again"]), (&json!(100), &json!(3)), "{back}");
    let what: Vec<_> =
        back["changes"].as_array().unwrap().iter().map(|change| change["what"].clone()).collect();
    assert_eq!(what, [json!("world.set"), json!("world.spawn"), json!("world.set")], "{back}");
    assert_eq!(
        back["changes"][0],
        json!({"step": 100, "what": "world.set", "hand": 1, "who": "Ana", "name": "cart"})
    );
    assert_eq!(back["changes"][1]["step"], 120);
    let x = |server: &mut Server, entity: &Value| {
        let asked = json!({"entity": entity, "component": "Transform"});
        ok(server, "world.get", asked)["components"]["Transform"]["x"].clone()
    };
    assert_eq!(x(&mut server, &json!("cart")), json!(77.5));
    // The thing made again may have another id: the write after it follows it.
    let things = ok(&mut server, "world.query", json!({"where": [{"field": "Transform.y", "value": 6}]}));
    assert_eq!(things["total"], 1, "{things}");
    assert_eq!(x(&mut server, &things["entities"][0]["id"]), json!(9.0));
    // They are changes of the moment put back now, at its step.
    let edits = ok(&mut server, "input.history", json!({}))["edits"].clone();
    assert!(edits.as_array().unwrap().iter().all(|step| step == 100), "{edits}");

    // Without again, the same restore says the same changes and makes none.
    let back = ok(&mut server, "game.restore", json!({"id": taken["id"]}));
    assert_eq!((&back["again"], back["changes"].as_array().map(Vec::len)), (&json!(0), Some(3)), "{back}");
    assert_ne!(x(&mut server, &json!("cart")), json!(77.5));
}

#[test]
fn a_change_that_is_refused_in_the_moment_put_back_puts_nothing_back() {
    // The machines fire a pellet every 40 steps: one made at step 40 is not there at 10.
    let mut server = served("machines");
    ok(&mut server, "game.step", json!({"steps": 10}));
    let taken = ok(&mut server, "game.snapshot", json!({}));
    ok(&mut server, "game.step", json!({"steps": 31}));
    let pellets = ok(&mut server, "world.query", json!({"with": ["Pellet"]}));
    let pellet = pellets["entities"][0]["id"].clone();
    assert!(pellet.is_string(), "{pellets}");
    ok(
        &mut server,
        "world.set",
        json!({"entity": "ram", "component": "Transform", "field": "y", "value": 33}),
    );
    ok(
        &mut server,
        "world.set",
        json!({"entity": pellet, "component": "Transform", "field": "y", "value": 280}),
    );
    let before = ok(&mut server, "game.info", json!({}));
    let edits = ok(&mut server, "input.history", json!({}))["edits"].clone();

    let refused = call(&mut server, "game.restore", json!({"id": taken["id"], "again": true}));
    let message = refused["error"]["message"].as_str().unwrap_or_default().to_owned();
    assert!(
        message
            .contains("game.restore made nothing again and put nothing back: the world.set made at step 41"),
        "{refused}"
    );
    let now = ok(&mut server, "game.info", json!({}));
    assert_eq!((&now["step"], &now["checksum"]), (&before["step"], &before["checksum"]), "{now}");
    assert_eq!(ok(&mut server, "input.history", json!({}))["edits"], edits);
    // And the snapshot is still there to put back.
    let back = ok(&mut server, "game.restore", json!({"id": taken["id"]}));
    assert_eq!(back["edits_after"], json!([41, 41]));
}
