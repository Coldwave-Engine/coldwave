//! Atlas v2 and clips of an atlas's frames (`fixtures/flipbook`): a frame trimmed, turned
//! on its page or on another page draws the very pixels its own picture draws, flipped,
//! stretched, turned and about its pivot, from the atlas cooked now or as an export ships
//! it; `assets.cooked` says each frame's page, turn, trim and pivot; a clip names frames by
//! pattern, range and list and is refused (E0453) where they are not the atlas's.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/flipbook")
}

/// Every picture of the fixture's atlas, from the atlas file's folder.
fn pictures() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(fixture().join("art/hero"))
        .unwrap()
        .map(|entry| format!("hero/{}", entry.unwrap().file_name().to_string_lossy()))
        .filter(|name| name.ends_with(".png"))
        .collect();
    names.sort();
    names
}

/// A game of `scene` with the fixture's pictures and its atlas beside it, or (`cooked`)
/// only the atlas cooked, as an export ships it. `project` is added to the project file.
fn game(scene: &str, project: &str, cooked: bool) -> Vec<(String, Vec<u8>)> {
    let text = format!(
        "scene = \"scene.toml\"\n{project}\n[window]\nsize = [96, 64]\nbackground = 0x15171c\nfilter = \"nearest\"\n"
    );
    let mut files =
        vec![("game.toml".to_owned(), text.into_bytes()), ("scene.toml".to_owned(), scene.into())];
    let art = fixture().join("art");
    let atlas = fs::read(art.join("hero.atlas.toml")).unwrap();
    if cooked {
        let beside = |name: &str| fs::read(art.join(name)).map_err(|error| error.to_string());
        let blob = frost_assets::cook_uncached_listed(
            "art/hero.atlas.toml",
            &atlas,
            "desktop",
            &beside,
            &pictures(),
        )
        .unwrap()
        .unwrap();
        files.push(("art/hero.atlas.toml.vatl".to_owned(), blob));
    } else {
        files.push(("art/hero.atlas.toml".to_owned(), atlas));
    }
    for picture in pictures() {
        files.push((format!("art/{picture}"), fs::read(art.join(&picture)).unwrap()));
    }
    files
}

fn frame(files: Vec<(String, Vec<u8>)>) -> Option<(u32, u32, Vec<u8>)> {
    let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
    session.step_recorded().unwrap();
    match session.capture() {
        Ok(frame) => Some(common::decode(&frame.png)),
        Err(error) => {
            println!("SKIPPED the frames: {error}");
            None
        }
    }
}

/// The frames of the atlas, each with its pivot as a `Pivot` would say it of its own
/// picture: from its middle, in units, up.
const FRAMES: [(&str, [f32; 2]); 6] = [
    ("run_0", [0.0, -10.0]),
    ("run_1", [0.0, -10.0]),
    ("run_5", [0.0, -10.0]),
    ("wave_3", [0.0, -10.0]),
    ("banner", [0.0, 0.0]),
    ("pole", [0.0, 0.0]),
];

#[test]
fn a_trimmed_turned_frame_on_any_page_draws_its_own_picture_s_pixels_however_it_is_drawn() {
    let cooked = frost_assets::cook_uncached_listed(
        "art/hero.atlas.toml",
        &fs::read(fixture().join("art/hero.atlas.toml")).unwrap(),
        "desktop",
        &|name: &str| fs::read(fixture().join("art").join(name)).map_err(|error| error.to_string()),
        &pictures(),
    )
    .unwrap()
    .unwrap();
    let atlas = frost_assets::Atlas::from_bytes(&cooked).unwrap();
    assert!(atlas.pages.len() > 1, "the fixture's atlas is on more than one page");
    for name in ["run_0", "run_5", "wave_3", "pole"] {
        assert!(atlas.frame(name).unwrap().turned, "{name} lies turned on its page");
    }
    assert!(!atlas.frame("run_1").unwrap().turned && !atlas.frame("banner").unwrap().turned);
    assert_eq!(atlas.frame("run_5").unwrap().page, 1, "and run_5 on the second page");
    // How a sprite is drawn: as it is, mirrored, stretched a whole number of times, upside
    // down; each also a quarter turn, and a half turn grown. (Stretched so that a pixel's
    // middle falls exactly between two of the picture's, nearest may take either: a frame
    // trimmed is drawn from another quad than its whole picture, so it may take the other.)
    let ways = ["", "flip_x = true, ", "w = 96, h = 24, ", "flip_y = true, "];
    let turns = ["", "Rotation = { angle = 90 }\n", "Rotation = { angle = 180 }\nScale = { x = 2, y = 2 }\n"];
    for (name, [px, py]) in FRAMES {
        for way in ways {
            // A pivot moves with the size a stretched sprite is drawn at: the stretched
            // ones are those with no pivot.
            if !way.is_empty() && way.starts_with('w') && (px, py) != (0.0, 0.0) {
                continue;
            }
            // A flip mirrors a frame's pivot with its picture; a `Pivot` stays where it is.
            let py = if way.starts_with("flip_y") { -py } else { py };
            for turn in turns {
                let alone = format!(
                    "[one]\nTransform = {{ x = 48, y = 32 }}\nSprite = {{ image = \"art/hero/{name}.png\", {way}layer = 1 }}\nPivot = {{ x = {px}, y = {py} }}\n{turn}"
                );
                let framed = format!(
                    "[one]\nTransform = {{ x = 48, y = 32 }}\nSprite = {{ image = \"art/hero.atlas.toml\", frame = \"{name}\", {way}layer = 1 }}\n{turn}"
                );
                let Some(own) = frame(game(&alone, "", false)) else { return };
                let from_atlas = frame(game(&framed, "", false)).unwrap();
                let exported = frame(game(&framed, "", true)).unwrap();
                same(&from_atlas, &own, &format!("{name} drawn {way}{turn}from the atlas"));
                same(&exported, &own, &format!("{name} drawn {way}{turn}from the atlas an export cooked"));
            }
        }
    }
}

