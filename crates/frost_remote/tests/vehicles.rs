//! A 3D game's `Vehicle`: what it cannot be, said before the game runs; its wheels read
//! over the protocol; and `fixtures/wheels` kept with its wheels in the air, sought and
//! run on worker threads.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply["error"].is_null(), "{method}: {reply}");
    reply["result"].clone()
}

/// A game of one scene with no script, held in memory: `project` is its file's start.
fn game(project: &str, scene: &str) -> Result<Session, frost_remote::RemoteError> {
    let project = format!("{project}scene = \"s.toml\"\n");
    let files = [("s.toml".to_owned(), scene.to_owned()), ("game.toml".to_owned(), project)];
    Session::from_files(Path::new("game.toml"), files)
}

/// `fixtures/wheels`, with `threads` written into its `[physics]`.
fn wheels(threads: &str) -> Session {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/wheels");
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for name in ["game.toml", "scene.toml", "drive.luau"] {
        let mut text = std::fs::read_to_string(folder.join(name)).unwrap();
        if name == "game.toml" {
            text = text.replace("[physics]\n", &format!("[physics]\n{threads}"));
        }
        files.push((name.to_owned(), text.into_bytes()));
    }
    Session::from_files(Path::new("game.toml"), files).unwrap()
}

/// What a `Vehicle` cannot be is said by `frost check` on the scene's thing, each with a
/// code of its own and what to do instead, before a step: the game does not load.
#[test]
fn what_a_vehicle_cannot_be_is_said_by_frost_check_before_the_game_runs() {
    let three = "space = \"3d\"\n";
    let capsule = "Collider = { shape = \"capsule\", h = 2 }";
    for (at, (space, parts, code, why)) in [
        (
            "",
            "Collider = {}\nBody = {}\nVehicle = {}",
            "E0459",
            "held to the car by a `Joint` of kind \"wheel\"",
        ),
        (three, &format!("{capsule}\nMover = {{}}\nVehicle = {{}}"), "E0460", "Take the `Mover` away"),
        (
            three,
            "Collider = {}\nBody = { kind = \"kinematic\" }\nVehicle = {}",
            "E0460",
            "on a kinematic body",
        ),
        (
            three,
            "Collider = {}\nBody = { kind = \"static\" }\nVehicle = {}",
            "E0460",
            "Leave `Body.kind` at \"dynamic\"",
        ),
        (three, "Collider = {}\nVehicle = {}", "E0460", "Give it a `Body`"),
        (three, "Vehicle = {}", "E0461", "Give it a `Collider`"),
        (three, "Collider = {}\nBody = {}\nVehicle = { wheel = 0 }", "E0462", "a wheel's radius is above 0"),
        (
            three,
            "Collider = {}\nBody = {}\nVehicle = { drive = \"rear\" }",
            "E0462",
            "\"front\", \"back\" or \"all\"",
        ),
        (three, "Collider = {}\nBody = {}\nVehicle = { front = -2 }", "E0462", "above `back`"),
        (three, "Collider = {}\nBody = {}\nVehicle = { steer = 120 }", "E0462", "under 90 degrees"),
    ]
    .into_iter()
    .enumerate()
    {
        let scene = format!("[floor]\nTransform = {{ y = -1 }}\nCollider = {{ w = 40 }}\n\n[kart]\nTransform = {{}}\n{parts}\n");
        let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("frost_remote_vehicle_{}_{at}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("game.toml"), format!("{space}scene = \"s.toml\"\n")).unwrap();
        std::fs::write(folder.join("s.toml"), &scene).unwrap();
        let (found, _) = Session::check(&folder.join("game.toml"));
        std::fs::remove_dir_all(&folder).unwrap();
        let said = found.iter().find(|problem| problem.error).unwrap_or_else(|| panic!("{parts}: {found:?}"));
        assert!(
            said.code == code && said.message.contains("kart") && said.message.contains(why),
            "{parts}: {said:?}"
        );
        // And loading it says the same.
        let loaded = game(space, &scene).map(drop).unwrap_err();
        assert!(loaded.code() == code && loaded.to_string().contains(why), "{loaded}");
    }
    // In a 2D game the scene's file and line are told too.
    let flat = game("", "[kart]\nTransform = {}\nVehicle = {}\n").map(drop).unwrap_err();
    assert_eq!((flat.file(), flat.line()), (Some(Path::new("s.toml")), Some(3)), "{flat}");
    // A 2D game that declares a `Vehicle` of its own keeps it, and a 3D game with one and
    // no physics does too.
    let own = "[components]\nVehicle = { fuel = 3.0 }\n";
    let project = |space: &str| format!("{space}scene = \"s.toml\"\n{own}");
    for space in ["", three] {
        let files = [
            ("s.toml".to_owned(), "[kart]\nTransform = {}\nVehicle = { fuel = 1 }\n".to_owned()),
            ("game.toml".to_owned(), project(space)),
        ];
        Session::from_files(Path::new("game.toml"), files).unwrap();
    }
}

