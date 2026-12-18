//! Leaving work out changes nothing. The systems keep what they worked out while the
//! world says nothing they read was written (`World::version`, `World::written_since`):
//! the physics its bodies, the interface its boxes, the painter the pictures it checked.
//! Here every game of the repository is played twice, once like that and once with
//! `frost_core::distrust_versions` on, which makes every system do all its work in every
//! step, and the two must reach the same world after every step.
//!
//! The switch is one for the whole process, so this file has one test and nothing else.

mod common;

use std::path::{Path, PathBuf};

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every project file under a folder of games: each `game.toml`, and every other file
/// that holds a replay (a second size of a stress case, a demo).
fn games(folder: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders: Vec<_> =
        std::fs::read_dir(root().join(folder)).unwrap().map(|entry| entry.unwrap().path()).collect();
    folders.sort();
    for game in folders.into_iter().filter(|path| path.is_dir()) {
        let mut files: Vec<_> =
            std::fs::read_dir(&game).unwrap().map(|entry| entry.unwrap().path()).collect();
        files.sort();
        for file in files.into_iter().filter(|file| file.extension().is_some_and(|ext| ext == "toml")) {
            let text = std::fs::read_to_string(&file).unwrap();
            if file.file_name().is_some_and(|name| name == "game.toml") || Session::replayed(&text) {
                found.push(file);
            }
        }
    }
    found
}

