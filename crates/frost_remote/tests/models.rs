//! A 3D game's models: those its scenes' meshes name and those its project lists under
//! `models` are loaded; a Mesh that names any other is an error with a code, never a
//! thing drawn as nothing, and `frost check` says so of a script that names one.

mod common;

use std::path::Path;

use common::fixtures;
use frost_remote::Session;

/// A 3D game whose script spawns a crate, with `more` in its project file.
fn spawning(more: &str) -> Vec<(String, Vec<u8>)> {
    let project = format!(
        "space = \"3d\"\nscene = \"s.toml\"\nscripts = [\"spawn.luau\"]\n{more}\n[window]\nsize = [16, 16]\n"
    );
    let scene = "[camera]\nTransform = { z = 4 }\nCamera = {}\n";
    let script =
        "function on_scene()\n    spawn({ Transform = {}, Mesh = { file = \"art/crate.gltf\" } })\nend\n";
    let crate_model = std::fs::read(fixtures().join("../room/art/crate.gltf")).unwrap();
    vec![
        ("game.toml".into(), project.into_bytes()),
        ("s.toml".into(), scene.as_bytes().to_vec()),
        ("spawn.luau".into(), script.as_bytes().to_vec()),
        ("art/crate.gltf".into(), crate_model),
    ]
}

#[test]
fn a_model_only_a_script_names_is_loaded_when_the_project_lists_it() {
    let mut session =
        Session::from_files(Path::new("game.toml"), spawning("models = [\"art/crate.gltf\"]")).unwrap();
    session.step().unwrap();
    let problems = session.problems();
    assert!(problems.iter().all(|problem| !problem.code.starts_with("E043")), "{problems:?}");
}

#[test]
fn a_mesh_naming_a_model_not_loaded_is_refused_and_a_check_names_the_script() {
    let refused = Session::from_files(Path::new("game.toml"), spawning(""))
        .and_then(|mut session| session.step().map(|_| ()))
        .unwrap_err();
    assert_eq!(refused.code(), "E0438");
    assert!(
        refused.to_string().starts_with("E0438: the Mesh of entity e1.0 names the model \"art/crate.gltf\", which was not loaded with the game. Loaded: none."),
        "{refused}"
    );
    // Listed, it loads; a model its script also names, unlisted, is what a check says.
    let mut files = spawning("models = [\"art/crate.gltf\"]");
    // A piece of a name (`".glb"` joined to a variable) is not a model; a whole one is.
    files[2].1 = b"function on_scene()\n    spawn({ Transform = {}, Mesh = { file = \"art/crate.gltf\" } })\nend\nlocal later = \"art/barrel.glb\"\nlocal joined = \"kit/\" .. later .. \".glb\"\n".to_vec();
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let said: Vec<String> = session.problems().iter().map(|problem| problem.message.clone()).collect();
    assert!(
        said.iter().any(|message| message.starts_with("E0439: spawn.luau names the model \"art/barrel.glb\", which the game does not load. Loaded: art/crate.gltf.")),
        "{said:?}"
    );
    assert_eq!(said.iter().filter(|message| message.starts_with("E0439")).count(), 1, "{said:?}");
}

#[test]
fn a_changed_picture_is_redrawn_and_a_changed_model_taken_in_place_whatever_their_order() {
    // Two pictures and a model: the model is read after the pictures, so a picture is
    // found by its file, never by its place among the game's files.
    let mut files = spawning("models = [\"art/crate.gltf\"]\nimages = [\"a.png\", \"b.png\"]");
    let picture = std::fs::read(fixtures().join("../platformer/art/things.png")).unwrap();
    files.push(("a.png".into(), picture.clone()));
    files.push(("b.png".into(), picture.clone()));
    let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
    session.step().unwrap();
    let now = std::time::SystemTime::now();
    for name in ["a.png", "b.png"] {
        session.put_file(name, picture.clone());
        assert_eq!(
            session.file_changed(Path::new(name), now),
            Ok(frost_remote::Changed::Redrawn(name.to_owned()))
        );
    }
    let model = std::fs::read(fixtures().join("../room/art/crate.gltf")).unwrap();
    session.put_file("art/crate.gltf", model);
    // A model is only drawn: it is taken in where the game stands (`tests/swap.rs`).
    let stood = (session.steps(), session.checksum());
    assert_eq!(
        session.file_changed(Path::new("art/crate.gltf"), now),
        Ok(frost_remote::Changed::Swapped("art/crate.gltf".to_owned()))
    );
    assert_eq!((session.steps(), session.checksum()), stood);
}