/// A script that makes a `Vehicle` of what cannot be one stops the step with the same words.
#[test]
fn a_vehicle_a_script_spoils_stops_the_step() {
    let scene = "[floor]\nTransform = { y = -0.5 }\nCollider = { w = 40, d = 40 }\n\n[kart]\nTransform = { y = 1 }\nCollider = { w = 1.8, h = 0.6, d = 4 }\nBody = {}\nVehicle = {}\n";
    let mut server = Server::new(game("space = \"3d\"\n", scene).unwrap(), Dialect::Protocol, Trust::Trusted);
    ask(&mut server, "game.step", json!({"steps": 30}));
    let set = json!({"entity": "kart", "component": "Vehicle", "field": "travel", "value": -1});
    ask(&mut server, "world.set", set);
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "game.step", "params": {"steps": 1}});
    let reply = send(&mut server, &request.to_string());
    let said = reply["error"]["message"].as_str().unwrap_or_else(|| panic!("{reply}"));
    assert!(said.contains("E0462") && said.contains("kart") && said.contains("`Vehicle.travel`"), "{said}");
}

/// `physics.read` answers each car's four wheels, front left first, and a 2D game none.
#[test]
fn a_car_s_wheels_are_read_over_the_protocol() {
    let mut server = Server::new(wheels(""), Dialect::Protocol, Trust::Trusted);
    ask(&mut server, "game.step", json!({"steps": 30}));
    let read = ask(&mut server, "physics.read", json!({}));
    let vehicles = read["vehicles"].as_array().unwrap();
    let car = ask(&mut server, "world.get", json!({"entity": "car"}))["entity"].clone();
    assert_eq!((vehicles.len(), &vehicles[0]["entity"]), (1, &car), "{read}");
    let wheels = vehicles[0]["wheels"].as_array().unwrap();
    assert_eq!(wheels.len(), 4);
    // The car's front is towards +x, so its left is towards -z: front left, front right,
    // back left, back right, each standing on the floor.
    let number = |wheel: &Value, field: &str| wheel[field].as_f64().unwrap();
    for (wheel, [x, z]) in wheels.iter().zip([[1.25, -0.8], [1.25, 0.8], [-1.25, -0.8], [-1.25, 0.8]]) {
        assert!((number(wheel, "x") - x).abs() < 0.01 && (number(wheel, "z") - z).abs() < 0.01, "{wheel}");
        assert!((number(wheel, "y") - 0.3).abs() < 0.01 && wheel["touching"] == true, "{wheel}");
        let long: f64 = ["qx", "qy", "qz", "qw"].iter().map(|field| number(wheel, field).powi(2)).sum();
        assert!((long - 1.0).abs() < 1e-5, "a turn: {wheel}");
        assert_eq!(wheel.as_object().unwrap().len(), 8, "{wheel}");
    }
    let flat = game("", "[box]\nTransform = {}\nCollider = {}\nBody = {}\n").unwrap();
    let mut server = Server::new(flat, Dialect::Protocol, Trust::Trusted);
    assert_eq!(ask(&mut server, "physics.read", json!({}))["vehicles"], json!([]));
}

