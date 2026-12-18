//! 3D physics inside a game: `fixtures/space` played from its start, read over the
//! protocol, asked why, kept and put back, and the mistakes a 3D project can make.

mod common;

use std::path::{Path, PathBuf};

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/space/game.toml")
}

fn served() -> Server {
    Server::new(Session::load(&fixture()).unwrap(), Dialect::Protocol, Trust::Trusted)
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply["error"].is_null(), "{method}: {reply}");
    reply["result"].clone()
}

/// A 3D game of one scene and no script, held in memory.
fn game(table: &str, scene: &str) -> Result<Session, frost_remote::RemoteError> {
    let project = format!("space = \"3d\"\nscene = \"s.toml\"\n[physics]\n{table}");
    let files = [("s.toml".to_owned(), scene.to_owned()), ("game.toml".to_owned(), project)];
    Session::from_files(Path::new("game.toml"), files)
}

#[test]
fn a_game_says_its_physics_is_3d() {
    let session = Session::load(&fixture()).unwrap();
    assert!(session.uses_physics() && session.uses_3d_physics());
    let flat = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/physics/game.toml");
    let flat = Session::load(&flat).unwrap();
    assert!(flat.uses_physics() && !flat.uses_3d_physics());
}

#[test]
fn shapes_in_3d_are_read_over_the_protocol() {
    let mut server = served();
    let shapes = ask(&mut server, "physics.read", json!({}))["shapes"].as_array().unwrap().clone();
    let count = |body: &str| shapes.iter().filter(|shape| shape["body"] == body).count();
    assert_eq!((count("dynamic"), count("kinematic"), count("static")), (160, 1, 6), "before any step");
    let of = |shape: &str| shapes.iter().filter(|one| one["shape"] == shape).count();
    // 32 of each but the boxes; a capsule no taller than it is wide is a ball, which 16
    // of the 32 are.
    assert_eq!((of("box"), of("sphere"), of("capsule"), of("cylinder")), (71, 48, 16, 32));
    assert_eq!(shapes.iter().filter(|shape| shape["sensor"] == true).count(), 1);
    let floor = ask(&mut server, "world.get", json!({"entity": "floor"}))["entity"].clone();
    let floor = shapes.iter().find(|shape| shape["entity"] == floor).unwrap();
    assert_eq!((&floor["size"], &floor["at"]), (&json!([14.0, 1.0, 14.0]), &json!([0.0, -0.5, 0.0])));
    assert_eq!(floor["turn"], json!([0.0, 0.0, 0.0, 1.0]));
}

#[test]
fn a_body_s_place_says_the_physics_wrote_it() {
    let mut server = served();
    ask(&mut server, "blame.on", json!({}));
    ask(&mut server, "game.step", json!({"steps": 30}));
    let why =
        ask(&mut server, "blame.value", json!({"entity": "lift", "component": "Transform", "field": "y"}));
    assert_eq!(why["writer"]["kind"], "system", "{why}");
    assert_eq!(why["writer"]["system"], "physics", "{why}");
    assert_eq!(
        (why["writer"]["first"].as_u64(), why["writer"]["writes"].as_u64()),
        (Some(1), Some(30)),
        "{why}"
    );
    // What sends it up is the scene's `Body.vy`, which nothing has written since.
    let why = ask(&mut server, "blame.value", json!({"entity": "lift", "component": "Body", "field": "vy"}));
    assert_eq!(
        (&why["writer"]["kind"], &why["writer"]["file"]),
        (&json!("scene"), &json!("level.toml")),
        "{why}"
    );
}

#[test]
fn a_snapshot_of_3d_physics_puts_the_game_back_bit_for_bit() {
    let mut server = served();
    ask(&mut server, "game.step", json!({"steps": 120}));
    let id = ask(&mut server, "game.snapshot", json!({}))["id"].clone();
    let first = ask(&mut server, "game.step", json!({"steps": 200}))["checksum"].clone();
    ask(&mut server, "game.restore", json!({"id": id}));
    assert_eq!(ask(&mut server, "game.step", json!({"steps": 200}))["checksum"], first);
}

