//! Joints, the box cast and bullets inside a game: `fixtures/machines`, which plays
//! itself, read over the protocol.

mod common;

use std::path::{Path, PathBuf};

use common::{decode, no_adapter, send};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const END: &str = "57ee3ff33800800b";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/machines/game.toml")
}

fn served() -> Server {
    Server::new(Session::load(&fixture()).unwrap(), Dialect::Protocol, Trust::Trusted)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

fn seek(server: &mut Server, step: u64) -> String {
    let reply = call(server, "game.seek", json!({"step": step}));
    assert_eq!(reply["result"]["step"], step, "{reply}");
    reply["result"]["checksum"].as_str().unwrap().to_owned()
}

fn read(server: &mut Server, entity: &str, component: &str) -> Value {
    let reply = call(server, "world.get", json!({"entity": entity, "component": component}));
    reply["result"]["components"][component].clone()
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or_else(|| panic!("{value}"))
}

#[test]
fn every_machine_does_what_its_joint_says_and_ends_where_it_always_ends() {
    let mut server = served();
    let mut swung = (f64::MAX, f64::MIN);
    let mut ram = (f64::MAX, f64::MIN);
    for step in (10..=600).step_by(10) {
        seek(&mut server, step);
        // The rod: the bob is always 60 from the pin at 90, 250.
        let bob = read(&mut server, "bob", "Transform");
        let far = ((number(&bob["x"]) - 90.0).powi(2) + (number(&bob["y"]) - 250.0).powi(2)).sqrt();
        assert!((far - 60.0).abs() < 0.5, "step {step}: the bob is {far} from its pin");
        swung = (swung.0.min(number(&bob["x"])), swung.1.max(number(&bob["x"])));
        // The hinge with a motor: the mill stays on its pin.
        let mill = read(&mut server, "mill", "Transform");
        assert!(
            (number(&mill["x"]) - 530.0).abs() < 0.2 && (number(&mill["y"]) - 215.0).abs() < 0.2,
            "{mill}"
        );
        // The slider: the ram keeps its height and does not turn.
        let at = read(&mut server, "ram", "Transform");
        assert!((number(&at["y"]) - 28.0).abs() < 0.2, "step {step}: {at}");
        ram = (ram.0.min(number(&at["x"])), ram.1.max(number(&at["x"])));
        // The weld: the foot is where it was made on the L, 16 along and 16 down,
        // turned with it.
        let (ell, foot) = (read(&mut server, "ell", "Transform"), read(&mut server, "ell_foot", "Transform"));
        let apart = ((number(&foot["x"]) - number(&ell["x"])).powi(2)
            + (number(&foot["y"]) - number(&ell["y"])).powi(2))
        .sqrt();
        assert!((apart - 512.0_f64.sqrt()).abs() < 0.3, "step {step}: the L's parts are {apart} apart");
    }
    assert!(swung.0 < 40.0 && swung.1 > 140.0, "the pendulum swings from side to side: {swung:?}");
    // Made at 560 with limits of -60 and 50, turned round by the script at 505 and 605.
    assert!(ram.0 < 507.0 && ram.0 > 499.0 && ram.1 > 603.0 && ram.1 < 611.0, "{ram:?}");

    assert_eq!(seek(&mut server, 600), END);
    // The mill has turned 120 degrees a second for ten seconds.
    let turned = number(&read(&mut server, "mill", "Rotation")["angle"]);
    assert!((turned - 1200.0).abs() < 15.0 || (turned.rem_euclid(360.0) - 120.0).abs() < 15.0, "{turned}");
    // The bridge holds: its middle hangs below its posts at 120, and above the floor.
    let middle = number(&read(&mut server, "plank4", "Transform")["y"]);
    assert!(middle < 118.0 && middle > 80.0, "{middle}");
    // The cart drove from 60 to the ram and is held there on its wheels.
    let chassis = read(&mut server, "chassis", "Transform");
    assert!(number(&chassis["x"]) > 400.0 && (number(&chassis["y"]) - 34.0).abs() < 4.0, "{chassis}");
    let tally = read(&mut server, "tally", "Tally");
    assert_eq!(tally["fired"], 15);
    // The fifteenth is in the air. Every bullet before it hit the flap. A plain pellet covers 40 a step and the flap is 3
    // thick: none of them did.
    assert_eq!(
        (&tally["hits"], &tally["plain_hits"], &tally["through"]),
        (&json!(7), &json!(0), &json!(7)),
        "{tally}"
    );
    // What the box cast sees ahead of the cart: the ram, which comes and goes.
    let ahead = number(&tally["ahead"]);
    assert!((0.0..120.0).contains(&ahead), "{tally}");
}

#[test]
fn seeking_back_and_forward_through_joints_is_exact() {
    let mut plain = Session::load(&fixture()).unwrap();
    let mut at = |step: u64| {
        while plain.steps() < step {
            plain.step_recorded().unwrap();
        }
        format!("{:016x}", plain.checksum())
    };
    let (early, middle, late) = (at(120), at(333), at(600));
    assert_eq!(late, END);

    let mut server = served();
    assert_eq!(seek(&mut server, 600), late);
    assert_eq!(seek(&mut server, 120), early, "backwards: loaded again and replayed");
    assert_eq!(seek(&mut server, 333), middle, "forwards: run on from where it stood");
    assert_eq!(seek(&mut server, 120), early);
    call(&mut server, "game.step", json!({"steps": 7}));
    assert_eq!(seek(&mut server, 600), late);
}

#[test]
fn joints_are_read_over_the_protocol_with_the_points_they_hold() {
    let mut server = served();
    let reply = call(&mut server, "physics.read", json!({}));
    let joints = reply["result"]["joints"].as_array().unwrap();
    let count = |kind: &str| joints.iter().filter(|joint| joint["kind"] == kind).count();
    let counts = ["distance", "revolute", "prismatic", "weld", "wheel"].map(count);
    // Revolute: eight planks, the right post, the mill and the flap.
    assert_eq!(counts, [1, 11, 1, 1, 2], "{joints:?}");
    let id = |server: &mut Server, name: &str| {
        call(server, "world.get", json!({"entity": name}))["result"]["entity"].clone()
    };
    let bob = id(&mut server, "bob");
    let rod = joints.iter().find(|joint| joint["entity"] == bob).unwrap();
    assert_eq!(rod, &json!({"entity": bob, "kind": "distance", "a": [90.0, 250.0], "b": [150.0, 250.0]}));
    // A hinge holds one point: the first plank's left end, on the left post.
    let plank = id(&mut server, "plank1");
    let hinge = joints.iter().find(|joint| joint["entity"] == plank).unwrap();
    assert_eq!((&hinge["a"], &hinge["b"]), (&json!([220.0, 120.0]), &json!([220.0, 120.0])));

    // Later they are where the bodies have taken them: the rod's far end on the bob.
    seek(&mut server, 200);
    let reply = call(&mut server, "physics.read", json!({}));
    let rod = reply["result"]["joints"].as_array().unwrap().iter().find(|joint| joint["entity"] == bob);
    let at = read(&mut server, "bob", "Transform");
    let b = &rod.unwrap()["b"];
    assert!(
        (number(&b[0]) - number(&at["x"])).abs() < 0.01 && (number(&b[1]) - number(&at["y"])).abs() < 0.01
    );
}

#[test]
fn a_joint_that_cannot_be_made_stops_the_load_with_its_code() {
    let scene = "[door]\nTransform = {}\nCollider = {}\nBody = {}\nJoint = { to = \"frame\" }\n";
    let files = [("s.toml", scene), ("game.toml", "scene = \"s.toml\"\n")]
        .map(|(name, text)| (name.to_owned(), text.to_owned()));
    let error = Session::from_files(Path::new("game.toml"), files).err().unwrap();
    assert_eq!(error.code(), "E1111");
    let said = error.to_string();
    assert!(said.contains("door") && said.contains("names \"frame\""), "{said}");
}

#[test]
fn the_overlay_draws_what_physics_read_answers_over_the_frame() {
    let test = "the_overlay_draws_what_physics_read_answers_over_the_frame";
    let mut session = Session::load(&fixture()).unwrap();
    let plain = match session.capture() {
        Ok(frame) => decode(&frame.png),
        Err(error) if no_adapter(test, &json!(error.code())) => return,
        Err(error) => panic!("{error}"),
    };
    let drawn = decode(&session.capture_with(u32::MAX, u32::MAX, true).unwrap().png);
    assert_eq!((plain.0, plain.1), (640, 360));
    // The pixel a point of the world is drawn on: a line along y is on the row of
    // pixels just under it, and one along x on the column just right of it.
    let pixel = |frame: &(u32, u32, Vec<u8>), x: u32, y: u32| {
        let at = (((360 - y) * 640 + x) * 4) as usize;
        [frame.2[at], frame.2[at + 1], frame.2[at + 2]]
    };
    // Before any step, where the scene puts things. The rod is a white line from its
    // pin at 90, 250 to the bob at 150, 250, with a square on each end.
    for x in [89, 91, 110, 130, 149, 151] {
        assert_eq!(pixel(&drawn, x, 250), [0xff, 0xff, 0xff], "the rod at {x}");
    }
    assert_eq!(pixel(&drawn, 91, 251), [0xff, 0xff, 0xff], "the square on the pin");
    assert_eq!(pixel(&plain, 110, 250), [0x15, 0x17, 0x1c], "nothing there without it");
    // The bob is a circle of radius 10, dynamic: green at its top and its side, and
    // not at the corner of the box it is drawn as.
    assert_eq!(pixel(&drawn, 150, 260), [0x00, 0xe4, 0x36]);
    assert_eq!(pixel(&drawn, 160, 251), [0x00, 0xe4, 0x36]);
    assert_eq!(pixel(&drawn, 159, 259), pixel(&plain, 159, 259));
    // The floor is static: grey along its top edge at 16. The left post too.
    assert_eq!(pixel(&drawn, 300, 16), [0x8b, 0x93, 0xa7]);
    assert_eq!(pixel(&drawn, 216, 120), [0x8b, 0x93, 0xa7]);
    // The ram is a dynamic box of 24 at 560, 28: its left edge is at 548.
    assert_eq!(pixel(&drawn, 548, 30), [0x00, 0xe4, 0x36]);
    // Only outlines: most of the frame is as it was.
    let changed = plain.2.chunks(4).zip(drawn.2.chunks(4)).filter(|(a, b)| a != b).count();
    assert!((1500..6000).contains(&changed), "{changed} pixels differ");

    // In a picture twice the frame's size the overlay lies on the things as they are drawn
    // there, twice as large: the rod's row and the ram's left edge at twice their places.
    session.draw_at(Some((1280, 720)));
    let large = decode(&session.capture_with(u32::MAX, u32::MAX, true).unwrap().png);
    session.draw_at(None);
    assert_eq!((large.0, large.1), (1280, 720));
    let twice = |x: u32, y: u32| {
        let at = (((720 - 2 * y) * 1280 + 2 * x) * 4) as usize;
        [large.2[at], large.2[at + 1], large.2[at + 2]]
    };
    for x in [91, 110, 130, 149] {
        assert_eq!(twice(x, 250), [0xff, 0xff, 0xff], "the rod at {x}, twice as large");
    }
    assert_eq!(twice(548, 30), [0x00, 0xe4, 0x36], "the ram's left edge");
    assert_eq!(twice(300, 16), [0x8b, 0x93, 0xa7], "the floor's top edge");

    // Once things touch there are contacts, in red: the ram rests on the floor.
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    seek(&mut server, 60);
    let reply = call(&mut server, "frame.capture", json!({"overlay": "physics"}));
    let frame = common::unbase64(reply["result"]["png"].as_str().unwrap());
    let red = decode(&frame).2.chunks(4).filter(|pixel| pixel[..3] == [0xff, 0x00, 0x4d]).count();
    let contacts =
        call(&mut server, "physics.read", json!({}))["result"]["contacts"].as_array().unwrap().len();
    assert!(contacts >= 4 && red >= contacts * 9, "{contacts} contacts, {red} red pixels");
    // Smaller, it is the same picture shrunk; and an overlay that is not one is refused.
    let reply = call(&mut server, "frame.capture", json!({"overlay": "physics", "width": 320}));
    assert_eq!(reply["result"]["width"], 320, "{reply}");
    let reply = call(&mut server, "frame.capture", json!({"overlay": "wires"}));
    assert!(
        reply["error"]["message"].as_str().unwrap().contains("the overlays are \"physics\" and \"skeleton\""),
        "{reply}"
    );
}

#[test]
fn despawning_what_a_joint_holds_removes_the_joint_with_one_warning_and_the_game_goes_on() {
    let scene = "[post]\nTransform = { x = 50, y = 50 }\nCollider = {}\n\n[bob]\nTransform = { x = 90, y = 50 }\nCollider = {}\nBody = {}\nJoint = { kind = \"distance\", to = \"post\" }\n";
    let script =
        "function step() state.n = (state.n or 0) + 1 if state.n == 5 then despawn(find(\"post\")) end end";
    let files = [
        ("s.toml", scene),
        ("s.luau", script),
        ("game.toml", "scene = \"s.toml\"\nscripts = [\"s.luau\"]\n"),
    ]
    .map(|(name, text)| (name.to_owned(), text.to_owned()));
    let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
    assert_eq!(session.warnings(), [] as [String; 0]);
    for _ in 0..60 {
        session.step().unwrap();
    }
    let warnings = session.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].starts_with("W1112 bob: ") && warnings[0].contains("was despawned"), "{warnings:?}");
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    let bob = call(&mut server, "world.get", json!({"entity": "bob"}));
    assert!(bob["result"]["components"]["Joint"].is_null(), "{bob}");
    assert!(number(&bob["result"]["components"]["Transform"]["y"]) < 0.0, "it fell: {bob}");
}
