//! Where `world.entities` says each thing is written (`file`, `line`) is read once for the
//! scene's texts and kept (`src/written.rs`): it is never answered from texts the game no
//! longer has. A scene saved and taken in with the game going on, a scene saved that loads
//! the game again, a file the protocol writes (`project.rename`, `project.undo`), a scene
//! started and a moment of another scene put back each answer the places of the texts the
//! game has then.

use std::fs;
use std::path::{Path, PathBuf};

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const A: &str = "[hero]\nTransform = { x = 1 }\n\n[foe]\nTransform = { x = 2 }\n";
const B: &str = "# the second room\n\n[door]\nTransform = { x = 5 }\n\n[hero]\nTransform = { x = 6 }\n";

fn game(name: &str) -> PathBuf {
    let folder =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("frost_written_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let project = "scene = \"a.toml\"\nscenes = [\"b.toml\"]\n\n[window]\nsize = [320, 180]\n";
    fs::write(folder.join("game.toml"), project).unwrap();
    fs::write(folder.join("a.toml"), A).unwrap();
    fs::write(folder.join("b.toml"), B).unwrap();
    folder
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    let reply: Value = serde_json::from_str(&server.handle(&line).unwrap()).unwrap();
    reply.get("result").cloned().unwrap_or_else(|| panic!("{method} failed: {reply}"))
}

/// Each thing listed as `name file:line`, by name.
fn places(server: &mut Server) -> Vec<String> {
    let listed = call(server, "world.entities", json!({}));
    let row =
        |row: &Value| format!("{} {}:{}", row["name"].as_str().unwrap_or("-"), row["file"], row["line"]);
    let mut places: Vec<String> = listed["entities"].as_array().unwrap().iter().map(row).collect();
    places.sort();
    places
}

/// Writes a file so that its size or time is another than before.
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
fn a_saved_scene_is_answered_where_its_new_text_writes_things() {
    let folder = game("saved");
    let session = Session::load(&folder.join("game.toml")).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write).taking_in();
    assert_eq!(places(&mut server), ["foe \"a.toml\":4", "hero \"a.toml\":1"]);
    call(&mut server, "game.step", json!({"steps": 3}));

    // Lines moved and nothing else: taken in with the game going on, and the places move.
    save(&folder.join("a.toml"), &format!("# moved down\n\n{A}"));
    assert_eq!(places(&mut server), ["foe \"a.toml\":6", "hero \"a.toml\":3"]);
    let info = call(&mut server, "game.info", json!({}));
    assert_eq!(
        (info["step"].clone(), info["taken_in"][0]["what"].clone()),
        (json!(3), json!("swapped")),
        "{info}"
    );

    // The two written the other way round, a value changed: still taken in, in place.
    save(&folder.join("a.toml"), "[foe]\nTransform = { x = 2 }\n\n[hero]\nTransform = { x = 9 }\n");
    assert_eq!(places(&mut server), ["foe \"a.toml\":1", "hero \"a.toml\":4"]);
    assert_eq!(call(&mut server, "game.info", json!({}))["step"], 3);

    // A thing added: the game is loaded again, and the new thing has its place too.
    save(&folder.join("a.toml"), &format!("[lamp]\nTransform = {{ x = 3 }}\n\n{A}"));
    assert_eq!(places(&mut server), ["foe \"a.toml\":7", "hero \"a.toml\":4", "lamp \"a.toml\":1"]);
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_scene_started_or_put_back_answers_its_own_places() {
    let folder = game("scenes");
    let mut server =
        Server::new(Session::load(&folder.join("game.toml")).unwrap(), Dialect::Protocol, Trust::Write);
    let first = places(&mut server);
    assert_eq!(first, ["foe \"a.toml\":4", "hero \"a.toml\":1"]);
    let kept = call(&mut server, "game.snapshot", json!({}))["id"].clone();

    call(&mut server, "scene.load", json!({"name": "b.toml"}));
    assert_eq!(places(&mut server), ["door \"b.toml\":3", "hero \"b.toml\":6"]);

    // The moment in the first scene put back: its places, not the second's.
    call(&mut server, "game.restore", json!({"id": kept}));
    assert_eq!(places(&mut server), first);
    call(&mut server, "scene.load", json!({"name": "b.toml"}));
    call(&mut server, "scene.load", json!({"name": "a.toml"}));
    assert_eq!(places(&mut server), first);
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_scene_the_protocol_renames_is_answered_by_its_new_name() {
    let folder = game("renamed");
    let mut server =
        Server::new(Session::load(&folder.join("game.toml")).unwrap(), Dialect::Protocol, Trust::Trusted);
    assert_eq!(places(&mut server), ["foe \"a.toml\":4", "hero \"a.toml\":1"]);
    call(&mut server, "project.rename", json!({"from": "a.toml", "to": "room.toml"}));
    assert_eq!(places(&mut server), ["foe \"room.toml\":4", "hero \"room.toml\":1"]);
    call(&mut server, "project.undo", json!({}));
    assert_eq!(places(&mut server), ["foe \"a.toml\":4", "hero \"a.toml\":1"]);
    let _ = fs::remove_dir_all(&folder);
}