#[test]
fn the_physics_table_of_a_3d_game_is_checked_like_the_rest() {
    let crate_ = "[crate]\nTransform = { y = 5 }\nCollider = {}\nBody = {}\n";
    let load = |table: &str| game(table, crate_).map(drop).map_err(|error| error.to_string());
    assert_eq!(load("gravity = [0, -9.81, 0]\nunit = 1\nsubsteps = 2\nthreads = 4\n"), Ok(()));
    let said = load("threads = 17\n").unwrap_err();
    assert!(said.contains("physics.threads"), "{said}");
    let said = load("gravity = [0, -9.81]\n").unwrap_err();
    assert!(said.contains("physics.gravity") && said.contains("[x, y, z]"), "{said}");
    let said = game("", crate_).map(drop).map_err(|error| error.to_string());
    assert_eq!(said, Ok(()));
    // Which physics a game has is its `space`, never a key of the table.
    let said = load("dimensions = 3\n").unwrap_err();
    assert!(said.contains("physics.dimensions"), "{said}");

    // A 3D collider has no 2D field, and its shapes are the 3D ones.
    let said = game("", "[crate]\nTransform = {}\nCollider = { points = \"0,0 1,0 0,1\" }\n").err().unwrap();
    assert!(said.to_string().contains("points"), "{said}");
    let said = game("", "[crate]\nTransform = {}\nCollider = { shape = \"circle\" }\n").err().unwrap();
    assert_eq!(said.code(), "E1102");
    assert!(said.to_string().contains("\"sphere\""), "{said}");

    // Gravity is the project's, along any side: here a crate falls along z.
    let session = game("gravity = [0, 0, -9.81]\n", crate_).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    ask(&mut server, "game.step", json!({"steps": 60}));
    let place = ask(&mut server, "world.get", json!({"entity": "crate", "component": "Transform"}));
    let place = &place["components"]["Transform"];
    assert!(place["z"].as_f64().is_some_and(|z| z < -4.0), "{place}");
    assert_eq!(place["y"], 5.0, "{place}");
}

#[test]
fn a_script_in_a_3d_game_asks_a_ray_and_is_told_the_2d_questions_are_not_there_yet() {
    // fixtures/space asks a ray down the middle of the pit every step: by the end it
    // meets the top of the pile, facing up more than not.
    let mut server = served();
    ask(&mut server, "game.step", json!({"steps": 600}));
    let tally = ask(&mut server, "world.get", json!({"entity": "tally", "component": "Tally"}));
    let tally = &tally["components"]["Tally"];
    let (top, facing) = (tally["top"].as_f64().unwrap(), tally["facing"].as_f64().unwrap());
    assert!(top > 0.5 && top < 13.0 && facing > 0.0 && facing <= 1.0, "{tally}");

    let asks = |line: &str| {
        let project = "space = \"3d\"\nscene = \"s.toml\"\nscripts = [\"main.luau\"]\n[physics]\n";
        let files = [
            ("game.toml".to_owned(), project.to_owned()),
            ("s.toml".to_owned(), "[floor]\nTransform = {}\nCollider = { w = 10, d = 10 }\n".to_owned()),
            ("main.luau".to_owned(), format!("function step(dt)\n    {line}\nend\n")),
        ];
        let session = Session::from_files(Path::new("game.toml"), files).unwrap();
        let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": "game.step", "params": {"steps": 1}});
        send(&mut server, &request.to_string())
    };
    let reply = asks("assert(physics.linecast(0, 5, 0, 0, -5, 0).entity)");
    assert!(reply["error"].is_null(), "{reply}");
    // The cast and the overlap answer in 3D; given 2D's form they say the 3D one.
    let reply = asks("assert(physics.cast(0, 5, 0, 1, 1, 1, 0, -9, 0).entity)\n    assert(#physics.overlap(0, -0.5, 0, 2, 1, 2) == 1)");
    assert!(reply["error"].is_null(), "{reply}");
    let reply = asks("physics.cast(0, 5, 1, 1, 0, -5)");
    let said = reply.to_string();
    assert!(
        said.contains("in a 3D game takes `physics.cast(x, y, z, w, h, d, dx, dy, dz, mask?, ignore?)`"),
        "{reply}"
    );
}

/// fixtures/walk: a person's walk through a 3D room, on its recording. What `Tally` kept
/// says each thing a mover meets did what the reference says.
#[test]
fn a_walk_through_the_3d_room_meets_each_thing_as_the_reference_says() {
    let walk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/walk/game.toml");
    let mut session = Session::load(&walk).unwrap();
    (0..1500).for_each(|_| session.step_recorded().unwrap());
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    let tally = ask(&mut server, "world.get", json!({"entity": "tally", "component": "Tally"}));
    let tally = &tally["components"]["Tally"];
    let number = |field: &str| tally[field].as_f64().unwrap();
    // Stopped by the slope of 60 degrees at the left, within a stride of its foot.
    assert!(number("leftmost") > -1.6 && number("leftmost") < -0.5, "{tally}");
    // Carried up by the lift to its top, 2 metres up, standing on it.
    assert!(number("ridden") > 2.9, "{tally}");
    // Under the roof only crouched, and through the other mover while it waited.
    assert!(number("under_roof") > 60.0 && number("passed") > 5.0, "{tally}");
    // Into the pit once, and put back at the start by a place the script wrote.
    assert_eq!(number("respawns"), 1.0, "{tally}");
    assert!(number("furthest") > 27.0, "{tally}");
}

