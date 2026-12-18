//! `frost serve` takes in the game's saved files before each command, as a copy takes in
//! its folder's: a script swapped keeping the world and its state, a picture shown, a
//! scene's values written in and a scene with a thing added loaded again, a file that does
//! not load refused with the game running on.

use std::fs;
use std::path::{Path, PathBuf};

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn game(name: &str) -> PathBuf {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_take_in_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d");
    for file in ["game.toml", "demo.toml", "demo.luau"] {
        fs::copy(fixture.join(file), folder.join(file)).unwrap();
    }
    folder
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    let reply: Value = serde_json::from_str(&server.handle(&line).unwrap()).unwrap();
    reply.get("result").cloned().unwrap_or_else(|| panic!("{method} failed: {reply}"))
}

fn taken(server: &mut Server) -> Vec<Value> {
    call(server, "game.info", json!({}))["taken_in"].as_array().unwrap().clone()
}

/// Writes a file so that its size or time is another than before: a save a moment after
/// a read on a file system with coarse times must still be seen.
fn save(file: &Path, text: &str) {
    let before = fs::metadata(file).ok().and_then(|meta| meta.modified().ok());
    fs::write(file, text).unwrap();
    let after = fs::metadata(file).unwrap().modified().unwrap();
    if Some(after) == before {
        let later = after + std::time::Duration::from_secs(1);
        fs::File::options().write(true).open(file).unwrap().set_modified(later).unwrap();
    }
}

#[test]
fn a_saved_file_is_taken_in_before_the_next_command() {
    let folder = game("served");
    let session = Session::load(&folder.join("game.toml")).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write).taking_in();
    call(&mut server, "game.step", json!({"steps": 60}));
    let state = call(&mut server, "script.state", json!({}))["states"].clone();
    assert!(taken(&mut server).is_empty(), "nothing saved, nothing taken in");

    // A script: swapped, the world and its state kept.
    let script = folder.join("demo.luau");
    let source = fs::read_to_string(&script).unwrap();
    save(&script, &format!("{source}\nlocal _saved = 1\n"));
    let info = call(&mut server, "game.info", json!({}));
    assert_eq!(info["step"], 60, "the game went on where it was");
    let last = &info["taken_in"][0];
    assert_eq!((last["file"].as_str(), last["what"].as_str()), (Some("demo.luau"), Some("reloaded")));
    assert_eq!(call(&mut server, "script.state", json!({}))["states"], state, "its state is kept");

    // A script that does not compile: refused, the old code runs on, tried again only
    // once saved again.
    save(&script, &format!("{source}\nfunction step(\n"));
    let refused = taken(&mut server).last().cloned().unwrap();
    assert_eq!(refused["what"], "refused");
    assert!(refused["error"].as_str().unwrap().starts_with("E0301 demo.luau line"), "{refused}");
    assert_eq!(call(&mut server, "game.step", json!({"steps": 1}))["step"], 61, "the old code runs");
    assert_eq!(taken(&mut server).len(), 2, "a refused file is not tried again until saved again");
    save(&script, &source);
    assert_eq!(taken(&mut server).last().unwrap()["what"], "reloaded");

    // The same words saved again are no change.
    save(&script, &source);
    assert_eq!(taken(&mut server).len(), 3);

    // A scene's value: written into the game, which goes on where it was.
    let scene = folder.join("demo.toml");
    save(&scene, &fs::read_to_string(&scene).unwrap().replace("0x2b2f38", "0xff2f38"));
    let info = call(&mut server, "game.info", json!({}));
    assert_eq!(info["step"], 61);
    assert_eq!(info["taken_in"].as_array().unwrap().last().unwrap()["what"], "swapped");
    // A thing added: the game loaded again from its files.
    let text = fs::read_to_string(&scene).unwrap();
    save(&scene, &format!("{text}\n[added]\nTransform = {{ x = 1, y = 1 }}\n"));
    let info = call(&mut server, "game.info", json!({}));
    assert_eq!(info["step"], 0);
    assert_eq!(info["taken_in"].as_array().unwrap().last().unwrap()["what"], "restarted");
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_scene_that_does_not_load_leaves_the_game_and_its_watch_as_they_were() {
    let folder = game("broken");
    let session = Session::load(&folder.join("game.toml")).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write).taking_in();
    call(&mut server, "game.step", json!({"steps": 30}));
    let scene = folder.join("demo.toml");
    let text = fs::read_to_string(&scene).unwrap();
    save(&scene, &format!("{text}\n[ground\n"));
    let info = call(&mut server, "game.info", json!({}));
    assert_eq!(info["step"], 30, "the game runs on as it was");
    assert_eq!(info["taken_in"][0]["what"], "refused");
    // Every other file is still watched: a script saved now is taken in.
    let script = folder.join("demo.luau");
    save(&script, &format!("{}\nlocal _saved = 1\n", fs::read_to_string(&script).unwrap()));
    assert_eq!(taken(&mut server).last().unwrap()["what"], "reloaded");
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_server_that_is_not_taking_in_leaves_saves_to_its_program() {
    let folder = game("not");
    let session = Session::load(&folder.join("game.toml")).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    call(&mut server, "game.step", json!({"steps": 10}));
    let scene = folder.join("demo.toml");
    save(&scene, &fs::read_to_string(&scene).unwrap().replace("0x2b2f38", "0xff2f38"));
    let info = call(&mut server, "game.info", json!({}));
    assert_eq!((info["step"].as_u64(), info["taken_in"].as_array().map(Vec::len)), (Some(10), Some(0)));
    let _ = fs::remove_dir_all(&folder);
}
