//! A saved file that says what the game was already told (an editor's own save) loads
//! nothing: the step, the world and the snapshots stay. A scene saved with other values
//! of its things' fields has them written into the running game, which goes on; any other
//! save loads the game again from its files.

use std::fs;
use std::path::{Path, PathBuf};

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// The 2D fixture in a folder of its own, served as `frost serve` serves it, 60 steps on.
fn served(name: &str) -> (PathBuf, Server) {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_held_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d");
    for file in ["game.toml", "demo.toml", "demo.luau"] {
        fs::copy(fixture.join(file), folder.join(file)).unwrap();
    }
    let project = folder.join("game.toml");
    let text = fs::read_to_string(&project).unwrap();
    fs::write(&project, format!("{text}\n[tuning]\njump = 280\nfall = 9\n")).unwrap();
    let mut server =
        Server::new(Session::load(&project).unwrap(), Dialect::Protocol, Trust::Trusted).taking_in();
    call(&mut server, "game.step", json!({"steps": 60}));
    (folder, server)
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    serde_json::from_str(&server.handle(&line).unwrap()).unwrap()
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = ask(server, method, params);
    reply.get("result").cloned().unwrap_or_else(|| panic!("{method} failed: {reply}"))
}

/// Replaces `from`, which the file has, and gives the file another time than before.
fn save(file: &Path, from: &str, to: &str) {
    let (text, before) = (fs::read_to_string(file).unwrap(), fs::metadata(file).unwrap().modified().unwrap());
    assert!(text.contains(from), "{} has no {from:?}", file.display());
    fs::write(file, text.replacen(from, to, 1)).unwrap();
    let later = before + std::time::Duration::from_secs(1);
    fs::File::options().write(true).open(file).unwrap().set_modified(later).unwrap();
}

/// The step the game stands at, and what the last file taken in did.
fn stands(server: &mut Server) -> (u64, Option<String>) {
    let info = call(server, "game.info", json!({}));
    let last =
        info["taken_in"].as_array().unwrap().last().map(|one| one["what"].as_str().unwrap().to_owned());
    (info["step"].as_u64().unwrap(), last)
}

fn set(server: &mut Server, entity: &str, component: &str, field: &str, value: Value) {
    let what = json!({"entity": entity, "component": component, "field": field, "value": value});
    call(server, "world.set", what);
}