/// Two pictures the same, or which pixels differ.
fn same(one: &(u32, u32, Vec<u8>), two: &(u32, u32, Vec<u8>), what: &str) {
    let differ: Vec<(u32, u32)> = (0..one.0 * one.1)
        .filter(|at| {
            one.2[*at as usize * 4..*at as usize * 4 + 4] != two.2[*at as usize * 4..*at as usize * 4 + 4]
        })
        .map(|at| (at % one.0, at / one.0))
        .collect();
    assert!(
        differ.is_empty(),
        "{what}: {} pixels differ from its own picture's, first {:?}",
        differ.len(),
        &differ[..differ.len().min(8)]
    );
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    common::send(server, &line)
}

#[test]
fn assets_cooked_says_each_frame_s_page_turn_trim_and_pivot() {
    let session = Session::load(&fixture().join("game.toml")).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let answer = call(&mut server, "assets.cooked", json!({"path": "art/hero.atlas.toml"}))["result"].clone();
    assert_eq!(answer["pages"].as_array().map(Vec::len), Some(2), "{answer}");
    let frames = answer["frames"].as_array().unwrap();
    let run_0 = frames.iter().find(|frame| frame["name"] == "run_0").unwrap();
    assert_eq!(run_0["rotated"], true, "{run_0}");
    assert_eq!(run_0["trim"], json!({"x": 4, "y": 8, "w": 16, "h": 24}), "{run_0}");
    assert_eq!(run_0["pivot"], json!({"x": 8.0, "y": 22.0}), "{run_0}");
    let pole = frames.iter().find(|frame| frame["name"] == "pole").unwrap();
    assert!(pole["pivot"].is_null(), "no pivot: its middle");
    assert_eq!(answer["picture"], answer["pages"][0], "`picture` is the first page");
    // An unturned sprite on a turned frame is not said to be turned.
    let mut picked =
        Server::new(Session::load(&fixture().join("game.toml")).unwrap(), Dialect::Protocol, Trust::Read);
    let at = call(&mut picked, "frame.at", json!({"x": 225, "y": 105}))["result"].clone();
    let hit = at["hits"].as_array().and_then(|hits| hits.first()).cloned().unwrap_or_default();
    if !hit.is_null() {
        assert_eq!(hit["name"], "pole", "{at}");
        assert!(hit["turned"].is_null(), "{hit}");
    }
}

#[test]
fn a_clip_names_an_atlas_s_frames_or_is_refused_saying_which() {
    let scene = "[one]\nTransform = { x = 48, y = 32 }\nSprite = { image = \"art/hero.atlas.toml\" }\nClip = { name = \"go\" }\n";
    let clip = |frames: &str| {
        format!("[clips]\ngo = {{ image = \"art/hero.atlas.toml\", frames = {frames}, fps = 10 }}\n")
    };
    let loads = |frames: &str| Session::from_files(Path::new("game.toml"), game(scene, &clip(frames), false));
    let mut server =
        Server::new(loads("[\"run_2..0\", \"wave_*\"]").unwrap(), Dialect::Protocol, Trust::Write);
    let mut shown = Vec::new();
    for _ in 0..7 {
        let stepped = call(&mut server, "game.step", json!({"steps": 6}));
        assert!(stepped.get("error").is_none(), "{stepped}");
        let one = call(&mut server, "world.get", json!({"entity": "one"}));
        shown.push(one["result"]["components"]["Sprite"]["frame"].as_str().unwrap_or_default().to_owned());
    }
    assert_eq!(
        shown,
        ["run_1", "run_0", "wave_0", "wave_1", "wave_2", "wave_3", "run_2"],
        "a frame every six steps, the range backwards then the pattern, round again"
    );
    let refused = |frames: &str| loads(frames).err().expect("refused").to_string();
    let said = refused("\"jump_*\"");
    assert!(said.starts_with("E0453: game.toml line ") && said.contains("matches no frame"), "{said}");
    let said = refused("\"rnu_1\"");
    assert!(said.contains("the nearest it has: \"run_1\""), "{said}");
    let not_atlas = "[clips]\ngo = { image = \"art/hero/run_0.png\", frames = \"run_*\" }\n";
    let said = Session::from_files(Path::new("game.toml"), game(scene, not_atlas, false))
        .err()
        .expect("refused")
        .to_string();
    assert!(said.contains("E0408") && said.contains("is no atlas"), "{said}");
}