/// fixtures/space with its physics on 4 worker threads comes to the very checksums it
/// comes to on the stepping thread alone; and a 2D game's table has no `threads`.
#[test]
fn a_3d_game_s_physics_on_worker_threads_is_the_same_game() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/space");
    let run = |threads: &str| {
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        for name in ["game.toml", "level.toml", "main.luau"] {
            let mut text = std::fs::read_to_string(folder.join(name)).unwrap();
            if name == "game.toml" {
                text = text.replace("[physics]\n", &format!("[physics]\n{threads}"));
            }
            files.push((name.to_owned(), text.into_bytes()));
        }
        let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
        (0..300)
            .map(|_| {
                session.step_recorded().unwrap();
                session.checksum()
            })
            .collect::<Vec<u64>>()
    };
    assert_eq!(run("threads = 4\n"), run(""));
    let flat = "scene = \"s.toml\"\n[physics]\nthreads = 2\n";
    let files = [("game.toml".to_owned(), flat.to_owned()), ("s.toml".to_owned(), String::new())];
    let said = Session::from_files(Path::new("game.toml"), files).map(drop).unwrap_err().to_string();
    assert!(said.contains("physics.threads"), "{said}");
}

/// `threads` above this machine's cores is not a mistake that stops the game: `frost check`
/// warns of it (W1116) and the physics runs on as many workers as there are cores.
#[test]
fn more_workers_than_cores_are_clamped_and_frost_check_says_so() {
    let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get());
    if cores > 16 {
        return;
    }
    let project = "space = \"3d\"\nscene = \"s.toml\"\n[physics]\nthreads = 16\n";
    let files = [("game.toml".to_owned(), project.to_owned()), ("s.toml".to_owned(), String::new())];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    assert!(session
        .warnings()
        .iter()
        .any(|line| line.starts_with("W1116") && line.contains(&format!("{cores} cores"))));
    let problems = session.problems();
    let said: Vec<_> = problems.iter().filter(|problem| problem.code == "W1116").collect();
    assert!(said.len() == 1 && !said[0].error, "said once, as a warning: {problems:?}");
}

/// What a joint cannot be in 3D (a weld's spring, a distance joint's power, a wheel, a
/// ball's limits) and in 2D (a ball) is said by `frost check` on the scene's thing, before a
/// step: the game does not load.
#[test]
fn what_a_joint_cannot_be_is_said_by_frost_check_before_the_game_runs() {
    for (space, joint, why) in [
        ("space = \"3d\"\n", "kind = \"weld\", to = \"post\", spring = 2", "a 3D weld does not give"),
        ("space = \"3d\"\n", "kind = \"distance\", power = 5", "a 3D distance joint has no motor"),
        (
            "space = \"3d\"\n",
            "kind = \"wheel\", to = \"post\"",
            "a car's wheels come with a `Vehicle` on its body",
        ),
        ("space = \"3d\"\n", "kind = \"ball\", limit = true", "are not in yet: they come as their own part"),
        ("", "kind = \"ball\"", "which is a 3D game's"),
    ] {
        let scene = format!(
            "[post]\nTransform = {{}}\nCollider = {{}}\n\n[door]\nTransform = {{ x = 2 }}\nCollider = {{}}\nBody = {{}}\nJoint = {{ {joint} }}\n"
        );
        let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "frost_remote_joint_{}_{}",
            std::process::id(),
            why.len()
        ));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("game.toml"), format!("{space}scene = \"s.toml\"\n")).unwrap();
        std::fs::write(folder.join("s.toml"), &scene).unwrap();
        let (found, _) = Session::check(&folder.join("game.toml"));
        std::fs::remove_dir_all(&folder).unwrap();
        let said = found.iter().find(|problem| problem.error).unwrap_or_else(|| panic!("{joint}: {found:?}"));
        assert!(
            said.code == "E1111" && said.message.contains("door") && said.message.contains(why),
            "{joint}: {said:?}"
        );
    }
}

