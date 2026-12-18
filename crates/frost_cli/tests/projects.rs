//! `frost projects`: the engine says which files of a folder are project files.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_projects_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    for (file, text) in files {
        fs::write(folder.join(file), text).unwrap();
    }
    folder
}

fn listed(folder: &Path) -> (Value, bool) {
    asked(folder, &[])
}

fn asked(folder: &Path, more: &[&str]) -> (Value, bool) {
    let output = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["projects", folder.to_str().unwrap(), "--json"])
        .args(more)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    (
        serde_json::from_str(text.trim()).unwrap_or_else(|_| panic!("not JSON: {text}")),
        output.status.success(),
    )
}

#[test]
fn a_folder_s_project_files_are_listed_with_their_space_and_scenes() {
    let both = folder(
        "both",
        &[
            ("game.toml", "scene = \"one.toml\"\nscenes = [\"two.toml\"]\n"),
            ("game3d.toml", "scene = \"world.toml\"\nspace = \"3d\"\n"),
            // A scene and a stray file are not project files; one with a mistake is.
            ("one.toml", "[hero]\nTransform = { x = 1 }\n"),
            ("budgets.toml", "[api]\nlimit = 3\n"),
            ("broken.toml", "scene = \"one.toml\"\nnonsense = 1\n"),
            ("notes.txt", "scene = \"one.toml\"\n"),
        ],
    );
    assert_eq!(
        listed(&both),
        (
            json!([
                {"file": "broken.toml", "space": "2d", "scenes": 1, "test_of": null},
                {"file": "game.toml", "space": "2d", "scenes": 2, "test_of": null},
                {"file": "game3d.toml", "space": "3d", "scenes": 1, "test_of": null}
            ]),
            true
        )
    );
    let only = folder("only3d", &[("game3d.toml", "scene = \"world.toml\"\nspace = \"3d\"\n")]);
    assert_eq!(
        listed(&only),
        (json!([{"file": "game3d.toml", "space": "3d", "scenes": 1, "test_of": null}]), true)
    );
    let none = folder("none", &[("one.toml", "[hero]\n")]);
    assert_eq!(listed(&none), (json!([]), true));
    for made in [both, only, none] {
        fs::remove_dir_all(made).unwrap();
    }
}

/// A repository whose game is a folder down, as a larger game's often is: the top has no project file.
#[test]
fn deep_finds_the_games_in_the_folders_under_and_guesses_each_folder_s_game() {
    let game = "scene = \"play.toml\"\nspace = \"3d\"\n";
    let replayed = format!("{game}replay = {{ steps = 3, checksum = \"00\" }}\n");
    let repo = folder("deep", &[("README.md", "a game"), ("notes.toml", "[a]\nb = 1\n")]);
    let write = |file: &str, text: &str| {
        let file = repo.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    };
    // The game's folder: the game and its older slice both have a run; a bench and a sweep have none.
    write("expedition/expedition.toml", &replayed);
    write("expedition/game.toml", &replayed);
    write("expedition/bench1080.toml", game);
    write("expedition/sweep.toml", game);
    write("expedition/scenes/play.toml", "[hero]\nTransform = { x = 1 }\n");
    write("expedition/tests/walk.toml", &format!("{replayed}test_of = \"expedition.toml\"\n"));
    // A game with no run yet is its folder's game all the same; game.toml before another.
    // A game with a mistake elsewhere still has its run, and is its folder's game before one without.
    write("odd/a.toml", game);
    write("odd/z.toml", &format!("{replayed}nonsense = 1\n"));
    write("lab/a.toml", game);
    write("lab/game.toml", "scene = \"lab.toml\"\n");
    // Never looked in: what tools make, hidden folders, and folders too far down.
    for made in ["target", "node_modules", "build", "downloads", "bin", ".cache", ".git"] {
        write(&format!("{made}/game.toml"), &replayed);
    }
    write("a/b/c/d/game.toml", &replayed);
    write("a/b/c/game.toml", game);

    assert_eq!(listed(&repo), (json!([]), true), "the top alone has none, as before");
    let row = |file: &str, folder: &str, space: &str, test_of: Value, main: bool| {
        let replay = [
            "expedition/expedition.toml",
            "expedition/game.toml",
            "expedition/tests/walk.toml",
            "odd/z.toml",
        ]
        .contains(&file);
        json!({"file": file, "folder": folder, "space": space, "scenes": 1, "test_of": test_of,
            "replay": replay, "main": main})
    };
    let three = json!([
        row("a/b/c/game.toml", "a/b/c", "3d", Value::Null, true),
        row("expedition/bench1080.toml", "expedition", "3d", Value::Null, false),
        row("expedition/expedition.toml", "expedition", "3d", Value::Null, true),
        row("expedition/game.toml", "expedition", "3d", Value::Null, false),
        row("expedition/sweep.toml", "expedition", "3d", Value::Null, false),
        row("expedition/tests/walk.toml", "expedition/tests", "3d", json!("expedition.toml"), false),
        row("lab/a.toml", "lab", "3d", Value::Null, false),
        row("lab/game.toml", "lab", "2d", Value::Null, true),
        row("odd/a.toml", "odd", "3d", Value::Null, false),
        row("odd/z.toml", "odd", "3d", Value::Null, true),
    ]);
    assert_eq!(asked(&repo, &["--deep"]), (three.clone(), true));
    // The number may come before the folder or after it, and is how far down.
    let output = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["projects", "--deep", "3", repo.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&output.stdout).unwrap(), three);
    let one = asked(&repo, &["--deep", "1"]).0;
    let files: Vec<&str> = one.as_array().unwrap().iter().map(|row| row["file"].as_str().unwrap()).collect();
    assert_eq!(
        files,
        [
            "expedition/bench1080.toml",
            "expedition/expedition.toml",
            "expedition/game.toml",
            "expedition/sweep.toml",
            "lab/a.toml",
            "lab/game.toml",
            "odd/a.toml",
            "odd/z.toml"
        ]
    );
    assert_eq!(asked(&repo, &["--deep", "4"]).0.as_array().unwrap().len(), 11);
    assert_eq!(asked(&repo, &["--deep", "0"]), (json!([]), true));
    // In words, for a person.
    let said = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["projects", repo.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&said.stdout).contains("`--deep` looks in the folders under it too"));
    let said = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["projects", repo.to_str().unwrap(), "--deep"])
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&said.stdout).into_owned();
    assert!(said.contains("expedition/expedition.toml: 3d, 1 scene: the folder's game\n"), "{said}");
    assert!(said.contains("expedition/tests/walk.toml: 3d, 1 scene: a test of expedition.toml\n"), "{said}");
    fs::remove_dir_all(repo).unwrap();
}
