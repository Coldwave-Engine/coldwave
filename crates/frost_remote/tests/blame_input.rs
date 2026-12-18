//! `blame.input` over the protocol: where each input that changed at a step went.

mod common;

use common::send;
use frost_platform::{Devices, Key};
use frost_remote::{Dialect, Play, Server, Session, Trust};
use serde_json::{json, Value};

/// A menu of one button on the right and one bare panel on the left, a pointer, a press
/// the interface takes, `jump` bound to Space and `wave` bound to nothing.
const PROJECT: &str = "scene = 's.toml'\nscripts = ['main.luau']\n[window]\nsize = [320, 180]\n[ui]\npress = 'click'\n[input]\nactions = ['x', 'y', 'click', 'jump', 'wave']\npointer = { x = 'x', y = 'y' }\n[input.keys]\njump = ['Space']\nclick = ['MouseLeft']\n";
const SCENE: &str = "[button]\nTransform = {}\nScreen = {}\nNode = { w = 60, h = 40 }\nAnchor = { x = 0.75 }\nRect = {}\nButton = { event = 'choose' }\n\n[panel]\nTransform = {}\nScreen = {}\nNode = { w = 60, h = 40 }\nAnchor = { x = 0.25 }\nRect = {}\n";
const SCRIPT: &str = "function step(dt)\n  state.clicks = (state.clicks or 0) + input.get('click')\nend\n";

fn session() -> Session {
    let files = [
        ("game.toml".to_owned(), PROJECT.to_owned()),
        ("s.toml".to_owned(), SCENE.to_owned()),
        ("main.luau".to_owned(), SCRIPT.to_owned()),
    ];
    Session::from_files(std::path::Path::new("game.toml"), files).unwrap()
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

/// Holds `actions` and plays one step; answers `blame.input` of it.
fn step(server: &mut Server, actions: Value) -> Value {
    ask(server, "input.set", json!({"actions": actions}));
    ask(server, "game.step", json!({"steps": 1}));
    ask(server, "blame.input", json!({}))
}

/// The one input of an answer for `action`.
fn of<'a>(answer: &'a Value, action: &str) -> &'a Value {
    let inputs = answer["inputs"].as_array().unwrap();
    inputs.iter().find(|input| input["action"] == action).unwrap_or_else(|| panic!("{action}: {answer}"))
}

#[test]
fn an_action_is_read_by_the_game_with_the_keys_bound_to_it() {
    let mut server = Server::new(session(), Dialect::Protocol, Trust::Write);
    let answer = step(&mut server, json!({"jump": 1}));
    assert_eq!(
        (answer["step"].clone(), answer["asked"].clone(), answer["since"].clone()),
        (json!(1), json!(1), json!(0))
    );
    assert_eq!(answer["inputs"].as_array().unwrap().len(), 1, "{answer}");
    let jump = of(&answer, "jump");
    assert_eq!(jump["went"], "action");
    assert_eq!(jump["keys"], json!(["Space"]));
    assert_eq!((jump["was"].clone(), jump["value"].clone()), (json!(0.0), json!(1.0)));
    assert!(jump["said"].as_str().unwrap().contains("bound to Space"), "{jump}");
    assert_eq!(answer["next"][0]["tool"], "graph_uses", "{answer}");
    // An action no key drives says so.
    let wave = of(&step(&mut server, json!({"wave": 1})), "wave").clone();
    assert_eq!((wave["went"].clone(), wave["keys"].clone()), (json!("action"), json!([])));
    // A step that changed nothing says nothing; an earlier step is asked by its number.
    assert_eq!(step(&mut server, json!({}))["inputs"], json!([]));
    let first = ask(&mut server, "blame.input", json!({"step": 1}));
    assert_eq!(of(&first, "jump")["went"], "action");
    let past = call(&mut server, "blame.input", json!({"step": 9}));
    assert_eq!(past["error"]["data"]["code"], "E0413", "{past}");
}

#[test]
fn input_held_while_the_clock_is_paused_is_read_by_no_step() {
    let mut server = Server::new(session(), Dialect::Protocol, Trust::Write);
    ask(&mut server, "game.time", json!({"rate": 0}));
    ask(&mut server, "input.set", json!({"action": "jump", "value": 1}));
    let answer = ask(&mut server, "blame.input", json!({}));
    let jump = of(&answer, "jump");
    assert_eq!((jump["step"].clone(), jump["went"].clone()), (json!(1), json!("paused")), "{answer}");
    assert_eq!(answer["next"][0]["tool"], "game_time");
    ask(&mut server, "game.time", json!({"rate": 1}));
    let answer = ask(&mut server, "blame.input", json!({}));
    assert_eq!(of(&answer, "jump")["went"], "next");
    // Once a step reads it, it is that step's.
    ask(&mut server, "game.step", json!({"steps": 1}));
    assert_eq!(of(&ask(&mut server, "blame.input", json!({})), "jump")["went"], "action");
}

