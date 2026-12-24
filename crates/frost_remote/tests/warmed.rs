//! `game.warm`: the graphics device begins every pipeline the game is drawn with, on
//! threads beside the session, and says how far it is. `frost serve` begins them once its
//! first request is answered; the first picture waits for them all. `game.info` says
//! nothing of them: its answer is the same however far they are.

mod common;

use std::fs;
use std::io::Cursor;
use std::path::Path;

use common::{no_adapter, send};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn game() -> Session {
    let painted = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/painted/art");
    let project =
        "space = \"3d\"\nscene = \"scene.toml\"\nmodels = [\"art/box.gltf\"]\n[window]\nsize = [64, 36]\n";
    let scene = "[camera]\nTransform = { z = 3 }\nCamera = {}\n\n[air]\nLight = { kind = \"ambient\", energy = 1 }\n\n[box]\nTransform = {}\nMesh = { file = \"art/box.gltf\" }\n";
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("scene.toml".to_owned(), scene.as_bytes().to_vec()),
        ("art/box.gltf".to_owned(), fs::read(painted.join("box.gltf")).unwrap()),
        ("art/boards.png".to_owned(), fs::read(painted.join("boards.png")).unwrap()),
    ];
    Session::from_files(Path::new("game.toml"), files).unwrap()
}

fn ask(method: &str) -> String {
    json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": {}}).to_string()
}

fn answer(server: &mut Server, method: &str) -> Value {
    let reply = send(server, &ask(method));
    assert!(reply["error"].is_null(), "{reply}");
    reply["result"].clone()
}

#[test]
fn game_warm_says_how_far_the_pipelines_are_and_the_first_picture_waits_for_them_all() {
    let mut server = Server::new(game(), Dialect::Protocol, Trust::Trusted);
    assert!(server.session().pipelines_ready().is_none(), "no device is opened by a load");
    let before = answer(&mut server, "game.info");
    let reply = send(&mut server, &ask("game.warm"));
    if !reply["error"].is_null() {
        assert!(
            no_adapter("game_warm_says_how_far_the_pipelines_are", &reply["error"]["data"]["code"]),
            "{reply}"
        );
        return;
    }
    // Begun, and none waited for: however many are built by now, all were asked for.
    let warmed = reply["result"].clone();
    let (ready, of) = (warmed["ready"].as_u64().unwrap(), warmed["of"].as_u64().unwrap());
    assert!(of > 0 && ready <= of, "{warmed}");
    // Asked again, nothing more is begun.
    assert_eq!(answer(&mut server, "game.warm")["of"], warmed["of"]);
    // game.info is as it was: how far the threads are is not in it.
    assert_eq!(answer(&mut server, "game.info"), before);
    // A picture is drawn with every one built. (It may ask for more: a way of drawing its
    // things need that the graph alone does not say.)
    answer(&mut server, "frame.capture");
    let drawn = answer(&mut server, "game.warm");
    assert_eq!(drawn["ready"], drawn["of"], "{drawn}");
    assert!(drawn["of"].as_u64().unwrap() >= of, "{warmed} then {drawn}");
}

#[test]
fn frost_serve_begins_the_pipelines_once_its_first_request_is_answered() {
    if game().warm().is_err() {
        println!("SKIPPED frost_serve_begins_the_pipelines: this machine has no graphics adapter (E0201)");
        return;
    }
    let mut plain = Server::new(game(), Dialect::Protocol, Trust::Trusted);
    let mut warming = Server::new(game(), Dialect::Protocol, Trust::Trusted).warming();
    let mut answers = Vec::new();
    for server in [&mut plain, &mut warming] {
        let asked = format!("{}\n{}\n", ask("game.info"), ask("game.info"));
        let mut answered = Vec::new();
        server.serve(Cursor::new(asked), &mut answered).unwrap();
        answers.push(String::from_utf8(answered).unwrap());
    }
    // The warming server has the device open and its pipelines asked for; the other not.
    assert!(plain.session().pipelines_ready().is_none());
    let (ready, of) = warming.session().pipelines_ready().expect("warmed after the first answer");
    assert!(of > 0 && ready <= of, "{ready} of {of}");
    // And what either said is the same: warming changes no answer of game.info, but for how
    // long its load took (`cooked.ms`), which is the clock's.
    let plain_answers = |text: &str| -> Vec<serde_json::Value> {
        text.lines()
            .map(|line| {
                let mut reply: serde_json::Value = serde_json::from_str(line).unwrap();
                if let Some(cooked) = reply["result"].get_mut("cooked").and_then(|c| c.as_object_mut()) {
                    cooked.remove("ms");
                }
                reply
            })
            .collect()
    };
    assert_eq!(plain_answers(&answers[0]), plain_answers(&answers[1]));
}

