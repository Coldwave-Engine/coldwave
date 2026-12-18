//! The exact paths of `watching.rs`'s rule, over the protocol: a game's own text saved is
//! taken in by the next command, at once; an asset (here a picture) by a command that asks
//! for it by its path, at once. Its watched path (the first command after two looks) is held
//! by `watching.rs`'s own test, by the watcher's count of its looks.

use std::fs;
use std::path::{Path, PathBuf};

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const PICTURES: usize = 300;

fn game() -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("frost_watched_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("art")).unwrap();
    let hero = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/examples/sprites-2d/hero.png");
    let mut scene = String::new();
    for at in 0..PICTURES {
        fs::copy(&hero, folder.join(format!("art/p{at}.png"))).unwrap();
        scene += &format!(
            "[p{at}]\nTransform = {{ x = {at}, y = 8 }}\nSprite = {{ image = \"art/p{at}.png\" }}\n"
        );
    }
    fs::write(folder.join("scene.toml"), scene).unwrap();
    fs::write(folder.join("move.luau"), "function step(dt)\nend\n").unwrap();
    fs::write(folder.join("game.toml"), "scene = \"scene.toml\"\nscripts = [\"move.luau\"]\n").unwrap();
    folder
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    serde_json::from_str(&server.handle(&line).unwrap()).unwrap()
}

/// The files `game.info` says were taken in, the latest last.
fn taken(server: &mut Server) -> Vec<String> {
    let list = call(server, "game.info", json!({}))["result"]["taken_in"].as_array().unwrap().clone();
    list.iter().map(|taken| taken["file"].as_str().unwrap().to_owned()).collect()
}

/// Writes a file so that its size is another than before.
fn save(file: &Path, more: &[u8]) {
    let mut bytes = fs::read(file).unwrap();
    bytes.extend_from_slice(more);
    fs::write(file, bytes).unwrap();
}

#[test]
fn a_saved_script_and_a_picture_a_command_names_are_taken_in_at_once() {
    let folder = game();
    let session = Session::load(&folder.join("game.toml")).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write).taking_in();
    // The first command looks at every file and begins the watch over the pictures.
    assert!(taken(&mut server).is_empty(), "nothing saved, nothing taken in");
    assert!(taken(&mut server).is_empty());

    // The game's own text: at once, every time.
    for round in 0..3 {
        save(&folder.join("move.luau"), format!("\n-- saved {round}\n").as_bytes());
        let at_once = taken(&mut server);
        assert_eq!(at_once.iter().filter(|file| *file == "move.luau").count(), round + 1, "{at_once:?}");
    }

    // A command that names the picture takes it in exactly, at once.
    save(&folder.join("art/p40.png"), b"\0");
    call(&mut server, "assets.cooked", json!({"path": "art/p40.png"}));
    let named = taken(&mut server);
    assert_eq!(named.last().map(String::as_str), Some("art/p40.png"), "{named:?}");
    let _ = fs::remove_dir_all(&folder);
}
