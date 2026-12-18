//! `fixtures/menu`: a title menu and a settings menu walked by three recordings (keys,
//! a gamepad's stick and the pointer), read back over the protocol.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{fixtures, send};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn folder() -> PathBuf {
    fixtures().join("../menu")
}

/// The game with one of its recordings played for `steps` steps.
fn walked(recording: &str, steps: u64) -> Server {
    let mut session = Session::load(&folder().join("game.toml")).unwrap();
    let file = folder().join(recording);
    session.play_recording(&file, &fs::read_to_string(&file).unwrap()).unwrap();
    while session.steps() < steps {
        session.step_recorded().unwrap();
    }
    Server::new(session, Dialect::Protocol, Trust::Trusted)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply["error"].is_null(), "{method}: {reply}");
    reply["result"].clone()
}

fn field(server: &mut Server, entity: &str, component: &str, field: &str) -> Value {
    let reply = call(server, "world.get", json!({"entity": entity, "component": component}));
    reply["components"][component][field].clone()
}

#[test]
fn keys_a_stick_and_the_pointer_each_walk_the_menus_to_the_same_settings() {
    // What the game itself made of the pointer's button: only the pointer's recording
    // presses it, and only its three steps on the bare frame got past the menus.
    let hands = [
        ("keys.toml", None, "81aeeb637fdb2659"),
        ("pad.toml", None, "37fd5b822b4340be"),
        ("pointer.toml", Some(3), "c0653b245c3f8dfc"),
    ];
    for (recording, clicks, end) in hands {
        let mut server = walked(recording, 150);
        // Each hand leaves its own mark on the world (where the pointer is, what was
        // held), so each ends on a checksum of its own, the same every time.
        assert_eq!(call(&mut server, "game.info", json!({}))["checksum"], end, "{recording}");
        let mut read =
            |entity: &str, component: &str, name: &str| field(&mut server, entity, component, name);
        assert_eq!(read("music", "Slider", "value"), json!(0.7), "{recording}");
        assert_eq!(read("quality", "Choice", "index"), json!(2), "{recording}");
        assert_eq!(read("quality", "Text", "text"), json!("HIGH"), "{recording}");
        assert_eq!(read("sound", "Toggle", "on"), json!(false), "{recording}");
        assert_eq!(read("settings", "Node", "shown"), json!(false), "{recording}");
        assert_eq!(read("main", "Node", "shown"), json!(true), "{recording}");
        assert_eq!(read("status", "Text", "text"), json!("PLAY"), "{recording}");
        let state = call(&mut server, "script.state", json!({}));
        let clicks = clicks.map_or(Value::Null, |clicks: u64| json!(clicks));
        assert_eq!(state["states"]["menu.luau"]["clicks"], clicks, "{recording}: {state}");

        // The slider was the music's volume, and the toggle held the music.
        let asked = call(&mut server, "audio.requests", json!({}));
        let kinds: Vec<&str> = asked["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|request| request["request"].as_str().unwrap())
            .collect();
        assert_eq!(kinds.last(), Some(&"pause"), "{recording}: {asked}");
        let fades: Vec<&Value> = asked["requests"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|request| request["request"] == "fade")
            .collect();
        let last = fades.last().unwrap_or_else(|| panic!("{asked}"));
        assert_eq!(
            (&last["volume"], &last["seconds"]),
            (&json!(f64::from(0.7_f32)), &json!(f64::from(0.1_f32))),
            "{recording}: {asked}"
        );
    }
}

#[test]
fn the_tree_says_where_every_node_is_what_it_is_and_which_has_the_focus() {
    // In the settings, after the music went up twice: the focus is on the slider.
    let mut server = walked("keys.toml", 50);
    let tree = call(&mut server, "ui.tree", json!({}));
    assert_eq!((&tree["step"], &tree["focus"]), (&json!(50), &json!("music")), "{tree}");
    let nodes = tree["nodes"].as_array().unwrap();
    let of = |name: &str| nodes.iter().find(|node| node["name"] == name).unwrap_or_else(|| panic!("{name}"));
    assert_eq!(nodes.len(), 14);
    let boxed = |name: &str| {
        let node = of(name);
        json!([node["x"], node["y"], node["w"], node["h"], node["shown"], node["kind"], node["value"]])
    };
    assert_eq!(boxed("settings"), json!([160.0, 82.0, 128.0, 116.0, true, "box", null]));
    assert_eq!(boxed("music"), json!([160.0, 124.0, 120.0, 24.0, true, "slider", 0.7]));
    // The fill keeps its two units clear of each end: seven tenths of 116.
    assert_eq!(boxed("music_fill"), json!([142.6, 115.5, 81.2, 3.0, true, "box", null]));
    assert_eq!(boxed("quality"), json!([160.0, 96.0, 120.0, 24.0, true, "choice", 0]));
    assert_eq!(boxed("sound"), json!([160.0, 68.0, 120.0, 24.0, true, "toggle", true]));
    assert_eq!(boxed("done"), json!([160.0, 40.0, 120.0, 24.0, true, "button", null]));
    // The title menu is laid out and hidden, and so is everything in it.
    assert_eq!(boxed("play"), json!([160.0, 110.0, 120.0, 24.0, false, "button", null]));
    // A text and a menu with no size written have the size of what they hold.
    assert_eq!(boxed("title"), json!([160.0, 166.0, 82.0, 16.0, true, "box", null]));
    assert_eq!(boxed("main"), json!([160.0, 82.0, 128.0, 88.0, false, "box", null]));
    // A rule stretched across the frame, 16 units clear at each end.
    assert_eq!(boxed("rule"), json!([160.0, 149.0, 288.0, 2.0, true, "box", null]));
    assert_eq!(of("music_fill")["parent"], of("music")["entity"]);
    assert_eq!(of("settings")["parent"], Value::Null);
    // What a node reads, and what cannot be used.
    let says = |name: &str| json!([of(name)["text"], of(name)["off"], of(name)["locked"]]);
    assert_eq!(says("quality"), json!(["LOW", false, false]), "the option it stands on");
    assert_eq!(says("quit"), json!(["QUIT", true, false]));
    assert_eq!(says("rule"), json!([null, false, false]));
    assert_eq!(tree["modal"], Value::Null);
}

#[test]
fn a_menu_has_its_focus_in_the_step_it_is_shown_and_a_client_can_move_it() {
    // Before any step the title has it, where the project says.
    let mut server = walked("keys.toml", 0);
    assert_eq!(call(&mut server, "ui.tree", json!({}))["focus"], "play");
    // Step 21 is the accept on SETTINGS: the script shows the settings in it, and they
    // have the focus when it is over.
    let mut server = walked("keys.toml", 21);
    assert_eq!(field(&mut server, "settings", "Node", "shown"), json!(true));
    assert_eq!(call(&mut server, "ui.tree", json!({}))["focus"], "music");
    // A client gives it to a node, with no step; a node that is hidden is not given it.
    let moved = call(&mut server, "ui.focus", json!({"entity": "done"}));
    assert_eq!(moved, json!({"step": 21, "focus": "done"}));
    assert_eq!(call(&mut server, "ui.focus", json!({"entity": "play"}))["focus"], "done");
    assert_eq!(call(&mut server, "ui.tree", json!({}))["focus"], "done");
}

fn components(server: &mut Server) -> Vec<String> {
    let reply = call(server, "world.components", json!({}));
    let names = reply["components"].as_array().unwrap().iter();
    names.map(|component| component["name"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn only_a_game_with_an_interface_has_its_components() {
    // No `[ui]` table and no node: none of them, and an empty tree.
    let plain = Session::load(&fixtures().join("game.toml")).unwrap();
    let mut plain = Server::new(plain, Dialect::Protocol, Trust::Trusted);
    assert_eq!(
        call(&mut plain, "ui.tree", json!({})),
        json!({"step": 0, "focus": null, "modal": null, "nodes": []})
    );
    let names = components(&mut plain);
    for ours in [
        "Node", "Anchor", "Stack", "Grid", "Button", "Slider", "Choice", "Toggle", "Bar", "Inherit", "Scroll",
    ] {
        assert!(!names.iter().any(|name| name == ours), "{ours} in {names:?}");
    }

    // A node in a scene that is not the first is enough, with no `[ui]` table; a word
    // that only ends in `Node`, or one in a comment, is not.
    let game = |second: &str| {
        let files = vec![
            ("game.toml".to_owned(), b"scene = \"one.toml\"\nscenes = [\"two.toml\"]\n".to_vec()),
            ("one.toml".to_owned(), b"[dot]\nTransform = {}\n".to_vec()),
            ("two.toml".to_owned(), second.as_bytes().to_vec()),
        ];
        Session::from_files(Path::new("game.toml"), files)
            .map(|session| components(&mut Server::new(session, Dialect::Protocol, Trust::Trusted)))
    };
    let names = game("[box]\nTransform = {}\n  Node = { w = 4, h = 4 }\n").unwrap();
    assert!(names.contains(&"Node".to_owned()) && names.contains(&"Bar".to_owned()), "{names:?}");
    let names = game("# Node = {}\n[box]\nTransform = {}\n").unwrap();
    assert!(!names.contains(&"Node".to_owned()), "{names:?}");
}

#[test]
fn seeking_through_the_menus_stands_where_a_plain_replay_does() {
    let at = |step: u64| {
        let mut server = walked("keys.toml", step);
        call(&mut server, "game.info", json!({}))["checksum"].as_str().unwrap().to_owned()
    };
    let (title, settings, back) = (at(16), at(96), at(150));
    let mut server =
        Server::new(Session::load(&folder().join("game.toml")).unwrap(), Dialect::Protocol, Trust::Trusted);
    let mut seek = |step: u64| {
        let reply = call(&mut server, "game.seek", json!({"step": step}));
        assert_eq!(reply["step"], step);
        reply["checksum"].as_str().unwrap().to_owned()
    };
    assert_eq!(seek(96), settings);
    assert_eq!(seek(16), title, "backwards, to before the settings were opened");
    assert_eq!(seek(150), back);
    assert_eq!(seek(96), settings, "the focus and the held keys are part of what is restored");
    assert_eq!(settings, "3dcc0c047594b25f");
}

#[test]
fn a_game_is_tried_at_another_frame_and_its_nodes_follow_the_edges() {
    let mut server = walked("keys.toml", 0);
    let title = |server: &mut Server| {
        let tree = call(server, "ui.tree", json!({}));
        let nodes = tree["nodes"].as_array().unwrap();
        let node = |name: &str| nodes.iter().find(|node| node["name"] == name).unwrap().clone();
        json!([node("title")["x"], node("title")["y"], node("rule")["w"]])
    };
    assert_eq!(title(&mut server), json!([160.0, 166.0, 288.0]));
    // Wider and taller: the title keeps its 6 units from the top, the rule its 16 from
    // each side, and the picture is the new size.
    let reset = call(&mut server, "game.reset", json!({"width": 480, "height": 270}));
    assert_eq!(reset["step"], 0);
    let info = call(&mut server, "game.info", json!({}));
    assert_eq!((&info["width"], &info["height"]), (&json!(480), &json!(270)));
    assert_eq!(title(&mut server), json!([240.0, 256.0, 448.0]));
    // The size holds for a reset that names none, and one side alone is refused.
    call(&mut server, "game.reset", json!({}));
    assert_eq!(title(&mut server), json!([240.0, 256.0, 448.0]));
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "game.reset", "params": {"width": 480}});
    let reply = send(&mut server, &request.to_string());
    assert!(reply["error"]["message"].as_str().unwrap().contains("given together"), "{reply}");
}

/// `card.toml`, the fixture's turned card, as a 2D game or a 3D one.
fn card(space: &str) -> Server {
    let read = |name: &str| fs::read(folder().join(name)).unwrap();
    let project = format!("{space}{}", String::from_utf8(read("card.toml")).unwrap());
    let files = ["card_scene.toml", "menu.luau", "tune.ogg"].map(|name| (name.to_owned(), read(name)));
    let files: Vec<_> =
        std::iter::once(("card.toml".to_owned(), project.into_bytes())).chain(files).collect();
    let session = Session::from_files(Path::new("card.toml"), files).unwrap();
    Server::new(session, Dialect::Protocol, Trust::Trusted)
}

/// A step from a point turned anticlockwise by `degrees`.
fn turned((x, y): (f64, f64), degrees: f64) -> (f64, f64) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    (x * cos - y * sin, x * sin + y * cos)
}

#[test]
fn a_turned_card_is_laid_out_level_then_turned_and_pressed_where_it_is_drawn() {
    for space in ["", "space = \"3d\"\n"] {
        let mut server = card(space);
        let boxes = |server: &mut Server| {
            let tree = call(server, "ui.tree", json!({}));
            let of = |name: &str| {
                let nodes = tree["nodes"].as_array().unwrap();
                let node = nodes.iter().find(|node| node["name"] == name).unwrap();
                let number = |field: &str| node[field].as_f64().unwrap();
                ((number("x"), number("y")), number("turn"))
            };
            ["card", "play", "music", "stamp", "stamp_word"].map(of)
        };
        let stands = boxes(&mut server);
        // The same card with no turn written: where a level card puts each node.
        for node in ["card", "stamp"] {
            let level = json!({"entity": node, "component": "Node", "field": "turn", "value": 0.0});
            call(&mut server, "world.set", level);
        }
        let level = boxes(&mut server);
        let mut server = card(space);
        let (middle, _) = level[0];
        assert_eq!((stands[0], level[0].1), ((middle, 20.0), 0.0), "a card turns about its middle");
        // Each node in it stands where the card's turn carries its level place, turned
        // as the card is; the stamp by its own 25 degrees more, and its word with it.
        for (at, more) in [(1, 0.0), (2, 0.0), (3, 25.0), (4, 25.0)] {
            let (was, (now, turn)) = (level[at].0, stands[at]);
            let step = turned((was.0 - middle.0, was.1 - middle.1), 20.0);
            let near = (now.0 - middle.0 - step.0).abs() < 1e-3 && (now.1 - middle.1 - step.1).abs() < 1e-3;
            assert!(near && turn == 20.0 + more, "{space}{at}: {now:?} turned {turn}, level {was:?}");
        }

        // A press at a point from a node's middle, counted along the frame or along the
        // node's own sides.
        let press = |server: &mut Server, at: usize, step: (f64, f64)| {
            let ((x, y), _) = stands[at];
            let aim = |name: &str, value: f64| json!({"action": name, "value": value});
            call(server, "input.set", aim("aim_x", (x + step.0) / 160.0 - 1.0));
            call(server, "input.set", aim("aim_y", (y + step.1) / 90.0 - 1.0));
            for click in [0.0, 1.0, 0.0] {
                call(server, "input.set", aim("click", click));
                call(server, "game.step", json!({}));
            }
            field(server, "status", "Text", "text")
        };
        // The button's top left corner as a level button has it is off the turned one
        // (and on nothing else that is used); its top right corner along its own sides
        // is on it, though a level box there would miss it.
        assert_eq!(press(&mut server, 1, (-55.0, 9.0)), json!(""), "{space}");
        assert_eq!(press(&mut server, 1, turned((55.0, 9.0), 20.0)), json!("PLAY"), "{space}");
        // A slider is dragged along its own length: 24 of its 120 units past the middle.
        assert_eq!(press(&mut server, 2, turned((24.0, 0.0), 20.0)), json!("MUSIC 70"), "{space}");
        assert_eq!(field(&mut server, "music", "Slider", "value"), json!(0.7), "{space}");
    }
}