/// A game of a box, its scene's `[box]` given `extra`, and its one script `script`.
fn boxed(extra: &str, script: &str) -> Session {
    let project =
        "space = \"3d\"\nscene = \"scene.toml\"\nscripts = [\"main.luau\"]\n[window]\nsize = [64, 36]\n";
    let scene = format!("[camera]\nTransform = {{ z = 3 }}\nCamera = {{}}\n\n[air]\nLight = {{ kind = \"ambient\", energy = 1 }}\n\n[box]\nTransform = {{}}\nMesh = {{ file = \"box\" }}\n{extra}");
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("scene.toml".to_owned(), scene.into_bytes()),
        ("main.luau".to_owned(), script.as_bytes().to_vec()),
    ];
    Session::from_files(Path::new("game.toml"), files).unwrap()
}

/// How many pipelines a game asked for once warmed, and once it has drawn `steps` steps.
fn asked(mut game: Session, steps: usize) -> Option<(usize, usize)> {
    game.warm().ok()?;
    let warmed = game.pipelines_ready().unwrap().1;
    for _ in 0..steps {
        game.step().unwrap();
        game.draw().unwrap();
    }
    Some((warmed, game.pipelines_ready().unwrap().1))
}

#[test]
fn an_outline_a_scene_or_a_script_can_draw_is_made_as_the_game_loads_and_none_while_it_plays() {
    let none = "function step() end\n";
    let Some((plain, _)) = asked(boxed("", none), 0) else {
        println!("SKIPPED an_outline_...: this machine has no graphics adapter (E0201)");
        return;
    };
    // The scene names one: made with the rest as it loads, and none asked for at play.
    let (warmed, played) = asked(boxed("Outline = {}\n", none), 3).unwrap();
    assert!(warmed > plain, "{plain} then {warmed}");
    assert_eq!(played, warmed, "nothing compiles while it plays");
    // A script gives one, after the first picture: the same, made as it loads.
    let later = "local made = false\nfunction step()\n  if not made then\n    made = true\n    spawn(\"Transform\", { Transform = { x = 1 }, Mesh = { file = \"box\" }, Outline = {} })\n  end\nend\n";
    let (by_script, played) = asked(boxed("", later), 3).unwrap();
    assert_eq!(by_script, warmed);
    assert_eq!(played, warmed);
    // A game that can draw none makes none, and draws as it did.
    let (_, played) = asked(boxed("", none), 3).unwrap();
    assert_eq!(played, plain, "a game with no outline builds no pipeline of one");
}

/// A script that gives a lamp may give any number of them, at once and in the middle of a
/// fight: the lit pipelines read those past the strongest sixteen from the load on.
#[test]
fn twenty_guns_fired_at_once_ask_for_no_pipeline_while_the_game_plays() {
    let fire = "local step_of = 0\nfunction step()\n  step_of += 1\n  if step_of == 2 then\n    for i = 1, 20 do\n      spawn({ Transform = { x = i / 10 - 1, z = 1 }, Light = { kind = \"point\", range = 6 } })\n    end\n  end\nend\n";
    let Some((plain, _)) = asked(boxed("", "function step() end\n"), 0) else {
        println!("SKIPPED twenty_guns_...: this machine has no graphics adapter (E0201)");
        return;
    };
    let (warmed, played) = asked(boxed("", fire), 4).unwrap();
    assert_eq!(warmed, plain, "as many as a game with no lamp of its own has: one set, not two");
    assert_eq!(played, warmed, "nothing compiles while it plays");
    // Lamps no text says are the load's too: every one the scene holds as it starts.
    let lamps: String = (0..20)
        .map(|i| format!("\n[lamp{i}]\nTransform = {{ x = {i}, z = 1 }}\nLight.range = 6\n"))
        .collect();
    let (warmed, played) = asked(boxed(&lamps, "function step() end\n"), 3).unwrap();
    assert_eq!((warmed, played), (plain, plain));
}

#[test]
fn a_game_that_can_outline_reads_how_far_ahead_each_surface_is_and_a_game_with_none_draws_as_it_did() {
    let passes = |game: Session| -> Option<Vec<Value>> {
        let mut server = Server::new(game, Dialect::Protocol, Trust::Trusted);
        let reply = send(&mut server, &ask("frame.capture"));
        if !reply["error"].is_null() {
            assert!(no_adapter("a_game_that_can_outline", &reply["error"]["data"]["code"]), "{reply}");
            return None;
        }
        Some(answer(&mut server, "render.passes")["passes"].as_array().unwrap().clone())
    };
    let none = "function step() end\n";
    let Some(plain) = passes(boxed("", none)) else { return };
    let names = |passes: &[Value]| passes.iter().map(|pass| pass["name"].clone()).collect::<Vec<_>>();
    assert_eq!(names(&plain), [json!("meshes"), json!("layers")], "no pass of the outline's");
    let outlined = passes(boxed("Outline = {}\n", none)).unwrap();
    assert_eq!(names(&outlined), [json!("outline_seen"), json!("meshes"), json!("layers")]);
    assert_eq!(outlined[1]["read"], json!(["outline_distance"]));
}
