//! A game handed its models cooked already, as an exported game is (`NAME.vmsh` beside
//! where each model was, and no model file), plays and draws as the game it was cooked
//! from: what a player, which has no cook, sees. A model the project file lists
//! (`models`), which only a script's spawn draws, is shipped and drawn the same way.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use frost_remote::Session;

fn room() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/room")
}

/// The room's files as an export ships them: each model as its cooked `.vmsh`.
fn exported() -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    for name in ["game.toml", "room.toml", "look.luau"] {
        files.push((name.to_owned(), fs::read(room().join(name)).unwrap()));
    }
    for model in ["room", "crate", "pillar"] {
        let name = format!("art/{model}.gltf");
        let bytes = fs::read(room().join(&name)).unwrap();
        let none = |uri: &str| Err(format!("no {uri}"));
        let cooked = frost_assets::cook_uncached(&name, &bytes, "desktop", &none).unwrap().unwrap();
        files.push((format!("{name}.vmsh"), cooked));
    }
    files
}

#[test]
fn a_room_given_its_models_cooked_plays_and_draws_as_the_room() {
    let mut cooked = Session::from_files(Path::new("game.toml"), exported()).unwrap();
    let mut room = Session::load(&room().join("game.toml")).unwrap();
    for _ in 0..120 {
        cooked.step_recorded().unwrap();
        room.step_recorded().unwrap();
    }
    assert_eq!(cooked.checksum(), room.checksum());
    let files: Vec<String> = cooked.files().iter().map(|file| file.to_string_lossy().into_owned()).collect();
    assert!(files.contains(&"art/crate.gltf.vmsh".to_owned()), "{files:?}");
    let (cooked_frame, room_frame) = match (cooked.capture(), room.capture()) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(error), _) | (_, Err(error)) => {
            println!("SKIPPED the frames: {error}");
            return;
        }
    };
    assert_eq!(common::decode(&cooked_frame.png), common::decode(&room_frame.png), "the same pixels");
}

#[test]
fn a_game_with_neither_the_model_nor_it_cooked_says_what_to_do() {
    let mut files = exported();
    files.retain(|(name, _)| name != "art/crate.gltf.vmsh");
    let refused = Session::from_files(Path::new("game.toml"), files).err().expect("the crate is missing");
    let said = refused.to_string();
    assert!(said.contains("art/crate.gltf"), "{said}");
}

/// A game of the room's light and camera and no Mesh at all: the crate is listed in the
/// project file and drawn only by what the script spawns (none when `spawned` is false);
/// its model as the file, or, `cooked`, as an export ships it.
fn listed(spawned: bool, cooked: bool) -> Vec<(String, Vec<u8>)> {
    let project = "space = \"3d\"\nscene = \"room.toml\"\nscripts = [\"look.luau\"]\n\
                   models = [\"art/crate.gltf\"]\n\n[window]\nsize = [960, 540]\nbackground = 0x0b0d12\n";
    let scene = fs::read_to_string(room().join("room.toml")).unwrap();
    let scene: Vec<&str> = scene.split("\n[").filter(|entity| !entity.contains("Mesh =")).collect();
    let spawn = if spawned {
        "if (state.steps or 0) == 0 then\n    spawn({ Transform = { x = 0, z = -4 }, \
         Mesh = { file = \"art/crate.gltf\" } })\nend\n"
    } else {
        ""
    };
    let script = fs::read_to_string(room().join("look.luau")).unwrap();
    let script = script.replacen("function step(dt)\n", &format!("function step(dt)\n{spawn}"), 1);
    let model = fs::read(room().join("art/crate.gltf")).unwrap();
    let none = |uri: &str| Err(format!("no {uri}"));
    let (name, model) = if cooked {
        let cooked =
            frost_assets::cook_uncached("art/crate.gltf", &model, "desktop", &none).unwrap().unwrap();
        ("art/crate.gltf.vmsh", cooked)
    } else {
        ("art/crate.gltf", model)
    };
    vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("room.toml".to_owned(), scene.join("\n[").into_bytes()),
        ("look.luau".to_owned(), script.into_bytes()),
        (name.to_owned(), model),
    ]
}

#[test]
fn a_listed_model_only_a_script_spawns_draws_in_an_exported_game() {
    let play = |files| {
        let mut game = Session::from_files(Path::new("game.toml"), files).unwrap();
        for _ in 0..10 {
            game.step_recorded().unwrap();
        }
        game
    };
    let (mut exported, mut source, mut bare) =
        (play(listed(true, true)), play(listed(true, false)), play(listed(false, true)));
    assert_eq!(exported.checksum(), source.checksum());
    let files: Vec<String> =
        exported.files().iter().map(|file| file.to_string_lossy().into_owned()).collect();
    assert!(files.contains(&"art/crate.gltf.vmsh".to_owned()), "the cooked model is read: {files:?}");
    let frames = (exported.capture(), source.capture(), bare.capture());
    let (Ok(exported), Ok(source), Ok(bare)) = frames else {
        println!("SKIPPED the frames: no device");
        return;
    };
    let exported = common::decode(&exported.png);
    assert_eq!(exported, common::decode(&source.png), "the same pixels as the game it was cooked from");
    assert_ne!(exported, common::decode(&bare.png), "and the spawned crate is in them");
}
