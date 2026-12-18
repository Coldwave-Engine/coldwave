//! Aseprite files (`fixtures/aseprite`): a file is an atlas a sprite names; each tag is a
//! clip `STEM/TAG` the game plays with no `[clips]` line, each frame for its own duration
//! in whole steps; `assets.cooked` says its frames, pivots, borders and clips; a broken file
//! is refused naming the file and the frame (E0558); a clip name made twice is refused
//! (E0559); a saved file is taken in: redrawn, or the game restarted when its tags changed.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use frost_remote::{Changed, Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/aseprite")
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    common::send(server, &line)
}

/// The fixture's files, with `project` added to its project file and `hero` in place of
/// its figure's file where given.
fn game(project: &str, hero: Option<Vec<u8>>) -> Vec<(String, Vec<u8>)> {
    let text = fs::read_to_string(fixture().join("game.toml")).unwrap() + project;
    let mut files = vec![
        ("game.toml".to_owned(), text.into_bytes()),
        ("scene.toml".to_owned(), fs::read(fixture().join("scene.toml")).unwrap()),
        ("art/panel.aseprite".to_owned(), fs::read(fixture().join("art/panel.aseprite")).unwrap()),
    ];
    let hero = hero.unwrap_or_else(|| fs::read(fixture().join("art/hero.aseprite")).unwrap());
    files.push(("art/hero.aseprite".to_owned(), hero));
    files
}

/// The frame each figure shows after each of `steps` steps.
fn shown(server: &mut Server, who: &str, steps: usize) -> Vec<String> {
    (0..steps)
        .map(|_| {
            let stepped = call(server, "game.step", json!({"steps": 1}));
            assert!(stepped.get("error").is_none(), "{stepped}");
            let one = call(server, "world.get", json!({"entity": who}));
            one["result"]["components"]["Sprite"]["frame"].as_str().unwrap_or_default().to_owned()
        })
        .collect()
}

/// Each run of the same frame in `frames`, with how many steps it lasted.
fn runs(frames: &[String]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for frame in frames {
        match out.last_mut() {
            Some((last, count)) if last == frame => *count += 1,
            _ => out.push((frame.clone(), 1)),
        }
    }
    out
}

#[test]
fn each_tag_plays_as_a_clip_for_its_frames_own_durations() {
    let session = Session::from_files(Path::new("game.toml"), game("", None)).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    // walk: 100, 150, 100, 150 ms, forward for ever: 6, 9, 6, 9 steps.
    let walk = runs(&shown(&mut server, "walker", 60));
    let lengths: Vec<usize> = walk.iter().map(|(_, count)| *count).collect();
    let names: Vec<&str> = walk.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names[..6], ["0", "1", "2", "3", "0", "1"], "{walk:?}");
    assert_eq!(lengths[1..5], [9, 6, 9, 6], "{walk:?}");
    let mut server = Server::new(
        Session::from_files(Path::new("game.toml"), game("", None)).unwrap(),
        Dialect::Protocol,
        Trust::Write,
    );
    // wave: 100 ms each, there and back twice, then still on its first frame.
    let wave = runs(&shown(&mut server, "waver", 90));
    let names: Vec<&str> = wave.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["6", "7", "8", "7", "6"], "{wave:?}");
    assert_eq!(wave[1].1, 6, "{wave:?}");
}