#[test]
fn a_press_on_a_node_is_the_interface_s_and_its_letting_go_sends_the_button_s_event() {
    let mut server = Server::new(session(), Dialect::Protocol, Trust::Write);
    // The pointer over the button, then pressed: the interface takes it from the scripts.
    step(&mut server, json!({"x": 0.5, "y": 0}));
    let pressed = step(&mut server, json!({"x": 0.5, "y": 0, "click": 1}));
    let click = of(&pressed, "click");
    assert_eq!(
        (click["went"].clone(), click["name"].clone()),
        (json!("interface"), json!("button")),
        "{pressed}"
    );
    assert_eq!(click["events"], json!([]));
    assert!(click["said"].as_str().unwrap().contains("the scripts read click as 0"), "{click}");
    assert_eq!(pressed["next"][0]["tool"], "ui_tree");
    let state = ask(&mut server, "script.state", json!({}));
    assert_eq!(state["states"]["main.luau"]["clicks"], json!(0), "the scripts never read the press: {state}");
    let let_go = step(&mut server, json!({"x": 0.5, "y": 0, "click": 0}));
    let click = of(&let_go, "click");
    assert_eq!(click["went"], "interface", "{let_go}");
    assert_eq!(click["events"][0]["name"], "choose", "{let_go}");
    assert!(click["said"].as_str().unwrap().ends_with("which sent choose"), "{click}");
}

#[test]
fn a_press_on_a_bare_node_is_swallowed_and_one_beside_every_node_is_the_game_s() {
    let mut server = Server::new(session(), Dialect::Protocol, Trust::Write);
    step(&mut server, json!({"x": -0.5, "y": 0}));
    let swallowed = step(&mut server, json!({"x": -0.5, "y": 0, "click": 1}));
    let click = of(&swallowed, "click");
    assert_eq!(
        (click["went"].clone(), click["name"].clone()),
        (json!("interface"), json!("panel")),
        "{swallowed}"
    );
    assert!(click["said"].as_str().unwrap().contains("sent no event"), "{click}");
    step(&mut server, json!({"x": 0, "y": 0.9, "click": 0}));
    let free = step(&mut server, json!({"x": 0, "y": 0.9, "click": 1}));
    let click = of(&free, "click");
    assert_eq!(
        (click["went"].clone(), click["keys"].clone()),
        (json!("action"), json!(["MouseLeft"])),
        "{free}"
    );
}

#[test]
fn the_pointer_s_place_while_it_is_captured_is_held_by_the_capture() {
    let mut server = Server::new(session(), Dialect::Protocol, Trust::Write);
    ask(&mut server, "input.capture", json!({"player": 0, "granted": true}));
    let answer = step(&mut server, json!({"x": 0.3}));
    let x = of(&answer, "x");
    assert_eq!(x["went"], "capture", "{answer}");
    assert!(x["said"].as_str().unwrap().contains("MouseDeltaX"), "{x}");
    assert_eq!(answer["next"][0]["tool"], "input_capture");
    ask(&mut server, "input.capture", json!({"player": 0, "granted": false}));
    assert_eq!(of(&step(&mut server, json!({"x": 0.4})), "x")["went"], "action");
}

#[test]
fn a_key_bound_to_nothing_is_said_and_a_bound_one_is_not() {
    let mut session = session();
    let mut play = Play::new(&session).unwrap();
    let mut devices = Devices::default();
    devices.keys.set(Key::named("Q").unwrap(), true);
    devices.keys.set(Key::named("Space").unwrap(), true);
    play.input(&mut session, devices, (320, 180));
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    // Not stepped yet: the key is the next step's, and stays loose once it runs.
    let held = ask(&mut server, "blame.input", json!({}));
    let unbound: Vec<&Value> =
        held["inputs"].as_array().unwrap().iter().filter(|i| i["went"] == "unbound").collect();
    assert_eq!(unbound.len(), 1, "Space is bound: {held}");
    assert_eq!((unbound[0]["key"].clone(), unbound[0]["step"].clone()), (json!("Q"), json!(1)));
    assert_eq!(of(&held, "jump")["went"], "next");
    assert!(held["next"][0]["why"].is_string());
    ask(&mut server, "game.step", json!({"steps": 1}));
    let ran = ask(&mut server, "blame.input", json!({"step": 1}));
    assert_eq!(of(&ran, "jump")["went"], "action");
    assert!(
        ran["inputs"].as_array().unwrap().iter().any(|i| i["key"] == "Q" && i["went"] == "unbound"),
        "{ran}"
    );
}

#[test]
fn a_moment_put_back_starts_the_record_again_and_an_older_step_is_refused() {
    let mut server = Server::new(session(), Dialect::Protocol, Trust::Write);
    step(&mut server, json!({"jump": 1}));
    let id = ask(&mut server, "game.snapshot", json!({}))["id"].clone();
    step(&mut server, json!({"jump": 0}));
    ask(&mut server, "game.restore", json!({"id": id}));
    let answer = ask(&mut server, "blame.input", json!({}));
    assert_eq!((answer["since"].clone(), answer["inputs"].clone()), (json!(1), json!([])), "{answer}");
    let refused = call(&mut server, "blame.input", json!({"step": 1}));
    assert_eq!(refused["error"]["data"]["code"], "E0413", "{refused}");
    assert!(refused["error"]["message"].as_str().unwrap().contains("game.restore"), "{refused}");
}
