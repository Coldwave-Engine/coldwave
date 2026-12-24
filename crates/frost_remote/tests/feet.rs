//! How far feet slide while they stand, in `fixtures/feet`: a person and a dog cross slopes
//! at speeds between those their clips were made for. The game is played three ways on the
//! same input: as a blend that goes round by time (before `phase_by`), by the ground covered
//! (`phase_by`, no `Foot`), and as it is (with its feet put on the ground and held). Its
//! `measure.luau` adds up, as drawn, how far each foot touching the ground went across and
//! how far each walker went; the slide is said in centimetres a metre, a foot's mean.
//!
//!   cargo test -p frost_remote --test feet -- --nocapture

mod common;

use std::path::{Path, PathBuf};

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn files(folder: &Path, under: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, under, out);
        } else {
            let name = path.strip_prefix(under).unwrap().to_string_lossy().replace('\\', "/");
            out.push((name, std::fs::read(&path).unwrap()));
        }
    }
}

/// The fixture's files, its text files changed by `change`.
fn game(change: impl Fn(&str, String) -> String) -> Session {
    let folder: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/feet");
    let mut all = Vec::new();
    files(&folder, &folder, &mut all);
    let all = all.into_iter().map(|(name, bytes)| match name.ends_with(".toml") {
        true => {
            let text = change(&name, String::from_utf8(bytes).unwrap());
            (name, text.into_bytes())
        }
        false => (name, bytes),
    });
    Session::from_files(Path::new("game.toml"), all).unwrap()
}

/// The scene without its `Foot` things.
fn footless(scene: String) -> String {
    scene.split("\n\n").filter(|table| !table.contains("Foot =")).collect::<Vec<_>>().join("\n\n")
}

/// Each walker's slide, in centimetres a metre a foot, after the six seconds.
fn slides(session: Session) -> [f64; 2] {
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let ask = |server: &mut Server, method: &str, params: Value| {
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
        common::send(server, &line)
    };
    let stepped = ask(&mut server, "game.step", json!({"steps": 360}));
    assert!(stepped.get("error").is_none(), "{stepped}");
    [("strider", 2.0), ("hound", 4.0)].map(|(name, feet)| {
        let got = ask(&mut server, "world.get", json!({"entity": name, "component": "Slide"}));
        let slide = &got["result"]["components"]["Slide"];
        let (slid, went) = (slide["slide"].as_f64().unwrap(), slide["metres"].as_f64().unwrap());
        assert!(went > 8.0, "{name} went {went} m");
        100.0 * slid / went / feet
    })
}

#[test]
fn feet_hold_the_ground_by_the_ground_covered_and_then_by_standing_on_it() {
    let before = slides(game(|name, text| match name {
        "game.toml" => text.replace("phase_by = \"Gait.speed\", ", ""),
        "scene.toml" => footless(text),
        _ => text,
    }));
    let stride = slides(game(|name, text| if name == "scene.toml" { footless(text) } else { text }));
    let planted = slides(game(|_, text| text));
    println!("slide while standing, cm a metre a foot:");
    println!("               person    dog");
    for (said, [person, dog]) in [("by time", before), ("by the ground", stride), ("and feet", planted)] {
        println!("{said:>14} {person:>8.2} {dog:>6.2}");
    }
    // The mix's own stride takes some slide away (the plan holds each clip's speed for a
    // while, where time and ground agree); feet held on the ground take nearly all of it.
    for walker in 0..2 {
        assert!(stride[walker] < before[walker], "by the ground: {stride:?} against {before:?}");
        assert!(planted[walker] < stride[walker] / 3.0, "standing: {planted:?} against {stride:?}");
        assert!(planted[walker] < 4.0, "{planted:?}");
    }
}

/// A 2D game's own `Foot`, `Hand`, `Swing` and `Layer` are the game's: the engine's are a 3D
/// game's, and check nothing of them.
#[test]
fn a_2d_game_s_own_foot_and_hand_are_its_own() {
    let project = "scene = \"scene.toml\"\n\n[components]\nFoot = { damage = 5 }\nHand = { cards = 5 }\n\
        Swing = { damage = 1 }\nLayer = { at = 1 }\n";
    let scene = "[kick]\nTransform = { x = 10 }\nFoot = { damage = 2 }\nHand = { cards = 3 }\nSwing = {}\nLayer = {}\n";
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("scene.toml".to_owned(), scene.as_bytes().to_vec()),
    ];
    let mut session = Session::from_files(Path::new("game.toml"), files).expect("it loads");
    for _ in 0..3 {
        session.step().expect("it plays");
    }
}
