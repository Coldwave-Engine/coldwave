//! A script reload is part of a run: a run made while a script is edited, saved as
//! `input.history` writes it, replays to the same checksum, the new code swapped in before
//! the same step. A recording with no `reloads` plays as it always did.

use std::fs;
use std::path::{Path, PathBuf};

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d")
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    let reply: Value = serde_json::from_str(&server.handle(&line).unwrap()).unwrap();
    reply.get("result").cloned().unwrap_or_else(|| panic!("{method} failed: {reply}"))
}

/// The 2D fixture in a folder of its own, its recording the file `run.toml` holds.
fn replaying(test: &str, run: &str) -> PathBuf {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_reloaded_{test}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    for file in ["demo.toml", "demo.luau"] {
        fs::copy(fixture().join(file), folder.join(file)).unwrap();
    }
    let project = fs::read_to_string(fixture().join("game.toml")).unwrap();
    let start = project.find("recording = [").unwrap();
    let end = start + project[start..].find("\n]").unwrap() + 2;
    let project = format!("{}recording = \"run.toml\"{}", &project[..start], &project[end..]);
    fs::write(folder.join("game.toml"), project).unwrap();
    fs::write(folder.join("run.toml"), run).unwrap();
    folder
}

/// The checksum of the game in `folder` after `steps` steps of its recording.
fn replayed(folder: &Path, steps: u64) -> u64 {
    let mut session = Session::load(&folder.join("game.toml")).unwrap();
    for _ in 0..steps {
        session.step_recorded().unwrap();
    }
    session.checksum()
}

#[test]
fn a_run_made_while_a_script_was_edited_replays_to_the_same_checksum() {
    let source = fs::read_to_string(fixture().join("demo.luau")).unwrap();
    let higher = source.replace("jump_speed = 620", "jump_speed = 900");
    assert_ne!(higher, source, "the tunable is where the test expects it");
    let session = Session::load(&fixture().join("game.toml")).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    // Live: run right, jump, the code swapped part way, jump again.
    call(&mut server, "input.set", json!({"action": "move_x", "value": 1.0}));
    call(&mut server, "game.step", json!({"steps": 40}));
    call(&mut server, "input.set", json!({"action": "jump", "value": 1.0}));
    call(&mut server, "game.step", json!({"steps": 3}));
    call(&mut server, "input.set", json!({"action": "jump", "value": 0.0}));
    call(&mut server, "game.step", json!({"steps": 40}));
    call(&mut server, "script.reload", json!({"name": "demo.luau", "source": higher}));
    call(&mut server, "game.step", json!({"steps": 10}));
    call(&mut server, "input.set", json!({"action": "jump", "value": 1.0}));
    call(&mut server, "game.step", json!({"steps": 3}));
    call(&mut server, "input.set", json!({"action": "jump", "value": 0.0}));
    call(&mut server, "game.step", json!({"steps": 60}));
    let live = call(&mut server, "world.checksum", json!({}));
    let history = call(&mut server, "input.history", json!({}));
    let run = history["recording"].as_str().unwrap();
    assert!(run.contains("reloads = [\n    { step = 83, script = \"demo.luau\", source = \""), "{run}");
    let steps = history["step"].as_u64().unwrap();
    assert_eq!(steps, 156);

    let folder = replaying("edited", run);
    let sum = format!("{:016x}", replayed(&folder, steps));
    assert_eq!(sum, live["checksum"].as_str().unwrap(), "the replay swaps the code where the run did");

    // Without its reloads the same input comes to another game: they are what held it.
    let start = run.find("reloads = [").unwrap();
    let end = start + run[start..].find("\n]\n").unwrap() + 3;
    let bare = format!("{}{}", &run[..start], &run[end..]);
    let folder_bare = replaying("bare", &bare);
    assert_ne!(format!("{:016x}", replayed(&folder_bare, steps)), sum);
    let _ = fs::remove_dir_all(&folder);
    let _ = fs::remove_dir_all(&folder_bare);
}

#[test]
fn a_recording_with_no_reloads_replays_as_it_always_did() {
    // The fixture's own recording, which has none, still comes to the run it records: the
    // world before the first step and after each, summed (`frost test` holds every
    // fixture's the same way).
    let project = fs::read_to_string(fixture().join("game.toml")).unwrap();
    let replay = project.lines().find(|line| line.starts_with("replay = ")).unwrap();
    let steps: u64 =
        replay.split("steps = ").nth(1).unwrap().split(',').next().unwrap().trim().parse().unwrap();
    let sum = replay.split("checksum = \"").nth(1).unwrap().split('"').next().unwrap();
    let mut session = Session::load(&fixture().join("game.toml")).unwrap();
    let mut run = frost_remote::RunSum::new();
    run.add(session.checksum());
    for _ in 0..steps {
        session.step_recorded().unwrap();
        run.add(session.checksum());
    }
    assert_eq!(format!("{:016x}", run.get()), sum);
    // And a recording that reloads nothing writes no `reloads`.
    let session = Session::load(&fixture().join("game.toml")).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    call(&mut server, "game.step", json!({"steps": 5}));
    let history = call(&mut server, "input.history", json!({}));
    assert!(!history["recording"].as_str().unwrap().contains("reloads"));
}

#[test]
fn a_reload_out_of_step_order_is_refused_naming_where() {
    let folder = replaying(
        "order",
        "recording = [{ steps = 10 }]\nreloads = [\n    { step = 5, script = \"demo.luau\", source = \"\" },\n    { step = 2, script = \"demo.luau\", source = \"\" },\n]\n",
    );
    let mut session = Session::load(&folder.join("game.toml")).unwrap();
    let error = session.step_recorded().unwrap_err();
    assert!(error.to_string().contains("reloads[1]"), "{error}");
    let _ = fs::remove_dir_all(&folder);
}