#[test]
fn assets_cooked_says_the_frames_pivots_borders_and_clips() {
    let session = Session::from_files(Path::new("game.toml"), game("", None)).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let hero = call(&mut server, "assets.cooked", json!({"path": "art/hero.aseprite"}))["result"].clone();
    assert_eq!(hero["importer"], "aseprite", "{hero}");
    let frames = hero["frames"].as_array().unwrap();
    let names: Vec<&str> = frames.iter().map(|frame| frame["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["0", "1", "2", "3", "4", "5", "6", "7", "8", "feet"]);
    assert_eq!(frames[0]["pivot"], json!({"x": 12.0, "y": 31.0}), "the feet slice's pivot");
    assert_eq!(
        (frames[4]["x"].clone(), frames[4]["y"].clone()),
        (frames[6]["x"].clone(), frames[6]["y"].clone()),
        "frame 6 is frame 4's pixels, packed once"
    );
    let clips: Vec<&str> =
        hero["clips"].as_array().unwrap().iter().map(|clip| clip["name"].as_str().unwrap()).collect();
    assert_eq!(clips, ["hero/walk", "hero/idle", "hero/wave"]);
    assert_eq!(hero["clips"][0], json!({"name": "hero/walk", "seconds": 0.5, "loops": true}));
    let panel = call(&mut server, "assets.cooked", json!({"path": "art/panel.aseprite"}))["result"].clone();
    let frames = panel["frames"].as_array().unwrap();
    assert_eq!(frames[1]["name"], "panel");
    assert_eq!(frames[1]["borders"], json!({"left": 4, "right": 4, "top": 4, "bottom": 4}), "{panel}");
    assert!(frames[0]["borders"].is_null());
}

#[test]
fn a_broken_file_is_refused_naming_the_file_and_the_frame() {
    let mut hero = fs::read(fixture().join("art/hero.aseprite")).unwrap();
    // The second frame's magic number.
    let first = u32::from_le_bytes(hero[128..132].try_into().unwrap()) as usize;
    hero[128 + first + 4] = 0;
    let error = Session::from_files(Path::new("game.toml"), game("", Some(hero))).err().unwrap().to_string();
    assert_eq!(
        error,
        "E0558: art/hero.aseprite cannot be made an atlas: frame 1: its header has not the number 0xF1FA."
    );
}

#[test]
fn a_clip_name_made_twice_is_refused() {
    let clips = "\n[clips]\n\"hero/walk\" = { image = \"art/hero.aseprite\", frames = \"0..3\", fps = 10 }\n";
    let error = Session::from_files(Path::new("game.toml"), game(clips, None)).err().unwrap().to_string();
    assert!(error.starts_with("E0559: art/hero.aseprite"), "{error}");
    assert!(
        error.contains(
            "its tag \"walk\" is the clip \"hero/walk\", and so is a clip of the project's `[clips]`"
        ),
        "{error}"
    );
}

#[test]
fn a_saved_file_is_redrawn_or_restarts_the_game_when_its_tags_change() {
    let mut session = Session::from_files(Path::new("game.toml"), game("", None)).unwrap();
    session.step().unwrap();
    // The panel's last pixel, a clear corner, painted: no tags change, it is redrawn.
    let mut panel = fs::read(fixture().join("art/panel.aseprite")).unwrap();
    *panel.last_mut().unwrap() = 1;
    session.put_file("art/panel.aseprite", panel);
    let changed = session.file_changed(Path::new("art/panel.aseprite"), std::time::SystemTime::now());
    assert_eq!(changed, Ok(Changed::Redrawn("art/panel.aseprite".to_owned())));
    // The walk's first frame 200 ms, not 100: its clip changes, and the game starts again.
    let mut retimed = fs::read(fixture().join("art/hero.aseprite")).unwrap();
    retimed[128 + 8] = 200;
    session.put_file("art/hero.aseprite", retimed);
    let changed = session.file_changed(Path::new("art/hero.aseprite"), std::time::SystemTime::now());
    assert_eq!(changed, Ok(Changed::Restarted));
}

#[test]
fn a_tag_s_clip_is_found_where_a_scene_plays_it() {
    let session = Session::from_files(Path::new("game.toml"), game("", None)).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let uses = call(&mut server, "graph.uses", json!({"kind": "clip", "name": "hero/walk"}))["result"]
        ["uses"]
        .clone();
    let files: Vec<&str> = uses.as_array().unwrap().iter().map(|one| one["file"].as_str().unwrap()).collect();
    assert_eq!(files, ["scene.toml"], "{uses}");
}

#[test]
fn a_clip_no_tag_makes_is_refused_with_the_clips_there_are() {
    let mut files = game("", None);
    let scene = String::from_utf8(files[1].1.clone()).unwrap().replace("hero/wave", "hero/run");
    files[1].1 = scene.into_bytes();
    let error = Session::from_files(Path::new("game.toml"), files).err().unwrap().to_string();
    assert!(error.starts_with("E1001") && error.contains("hero/run"), "{error}");
    assert!(
        error.contains("hero/walk") && error.contains("hero/idle") && error.contains("hero/wave"),
        "{error}"
    );
}
