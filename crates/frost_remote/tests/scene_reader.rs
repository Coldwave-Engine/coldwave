//! The scene reader (`frost_scene`'s `read.rs`) changes nothing a game loads to or says.
//! Every game of the repository (fixtures, templates, demos, stress games, the docs'
//! examples) is loaded twice, with the reader and with the general parser alone
//! (`frost_scene::parser_only`), and must come to the same world: every thing with every
//! part (`world.entities`), the checksum of the scene it starts in and of each other scene
//! it can load; or the same refusal, said the same. Then faulty copies of some games'
//! scenes (a byte taken out or put in, a line twice, a value made wrong) must be refused,
//! or loaded, the same both ways. And every scene of the repository is counted: how many
//! of its runs of things the reader read and how many it left to the parser.
//!
//! The switch is one for the whole process, so this file has one test and nothing else.
//! Run it after any upgrade of the `toml` crate.

mod common;

use std::path::{Path, PathBuf};

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use frost_scene::Reading;
use serde_json::{json, Value};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every `.toml` file under a folder, in order of their paths, but what tools leave.
fn tomls(folder: &Path, into: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy();
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        if path.is_dir() {
            tomls(&path, into);
        } else if name.ends_with(".toml") {
            into.push(path);
        }
    }
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

/// What a game loads to, or how it is refused, and how its scenes' texts were read.
fn loaded(game: &Path, reader: bool) -> (String, Reading) {
    frost_scene::parser_only(!reader);
    let session = Session::load(game);
    frost_scene::parser_only(false);
    let session = match session {
        Ok(session) => session,
        Err(error) => return (format!("refused: {} {error}", error.code()), Reading::default()),
    };
    let mut reading = session.scene_reading();
    let mut said = format!("checksum {}\n", session.checksum());
    let scenes: Vec<String> = session.scenes().into_iter().map(str::to_owned).collect();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    // Every thing with its parts; not the answer's `revision`, a count of the process's
    // writes to any world, which a load the other way has made more of.
    let mut entities = call(&mut server, "world.entities", json!({"parts": true}));
    entities["result"]["revision"] = Value::Null;
    said.push_str(&entities.to_string());
    // Each scene the game can load, by the protocol, with the reader as the game is.
    for scene in scenes {
        frost_scene::parser_only(!reader);
        let answer = call(&mut server, "scene.load", json!({"name": scene}));
        frost_scene::parser_only(false);
        let sum = call(&mut server, "world.checksum", json!({}));
        said.push_str(&format!("\n{scene}: {answer} {sum}"));
        reading += server.session().scene_reading();
    }
    (said, reading)
}

/// A copy of a game's folder in the test's own place, with its scene `scene` written as
/// `text`: the game to load.
fn copied(game: &Path, scene: &str, text: &str, place: &Path) -> PathBuf {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') {
                continue;
            }
            if entry.path().is_dir() {
                copy(&entry.path(), &to.join(&name));
            } else {
                std::fs::copy(entry.path(), to.join(&name)).unwrap();
            }
        }
    }
    let _ = std::fs::remove_dir_all(place);
    copy(game.parent().unwrap(), place);
    std::fs::write(place.join(scene), text).unwrap();
    place.join(game.file_name().unwrap())
}

/// A faulty copy of a scene's text: the `n`th of a seeded set of changes.
fn mutated(text: &str, n: u64) -> String {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64 ^ n.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let mut next = || {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        state.wrapping_mul(0x2545_f491_4f6c_dd1d)
    };
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let at = (next() % lines.len() as u64) as usize;
    let line = lines[at];
    let byte = line
        .char_indices()
        .map(|(at, _)| at)
        .nth((next() % line.chars().count().max(1) as u64) as usize)
        .unwrap_or(0);
    let put =
        ["\"", ",", "}", "{", "=", "#", "\\", "\r", "_", ".", " x", "0", "\n", "[", "é", "\t", "'", "e9"];
    let changed = match n % 7 {
        0 => format!(
            "{}{}",
            &line[..byte],
            line.get(byte..).map_or("", |rest| &rest[rest.chars().next().map_or(0, char::len_utf8)..])
        ),
        1 | 2 => format!("{}{}{}", &line[..byte], put[(next() % put.len() as u64) as usize], &line[byte..]),
        3 => format!("{line}{line}"),
        4 => line.replacen(
            |c: char| c.is_ascii_digit(),
            ["01", "1e999", "0x", "9999999999", "-", "0o7"][(next() % 6) as usize],
            1,
        ),
        5 => line.replacen(|c: char| c.is_ascii_uppercase(), "Q", 1),
        _ => line.replacen(" = ", "=", 1).replacen(", ", " ,", 1),
    };
    let mut out: String = lines[..at].concat();
    out.push_str(&changed);
    out.push_str(&lines[at + 1..].concat());
    out
}

#[test]
fn every_game_loads_the_same_with_the_scene_reader() {
    let mut files = Vec::new();
    for folder in ["fixtures", "demos", "stress", "docs"] {
        tomls(&root().join(folder), &mut files);
    }
    let texts: Vec<(PathBuf, String)> = files
        .into_iter()
        .filter_map(|file| std::fs::read_to_string(&file).ok().map(|text| (file, text)))
        .collect();

    // Every game, both ways.
    let games: Vec<&PathBuf> = texts
        .iter()
        .filter(|(_, text)| frost_remote::outline(text).is_some())
        .map(|(file, _)| file)
        .collect();
    assert!(games.len() > 150, "{} games", games.len());
    let (mut refused, mut reading, mut whole) = (0, Reading::default(), 0);
    for game in &games {
        let (with, read) = loaded(game, true);
        let (without, _) = loaded(game, false);
        reading += read;
        whole += usize::from(read.whole);
        assert!(
            with == without,
            "{}: the scene reader changes the game\n--- with:\n{with}\n--- without:\n{without}",
            game.display()
        );
        refused += usize::from(with.starts_with("refused"));
    }

    // Faulty scenes of some games, both ways.
    let place = Path::new(env!("CARGO_TARGET_TMPDIR")).join("scene_reader");
    let mut faults = 0;
    for (game, scene) in [
        ("fixtures/platformer/game.toml", "level.toml"),
        ("fixtures/arena/game.toml", "arena.toml"),
        ("fixtures/embers/game.toml", "arena.toml"),
    ] {
        let game = root().join(game);
        let Ok(text) = std::fs::read_to_string(game.parent().unwrap().join(scene)) else {
            panic!("{}: no scene {scene}", game.display())
        };
        for n in 0..28 {
            let faulty = mutated(&text, n);
            let copy = copied(&game, scene, &faulty, &place);
            let (with, _) = loaded(&copy, true);
            let (without, _) = loaded(&copy, false);
            assert!(with == without, "{} with change {n} of {scene}: the scene reader differs\n--- with:\n{with}\n--- without:\n{without}", game.display());
            faults += usize::from(with.starts_with("refused"));
        }
    }
    let _ = std::fs::remove_dir_all(&place);

    println!(
        "{} games loaded alike ({refused} refused alike, C# among them without its feature); 84 faulty scenes: {faults} refused alike, the rest loaded alike; \
         their scenes as each starts: {} runs of things read by the scene reader, {} by the parser, {} things inline, {whole} games with a text read whole",
        games.len(),
        reading.read,
        reading.parsed,
        reading.inline
    );
    assert!(reading.read > 20 * reading.parsed.max(1), "{reading:?}");
}
