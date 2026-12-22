//! A scatter's places as written (`places = "NAME.places"`, a line a place): the game runs,
//! is weighed and exported from the text; and a game that holds only a cooked file is told
//! so by a code where it was once a panic.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A 3D game in a folder of its own whose one thing draws the scatter `flora.scatter.toml`.
fn game(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("places").join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("game.toml"), "space = \"3d\"\nscene = \"scene.toml\"\n").unwrap();
    let scene = "[camera]\nTransform = { y = 2, z = 8 }\nCamera = {}\n\n[flora]\nTransform = {}\nScatter = { file = \"flora.scatter.toml\" }\n";
    fs::write(folder.join("scene.toml"), scene).unwrap();
    folder
}

/// The cooked table (`VSCT` 1) of one kind, the engine's `box`, at one place.
fn cooked() -> Vec<u8> {
    let mut blob = b"VSCT".to_vec();
    blob.extend(1u32.to_le_bytes());
    blob.extend(16f32.to_le_bytes());
    blob.extend(1u32.to_le_bytes());
    blob.extend(3u32.to_le_bytes());
    blob.extend(b"box");
    for number in [0f32, 0.0] {
        blob.extend(number.to_le_bytes());
    }
    for number in [1u32, 0xff_ffff, 0, 0, 0, 0, 1] {
        blob.extend(number.to_le_bytes());
    }
    for number in [1f32, 0.5, -2.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0] {
        blob.extend(number.to_le_bytes());
    }
    blob
}

#[test]
fn a_scatter_of_written_places_runs_and_is_weighed_from_its_text() {
    let folder = game("written");
    let scatter = "kinds = [{ model = \"box\", places = \"boxes.places\", far = [40, 50] }]\n";
    fs::write(folder.join("flora.scatter.toml"), scatter).unwrap();
    fs::write(
        folder.join("boxes.places"),
        "# x y z, its turn, its size\n1 0.5 -2\n-30 0.5 4  0 0.7071 0 0.7071  2\n",
    )
    .unwrap();
    let project = folder.join("game.toml");
    let ran = frost(&["run", "--headless", "--steps", "2", project.to_str().unwrap()]);
    assert!(ran.status.success(), "{}{}", text(&ran.stdout), text(&ran.stderr));
    let weighed = frost(&["check", "--costs", project.to_str().unwrap()]);
    assert!(weighed.status.success(), "{}{}", text(&weighed.stdout), text(&weighed.stderr));
    let said = text(&weighed.stdout);
    assert!(said.contains("flora.scatter.toml"), "the scatter is weighed, cooked: {said}");
    assert!(!said.contains("boxes.places"), "its places go inside it, not beside it: {said}");

    // A line that is no place is the scatter's refusal, with the line.
    fs::write(folder.join("boxes.places"), "1 0.5 -2\n1 2\n").unwrap();
    let refused = frost(&["check", project.to_str().unwrap()]);
    let said = text(&refused.stdout) + &text(&refused.stderr);
    assert!(
        !refused.status.success() && said.contains("E0590") && said.contains("boxes.places: line 2"),
        "{said}"
    );
}

/// The class: a game holding only what a cook made of a file plays (a player reads
/// `NAME.vsct` where `NAME` is not there), and has nothing to be cooked from: weighing it
/// and exporting it say so with a code. Both once panicked ("its importer takes it").
#[test]
fn a_game_with_only_a_cooked_file_is_refused_by_a_code_where_it_is_cooked_again() {
    let folder = game("cooked");
    fs::write(folder.join("flora.scatter.toml.vsct"), cooked()).unwrap();
    let project = folder.join("game.toml");
    let ran = frost(&["run", "--headless", "--steps", "2", project.to_str().unwrap()]);
    assert!(ran.status.success(), "it plays: {}{}", text(&ran.stdout), text(&ran.stderr));
    let out = folder.join("out");
    for args in [
        vec!["check", "--costs", project.to_str().unwrap()],
        vec!["export", "web", project.to_str().unwrap(), "--out", out.to_str().unwrap()],
    ] {
        let refused = frost(&args);
        let said = text(&refused.stdout) + &text(&refused.stderr);
        assert!(!said.contains("panicked"), "{args:?}: {said}");
        if said.contains("E0509") {
            // No Emscripten SDK here: the export stops before it reads the game's files.
            continue;
        }
        assert!(!refused.status.success(), "{args:?}: {said}");
        assert!(
            said.contains("E0595") && said.contains("flora.scatter.toml.vsct") && said.contains("places"),
            "{args:?}: {said}"
        );
    }
}