/// The world's checksum after each of the first `steps` steps of a game on its
/// recording, or with every input at rest when it has none.
fn played(game: &Path, steps: u64) -> Vec<u64> {
    let Some(mut session) = common::load_game(game) else { return Vec::new() };
    (0..steps)
        .map(|_| {
            session.step_recorded().unwrap_or_else(|error| panic!("{}: {error}", game.display()));
            session.checksum()
        })
        .collect()
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

/// A game taken through everything that replaces or rewrites its world under the
/// systems, each followed by steps: the checksum after every step.
type Write = (&'static str, &'static str, &'static str, Value);

/// A game, the script to swap for itself, the scene to load, a client's writes and the
/// entity it removes.
type Disturbed = (PathBuf, Option<&'static str>, Option<&'static str>, Vec<Write>, Option<&'static str>);

fn disturbed(
    game: &Path,
    script: Option<&str>,
    scene: Option<&str>,
    writes: &[Write],
    gone: Option<&str>,
) -> Vec<String> {
    let session = Session::load(game).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    let mut seen = Vec::new();
    // A step a script stops is told apart by what it said: that is compared too.
    let steps = |server: &mut Server, count: u32, seen: &mut Vec<String>| {
        for _ in 0..count {
            let request = json!({"jsonrpc": "2.0", "id": 1, "method": "game.step", "params": {}});
            let reply = send(server, &request.to_string());
            seen.push(match reply["result"]["checksum"].as_str() {
                Some(checksum) => checksum.to_owned(),
                None => reply["error"]["message"].to_string(),
            });
        }
    };
    steps(&mut server, 40, &mut seen);
    // Back to an earlier step, and on to a later one: a kept world is put back.
    for step in [12, 30, 5] {
        seen.push(call(&mut server, "game.seek", json!({"step": step}))["checksum"].to_string());
        steps(&mut server, 8, &mut seen);
    }
    // A moment kept, played on from and put back (`game.restore`): a world from the past
    // under systems that have seen its future, which must do again what they left out.
    let kept = call(&mut server, "game.snapshot", json!({}))["id"].clone();
    steps(&mut server, 12, &mut seen);
    seen.push(call(&mut server, "game.restore", json!({"id": kept}))["checksum"].to_string());
    steps(&mut server, 12, &mut seen);
    let (first, again) = (&seen[seen.len() - 25..seen.len() - 13], &seen[seen.len() - 12..]);
    assert_eq!(first, again, "{}: put back, the game goes on as it did", game.display());
    // A snapshot is kept, the game goes on, and is put back: the same steps follow.
    let kept = call(&mut server, "game.snapshot", json!({}))["id"].clone();
    steps(&mut server, 8, &mut seen);
    seen.push(call(&mut server, "game.restore", json!({"id": kept}))["checksum"].to_string());
    steps(&mut server, 8, &mut seen);
    // A client writes single fields of single entities, and removes an entity.
    for (entity, component, field, value) in writes {
        let at = json!({"entity": entity, "component": component, "field": field, "value": value});
        call(&mut server, "world.set", at);
        steps(&mut server, 4, &mut seen);
    }
    if let Some(entity) = gone {
        call(&mut server, "world.despawn", json!({"entity": entity}));
        steps(&mut server, 8, &mut seen);
    }
    // A script is swapped for itself while the game runs.
    if let Some(script) = script {
        let source = std::fs::read_to_string(game.with_file_name(script)).unwrap();
        call(&mut server, "script.reload", json!({"name": script, "source": source}));
        steps(&mut server, 8, &mut seen);
    }
    if let Some(scene) = scene {
        seen.push(call(&mut server, "scene.load", json!({"name": scene}))["checksum"].to_string());
        steps(&mut server, 8, &mut seen);
    }
    seen.push(call(&mut server, "game.reset", json!({}))["checksum"].to_string());
    steps(&mut server, 20, &mut seen);
    seen
}

#[test]
fn every_game_steps_to_the_same_worlds_whether_or_not_any_work_is_left_out() {
    // A stress case in a test build is slow, and its first steps are where it is built.
    let games: Vec<_> = games("fixtures")
        .into_iter()
        .map(|game| (game, 300))
        .chain(games("stress").into_iter().map(|game| (game, 40)))
        .collect();
    assert!(games.len() >= 28, "{} games found", games.len());
    let fixture = |game: &str| root().join("fixtures").join(game);
    let disturb: [Disturbed; 7] = [
        (
            fixture("physics/game.toml"),
            Some("main.luau"),
            None,
            vec![("cart", "Transform", "x", json!(33.5)), ("cart", "Body", "vy", json!(40.0))],
            Some("ramp"),
        ),
        (
            fixture("machines/game.toml"),
            Some("main.luau"),
            None,
            vec![("bob", "Transform", "y", json!(90.0)), ("plank2", "Collider", "w", json!(9.0))],
            Some("plank3"),
        ),
        (
            fixture("menu/game.toml"),
            Some("menu.luau"),
            None,
            vec![
                ("play", "Node", "h", json!(40.0)),
                ("play", "Transform", "x", json!(3.0)),
                ("title", "Transform", "y", json!(50.0)),
                ("quit", "Node", "shown", json!(false)),
                ("open", "Text", "text", json!("SETTINGS AND MORE")),
                ("main", "Anchor", "stretch_x", json!(true)),
            ],
            Some("quit"),
        ),
        (fixture("scenes/game.toml"), Some("show.luau"), Some("two.toml"), vec![], None),
        // What a text's size is worked out from: its words, its style, its width to wrap at.
        (
            fixture("fonts/game.toml"),
            None,
            None,
            vec![
                ("card_name", "Text", "text", json!("AV")),
                ("card_words", "Wrap", "w", json!(60.0)),
                ("card_name", "Font", "style", json!("body")),
            ],
            Some("card_words"),
        ),
        (
            fixture("platformer/game.toml"),
            None,
            None,
            vec![("hud_count", "Transform", "x", json!(20.0))],
            None,
        ),
        (root().join("stress/game/game.toml"), Some("game.luau"), None, vec![], None),
    ];
    let run = || {
        let plain: Vec<_> = games.iter().map(|(game, steps)| played(game, *steps)).collect();
        let shaken: Vec<_> = disturb
            .iter()
            .map(|(game, script, scene, writes, gone)| disturbed(game, *script, *scene, writes, *gone))
            .collect();
        (plain, shaken)
    };
    let trusted = run();
    frost_core::distrust_versions(true);
    let distrusted = run();
    frost_core::distrust_versions(false);
    for (((game, _), with), without) in games.iter().zip(&trusted.0).zip(&distrusted.0) {
        let differs = with.iter().zip(without).position(|(with, without)| with != without);
        assert_eq!(differs, None, "{}: step {differs:?} differs when work is left out", game.display());
    }
    for (((game, ..), with), without) in disturb.iter().zip(&trusted.1).zip(&distrusted.1) {
        let differs = with.iter().zip(without).position(|(with, without)| with != without);
        assert_eq!(differs, None, "{}: entry {differs:?} differs when work is left out", game.display());
        assert!(with.len() >= 80);
    }
}
