//! The protocol end to end: JSON-RPC lines into a served session, with no process and no
//! socket except where the test is about the socket.

mod common;
#[path = "protocol/replay.rs"]
mod replay;
use replay::serve_texts;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::Path;

use common::{decode, fixtures, no_adapter, send, served, unbase64};
use serde_json::{json, Value};
use std::time::Duration;

use frost_remote::{Dialect, Listener, Server, Session, Trust, CATALOGUE};

fn game() -> Server {
    served(Dialect::Protocol, Trust::Trusted)
}

/// Calls a command and returns its result, failing the test on an error reply.
fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert_eq!(reply["id"], 7);
    assert!(reply.get("error").is_none(), "{method} failed: {reply}");
    reply["result"].clone()
}

/// Calls a command that must be refused, and returns the error object.
fn refused(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 8, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply.get("result").is_none(), "{method} was not refused: {reply}");
    let error = reply["error"].clone();
    let (code, message) = (error["data"]["code"].as_str().unwrap(), error["message"].as_str().unwrap());
    assert!(message.starts_with(code), "the message starts with the stable code: {message}");
    error
}

/// The fixture's recorded input, read from the project file: steps, then held actions.
fn recording() -> Vec<(u64, Vec<(String, f64)>)> {
    let project = fs::read_to_string(fixtures().join("game.toml")).unwrap();
    let stretches: Vec<_> = project
        .lines()
        .filter_map(|line| line.trim().strip_prefix("{ steps = ")?.strip_suffix(" },"))
        .map(|stretch| {
            let mut parts = stretch.split(", ");
            let steps = parts.next().unwrap().parse().unwrap();
            let held = parts.map(|part| part.split_once(" = ").unwrap());
            (steps, held.map(|(action, value)| (action.to_owned(), value.parse().unwrap())).collect())
        })
        .collect();
    assert_eq!(stretches.iter().map(|(steps, _)| steps).sum::<u64>(), 360, "the recording was read whole");
    stretches
}

#[test]
fn protocol_snap_is_the_catalogue() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../protocol.snap");
    let checked_in = fs::read_to_string(&path).unwrap();
    assert!(
        checked_in == frost_remote::listing(),
        "protocol.snap differs from the catalogue. If the change is meant, regenerate it with\n  \
         cargo run -q -p frost_cli -- protocol > protocol.snap\nand commit it with the change.\n\n\
         checked in:\n{checked_in}\ncatalogue:\n{}",
        frost_remote::listing()
    );
    assert_eq!(checked_in.lines().count(), CATALOGUE.len(), "one line per command");
}

#[test]
fn every_declaration_is_complete_and_consistent() {
    for (at, command) in CATALOGUE.iter().enumerate() {
        let name = command.name;
        // `doctor` is of the machine the game is made on, not of a part of the game: the
        // one name with no namespace, the same word as `frost doctor`.
        let (namespace, verb) = match name {
            "doctor" => ("doctor", "doctor"),
            _ => name.split_once('.').unwrap_or_else(|| panic!("{name} is not namespaced")),
        };
        assert!(!namespace.is_empty() && !verb.is_empty() && !verb.contains('.'), "{name}");
        assert!(CATALOGUE[..at].iter().all(|earlier| earlier.name != name), "{name} is declared twice");
        assert!(command.about.ends_with('.') && !command.about.contains('\n'), "{name}: one line");
        assert_eq!(
            command.read_only,
            command.trust == Trust::Read,
            "{name}: only a read leaves the game alone"
        );
        assert!(!command.result.is_empty(), "{name} returns something");
        for field in command.params.iter().chain(command.result) {
            assert!(field.about.ends_with('.'), "{name}.{} is described", field.name);
        }
        assert!(command.result.iter().all(|field| !field.optional), "{name}: results have every field");
        assert!(frost_remote::find(name).is_some());
        assert!(frost_remote::describe(command).starts_with(name));
    }
}

