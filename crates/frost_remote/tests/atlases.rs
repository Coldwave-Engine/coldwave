//! Atlases: a sprite whose `image` is a `.atlas.toml` file names a `frame` on it, and
//! draws the very pixels the frame's own picture draws alone; an exported game, which has
//! the atlas only cooked (`NAME.vatl`), draws the same; a frame the atlas does not have,
//! or one of a picture that is no atlas, is an error that says the nearest names; and
//! `assets.cooked` says what the cook made of each file, for the editor.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn art() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/atlas/art")
}

/// Its pictures as their pixels, so a frame and its picture alone are held to the same bytes.
const PROJECT: &str =
    "scene = \"scene.toml\"\n[window]\nsize = [64, 32]\nbackground = 0x15171c\n[pictures]\nsprites = \"plain\"\n";

/// A game of one sprite, `sprite` the fields of its `Sprite`, with the runner's pictures
/// and the atlas of them beside it, or (`cooked`) only that atlas cooked, as an export
/// ships it.
fn game(sprite: &str, cooked: bool) -> Vec<(String, Vec<u8>)> {
    let scene = format!("[one]\nTransform = {{ x = 32, y = 16 }}\nSprite = {{ {sprite}, w = 24, h = 32 }}\n");
    let mut files =
        vec![("game.toml".to_owned(), PROJECT.into()), ("scene.toml".to_owned(), scene.into_bytes())];
    let pictures: Vec<String> =
        ["idle", "run_0", "run_1", "run_2", "run_3"].map(|pose| format!("hero/{pose}.png")).to_vec();
    let atlas = fs::read(art().join("hero.atlas.toml")).unwrap();
    if cooked {
        let beside = |name: &str| fs::read(art().join(name)).map_err(|error| error.to_string());
        let blob =
            frost_assets::cook_uncached_listed("art/hero.atlas.toml", &atlas, "desktop", &beside, &pictures)
                .unwrap()
                .unwrap();
        files.push(("art/hero.atlas.toml.vatl".to_owned(), blob));
    } else {
        files.push(("art/hero.atlas.toml".to_owned(), atlas));
    }
    for picture in &pictures {
        files.push((format!("art/{picture}"), fs::read(art().join(picture)).unwrap()));
    }
    if cooked {
        files.retain(|(name, _)| !name.ends_with(".png"));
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

#[test]
fn a_frame_draws_what_its_picture_draws_alone_and_an_export_draws_the_same() {
    let alone = frame(game("image = \"art/hero/run_2.png\"", false));
    let framed = frame(game("image = \"art/hero.atlas.toml\", frame = \"run_2\"", false));
    let exported = frame(game("image = \"art/hero.atlas.toml\", frame = \"run_2\"", true));
    let (Some(alone), Some(framed), Some(exported)) = (alone, framed, exported) else { return };
    assert_eq!(framed, alone, "a frame is its picture's pixels");
    assert_eq!(exported, alone, "and so is the frame of the atlas an export cooked");
    let other = frame(game("image = \"art/hero.atlas.toml\", frame = \"idle\"", false)).unwrap();
    assert_ne!(other, alone, "another frame is another picture");
}

#[test]
fn a_frame_the_atlas_does_not_have_says_the_nearest() {
    let refused = |sprite: &str| {
        Session::from_files(Path::new("game.toml"), game(sprite, false)).err().expect("refused").to_string()
    };
    let said = refused("image = \"art/hero.atlas.toml\", frame = \"run_9\"");
    assert!(said.starts_with("E0531: ") && said.contains("\"run_9\""), "{said}");
    assert!(said.contains("Nearest: run_0, run_1, run_2"), "{said}");
    let said = refused("image = \"art/hero/idle.png\", frame = \"idle\"");
    assert!(said.starts_with("E0531: ") && said.contains("has no frames"), "{said}");
}

#[test]
fn src_is_a_part_of_the_frame_and_a_repeated_frame_is_refused() {
    // run_2's right half, from the atlas, is the right half of run_2.png alone.
    let half = |sprite: &str| frame(game(&format!("{sprite}, src_x = 6, src_w = 6"), false));
    let (Some(alone), Some(framed)) =
        (half("image = \"art/hero/run_2.png\""), half("image = \"art/hero.atlas.toml\", frame = \"run_2\""))
    else {
        return;
    };
    assert_eq!(framed, alone, "src_* cut the frame as they cut its picture");
    let mut files = game("image = \"art/hero.atlas.toml\", frame = \"run_2\"", false);
    let scene = files.iter_mut().find(|(name, _)| name == "scene.toml").unwrap();
    scene.1.extend(b"Repeat = {}\n");
    let said = Session::from_files(Path::new("game.toml"), files).err().expect("refused").to_string();
    assert!(said.starts_with("E0533: ") && said.contains("needs a picture of its own"), "{said}");
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    common::send(server, &line)
}

#[test]
fn a_frame_and_a_repeat_meeting_while_the_game_runs_are_refused_either_way_round() {
    // A frame first, then a Repeat put on: refused, and the sprite is as it was.
    let framed = game("image = \"art/hero.atlas.toml\", frame = \"run_2\"", false);
    let mut server = Server::new(
        Session::from_files(Path::new("game.toml"), framed).unwrap(),
        Dialect::Protocol,
        Trust::Write,
    );
    let put = call(&mut server, "world.insert", json!({"entity": "one", "component": "Repeat"}));
    let said = put["error"]["message"].as_str().unwrap_or_default();
    assert!(said.contains("E0533") && said.contains("needs a picture of its own"), "{put}");
    let has = call(&mut server, "world.get", json!({"entity": "one"}));
    assert!(has["result"]["components"].get("Repeat").is_none(), "left as it was: {has}");

    // A Repeat first, then a frame written: refused, and the frame stays empty.
    let mut repeated = game("image = \"art/hero.atlas.toml\"", false);
    let scene = repeated.iter_mut().find(|(name, _)| name == "scene.toml").unwrap();
    scene.1.extend(b"Repeat = {}\n");
    let mut server = Server::new(
        Session::from_files(Path::new("game.toml"), repeated).unwrap(),
        Dialect::Protocol,
        Trust::Write,
    );
    // world.set writes a field and the next step holds the world to the game, as for a
    // picture the game did not load (E0420): the step is refused with E0533, and until
    // then the sprite is not drawn at all, never drawn wrong.
    let set = call(
        &mut server,
        "world.set",
        json!({"entity": "one", "component": "Sprite", "field": "frame", "value": "run_2"}),
    );
    assert!(set.get("error").is_none(), "{set}");
    let step = call(&mut server, "game.step", json!({}));
    let said = step["error"]["message"].as_str().unwrap_or_default();
    assert!(said.starts_with("E0533: ") && said.contains("needs a picture of its own"), "{step}");
}

#[test]
fn an_atlas_whose_pattern_matches_nothing_is_refused_with_its_code() {
    let mut files = game("image = \"art/hero.atlas.toml\", frame = \"idle\"", false);
    files.retain(|(name, _)| !name.ends_with(".png"));
    let said = Session::from_files(Path::new("game.toml"), files).err().expect("refused").to_string();
    assert!(said.starts_with("E0532: art/hero.atlas.toml cannot be made an atlas: its pattern"), "{said}");
}

fn cooked(server: &mut Server, path: &str) -> Value {
    let line =
        json!({"jsonrpc": "2.0", "id": 1, "method": "assets.cooked", "params": {"path": path}}).to_string();
    common::send(server, &line)
}

#[test]
fn assets_cooked_gives_an_atlas_s_frames_a_picture_s_size_and_a_model_s_parts() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let atlas = Session::load(&fixtures.join("atlas/game.toml")).unwrap();
    let mut server = Server::new(atlas, Dialect::Protocol, Trust::Read);
    let answer = cooked(&mut server, "art/hero.atlas.toml")["result"].clone();
    assert_eq!(answer["importer"], "atlas", "{answer}");
    assert_eq!(answer["frames"].as_array().unwrap().len(), 5, "{answer}");
    assert_eq!(answer["frames"][2]["name"], "run_1");
    assert_eq!((answer["frames"][2]["w"].as_u64(), answer["frames"][2]["h"].as_u64()), (Some(12), Some(16)));
    assert_eq!(answer["picture"]["levels"], 1);
    assert_eq!(answer["picture"]["srgb"], true, "a page is a colour");
    assert!(answer["parts"].is_null() && answer["problem"].is_null());
    let picture = cooked(&mut server, "art/hero/run_2.png")["result"].clone();
    assert_eq!(
        (picture["importer"].as_str(), picture["picture"]["width"].as_u64()),
        (Some("image"), Some(12)),
        "{picture}"
    );
    assert!(picture["frames"].is_null());
    let script = cooked(&mut server, "run.luau")["result"].clone();
    assert!(script["importer"].is_null() && script["problem"].is_null(), "read as written: {script}");
    let unknown = cooked(&mut server, "art/ghost.png");
    assert!(unknown["error"]["message"].as_str().unwrap().contains("assets.sources"), "{unknown}");

    let room = Session::load(&fixtures.join("room/game.toml")).unwrap();
    let mut server = Server::new(room, Dialect::Protocol, Trust::Read);
    let model = cooked(&mut server, "art/crate.gltf")["result"].clone();
    assert_eq!(model["importer"], "model", "{model}");
    let part = &model["parts"][0];
    assert!(part["vertices"].as_u64().unwrap() > 0 && part["triangles"].as_u64().unwrap() > 0, "{model}");
    assert_eq!(part["left_out"], 0, "every triangle of the crate has area");
    assert!(model["picture"].is_null() && model["frames"].is_null());
}

#[test]
fn assets_cooked_answers_a_refused_file_with_its_problem_and_code() {
    // The game on disk; its pictures go after it has loaded, so the atlas's pattern then
    // matches nothing.
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("atlas-refused");
    let _ = fs::remove_dir_all(&folder);
    for (name, bytes) in game("image = \"art/hero.atlas.toml\", frame = \"idle\"", false) {
        let path = folder.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    let session = Session::load(&folder.join("game.toml")).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    fs::remove_dir_all(folder.join("art/hero")).unwrap();
    let answer = cooked(&mut server, "art/hero.atlas.toml");
    assert!(answer.get("error").is_none(), "a refused file is an answer: {answer}");
    let problem = answer["result"]["problem"].as_str().unwrap();
    assert!(problem.starts_with("E0532: art/hero.atlas.toml cannot be cooked: its pattern"), "{problem}");
    assert!(answer["result"]["frames"].is_null() && answer["result"]["key"].is_null());
}

#[test]
fn assets_cooked_reads_a_model_with_the_pictures_the_project_asks_for() {
    // One box whose texture names a KTX2 picture and a PNG: the project that says nothing
    // shows the first, the one with `[pictures] use = "plain"` the second.
    let packed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/packed");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cooked-plain");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("art")).unwrap();
    for name in ["plain-scene.toml", "art/both.gltf", "art/crate.png", "art/crate.ktx2"] {
        fs::copy(packed.join(name), folder.join(name)).unwrap();
    }
    for (asked, picture) in [("plain", "art/crate.png"), ("ktx2", "art/crate.ktx2")] {
        let project =
            format!("space = \"3d\"\nscene = \"plain-scene.toml\"\n\n[pictures]\nuse = \"{asked}\"\n");
        fs::write(folder.join("game.toml"), project).unwrap();
        let session = Session::load(&folder.join("game.toml")).unwrap();
        let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
        let answer = cooked(&mut server, "art/both.gltf")["result"].clone();
        assert!(answer["problem"].is_null(), "{answer}");
        assert_eq!(answer["parts"][0]["paint"]["base_color_texture"], picture, "{answer}");
    }
}
