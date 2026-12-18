//! Physics inside a game: `fixtures/physics` played from its recording, read over the
//! protocol, and the mistakes a game can make with it.

mod common;

use std::path::{Path, PathBuf};

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/physics/game.toml")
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

/// A game of one scene and one script, held in memory.
fn game(project: &str, scene: &str, script: &str) -> Result<Session, frost_remote::RemoteError> {
    let project = format!("scene = \"s.toml\"\nscripts = [\"s.luau\"]\n{project}");
    let files =
        [("s.toml", scene), ("s.luau", script)].map(|(name, text)| (name.to_owned(), text.to_owned()));
    let files = files.into_iter().chain([("game.toml".to_owned(), project)]);
    Session::from_files(Path::new("game.toml"), files)
}

#[test]
fn the_recorded_game_ends_where_it_always_ends() {
    let mut server = served();
    // Carried by the cart it starts on, which has gone 14.5 to the right in 29 steps:
    // all but the first, at the end of which it had not yet come down onto it. It
    // stands exactly on the cart's top.
    seek(&mut server, 29);
    let (place, cart) = (read(&mut server, "hero", "Transform"), read(&mut server, "cart", "Transform"));
    assert!((cart["x"].as_f64().unwrap() - 54.5).abs() < 0.01, "{cart}");
    assert!(
        (place["x"].as_f64().unwrap() - 54.0).abs() < 0.01
            && (place["y"].as_f64().unwrap() - 52.0).abs() < 0.01,
        "{place}"
    );
    assert_eq!(read(&mut server, "hero", "Mover")["grounded"], true);
    // On the one-way platform, whose top is at 80, after jumping up through it.
    seek(&mut server, 110);
    let (place, mover) = (read(&mut server, "hero", "Transform"), read(&mut server, "hero", "Mover"));
    assert!((place["y"].as_f64().unwrap() - 92.0).abs() < 0.01, "{place}");
    assert_eq!(mover["grounded"], true);
    // Down through it to the floor, whose top is at 32.
    seek(&mut server, 160);
    assert!((read(&mut server, "hero", "Transform")["y"].as_f64().unwrap() - 44.0).abs() < 0.5);
    // Up the ramp and through the gate, once.
    seek(&mut server, 300);
    let place = read(&mut server, "hero", "Transform");
    assert!(
        place["x"].as_f64().unwrap() > 336.0 && (place["y"].as_f64().unwrap() - 92.0).abs() < 0.5,
        "{place}"
    );
    let tally = read(&mut server, "tally", "Tally");
    assert_eq!(tally["gate"], 1);
    // Crates lie ahead of it here. The ray that looks at the ground only sees past the
    // crates the other one stops at.
    assert!(tally["first"].as_f64().unwrap() + 100.0 < tally["wall"].as_f64().unwrap(), "{tally}");

    // The end. The checksum pins every bit of it; beyond that, only what the recording
    // guarantees is asked: the hero is up on the ledge side (whose top is at 80),
    // standing, and the 76 crates that fell into the pit were counted. Where it stands
    // among 200 loose crates, and how many are near it, hangs on a twelfth of a unit.
    assert_eq!(seek(&mut server, 900), "e9d0da7b37c3b717");
    let (place, tally) = (read(&mut server, "hero", "Transform"), read(&mut server, "tally", "Tally"));
    assert!(place["x"].as_f64().unwrap() > 300.0 && place["y"].as_f64().unwrap() > 91.5, "{place}");
    assert_eq!(read(&mut server, "hero", "Mover")["grounded"], true);
    assert_eq!(tally["pit"], 76, "{tally}");
    assert!(tally["gate"].as_u64().unwrap() >= 1, "{tally}");
}

#[test]
fn seeking_back_and_forward_through_physics_is_exact() {
    let mut plain = Session::load(&fixture()).unwrap();
    let mut at = |step: u64| {
        while plain.steps() < step {
            plain.step_recorded().unwrap();
        }
        format!("{:016x}", plain.checksum())
    };
    let (early, middle, late) = (at(200), at(450), at(900));
    assert_eq!(late, "e9d0da7b37c3b717");

    let mut server = served();
    assert_eq!(seek(&mut server, 900), late);
    assert_eq!(seek(&mut server, 200), early, "backwards: loaded again and replayed");
    assert_eq!(seek(&mut server, 450), middle, "forwards: run on from where it stood");
    assert_eq!(seek(&mut server, 200), early);
    // A client moves a crate; the next seek starts from the files again.
    call(&mut server, "game.step", json!({"steps": 7}));
    assert_eq!(seek(&mut server, 900), late);
}