#[test]
fn a_value_set_in_the_game_and_then_written_in_its_scene_loads_nothing() {
    let (folder, mut server) = served("value");
    let scene = folder.join("demo.toml");
    // The scene has four decimals of what was set, as an editor writes it.
    set(&mut server, "platform", "Transform", "x", json!(700.123_46));
    let snapshot = call(&mut server, "game.snapshot", json!({}));
    let world = call(&mut server, "world.checksum", json!({}))["checksum"].clone();
    save(&scene, "x = 640", "x = 700.1235");
    assert_eq!(stands(&mut server), (60, Some("swapped".to_owned())));
    assert_eq!(call(&mut server, "world.checksum", json!({}))["checksum"], world, "the world is as it was");
    assert_eq!(call(&mut server, "game.restore", json!({"id": snapshot["id"]}))["step"], 60);

    // The game loaded again starts from the file as it was saved.
    call(&mut server, "game.reset", json!({}));
    let platform = call(&mut server, "world.get", json!({"entity": "platform"}));
    assert!(
        (platform["components"]["Transform"]["x"].as_f64().unwrap() - 700.1235).abs() < 0.001,
        "{platform}"
    );
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_save_with_anything_the_game_was_not_told_of_is_taken_in() {
    let (folder, mut server) = served("other");
    let scene = folder.join("demo.toml");
    let x = |server: &mut Server| {
        call(server, "world.get", json!({"entity": "platform"}))["components"]["Transform"]["x"]
            .as_f64()
            .unwrap()
    };
    // Another value of the same field: written into the running game, which goes on.
    set(&mut server, "platform", "Transform", "x", json!(700));
    save(&scene, "x = 640", "x = 710");
    assert_eq!(stands(&mut server), (60, Some("swapped".to_owned())));
    assert_eq!(x(&mut server), 710.0);

    // The editor's value, and in the same save a person's colour of the ground from a
    // moment before: both in the game, neither lost.
    call(&mut server, "game.step", json!({"steps": 30}));
    set(&mut server, "platform", "Transform", "x", json!(720));
    save(&scene, "0x2b2f38", "0xff2f38");
    save(&scene, "x = 710", "x = 720");
    assert_eq!(stands(&mut server), (90, Some("swapped".to_owned())));
    assert_eq!(x(&mut server), 720.0);
    let colour =
        call(&mut server, "world.get", json!({"entity": "ground"}))["components"]["Rect"]["color"].clone();
    assert_eq!(colour, json!(0xff2f38));

    // A comment alone changes nothing of the game.
    save(&scene, "[platform]", "# Where it lands.\n[platform]");
    assert_eq!(stands(&mut server).0, 90);

    // A thing added: the game starts again from its files.
    let text = fs::read_to_string(&scene).unwrap();
    save(&scene, &text, &format!("{text}\n[added]\nTransform = {{ x = 1, y = 1 }}\n"));
    assert_eq!(stands(&mut server), (0, Some("restarted".to_owned())));
    assert_eq!(x(&mut server), 720.0, "and from the files as they are now");
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_tuned_number_written_in_the_project_file_loads_nothing_and_another_number_does() {
    let (folder, mut server) = served("tuned");
    let project = folder.join("game.toml");
    call(&mut server, "tuning.set", json!({"name": "jump", "value": 320}));
    save(&project, "jump = 280", "jump = 320");
    assert_eq!(stands(&mut server), (60, Some("swapped".to_owned())));
    save(&project, "fall = 9", "fall = 10");
    assert_eq!(stands(&mut server), (0, Some("restarted".to_owned())));
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_script_saved_once_is_loaded_once_whoever_also_hands_it_over() {
    let (folder, mut server) = served("script");
    let script = folder.join("demo.luau");
    let reloads =
        |server: &mut Server| call(server, "script.reloads", json!({}))["reloads"].as_array().unwrap().len();
    let handed = |server: &mut Server, script: &Path| {
        let source = fs::read_to_string(script).unwrap();
        ask(server, "script.reload", json!({"name": "demo.luau", "source": source}))
    };
    let first = fs::read_to_string(&script).unwrap().lines().next().unwrap().to_owned();
    // Saved, then handed over: an editor's order.
    save(&script, &first, &format!("local _one = 1\n{first}"));
    assert_eq!(handed(&mut server, &script)["result"]["step"], 60);
    assert_eq!(reloads(&mut server), 1);
    // Handed over again, with nothing saved: asked for, and made.
    handed(&mut server, &script);
    assert_eq!(reloads(&mut server), 2);
    // Handed over, then saved.
    let source = fs::read_to_string(&script).unwrap().replace("_one = 1", "_one = 2");
    call(&mut server, "script.reload", json!({"name": "demo.luau", "source": source}));
    save(&script, "_one = 1", "_one = 2");
    assert_eq!(reloads(&mut server), 3);
    // Saved, and other code handed over: both.
    save(&script, "_one = 2", "_one = 3");
    call(&mut server, "script.reload", json!({"name": "demo.luau", "source": source}));
    assert_eq!(reloads(&mut server), 5);
    // Saved twice, then handed over twice: the first is the save's, the second is asked for.
    save(&script, "_one = 3", "_one = 4");
    assert_eq!(reloads(&mut server), 6);
    save(&script, "_one = 4", "_one = 5");
    assert_eq!(reloads(&mut server), 7);
    handed(&mut server, &script);
    assert_eq!(reloads(&mut server), 7);
    handed(&mut server, &script);
    assert_eq!(reloads(&mut server), 8);
    let _ = fs::remove_dir_all(&folder);
}