/// A script asks where a car's wheels are, in a 3D game: nil for what is no car, and in a
/// 2D game it is told where a 2D car's wheels are.
#[test]
fn a_script_asks_for_a_car_s_wheels() {
    let asks = |space: &str, line: &str| {
        let project = format!("{space}scene = \"s.toml\"\nscripts = [\"main.luau\"]\n[physics]\n");
        let scene = "[floor]\nTransform = { y = -0.5 }\nCollider = { w = 40, d = 40 }\n\n[kart]\nTransform = { y = 0.6 }\nCollider = { w = 1.8, h = 0.6, d = 4 }\nBody = {}\n";
        let scene = match space.is_empty() {
            true => "[kart]\nTransform = {}\nCollider = {}\nBody = {}\n".to_owned(),
            false => format!("{scene}Vehicle = {{}}\n"),
        };
        let files = [
            ("game.toml".to_owned(), project),
            ("s.toml".to_owned(), scene),
            ("main.luau".to_owned(), format!("function step(dt)\n    {line}\nend\n")),
        ];
        let session = Session::from_files(Path::new("game.toml"), files).unwrap();
        let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": "game.step", "params": {"steps": 2}});
        send(&mut server, &request.to_string())
    };
    let three = "space = \"3d\"\n";
    let reads = "local wheels = physics.wheels(find(\"kart\"))\n    assert(#wheels == 4 and wheels[1].x > 0 and wheels[2].x < 0 and wheels[1].z > 1 and wheels[3].z < -1)\n    assert(wheels[4].qw > 0.9 and type(wheels[4].touching) == \"boolean\")\n    assert(physics.wheels(find(\"floor\")) == nil)";
    let reply = asks(three, reads);
    assert!(reply["error"].is_null(), "{reply}");
    let said = asks(three, "physics.wheels()").to_string();
    assert!(said.contains("`physics.wheels` needs an entity: one with a `Vehicle`."), "{said}");
    let said = asks("", "physics.wheels(find(\"kart\"))").to_string();
    assert!(
        said.contains("`physics.wheels` is a 3D game's") && said.contains("of kind \\\"wheel\\\""),
        "{said}"
    );
}

/// `fixtures/wheels` comes to the same checksums on four worker threads as on none, put
/// back from a snapshot taken with a wheel in the air and then with none on the ground,
/// and sought to any step of its recording.
#[test]
fn the_vehicle_fixture_is_the_same_game_put_back_in_the_air_sought_and_on_workers() {
    let run = |session: &mut Session, steps: u32| {
        (0..steps)
            .map(|_| {
                session.step_recorded().unwrap();
                session.checksum()
            })
            .collect::<Vec<u64>>()
    };
    let whole = run(&mut wheels(""), 600);
    assert_eq!(run(&mut wheels("threads = 4\n"), 600), whole, "on four workers");
    let sum = |step: usize| json!(format!("{:016x}", whole[step - 1]));

    for threads in ["", "threads = 4\n"] {
        let mut server = Server::new(wheels(threads), Dialect::Protocol, Trust::Trusted);
        let touching = |server: &mut Server| {
            let car = ask(server, "world.get", json!({"entity": "car"}));
            car["components"]["Vehicle"]["touching"].as_i64().unwrap()
        };
        // Up the ramp until its front wheels are over the end, then until all four are.
        let mut step = 0;
        for wanted in [2, 0] {
            while touching(&mut server) != wanted || step < 300 {
                ask(&mut server, "game.step", json!({"steps": 1}));
                step += 1;
                assert!(step < 500, "never {wanted} wheels on the ground");
            }
            let drawn = ask(&mut server, "physics.read", json!({}))["vehicles"].clone();
            let off =
                drawn[0]["wheels"].as_array().unwrap().iter().filter(|wheel| wheel["touching"] == false);
            assert_eq!(off.count() as i64, 4 - wanted, "{drawn}");
            let id = ask(&mut server, "game.snapshot", json!({}))["id"].clone();
            let first = ask(&mut server, "game.step", json!({"steps": 150}))["checksum"].clone();
            assert_eq!(first, sum(step + 150), "{threads}{wanted} wheels on the ground");
            ask(&mut server, "game.restore", json!({"id": id}));
            assert_eq!(
                ask(&mut server, "physics.read", json!({}))["vehicles"],
                drawn,
                "the wheels where they were"
            );
            assert_eq!(
                ask(&mut server, "game.step", json!({"steps": 150}))["checksum"],
                first,
                "{threads}put back with {wanted} wheels on the ground"
            );
            ask(&mut server, "game.restore", json!({"id": id}));
        }
        // Sought there and back: mid-weave, in the air, at the end, and mid-weave again.
        for step in [200, 410, 600, 200, 599, 330] {
            let stood = ask(&mut server, "game.seek", json!({"step": step}));
            assert_eq!(stood["checksum"], sum(step), "{threads}sought to {step}: {stood}");
        }
    }
    let tally = |server: &mut Server| {
        ask(server, "world.get", json!({"entity": "tally"}))["components"]["Tally"].clone()
    };
    let mut server = Server::new(wheels(""), Dialect::Protocol, Trust::Trusted);
    ask(&mut server, "game.seek", json!({"step": 600}));
    let kept = tally(&mut server);
    assert_eq!((kept["least"].as_i64(), kept["flown"].as_i64()), (Some(0), Some(42)), "it flew: {kept}");
}