#[test]
fn shapes_contacts_and_both_entities_of_an_event_are_read_over_the_protocol() {
    let mut server = served();
    let reply = call(&mut server, "physics.read", json!({}));
    let shapes = reply["result"]["shapes"].as_array().unwrap();
    let count = |body: &str| shapes.iter().filter(|shape| shape["body"] == body).count();
    assert_eq!((count("dynamic"), count("kinematic"), count("mover")), (200, 2, 1), "before any step");
    assert_eq!(shapes.iter().filter(|shape| shape["sensor"] == true).count(), 2);
    assert_eq!(shapes.iter().filter(|shape| shape["one_way"] == true).count(), 1);
    // The tilemap is two shapes: the ground with both walls and the ledge as one
    // outline, and the platform as a line along its top.
    let id = call(&mut server, "world.get", json!({"entity": "level"}))["result"]["entity"].clone();
    let level: Vec<_> = shapes.iter().filter(|shape| shape["entity"] == id).collect();
    assert_eq!(level.len(), 2, "{level:?}");
    assert_eq!(level[1]["points"], json!([[80.0, 80.0], [160.0, 80.0]]));
    assert_eq!(level[0]["closed"], true);
    let hero = shapes.iter().find(|shape| shape["body"] == "mover").unwrap();
    assert_eq!((&hero["points"], &hero["radius"]), (&json!([[40.0, 46.5], [40.0, 58.5]]), &json!(6.0)));

    seek(&mut server, 240);
    let reply = call(&mut server, "physics.read", json!({}));
    assert_eq!(reply["result"]["step"], 240);
    let contacts = reply["result"]["contacts"].as_array().unwrap();
    assert!(contacts.len() > 200, "the crates lie on each other: {}", contacts.len());
    let contact = &contacts[0];
    assert!(contact["at"][0].is_number() && contact["normal"][1].is_number(), "{contact}");
    assert!(contact["a"].as_str().unwrap().starts_with('e') && contact["b"].is_string(), "{contact}");

    // The hero walks through the gate at step 290.
    let gate = call(&mut server, "world.get", json!({"entity": "gate"}))["result"]["entity"].clone();
    let hero = call(&mut server, "world.get", json!({"entity": "hero"}))["result"]["entity"].clone();
    let mut entered = Vec::new();
    for step in 241..=300 {
        seek(&mut server, step);
        let events = call(&mut server, "events.read", json!({"name": "sensor_enter"}));
        let events = events["result"]["events"].as_array().unwrap().clone();
        entered.extend(events.into_iter().filter(|event| event["entity"] == gate));
    }
    assert_eq!(entered, [json!({"name": "sensor_enter", "entity": gate, "other": hero, "value": null})]);
}

#[test]
fn a_game_says_whether_it_needs_physics() {
    assert!(Session::load(&fixture()).unwrap().uses_physics());
    let other = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d/game.toml");
    assert!(!Session::load(&other).unwrap().uses_physics());
    // No collider in a scene: the table says it, and what a script does is not read.
    let script = "function step() spawn(\"Collider\", \"Body\") end";
    assert!(game("[physics]\n", "[a]\nTransform = {}\n", script).unwrap().uses_physics());
    assert!(!game("", "[a]\nTransform = {}\n", script).unwrap().uses_physics());
}

#[test]
fn a_collider_that_cannot_be_made_is_an_error_with_a_code_the_entity_and_what_to_write() {
    let scene = "[ball]\nTransform = { x = 5 }\nCollider = { shape = \"round\" }\n";
    let error = game("", scene, "").err().unwrap();
    assert_eq!(error.code(), "E1102");
    let said = error.to_string();
    assert!(said.contains("ball") && said.contains("\"round\"") && said.contains("\"circle\""), "{said}");

    // One a script makes while the game runs stops the step it is made in.
    let script =
        "function step() if not find(\"x\") then spawn(\"Collider\", \"Mover\", { name = \"x\" }) end end";
    let mut session = game("[physics]\n", "[a]\nTransform = {}\n", script).unwrap();
    session.step().unwrap();
    let error = session.step().unwrap_err();
    assert_eq!(error.code(), "E1106", "{error}");
    assert!(error.to_string().contains("capsule"), "{error}");
}

#[test]
fn the_physics_table_is_checked_like_the_rest_of_the_project_file() {
    let load =
        |table: &str| game(table, "[a]\nTransform = {}\n", "").map(drop).map_err(|error| error.to_string());
    assert_eq!(load("[physics]\ngravity = [0, -300.5]\nunit = 16\nsubsteps = 8\n"), Ok(()));
    let said = load("[physics]\ngravity = -980\n").unwrap_err();
    assert!(said.contains("E0403") && said.contains("physics.gravity") && said.contains("[x, y]"), "{said}");
    let said = load("[physics]\nunit = 0\n").unwrap_err();
    assert!(said.contains("physics.unit") && said.contains("1 or more"), "{said}");
    let said = load("[physics]\nsubsteps = 40\n").unwrap_err();
    assert!(said.contains("physics.substeps") && said.contains("from 1 to 16"), "{said}");
    let said = load("[physics]\nspeed = 2\n").unwrap_err();
    assert!(said.contains("physics.speed") && said.contains("gravity, unit, substeps"), "{said}");

    // Gravity is the project's: with none, a crate stays where it is.
    let scene = "[crate]\nTransform = { y = 50 }\nCollider = {}\nBody = {}\n";
    let mut session = game("[physics]\ngravity = [0, 0]\n", scene, "").unwrap();
    let before = session.checksum();
    session.step().unwrap();
    assert_eq!(session.checksum(), before);
}