/// `fixtures/hinges` holds its joints mid-swing through a snapshot, and comes to the same
/// checksums on four worker threads as on none.
#[test]
fn the_joints_fixture_is_the_same_game_put_back_mid_swing_and_on_workers() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/hinges");
    let load = |threads: &str| {
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        for name in ["game.toml", "scene.toml"] {
            let mut text = std::fs::read_to_string(folder.join(name)).unwrap();
            if name == "game.toml" {
                text = text.replace("[physics]\n", &format!("[physics]\n{threads}"));
            }
            files.push((name.to_owned(), text.into_bytes()));
        }
        Session::from_files(Path::new("game.toml"), files).unwrap()
    };
    let run = |session: &mut Session, steps: u32| {
        (0..steps)
            .map(|_| {
                session.step_recorded().unwrap();
                session.checksum()
            })
            .collect::<Vec<u64>>()
    };
    let mut none = load("");
    let whole = run(&mut none, 300);
    assert_eq!(run(&mut load("threads = 4\n"), 300), whole, "on four workers");
    let mut server = Server::new(load(""), Dialect::Protocol, Trust::Trusted);
    ask(&mut server, "game.step", json!({"steps": 90}));
    let id = ask(&mut server, "game.snapshot", json!({}))["id"].clone();
    let first = ask(&mut server, "game.step", json!({"steps": 120}))["checksum"].clone();
    ask(&mut server, "game.restore", json!({"id": id}));
    assert_eq!(ask(&mut server, "game.step", json!({"steps": 120}))["checksum"], first, "put back mid-swing");

    // physics.read draws each joint: where it holds both ends, and a hinge's axle.
    let joints = ask(&mut server, "physics.read", json!({}))["joints"].as_array().unwrap().clone();
    let kinds: Vec<_> = joints.iter().map(|joint| joint["kind"].as_str().unwrap()).collect();
    // In the order of the things' slots: a scene makes its things in the order of their names.
    assert_eq!(kinds, ["prismatic", "distance", "revolute", "ball", "ball", "ball", "ball", "ball", "weld"]);
    let door = &joints[2];
    assert_eq!(door["axis"], json!([0.0, 1.0, 0.0]), "{door}");
    assert_eq!(door["a"].as_array().unwrap().len(), 3);
    let rod = &joints[1];
    assert_eq!(rod["a"], json!([5.0, 6.0, 0.0]), "the rod's world point: {rod}");
}

/// `fixtures/quarry` at rest: a bowl that is its model's triangles, rocks that are hulls
/// and a sensor box. The overlay draws each as its lines through the picture's own matrix.
#[test]
fn the_overlay_draws_a_3d_game_s_colliders_through_the_picture_s_matrix() {
    let quarry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/quarry/game.toml");
    let mut server = Server::new(Session::load(&quarry).unwrap(), Dialect::Protocol, Trust::Trusted);
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}});
    let plain = send(&mut server, &request.to_string());
    if plain["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    ask(&mut server, "game.step", json!({"steps": 240}));
    let picture = |server: &mut Server, params: Value| {
        let frame = ask(server, "frame.capture", params);
        let clip: Vec<f32> =
            frame["view_projection"].as_array().unwrap().iter().map(|n| n.as_f64().unwrap() as f32).collect();
        (common::decode(&common::unbase64(frame["png"].as_str().unwrap())), clip)
    };
    let ((w, h, plain), _) = picture(&mut server, json!({}));
    let ((_, _, drawn), clip) = picture(&mut server, json!({"overlay": "physics"}));
    let count = |colour: [u8; 3]| {
        let over = plain.chunks(4).zip(drawn.chunks(4));
        over.filter(|(was, now)| was != now && now[..3] == colour).count()
    };
    let (still, moved, sensing) =
        (count([0x8b, 0x93, 0xa7]), count([0x00, 0xe4, 0x36]), count([0xff, 0x77, 0xa8]));
    assert!(still > 500 && moved > 500 && sensing > 100, "{still} grey, {moved} green, {sensing} pink");
    let other = plain.chunks(4).zip(drawn.chunks(4)).filter(|(was, now)| was != now).count();
    assert_eq!(other, still + moved + sensing, "only the three colours are drawn");

    // The sensor is a box that is not turned: each of its corners the eye sees is on a
    // pixel the overlay drew, where the picture's own matrix puts it.
    let shapes = ask(&mut server, "physics.read", json!({}))["shapes"].as_array().unwrap().clone();
    let sensor = shapes.iter().find(|shape| shape["sensor"] == true).expect("the sensor");
    let number = |value: &Value, at: usize| value[at].as_f64().unwrap() as f32;
    let (mut seen, mut on) = (0, 0);
    for corner in 0..8 {
        let p: Vec<f32> = (0..3)
            .map(|side| {
                let half = number(&sensor["size"], side) / 2.0;
                number(&sensor["at"], side) + if corner >> side & 1 == 1 { half } else { -half }
            })
            .collect();
        let row = |r: usize| clip[r] * p[0] + clip[4 + r] * p[1] + clip[8 + r] * p[2] + clip[12 + r];
        let (x, y) = ((row(0) / row(3) + 1.0) * 0.5 * w as f32, (1.0 - row(1) / row(3)) * 0.5 * h as f32);
        if row(3) <= 0.0 || !(0.0..w as f32 - 1.0).contains(&x) || !(0.0..h as f32 - 1.0).contains(&y) {
            continue;
        }
        seen += 1;
        let at = ((y.round() as u32 * w + x.round() as u32) * 4) as usize;
        on += usize::from(drawn[at..at + 3] != plain[at..at + 3]);
    }
    assert!(seen >= 4 && on == seen, "{on} of {seen} corners in the picture are drawn on");
}
