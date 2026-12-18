//! Ballast, the template made of physics: its recorded game through a session, room by
//! room, and what its rooms do to a player who does the wrong thing.

mod common;

use common::{fixtures, send};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn ballast() -> Server {
    let session = Session::load(&fixtures().join("../ballast/game.toml")).unwrap();
    assert_eq!((session.players(), session.frame_size()), (1, (960, 540)));
    assert_eq!(session.warnings(), [] as [String; 0]);
    assert!(session.uses_physics());
    Server::new(session, Dialect::Protocol, Trust::Write)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())["result"].clone()
}

fn read(server: &mut Server, entity: &str, component: &str) -> Value {
    call(server, "world.get", json!({"entity": entity, "component": component}))["components"][component]
        .clone()
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or_else(|| panic!("{value}"))
}

/// Starts the game from its title, in the room named.
fn started(room: &str) -> Server {
    let mut server = ballast();
    press(&mut server, "jump", 1.0, 1);
    press(&mut server, "jump", 0.0, 1);
    assert_eq!(read(&mut server, "game", "Game")["mode"], "play");
    if room != "room1.toml" {
        call(&mut server, "scene.load", json!({"name": room}));
        call(&mut server, "game.step", json!({"steps": 1}));
    }
    server
}

fn press(server: &mut Server, action: &str, value: f64, steps: u64) {
    call(server, "input.set", json!({"player": 0, "action": action, "value": value}));
    call(server, "game.step", json!({"steps": steps}));
}

fn put(server: &mut Server, entity: &str, x: f64, y: f64) {
    for (field, value) in [("x", x), ("y", y)] {
        call(
            server,
            "world.set",
            json!({"entity": entity, "component": "Transform", "field": field, "value": value}),
        );
    }
}