#[test]
fn a_session_is_driven_end_to_end_and_matches_frost_run() {
    let mut server = game();
    let info = call(&mut server, "game.info", json!({}));
    assert_eq!(info["step"], 0);
    assert_eq!(info["scripts"], json!(["demo.luau"]));
    assert_eq!(info["actions"], json!(["move_x", "jump"]));
    assert!(info["project"].as_str().unwrap().ends_with("game.toml"));
    let start = info["checksum"].as_str().unwrap().to_owned();
    assert_eq!(start.len(), 16);

    // Replay the project's recording through the protocol: set what is held, then step.
    let mut collected = 0;
    for (steps, held) in recording() {
        for action in ["move_x", "jump"] {
            let value = held.iter().find(|(name, _)| name == action).map_or(0.0, |(_, value)| *value);
            let set = call(&mut server, "input.set", json!({"player": 0, "action": action, "value": value}));
            assert_eq!(set, json!({"player": 0, "action": action, "value": value, "actions": null}));
        }
        for _ in 0..steps {
            call(&mut server, "game.step", json!({}));
            let events = call(&mut server, "events.read", json!({"name": "collected"}));
            for event in events["events"].as_array().unwrap() {
                collected += 1;
                assert_eq!(
                    event,
                    &json!({"name": "collected", "entity": "e7.0", "other": null, "value": f64::from(collected)})
                );
            }
        }
    }
    let end = call(&mut server, "game.info", json!({}));
    assert_eq!(end["step"], 360);
    assert_eq!(end["checksum"], "95e4121aa9246c14", "the checksum `frost run --steps 360` prints");
    assert_eq!(collected, 5, "every note was collected, and each sent one event");
    assert_eq!(call(&mut server, "events.read", json!({"name": "no_such_event"}))["events"], json!([]));

    // The world, read back: the player stands on the platform and the notes are gone.
    let player = call(&mut server, "world.get", json!({"entity": "player", "component": "Transform"}));
    assert_eq!(
        (player["entity"].as_str(), player["components"]["Transform"]["y"].as_f64()),
        (Some("e7.0"), Some(196.0))
    );
    let by_id = call(&mut server, "world.get", json!({"entity": "e7.0", "component": "Transform"}));
    assert_eq!(by_id, player, "a scene name and an id address the same entity");
    assert_eq!(call(&mut server, "world.entities", json!({"with": ["Note"]}))["entities"], json!([]));
    let solid = call(&mut server, "world.entities", json!({"with": ["Solid", "Rect"]}));
    assert_eq!(
        solid["entities"],
        json!([
            {"id": "e0.0", "name": "ground", "parent": null, "file": "demo.toml", "line": 8, "placed": null},
            {"id": "e6.0", "name": "platform", "parent": null, "file": "demo.toml", "line": 13, "placed": null}
        ])
    );
    assert_eq!(call(&mut server, "world.entities", json!({}))["entities"].as_array().unwrap().len(), 3);

    // A reset starts again, and many steps in one call are the same as one at a time.
    let reset = call(&mut server, "game.reset", json!({}));
    assert_eq!(reset, json!({"step": 0, "checksum": start, "seed": 0}));
    for (steps, held) in recording() {
        for action in ["move_x", "jump"] {
            let value = held.iter().find(|(name, _)| name == action).map_or(0.0, |(_, value)| *value);
            call(&mut server, "input.set", json!({"player": 0, "action": action, "value": value}));
        }
        call(&mut server, "game.step", json!({"steps": steps}));
    }
    assert_eq!(call(&mut server, "game.info", json!({}))["checksum"], "95e4121aa9246c14");
}

#[test]
fn components_and_fields_say_what_they_are_where_a_reference_or_a_comment_does() {
    let project = "scene = \"s.toml\"\n\n# Something to pick up.\n[components.Coin]\n# How many points it is worth.\nworth = 1\nspin = 0.0\n\n[components.Wall]\n\n[ui]\n\n[physics]\n";
    let files = [("game.toml".to_owned(), project), ("s.toml".to_owned(), "")];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let listed = call(&mut server, "world.components", json!({}));
    let of = |name: &str| {
        let components = listed["components"].as_array().unwrap();
        components.iter().find(|component| component["name"] == name).unwrap().clone()
    };
    let field = |component: &Value, name: &str| {
        component["fields"].as_array().unwrap().iter().find(|field| field["name"] == name).unwrap().clone()
    };
    // The game's own: the comment lines right above the declaration, or null.
    let coin = of("Coin");
    assert_eq!(coin["about"], "Something to pick up.");
    assert_eq!(field(&coin, "worth")["about"], "How many points it is worth.");
    assert_eq!(field(&coin, "spin")["about"], Value::Null);
    assert_eq!(of("Wall")["about"], Value::Null);
    // The engine's: what its reference says of each component and each field.
    let transform = of("Transform");
    assert_eq!(transform["about"], "Gives the entity its place in the world, which it needs to be drawn");
    assert_eq!(
        field(&transform, "x")["about"],
        "The centre of what is drawn, in world units from the left edge"
    );
    let named = |component: &Value| {
        component["fields"].as_array().unwrap().iter().all(|field| field["about"].is_string())
    };
    for name in ["Sprite", "Text", "Body", "Collider", "Mover", "Joint", "Node", "Button", "Clip"] {
        assert!(named(&of(name)), "every field of {name} is in a reference's table");
    }
    // Each engine component says what it is; the game's own are left to their comments.
    let components = listed["components"].as_array().unwrap();
    let engine = components.iter().filter(|component| component["declared"].is_null());
    let silent: Vec<&Value> =
        engine.filter(|component| !component["about"].is_string()).map(|c| &c["name"]).collect();
    assert!(silent.is_empty(), "{silent:?}");
    assert_eq!(
        components.len(),
        56,
        "the engine's 57 but `Font`, which comes with text styles, and `Emitter` and `Burst`, which come with specks, and the game's two"
    );
}