fn darts(server: &mut Server) -> Vec<f64> {
    let found = call(server, "world.query", json!({"with": ["Dart"], "fields": ["Transform.x"]}));
    found["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|dart| number(&dart["components"]["Transform"]["x"]))
        .collect()
}

#[test]
fn the_recorded_game_goes_through_three_rooms_by_way_of_every_machine() {
    let mut server = ballast();
    assert!(server.session().recording_file().is_some_and(|file| file.ends_with("run.toml")));
    // The step each thing first happened in, in the order the game asks for them: the
    // crate on the first switch, a ride on the lift, the second switch, the seesaw
    // tipped, the second room, its switch, its bridge down, the third room, a dart in
    // flight, a ride on the platform, and the last door.
    let mut first: [Option<u64>; 11] = [None; 11];
    let mut mark = |at: usize, step: u64, happened: bool| {
        if happened {
            first[at].get_or_insert(step);
        }
    };
    // The recorded player opens the pause menu once, in the second room, looks at it
    // for 40 steps and resumes: what the room was like in each of those steps.
    let mut held: Vec<Value> = Vec::new();
    for step in 1..=2009u64 {
        server.session().step_recorded().unwrap();
        let game = read(&mut server, "game", "Game");
        let (hero, mover) = (read(&mut server, "hero", "Transform"), read(&mut server, "hero", "Mover"));
        if game["mode"] == "pause" {
            let cart = call(&mut server, "world.get", json!({"entity": "cart"}))["components"].clone();
            held.push(json!([
                game["steps"],
                hero,
                mover,
                cart,
                call(&mut server, "physics.read", json!({}))["shapes"]
            ]));
        }
        assert_eq!((&mover["crushed"], &game["falls"]), (&json!(false), &json!(0)), "step {step}");
        // Inside the room, in every room: the walls are a tile thick.
        let (x, y) = (number(&hero["x"]), number(&hero["y"]));
        assert!(x > 21.9 && x < 458.1 && y > 27.9 && y < 200.0, "step {step}: {x}, {y}");
        let grounded = mover["grounded"] == true;
        match game["room"].as_u64().unwrap() {
            1 => {
                // Never inside the ledge it rides up beside.
                assert!(!(x > 202.5 && x < 341.5 && y < 107.5), "step {step}: in the ledge at {x}, {y}");
                let lift = number(&read(&mut server, "lift", "Transform")["y"]);
                let angle = read(&mut server, "plank", "Rotation")["angle"].as_f64();
                mark(0, step, game["a"] == true);
                mark(1, step, grounded && lift > 50.0 && (y - lift - 15.0).abs() < 0.6);
                mark(2, step, game["b"] == true);
                mark(3, step, angle.is_some_and(|angle| angle > 19.0));
            }
            2 => {
                let angle = number(&read(&mut server, "bridge", "Rotation")["angle"]);
                mark(4, step, true);
                mark(5, step, game["c"] == true);
                mark(6, step, angle.abs() > 179.0);
                // Over the gap only on the bridge, whose top is level with the banks.
                assert!(!(x > 198.0 && x < 314.0) || (y - 76.0).abs() < 1.0, "step {step}: {x}, {y}");
            }
            _ => {
                let platform = number(&read(&mut server, "platform", "Transform")["x"]);
                let shield = number(&read(&mut server, "shield", "Transform")["x"]);
                let flying = darts(&mut server);
                // No dart is ever past the shield, and the hero is behind it or above it.
                assert!(flying.iter().all(|dart| *dart > shield), "step {step}: {flying:?} past {shield}");
                assert!(x < shield || y > 40.0, "step {step}: in the open at {x}, {y}");
                mark(7, step, true);
                mark(8, step, !flying.is_empty());
                mark(9, step, grounded && (x - platform).abs() < 14.0 && x > 360.0 && x < 424.0);
            }
        }
        mark(10, step, game["mode"] == "win");
    }
    let order = first.map(|step| step.expect("every machine was used"));
    assert!(order.is_sorted(), "{order:?}");
    // Paused in the middle of pushing the cart: nothing of the room moved or counted.
    assert_eq!(held.len(), 40, "the steps the menu was up");
    assert!(held.iter().all(|step| *step == held[0]), "the room held still");
    assert!(
        held[0][3]["Body"]["vx"].as_f64().unwrap() > 10.0,
        "the cart kept its speed: {}",
        held[0][3]["Body"]
    );
    assert_eq!(format!("{:016x}", server.session().checksum()), "e6fd57f57eb7a3cd");
    assert_eq!(
        read(&mut server, "game", "Game"),
        json!({"mode": "win", "room": 3, "steps": 1847, "falls": 0, "a": false, "b": false, "c": false})
    );
    // Letting the chain go is despawning a joint, which is no mistake: nothing was warned of.
    assert_eq!(server.session().warnings(), [] as [String; 0]);
}

#[test]
fn a_switch_is_down_only_while_something_is_on_it_and_the_lift_crushes_who_stands_under_it() {
    let mut server = started("room1.toml");
    // Walking over the first switch puts it down, and walking off lets it up: the crate
    // is moved out of the way, so it is not what holds it.
    put(&mut server, "crate", 160.0, 24.0);
    press(&mut server, "move", -1.0, 30);
    assert_eq!(read(&mut server, "game", "Game")["a"], false, "not there yet");
    press(&mut server, "move", -1.0, 20);
    assert_eq!(read(&mut server, "game", "Game")["a"], true, "{}", read(&mut server, "hero", "Transform"));
    press(&mut server, "move", 1.0, 60);
    assert_eq!(read(&mut server, "game", "Game")["a"], false);

    // With the crate on the switch the lift runs. Standing where it comes down is being
    // crushed against the floor: the game puts the hero back at its start and counts it.
    put(&mut server, "crate", 44.0, 24.0);
    press(&mut server, "move", 0.0, 150);
    let lift = number(&read(&mut server, "lift", "Transform")["y"]);
    assert!(lift > 60.0, "the lift is up: {lift}");
    put(&mut server, "hero", 186.0, 28.0);
    let mut crushed = None;
    for step in 0..200 {
        press(&mut server, "move", 0.0, 1);
        let hero = read(&mut server, "hero", "Transform");
        assert!(number(&hero["y"]) > 27.9 && number(&hero["y"]) < 30.0, "step {step}: pushed to {hero}");
        if read(&mut server, "game", "Game")["falls"] == 1 {
            crushed = Some(step);
            assert_eq!(hero, json!({"x": 120.0, "y": 28.0}), "back at the start");
            break;
        }
    }
    assert!(crushed.is_some(), "the lift came down on the hero");
}

#[test]
fn the_gap_and_the_darts_send_the_hero_back_and_the_shield_stops_every_dart() {
    // Room 2: off the bank into the gap, before the bridge is down.
    let mut server = started("room2.toml");
    put(&mut server, "hero", 256.0, 90.0);
    press(&mut server, "move", 0.0, 40);
    assert_eq!(read(&mut server, "game", "Game")["falls"], 1);
    assert_eq!(read(&mut server, "hero", "Transform")["x"], 36.0, "back at the room's start");
    // Starting the room again puts everything back and keeps the count.
    press(&mut server, "move", 1.0, 60);
    assert!(number(&read(&mut server, "cart", "Transform")["x"]) > 90.0, "the cart was pushed");
    press(&mut server, "restart", 1.0, 2);
    press(&mut server, "restart", 0.0, 1);
    assert!((number(&read(&mut server, "cart", "Transform")["x"]) - 80.0).abs() < 0.5);
    assert_eq!(read(&mut server, "game", "Game")["falls"], 1);

    // Room 3: in the open, in front of the shield, the first dart (step 90, and ten
    // steps to get there) sends the hero back to the start, which is behind the shield.
    let mut server = started("room3.toml");
    put(&mut server, "hero", 140.0, 28.0);
    let mut seen = 0;
    for _ in 0..110 {
        press(&mut server, "move", 0.0, 1);
        seen += darts(&mut server).len();
    }
    assert!(seen > 0, "a dart flew");
    assert_eq!(read(&mut server, "game", "Game")["falls"], 1);
    assert_eq!(read(&mut server, "hero", "Transform")["x"], 40.0);
    // Behind it nothing happens however long the launcher goes on: every dart stops at
    // the shield, which is 16 thick, though a dart goes 15 units in a step.
    let before = number(&read(&mut server, "shield", "Transform")["x"]);
    for step in 0..400 {
        press(&mut server, "move", 0.0, 1);
        let shield = number(&read(&mut server, "shield", "Transform")["x"]);
        let flying = darts(&mut server);
        assert!(flying.iter().all(|dart| *dart > shield + 8.0), "step {step}: {flying:?} at {shield}");
    }
    assert_eq!(read(&mut server, "game", "Game")["falls"], 1);
    let after = number(&read(&mut server, "shield", "Transform")["x"]);
    assert!((before - after).abs() < 4.0, "the darts moved the shield from {before} to {after}");
}

#[test]
fn the_pause_menu_holds_the_room_and_its_three_buttons_do_what_they_say() {
    let mut server = started("room2.toml");
    let mode = |server: &mut Server| read(server, "game", "Game")["mode"].as_str().unwrap().to_owned();
    let focus = |server: &mut Server| call(server, "ui.tree", json!({}))["focus"].clone();
    let tap = |server: &mut Server, action: &str, value: f64| {
        press(server, action, value, 1);
        press(server, action, 0.0, 1);
    };
    let shown = |server: &mut Server| read(server, "pause", "Node")["shown"] == true;
    // Push the cart for a while, then pause mid-push.
    press(&mut server, "move", 1.0, 40);
    assert!(!shown(&mut server) && focus(&mut server).is_null(), "no menu while playing");
    tap(&mut server, "pause", 1.0);
    assert_eq!(mode(&mut server), "pause");
    assert!(shown(&mut server));
    assert_eq!(focus(&mut server), "resume", "the focus starts where the project says");
    let room = |server: &mut Server| {
        let cart = call(server, "world.get", json!({"entity": "cart"}))["components"].clone();
        json!([read(server, "hero", "Transform"), cart, read(server, "game", "Game")["steps"]])
    };
    let held = room(&mut server);
    assert!(number(&held[1]["Body"]["vx"]) > 10.0, "the cart was rolling: {}", held[1]["Body"]);
    // Still holding right, and jumping: the room takes none of it.
    press(&mut server, "jump", 1.0, 30);
    press(&mut server, "jump", 0.0, 1);
    assert_eq!(room(&mut server), held);
    assert_eq!(call(&mut server, "physics.read", json!({}))["paused"], true);

    // The pause key again is the menu's back action: it resumes, and the cart rolls on.
    tap(&mut server, "pause", 1.0);
    assert_eq!(mode(&mut server), "play");
    assert!(!shown(&mut server));
    assert_eq!(call(&mut server, "physics.read", json!({}))["paused"], false);
    call(&mut server, "game.step", json!({"steps": 10}));
    assert!(number(&room(&mut server)[1]["Transform"]["x"]) > number(&held[1]["Transform"]["x"]) + 3.0);
    assert!(read(&mut server, "hero", "Mover")["grounded"] == true, "the held jump key was not a jump");

    // RESUME, the first button, does the same.
    tap(&mut server, "pause", 1.0);
    tap(&mut server, "accept", 1.0);
    assert_eq!(mode(&mut server), "play");

    // RESTART ROOM: one down, and the room is as its file has it, still room 2.
    tap(&mut server, "pause", 1.0);
    tap(&mut server, "menu", -1.0);
    assert_eq!(focus(&mut server), "again");
    tap(&mut server, "accept", 1.0);
    let game = read(&mut server, "game", "Game");
    assert_eq!((&game["mode"], &game["room"]), (&json!("play"), &json!(2)));
    let (hero, cart) = (read(&mut server, "hero", "Transform"), read(&mut server, "cart", "Transform"));
    assert!((number(&hero["x"]) - 36.0).abs() < 4.0, "the hero is back at the start: {hero}");
    assert!(number(&cart["x"]) < number(&held[1]["Transform"]["x"]), "and the cart: {cart}");
    assert!(!shown(&mut server) && call(&mut server, "physics.read", json!({}))["paused"] == false);

    // QUIT TO TITLE: two down. The first room, the title over it, the clock at 0; and
    // the key that used the button does not start the game.
    tap(&mut server, "pause", 1.0);
    tap(&mut server, "menu", -1.0);
    tap(&mut server, "menu", -1.0);
    assert_eq!(focus(&mut server), "quit");
    tap(&mut server, "accept", 1.0);
    call(&mut server, "game.step", json!({"steps": 5}));
    let game = read(&mut server, "game", "Game");
    assert_eq!((&game["mode"], &game["room"], &game["steps"]), (&json!("title"), &json!(1), &json!(0)));
    assert_eq!(read(&mut server, "logo", "Opacity")["alpha"], 1.0);
    // The pause key does nothing on the title, and a jump starts the game as ever.
    tap(&mut server, "pause", 1.0);
    assert_eq!(mode(&mut server), "title");
    tap(&mut server, "jump", 1.0);
    assert_eq!(mode(&mut server), "play");
}