#[test]
fn the_world_can_be_read_and_written_field_by_field() {
    let mut server = game();
    let components = call(&mut server, "world.components", json!({}));
    let components = components["components"].as_array().unwrap();
    let names: Vec<_> = components.iter().map(|component| component["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "Transform",
            "Rect",
            "Sprite",
            "Text",
            "Tilemap",
            "Camera",
            "Pass",
            "Screen",
            "Opacity",
            "Tint",
            "Rotation",
            "Shadow",
            "Outline",
            "Pivot",
            "Blend",
            "Slice",
            "YSort",
            "Mask",
            "Order",
            "Scale",
            "Shape",
            "Corners",
            "Border",
            "Halo",
            "Gradient",
            "Backdrop",
            "Repeat",
            "Wrap",
            "Skin",
            "Spin",
            "Follow",
            "Shake",
            "Clip",
            "Tween",
            "Reach",
            "Parent",
            "For",
            "Tags",
            "Note",
            "Player",
            "Solid"
        ]
    );
    let player = names.iter().position(|name| *name == "Player").unwrap();
    assert_eq!(
        components[player]["fields"],
        json!([
            {"name": "grounded", "type": "bool", "default": false, "role": null, "range": null, "words": null, "names": [], "about": null},
            {"name": "vy", "type": "f32", "default": 0.0, "role": null, "range": null, "words": null, "names": [], "about": null}
        ])
    );
    // The project's own say where they are declared, for an editor to open; the engine's
    // do not. A field says the range it is meant to stay in, when it has one.
    assert_eq!(components[player]["declared"], json!({"file": "game.toml", "line": 18}));
    assert_eq!(components[8]["declared"], json!(null));
    assert_eq!(
        (&components[8]["name"], &components[8]["fields"][0]["range"]),
        (&json!("Opacity"), &json!({"min": 0.0, "max": 1.0, "step": null}))
    );
    // A field that is a colour says so; it is a whole number like any other.
    let roles = |component: usize| -> Vec<String> {
        let fields = components[component]["fields"].as_array().unwrap().iter();
        fields
            .filter(|field| field["role"] == "color")
            .map(|field| field["name"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        [roles(0), roles(1), roles(2), roles(3)],
        [vec![], vec!["color".to_owned()], vec!["tint".to_owned()], vec!["color".to_owned()]]
    );
    let color =
        components[1]["fields"].as_array().unwrap().iter().find(|field| field["name"] == "color").unwrap();
    assert_eq!(
        color,
        &json!({"name": "color", "type": "i32", "default": 0xffffff, "role": "color", "range": null, "words": null, "names": [], "about": "The colour as `0xRRGGBB`: red, green and blue, two hex digits each. Higher bits are ignored"})
    );

    let before = call(&mut server, "game.info", json!({}))["checksum"].clone();
    let set = json!({"entity": "player", "component": "Transform", "field": "x", "value": 500.5});
    let done = call(&mut server, "world.set", set);
    assert_eq!(done, json!({"entity": "e7.0", "component": "Transform", "field": "x", "value": 500.5}));
    let moved = call(&mut server, "world.get", json!({"entity": "player", "component": "Transform"}));
    assert_eq!(moved["components"], json!({"Transform": {"x": 500.5, "y": 118.0}}));
    assert_ne!(
        call(&mut server, "game.info", json!({}))["checksum"],
        before,
        "a write shows in the checksum"
    );

    // A whole number is a fine value for a float field; each other type takes only its own.
    call(
        &mut server,
        "world.set",
        json!({"entity": "player", "component": "Transform", "field": "x", "value": 3}),
    );
    call(
        &mut server,
        "world.set",
        json!({"entity": "player", "component": "Rect", "field": "layer", "value": 2}),
    );
    call(
        &mut server,
        "world.set",
        json!({"entity": "player", "component": "Player", "field": "grounded", "value": true}),
    );
    let wrong = [
        (
            json!({"entity": "player", "component": "Rect", "field": "layer", "value": 2.5}),
            "holds a whole number that fits 32 bits, but was given 2.5, which is not a whole number.",
        ),
        (
            json!({"entity": "player", "component": "Rect", "field": "layer", "value": 3000000000u64}),
            "but was given 3000000000, which does not fit 32 bits.",
        ),
        (
            json!({"entity": "player", "component": "Player", "field": "grounded", "value": 1}),
            "holds true or false",
        ),
        (
            json!({"entity": "player", "component": "Transform", "field": "x", "value": "far"}),
            "was given the string \"far\".",
        ),
    ];
    for (params, says) in wrong {
        let error = refused(&mut server, "world.set", params);
        assert_eq!((error["code"].as_i64(), error["data"]["code"].as_str()), (Some(1), Some("E0416")));
        assert!(error["message"].as_str().unwrap().contains(says), "{error}");
    }
    let after = call(&mut server, "world.get", json!({"entity": "player", "component": "Rect"}));
    assert_eq!(after["components"]["Rect"]["layer"], 2, "a refused write changes nothing");
}

#[test]
fn a_reload_through_the_protocol_changes_the_jump_and_keeps_the_game() {
    let mut server = game();
    let source = fs::read_to_string(fixtures().join("demo.luau")).unwrap();
    let higher = source.replace("jump_speed = 620", "jump_speed = 900");
    assert_ne!(higher, source);

    let peak = |server: &mut Server| {
        call(server, "input.set", json!({"player": 0, "action": "jump", "value": 1}));
        call(server, "game.step", json!({"steps": 2}));
        call(server, "input.set", json!({"player": 0, "action": "jump", "value": 0}));
        let mut highest: f64 = 0.0;
        for _ in 0..120 {
            call(server, "game.step", json!({}));
            let player = call(server, "world.get", json!({"entity": "player", "component": "Transform"}));
            highest = highest.max(player["components"]["Transform"]["y"].as_f64().unwrap());
        }
        highest
    };
    call(&mut server, "game.step", json!({"steps": 20}));
    let low = peak(&mut server);

    let before = call(&mut server, "game.info", json!({}));
    let reloaded = call(&mut server, "script.reload", json!({"name": "demo.luau", "source": higher}));
    assert_eq!(reloaded, json!({"name": "demo.luau", "step": before["step"], "queued": false}));
    assert_eq!(
        call(&mut server, "game.info", json!({})),
        before,
        "a reload does not touch the world or the clock"
    );
    let high = peak(&mut server);
    // From the ground the centre peaks near 222 at a jump speed of 620, and near 337 at 900.
    assert!((215.0..230.0).contains(&low) && (325.0..345.0).contains(&high), "peaks: {low} then {high}");

    // Code that does not load is refused with the script's error, file and line; the old code stays.
    let broken = refused(
        &mut server,
        "script.reload",
        json!({"name": "demo.luau", "source": "function step(dt)\n  oops(\n"}),
    );
    assert_eq!(broken["code"], 1);
    assert_eq!(broken["data"]["code"], "E0301");
    assert_eq!(broken["data"]["file"], "demo.luau");
    assert!(broken["data"]["line"].is_u64(), "{broken}");
    assert_eq!(peak(&mut server), high, "the game still runs the last code that loaded");
    let unknown = refused(&mut server, "script.reload", json!({"name": "other.luau", "source": ""}));
    assert_eq!(unknown["data"]["code"], "E0415");
    assert!(unknown["message"].as_str().unwrap().ends_with("It has: demo.luau."), "{unknown}");
}

#[test]
fn a_frame_is_captured_as_a_png_of_the_current_world() {
    let mut server = game();
    let request = r#"{"jsonrpc":"2.0","id":"shot","method":"frame.capture"}"#;
    let reply = send(&mut server, request);
    assert_eq!(reply["id"], "shot", "a string id is echoed as a string");
    if reply.get("error").is_some()
        && no_adapter("a_frame_is_captured_as_a_png_of_the_current_world", &reply["error"]["data"]["code"])
    {
        // The session is still usable after the refusal.
        assert_eq!(call(&mut server, "game.step", json!({}))["step"], 1);
        return;
    }
    let frame = &reply["result"];
    assert_eq!((frame["width"].as_u64(), frame["height"].as_u64()), (Some(960), Some(540)));
    // It says which part of the world it shows, as frame.view does, shrunk or not.
    let view = call(&mut server, "frame.view", json!({}))["view"].clone();
    assert!(view["right"].is_number() && frame["view"] == view, "{view}");
    assert_eq!(call(&mut server, "frame.capture", json!({"width": 480}))["view"], view);
    let (width, height, rgba) = decode(&unbase64(frame["png"].as_str().unwrap()));
    assert_eq!((width, height), (960, 540));
    let pixel = |rgba: &[u8], x: usize, y: usize| rgba[((539 - y) * 960 + x) * 4..][..4].to_vec();
    assert_eq!(pixel(&rgba, 10, 500), [0x15, 0x17, 0x1c, 255], "background");
    assert_eq!(pixel(&rgba, 120, 118), [0xf2, 0x36, 0x4b, 255], "the player where the scene put it");

    // Move the player through the protocol; the next capture shows it there.
    call(
        &mut server,
        "world.set",
        json!({"entity": "player", "component": "Transform", "field": "x", "value": 800}),
    );
    let moved = call(&mut server, "frame.capture", json!({}));
    let (_, _, rgba) = decode(&unbase64(moved["png"].as_str().unwrap()));
    assert_eq!(pixel(&rgba, 800, 118), [0xf2, 0x36, 0x4b, 255], "the player where it was moved to");
    assert_eq!(pixel(&rgba, 120, 118), [0x15, 0x17, 0x1c, 255], "and no longer where it was");
}

#[test]
fn game_time_sets_the_rate_a_clock_runs_the_game_at_and_stepping_does_not_mind_it() {
    let mut server = game();
    assert_eq!(call(&mut server, "game.time", json!({})), json!({"step": 0, "rate": 1.0}));
    assert_eq!(call(&mut server, "game.time", json!({"rate": 0})), json!({"step": 0, "rate": 0.0}));
    // Paused, the game still moves when it is stepped: that is the single step.
    assert_eq!(call(&mut server, "game.step", json!({"steps": 3}))["step"], 3);
    assert_eq!(call(&mut server, "game.time", json!({"rate": 0.25})), json!({"step": 3, "rate": 0.25}));
    // Loading the game again keeps the rate: a paused display stays paused.
    call(&mut server, "game.reset", json!({}));
    assert_eq!(call(&mut server, "game.time", json!({})), json!({"step": 0, "rate": 0.25}));
    for rate in [json!(0.05), json!(4.5), json!(-1)] {
        let error = refused(&mut server, "game.time", json!({"rate": rate}));
        assert_eq!(error["data"]["code"], "E0413", "{error}");
        assert!(
            error["message"].as_str().unwrap().contains("must be 0 (paused) or from 0.1 to 4."),
            "{error}"
        );
    }
    assert_eq!(call(&mut server, "game.time", json!({}))["rate"], 0.25, "a refused rate changes nothing");
}

#[test]
fn bad_lines_get_proper_errors_and_the_session_stays_usable() {
    let mut server = game();
    let cases: [(&str, i64, &str, Value); 12] = [
        ("{not json", -32700, "E0410", Value::Null),
        ("[]", -32600, "E0411", Value::Null),
        (r#"[{"jsonrpc":"2.0","id":1,"method":"game.info"}]"#, -32600, "E0411", Value::Null),
        ("42", -32600, "E0411", Value::Null),
        (r#"{"id":3,"method":"game.info"}"#, -32600, "E0411", json!(3)),
        (r#"{"jsonrpc":"2.0","id":4}"#, -32600, "E0411", json!(4)),
        (r#"{"jsonrpc":"2.0","id":{},"method":"game.info"}"#, -32600, "E0411", Value::Null),
        (r#"{"jsonrpc":"2.0","id":5,"method":"game.fly"}"#, -32601, "E0412", json!(5)),
        (r#"{"jsonrpc":"2.0","id":6,"method":"game.step","params":[10]}"#, -32602, "E0413", json!(6)),
        (
            r#"{"jsonrpc":"2.0","id":7,"method":"game.step","params":{"steps":"ten"}}"#,
            -32602,
            "E0413",
            json!(7),
        ),
        (r#"{"jsonrpc":"2.0","id":8,"method":"game.step","params":{"count":10}}"#, -32602, "E0413", json!(8)),
        (
            r#"{"jsonrpc":"2.0","id":9,"method":"world.get","params":{"component":"Rect"}}"#,
            -32602,
            "E0413",
            json!(9),
        ),
    ];
    for (line, number, code, id) in cases {
        let reply = send(&mut server, line);
        assert_eq!(reply["id"], id, "{line}");
        assert_eq!(reply["error"]["code"], number, "{line}: {reply}");
        assert_eq!(reply["error"]["data"]["code"], code, "{line}: {reply}");
        assert!(reply["error"]["message"].as_str().unwrap().starts_with(code), "{reply}");
    }
    let says = |server: &mut Server, method: &str, params: Value| {
        refused(server, method, params)["message"].as_str().unwrap().to_owned()
    };
    assert!(says(&mut server, "game.step", json!({"count": 1}))
        .contains("It takes {steps?: integer, until?: record, checksum?: value}."));
    assert!(says(&mut server, "game.step", json!({"steps": -1})).contains("\"steps\" must be a whole number"));
    assert!(says(&mut server, "game.step", json!({"steps": 0})).contains("must be from 1 to 36000"));
    assert!(says(&mut server, "world.get", json!({"component": "Rect"})).contains("\"entity\" is missing"));
    assert!(says(&mut server, "input.set", json!({"player": 0, "action": "jump", "value": 1.5}))
        .contains("\"value\" is 1.5, but must be from -1 to 1"));
    assert!(says(&mut server, "input.set", json!({"player": 0, "action": "jump", "value": -7}))
        .contains("Nothing was changed."));
    assert!(says(&mut server, "game.reset", json!({"seed": 4294967296u64}))
        .contains("must be from 0 to 4294967295"));

    // Requests that are well formed but name something the game does not have.
    let refusals = [
        ("world.get", json!({"entity": "nobody", "component": "Transform"}), "E0414"),
        ("world.get", json!({"entity": "e7.1", "component": "Transform"}), "E0414"),
        ("world.get", json!({"entity": "player", "component": "Wings"}), "E0415"),
        ("world.get", json!({"entity": "ground", "component": "Player"}), "E0003"),
        (
            "world.set",
            json!({"entity": "player", "component": "Transform", "field": "z", "value": 1}),
            "E0004",
        ),
        ("world.entities", json!({"with": ["Rect", "Wings"]}), "E0415"),
        ("input.set", json!({"player": 0, "action": "fly", "value": 1}), "E0415"),
        ("input.set", json!({"player": 1, "action": "jump", "value": 1}), "E0415"),
        ("script.state", json!({"name": "other.luau"}), "E0415"),
    ];
    for (method, params, code) in refusals {
        let error = refused(&mut server, method, params.clone());
        assert_eq!(
            (error["code"].as_i64(), error["data"]["code"].as_str()),
            (Some(1), Some(code)),
            "{method} {params}"
        );
    }

    // Nothing above moved the game, and it still answers.
    let info = call(&mut server, "game.info", json!({}));
    assert_eq!(info["step"], 0);
    assert_eq!(call(&mut server, "game.step", json!({"steps": 3}))["step"], 3);
}

#[test]
fn a_notification_is_carried_out_and_never_answered() {
    let mut server = game();
    assert_eq!(server.handle(r#"{"jsonrpc":"2.0","method":"game.step","params":{"steps":5}}"#), None);
    assert_eq!(server.handle(r#"{"jsonrpc":"2.0","method":"game.fly"}"#), None, "not even when it fails");
    assert_eq!(call(&mut server, "game.info", json!({}))["step"], 5);
}

#[test]
fn a_script_that_fails_mid_run_is_an_error_with_its_file_and_line() {
    let mut server = game();
    let source = "function step(dt)\n  local n = nil\n  return n.x\nend\n";
    call(&mut server, "script.reload", json!({"name": "demo.luau", "source": source}));
    let error = refused(&mut server, "game.step", json!({"steps": 10}));
    // And where on the line, with the name that was nil: a local, so since when is not known.
    let nil = json!({
        "name": "n", "how": "index", "key": "x", "op": null, "also": [], "since": null,
        "last_written": null,
    });
    assert_eq!(
        error["data"],
        json!({"code": "E0302", "file": "demo.luau", "line": 3, "column": 10, "nil": nil})
    );
    let good = fs::read_to_string(fixtures().join("demo.luau")).unwrap();
    call(&mut server, "script.reload", json!({"name": "demo.luau", "source": good}));
    let step = call(&mut server, "game.info", json!({}))["step"].as_u64().unwrap();
    assert_eq!(call(&mut server, "game.step", json!({}))["step"], step + 1, "the game runs again");
}

#[test]
fn a_connection_runs_only_the_commands_of_the_class_it_was_granted() {
    for granted in [Trust::Read, Trust::Write, Trust::Trusted] {
        // Counted from the declarations, not pinned: a new command is held to its class.
        let allowed = CATALOGUE.iter().filter(|command| command.trust <= granted).count();
        assert!(allowed > 0 && (granted != Trust::Trusted || allowed == CATALOGUE.len()));
        let mut server = served(Dialect::Protocol, granted);
        let mut ran = 0;
        for command in CATALOGUE {
            // Empty parameters: a command that is let through fails on them or runs.
            let request = json!({"jsonrpc": "2.0", "id": 1, "method": command.name});
            let reply = send(&mut server, &request.to_string());
            let code = reply["error"]["data"]["code"].as_str();
            assert_eq!(code == Some("E0417"), command.trust > granted, "{} for {granted:?}", command.name);
            ran += usize::from(code != Some("E0417"));
        }
        assert_eq!(ran, allowed, "{granted:?}");
    }
    // copy.make made copies in the fixture's folder: none is left there.
    let mut owner = served(Dialect::Protocol, Trust::Trusted);
    for copy in call(&mut owner, "copy.list", json!({}))["copies"].as_array().unwrap() {
        call(&mut owner, "copy.drop", json!({"copy": copy["copy"]}));
    }
    let mut reader = served(Dialect::Protocol, Trust::Read);
    let error = refused(&mut reader, "game.step", json!({}));
    assert!(error["message"].as_str().unwrap().contains("needs the \"write\" trust class"), "{error}");
    assert_eq!(call(&mut reader, "game.info", json!({}))["step"], 0, "the refused step did not run");
}

#[test]
fn lines_are_served_over_any_reader_and_writer() {
    let mut server = game();
    let input = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"game.step\"}\n\n  \nnonsense\r\n\
                 {\"jsonrpc\":\"2.0\",\"method\":\"game.step\"}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"game.info\"}";
    let mut output = Vec::new();
    server.serve(input.as_bytes(), &mut output).unwrap();
    let replies: Vec<Value> =
        String::from_utf8(output).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(replies.len(), 3, "blank lines and the notification get no reply");
    assert_eq!(replies[0]["result"]["step"], 1);
    assert_eq!(replies[1]["error"]["code"], -32700);
    assert_eq!(replies[2]["result"]["step"], 2, "the last line needs no line break");
}

#[test]
fn a_local_port_serves_one_client_after_another_and_the_game_carries_on() {
    let listener = Listener::bind(0).unwrap();
    let port = listener.port().unwrap();
    assert_ne!(port, 0);
    let taken = Listener::bind(port).err().expect("the port is taken now");
    assert_eq!(taken.code(), "E0406");
    let token = listener.token().to_owned();

    let client = std::thread::spawn(move || {
        let mut steps = Vec::new();
        for _ in 0..2 {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
            assert!(stream.peer_addr().unwrap().ip().is_loopback());
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            common::auth(&mut stream, &mut reader, &token);
            stream
                .write_all(
                    b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"game.step\",\"params\":{\"steps\":30}}\n",
                )
                .unwrap();
            let mut reply = String::new();
            reader.read_line(&mut reply).unwrap();
            let reply: Value = serde_json::from_str(&reply).unwrap();
            steps.push(reply["result"]["step"].as_u64().unwrap());
        }
        steps
    });
    // The session is not `Send`, so it is served here and the clients run on the thread.
    let mut server = game();
    listener.serve_next(&mut server).unwrap();
    listener.serve_next(&mut server).unwrap();
    assert_eq!(client.join().unwrap(), [30, 60], "the second client found the game where the first left it");
}

#[test]
fn reloads_are_remembered_with_their_outcome() {
    let mut server = game();
    assert_eq!(call(&mut server, "script.reloads", json!({}))["reloads"], json!([]));
    let good = fs::read_to_string(fixtures().join("demo.luau")).unwrap();
    call(&mut server, "game.step", json!({"steps": 4}));
    call(&mut server, "script.reload", json!({"name": "demo.luau", "source": good}));
    refused(&mut server, "script.reload", json!({"name": "demo.luau", "source": "function step("}));

    let reloads = call(&mut server, "script.reloads", json!({}))["reloads"].clone();
    let first = json!({
        "number": 1, "script": "demo.luau", "step": 4, "source": "command", "ok": true, "error": null,
        "ms_to_step": null, "ms_to_screen": null, "ms_from_save": null, "ms_compile": null, "state": [],
    });
    assert_eq!(reloads[0], first, "no step since, so it has not run; no window, so it is not shown");
    assert_eq!((reloads[1]["number"].as_u64(), reloads[1]["ok"].as_bool()), (Some(2), Some(false)));
    assert!(reloads[1]["error"].as_str().unwrap().starts_with("E0301 demo.luau line 1: "), "{reloads}");

    // Only the latest 32 are kept, and their numbers go on counting.
    for _ in 0..40 {
        call(&mut server, "script.reload", json!({"name": "demo.luau", "source": "function step(dt) end"}));
    }
    let reloads = call(&mut server, "script.reloads", json!({}))["reloads"].clone();
    let numbers: Vec<u64> =
        reloads.as_array().unwrap().iter().map(|reload| reload["number"].as_u64().unwrap()).collect();
    assert_eq!(numbers, (11..=42).collect::<Vec<_>>());
}

#[test]
fn a_served_game_times_each_stage_of_a_step_and_reads_move_no_frame() {
    let mut server = game();
    let input = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"game.step\",\"params\":{\"steps\":5}}\n\
                 {\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"profile.steps\",\"params\":{\"from\":5,\"to\":5,\"spans\":true}}\n\
                 {\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"profile.frame\"}\n\
                 {\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"profile.frame\"}\n";
    let mut output = Vec::new();
    server.serve(input.as_bytes(), &mut output).unwrap();
    let replies: Vec<Value> =
        String::from_utf8(output).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();

    let step = &replies[1]["result"]["steps"][0];
    let spans: Vec<_> = step["spans"]
        .as_array()
        .unwrap()
        .iter()
        .map(|span| (span["name"].as_str().unwrap(), span["count"].as_u64().unwrap()))
        .collect();
    // A step: the step, each of its stages in the order they run, the one script inside
    // its stage, its `step` function and the three `each` it calls (one place in the tree
    // each, by the line that calls it), and the sound that follows the step.
    let stages = [
        ("step", 1),
        ("input", 1),
        ("stream", 1),
        ("ui", 1),
        ("physics", 1),
        ("scripts", 1),
        ("script demo.luau", 1),
        ("step()", 1),
        ("each", 1),
        ("each", 1),
        ("each", 1),
        ("animation", 1),
        ("layout", 1),
        ("events", 1),
        ("sound", 1),
    ];
    assert_eq!(spans, stages);
    assert!(step["ms"].as_f64().unwrap() > 0.0, "{step}");
    // Nothing was drawn: what was counted is the scripts' work, the same every run.
    let counted: Vec<&str> = step["counters"].as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(counted, ["script_work", "script_work demo.luau"], "{step}");
    // profile.frame tells the last frame that drew a picture: none yet; reading moves nothing.
    let frame = &replies[2]["result"];
    assert_eq!((&frame["frame"], &frame["step"], &frame["spans"]), (&json!(0), &Value::Null, &json!([])));
    assert_eq!(&replies[3]["result"], frame, "a read is no frame that drew");
}

#[test]
fn an_inbox_hands_tcp_requests_to_the_thread_that_owns_the_game() {
    let listener = Listener::bind(0).unwrap();
    let port = listener.port().unwrap();
    let token = listener.token().to_owned();
    let inbox = listener.into_inbox();
    let mut server = game();
    assert_eq!(inbox.answer(&mut server, Duration::from_millis(1)), 0, "nothing waiting returns at once");

    let client = |steps: u64| {
        let token = token.clone();
        std::thread::spawn(move || {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            common::auth(&mut stream, &mut reader, &token);
            let mut seen = Vec::new();
            for _ in 0..3 {
                let request =
                    json!({"jsonrpc": "2.0", "id": 1, "method": "game.step", "params": {"steps": steps}});
                stream.write_all(format!("{request}\n\n").as_bytes()).unwrap();
                let mut reply = String::new();
                reader.read_line(&mut reply).unwrap();
                seen.push(serde_json::from_str::<Value>(&reply).unwrap()["result"]["step"].as_u64().unwrap());
            }
            seen
        })
    };
    // Two clients at once; their requests interleave but each is answered in its own order.
    let (ones, tens) = (client(1), client(10));
    let mut answered = 0;
    while answered < 6 {
        answered += inbox.answer(&mut server, Duration::from_millis(2));
        std::thread::yield_now();
    }
    let (ones, tens) = (ones.join().unwrap(), tens.join().unwrap());
    assert!(ones.is_sorted() && tens.is_sorted(), "{ones:?} {tens:?}");
    assert_eq!(ones.iter().chain(&tens).max(), Some(&33), "all six requests ran on one game: 3 + 30 steps");
    assert_eq!(call(&mut server, "game.info", json!({}))["step"], 33);
}

#[test]
fn one_read_returns_every_component_of_an_entity() {
    let mut server = game();
    let player = call(&mut server, "world.get", json!({"entity": "player"}));
    assert_eq!(
        player,
        json!({"entity": "e7.0", "components": {
            "Player": {"grounded": false, "vy": 0.0},
            "Rect": {"alpha": 1.0, "color": 0xf2364b, "h": 36.0, "layer": 2, "w": 36.0},
            "Transform": {"x": 120.0, "y": 118.0},
        }})
    );
    let one = call(&mut server, "world.get", json!({"entity": "player", "component": "Transform"}));
    assert_eq!(one, json!({"entity": "e7.0", "components": {"Transform": {"x": 120.0, "y": 118.0}}}));
}

#[test]
fn game_info_reports_the_frame_the_players_and_a_script_that_never_runs() {
    let info = call(&mut game(), "game.info", json!({}));
    assert_eq!(
        (info["width"].as_u64(), info["height"].as_u64(), info["players"].as_u64()),
        (Some(960), Some(540), Some(1))
    );
    assert_eq!(info["warnings"], json!([]));

    let files = vec![
        (
            "game.toml".to_owned(),
            "scene = \"s.toml\"\nscripts = [\"idle.luau\"]\n[window]\nsize = [320, 200]\n".to_owned(),
        ),
        ("s.toml".to_owned(), String::new()),
        ("idle.luau".to_owned(), "local function step(dt) end".to_owned()),
    ];
    let info = call(&mut serve_texts(files), "game.info", json!({}));
    assert_eq!((info["width"].as_u64(), info["height"].as_u64()), (Some(320), Some(200)));
    let warnings = info["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0]
        .as_str()
        .unwrap()
        .starts_with("W0308 idle.luau: the script defines no `step` function"));
}

#[test]
fn the_pong_fixture_s_recorded_match_ends_five_to_one() {
    let mut session = Session::load(&fixtures().join("../pong/game.toml")).unwrap();
    assert_eq!((session.players(), session.seed(), session.frame_size()), (2, 7, (960, 540)));
    assert_eq!(session.warnings(), [] as [String; 0]);
    for _ in 0..2124 {
        session.step_recorded().unwrap();
    }
    assert_eq!(format!("{:016x}", session.checksum()), "c9017ffb53a25238");
    // The match is over: nothing moves any more, so the checksum stands still.
    for _ in 0..60 {
        session.step_recorded().unwrap();
    }
    assert_eq!(format!("{:016x}", session.checksum()), "c9017ffb53a25238");
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let score = call(&mut server, "world.get", json!({"entity": "match"}));
    assert_eq!(
        score["components"]["Match"],
        json!({"score0": 5, "score1": 1, "winner": 0, "serve_in": 45, "serve_to": 1})
    );
}

#[test]
fn the_key_map_is_read_as_the_project_wrote_it_with_every_key_name_there_is() {
    let session = Session::load(&fixtures().join("../pong/game.toml")).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let found = call(&mut server, "input.keys", json!({}));
    assert_eq!(
        found["keys"],
        json!([
            {"action": "move", "player": 0, "key": null, "negative": "S", "positive": "W"},
            {"action": "move", "player": 1, "key": null, "negative": "Down", "positive": "Up"},
        ])
    );
    let names = found["names"].as_array().unwrap();
    // The keys (the keyboard's rest after the pad's buttons, then Android's Back), the
    // sticks, then the motions.
    assert_eq!(names.len(), 117 + 4 + 4);
    assert_eq!((&names[47]["name"], &names[120]["name"]), (&json!("PadA"), &json!("PadRightY")));
    assert_eq!((&names[63]["name"], &names[124]["name"]), (&json!("PageUp"), &json!("MouseDeltaY")));
    assert_eq!(names[116], json!({"name": "Back", "code": "Back"}));
    assert_eq!(names[44], json!({"name": "MouseLeft", "code": "MouseLeft"}));
    assert_eq!(found["pointer"], json!(null));
    assert_eq!(
        (&names[0], &names[26]),
        (&json!({"name": "A", "code": "KeyA"}), &json!({"name": "0", "code": "Digit0"}))
    );
    assert_eq!(
        (&names[36], &names[40]),
        (&json!({"name": "Space", "code": "Space"}), &json!({"name": "Left", "code": "ArrowLeft"}))
    );

    // A button has `key`; a name that is no key is given as written.
    let project = "scene = \"s.toml\"\n[input]\nactions = [\"jump\", \"at_x\", \"at_y\"]\npointer = { x = \"at_x\", y = \"at_y\" }\n[input.keys]\njump = [\"Space\", { player = 0, key = \"Spacebar\" }]\n";
    let files =
        vec![("game.toml".to_owned(), project.as_bytes().to_vec()), ("s.toml".to_owned(), Vec::new())];
    let session = Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    assert_eq!(
        call(&mut server, "input.keys", json!({}))["keys"],
        json!([
            {"action": "jump", "player": 0, "key": "Space", "negative": null, "positive": null},
            {"action": "jump", "player": 0, "key": "Spacebar", "negative": null, "positive": null},
        ])
    );
    let pointer = call(&mut server, "input.keys", json!({}))["pointer"].clone();
    assert_eq!(pointer, json!({"x": "at_x", "y": "at_y", "player": 0}));
}

/// `input.set` takes several actions at once, as game.try's inputs write a stretch;
/// one that cannot be held refuses them all. A parameter mistyped says what it meant.
#[test]
fn input_set_takes_the_map_form_and_a_mistyped_parameter_says_what_it_meant() {
    let mut server = game();
    let held = call(&mut server, "input.set", json!({"actions": {"move_x": -1, "jump": 1}}));
    assert_eq!(held["actions"], json!({"jump": 1.0, "move_x": -1.0}), "{held}");
    assert_eq!(held["player"], 0);
    let wrong = refused(&mut server, "input.set", json!({"actions": {"move_x": 0, "jupm": 1}}));
    assert!(wrong["message"].as_str().unwrap().contains("Did you mean \"jump\"?"), "{wrong}");
    let both =
        refused(&mut server, "input.set", json!({"action": "jump", "value": 1, "actions": {"jump": 0}}));
    assert!(both["message"].as_str().unwrap().contains("one of the two forms"), "{both}");
    let typo = refused(&mut server, "input.set", json!({"actoin": "jump", "value": 1}));
    assert!(
        typo["message"]
            .as_str()
            .unwrap()
            .contains("it has no parameter \"actoin\". Did you mean \"action\"?"),
        "{typo}"
    );
    // The old form is as it was.
    let one = call(&mut server, "input.set", json!({"player": 0, "action": "jump", "value": 0}));
    assert_eq!((one["action"].clone(), one["value"].clone()), (json!("jump"), json!(0.0)));
}
