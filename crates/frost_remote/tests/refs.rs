//! `project.refs`: every place in a game that names one of its files.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
}

#[test]
fn every_place_that_names_a_file_is_listed_and_a_made_name_is_said_to_be_one() {
    let folder =
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("frost_refs_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("levels")).unwrap();
    let files = [
        ("game.toml", "scene = \"levels/one.toml\"\nscenes = [\"levels/two.toml\"]\nscripts = [\"go.luau\"]\nlibraries = [\"kit.luau\"]\nreplay = { steps = 3, checksum = \"0000000000000000\" }\n"),
        ("walk.toml", "test_of = \"game.toml\"\nscene = \"levels/two.toml\"\nscripts = [\"go.luau\"]\nlibraries = [\"kit.luau\"]\nreplay = { steps = 3, checksum = \"0000000000000000\" }\n"),
        ("levels/one.toml", "[hero]\nTransform = { x = 1 }\n"),
        ("levels/two.toml", "[door]\nTransform = { x = 2 }\n"),
        ("kit.luau", "return { next = \"levels/two.toml\" }\n"),
        (
            "go.luau",
            "local kit = library(\"kit.luau\")\nfunction step(dt)\n    if false then scene.load(\"levels/two.toml\") end\n    if false then scene.load(kit.next) end\nend\n",
        ),
    ];
    for (name, text) in files {
        fs::write(folder.join(name), text).unwrap();
    }
    let mut server =
        Server::new(Session::load(&folder.join("game.toml")).unwrap(), Dialect::Protocol, Trust::Read);
    let refs = |server: &mut Server, file: &str| -> Vec<(String, u64, bool)> {
        let answer = ask(server, "project.refs", json!({"file": file}));
        let refs = answer["result"]["refs"].as_array().unwrap_or_else(|| panic!("{answer}")).clone();
        refs.iter()
            .map(|one| {
                (
                    one["path"].as_str().unwrap().to_owned(),
                    one["line"].as_u64().unwrap(),
                    one["followed"] == true,
                )
            })
            .collect()
    };
    let two = refs(&mut server, "levels/two.toml");
    assert_eq!(
        two,
        [
            ("game.toml".to_owned(), 2, true),
            ("walk.toml".to_owned(), 2, true),
            ("go.luau".to_owned(), 3, true),
            // `kit.next` is made as the script runs: said, never guessed.
            ("go.luau".to_owned(), 4, false),
            // The library writes the name as a plain string, which is a place too.
            ("kit.luau".to_owned(), 1, true),
        ]
    );
    let kit = refs(&mut server, "kit.luau");
    assert_eq!(
        kit[..3],
        [
            ("game.toml".to_owned(), 4, true),
            ("walk.toml".to_owned(), 4, true),
            ("go.luau".to_owned(), 1, true)
        ]
    );
    assert_eq!(
        refs(&mut server, "game.toml")[0],
        ("walk.toml".to_owned(), 1, true),
        "a saved test names its game"
    );
    let answer = ask(&mut server, "project.refs", json!({"file": "levels/two.toml"}));
    assert_eq!(answer["result"]["refs"][0]["text"], "scenes = [\"levels/two.toml\"]");
    assert_eq!(answer["result"]["refs"][0]["column"], 12);
    for bad in ["../x.toml", ".frost/accepted/game/manifest.json", "nope.toml", ""] {
        let refused = ask(&mut server, "project.refs", json!({"file": bad}));
        assert_eq!(refused["error"]["data"]["code"], "E0413", "{bad}: {refused}");
    }
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn any_file_is_removed_only_when_nothing_but_the_lists_name_it() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_refs_remove_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = "# the game\nscene = \"one.toml\"\nscenes = [\"two.toml\"]\nscripts = [\"go.luau\"]\ndata = [\"old_data.toml\", \"keep_data.toml\"] # both\n";
    let files = [
        ("game.toml", game),
        ("one.toml", "[hero]\nTransform = { x = 1 }\n"),
        ("two.toml", "[door]\nTransform = { x = 2 }\n"),
        ("old_data.toml", "a = 1\n"),
        ("keep_data.toml", "a = 2\n"),
        ("go.luau", "local keep = data(\"keep_data.toml\")\nfunction step(dt)\n    if false then sound.play(keep.name) end\nend\n"),
    ];
    for (name, text) in files {
        fs::write(folder.join(name), text).unwrap();
    }
    let mut server =
        Server::new(Session::load(&folder.join("game.toml")).unwrap(), Dialect::Protocol, Trust::Trusted);
    let remove = |server: &mut Server, file: &str| ask(server, "project.remove", json!({"file": file}));
    for (named, why) in [
        ("keep_data.toml", "go.luau:1"),
        ("one.toml", "game.toml:2"),
        ("game.toml", "the game's project file"),
    ] {
        let refused = remove(&mut server, named);
        assert_eq!(refused["error"]["data"]["code"], "E0446", "{named}: {refused}");
        assert!(refused["error"]["message"].as_str().unwrap().contains(why), "{named}: {refused}");
        assert!(folder.join(named).exists(), "{named} is still there");
    }
    assert_eq!(fs::read_to_string(folder.join("game.toml")).unwrap(), game, "nothing changed");
    let removed = remove(&mut server, "old_data.toml");
    assert_eq!(removed["result"]["unlisted"], json!(["data"]), "{removed}");
    assert_eq!(removed["result"]["wrote"][0]["path"], "game.toml", "{removed}");
    assert!(!folder.join("old_data.toml").exists());
    let now = fs::read_to_string(folder.join("game.toml")).unwrap();
    assert_eq!(now, game.replace("\"old_data.toml\", ", ""), "every other line and comment kept");
    // A scene only the project's `scenes` names: its whole line goes, as `add` wrote it.
    let removed = remove(&mut server, "two.toml");
    assert_eq!(removed["result"]["unlisted"], json!(["scenes"]), "{removed}");
    let now = fs::read_to_string(folder.join("game.toml")).unwrap();
    assert!(!now.contains("scenes") && now.starts_with("# the game\nscene = \"one.toml\"\nscripts"), "{now}");
    // A sound made as the script runs could not be a picture, but could be this sound.
    fs::write(folder.join("boom.wav"), b"RIFF").unwrap();
    let refused = remove(&mut server, "boom.wav");
    assert!(
        refused["error"]["message"].as_str().unwrap().contains("go.luau:3 (a name made as the script runs)"),
        "{refused}"
    );
    fs::remove_dir_all(&folder).unwrap();
}

/// A copy of a fixture's folder in a place of the test's own.
fn copy(fixture: &str, test: &str) -> PathBuf {
    fn all(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().flatten() {
            match entry.path().is_dir() {
                true => all(&entry.path(), &to.join(entry.file_name())),
                false => drop(fs::copy(entry.path(), to.join(entry.file_name())).unwrap()),
            }
        }
    }
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = fs::remove_dir_all(&folder);
    all(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(fixture), &folder);
    folder
}

/// Every file of the folder outside `.frost`, with its bytes.
fn held(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn all(folder: &Path, into: &mut Vec<(PathBuf, Vec<u8>)>) {
        for entry in fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() && entry.file_name() != ".frost" {
                all(&path, into);
            } else if path.is_file() {
                into.push((path.clone(), fs::read(&path).unwrap()));
            }
        }
    }
    let mut into = Vec::new();
    all(folder, &mut into);
    into.sort();
    into
}

fn trusted(folder: &Path) -> Server {
    Server::new(Session::load(&folder.join("game.toml")).unwrap(), Dialect::Protocol, Trust::Trusted)
}

/// Ballast loads its rooms by `scene.load(ROOMS[i])`, a name made as the script runs, so
/// every scene file beside it may be named there.
#[test]
fn a_file_that_only_may_be_named_is_removed_when_that_is_said_and_comes_back_by_undo() {
    let folder = copy("ballast", "refs_maybe");
    let before = held(&folder);
    let mut server = trusted(&folder);
    // Each place says why it is not followed, in a word.
    let refs = ask(&mut server, "project.refs", json!({"file": "template.toml"}));
    let refs = refs["result"]["refs"].as_array().unwrap().clone();
    assert_eq!(refs.len(), 5, "{refs:?}");
    for one in &refs {
        assert_eq!(
            (&one["path"], &one["followed"], &one["why"]),
            (&json!("main.luau"), &json!(false), &json!("made"))
        );
    }
    let named = ask(&mut server, "project.refs", json!({"file": "room2.toml"}));
    assert_eq!(named["result"]["refs"][0]["why"], Value::Null, "{named}");
    // Refused as ever, and the refusal says the way through.
    let refused = ask(&mut server, "project.remove", json!({"file": "template.toml"}));
    let said = refused["error"]["message"].as_str().unwrap_or_else(|| panic!("{refused}"));
    assert_eq!(refused["error"]["data"]["code"], "E0446");
    assert!(
        said.contains("main.luau:513 (a name made as the script runs)") && said.contains("maybe: true"),
        "{said}"
    );
    assert_eq!(held(&folder), before, "nothing changed");
    // A place that names it for certain still refuses, whatever is said.
    let refused = ask(&mut server, "project.remove", json!({"file": "room2.toml", "maybe": true}));
    let said = refused["error"]["message"].as_str().unwrap_or_else(|| panic!("{refused}"));
    assert!(refused["error"]["data"]["code"] == "E0446" && said.contains("main.luau:14"), "{said}");
    assert_eq!(held(&folder), before, "nothing changed");
    // Said: it goes, and the answer lists the places that may name it.
    let removed = ask(&mut server, "project.remove", json!({"file": "template.toml", "maybe": true}));
    let result = &removed["result"];
    assert_eq!((&result["file"], &result["change"]), (&json!("template.toml"), &json!(1)), "{removed}");
    let lines: Vec<u64> =
        result["maybe"].as_array().unwrap().iter().map(|one| one["line"].as_u64().unwrap()).collect();
    let listed: Vec<u64> = refs.iter().map(|one| one["line"].as_u64().unwrap()).collect();
    assert_eq!((lines.len(), &lines[..3], &lines), (5, &[513, 517, 542][..], &listed), "{removed}");
    assert_eq!(
        (&result["maybe"][0]["path"], &result["maybe"][0]["why"]),
        (&json!("main.luau"), &json!("made"))
    );
    assert!(!folder.join("template.toml").exists());
    let without: Vec<_> =
        before.iter().filter(|(path, _)| !path.ends_with("template.toml")).cloned().collect();
    assert_eq!(held(&folder), without, "only that file went");
    // One change: undone, every byte is back; made again, it is gone again.
    let undone = ask(&mut server, "project.undo", json!({}));
    assert_eq!(undone["result"]["change"], 1, "{undone}");
    assert_eq!(held(&folder), before);
    let again = ask(&mut server, "project.redo", json!({}));
    assert_eq!(again["result"]["change"], 1, "{again}");
    assert_eq!(held(&folder), without);
    fs::remove_dir_all(&folder).unwrap();
}

/// Breaker's project file names its recording under `[input]`: no list, a key.
#[test]
fn a_file_a_key_of_the_project_file_names_is_taken_out_of_it_when_that_is_said_in_one_change() {
    let folder = copy("breaker", "refs_unlist");
    let before = held(&folder);
    let game = fs::read_to_string(folder.join("game.toml")).unwrap();
    let mut server = trusted(&folder);
    let refused = ask(&mut server, "project.remove", json!({"file": "run.toml"}));
    let said = refused["error"]["message"].as_str().unwrap_or_else(|| panic!("{refused}"));
    assert!(said.contains("game.toml:100") && said.contains("unlist: true"), "{said}");
    assert_eq!(held(&folder), before, "nothing changed");
    // The scene the game starts in is not taken out: the game would not load.
    let refused =
        ask(&mut server, "project.remove", json!({"file": "level1.toml", "unlist": true, "maybe": true}));
    let said = refused["error"]["message"].as_str().unwrap_or_else(|| panic!("{refused}"));
    assert!(refused["error"]["data"]["code"] == "E0446" && said.contains("starts in"), "{said}");
    assert_eq!(held(&folder), before, "nothing changed");
    // Taken out of the project file, a script's made name may still be it: said apart.
    let refused = ask(&mut server, "project.remove", json!({"file": "run.toml", "unlist": true}));
    let said = refused["error"]["message"].as_str().unwrap_or_else(|| panic!("{refused}"));
    assert!(
        said.contains("main.luau:774") && !said.contains("game.toml:100") && said.contains("maybe: true"),
        "{said}"
    );
    assert_eq!(held(&folder), before, "nothing changed");
    // Said: the key's line goes and every other line and comment stays as written.
    let removed =
        ask(&mut server, "project.remove", json!({"file": "run.toml", "unlist": true, "maybe": true}));
    let result = &removed["result"];
    assert_eq!(
        (&result["unlisted"], &result["change"]),
        (&json!(["input.recording"]), &json!(1)),
        "{removed}"
    );
    assert_eq!(result["wrote"][0]["path"], "game.toml", "{removed}");
    assert!(!folder.join("run.toml").exists());
    let now = fs::read_to_string(folder.join("game.toml")).unwrap();
    assert_eq!(now, game.replace("recording = \"run.toml\"\n", ""));
    Session::load(&folder.join("game.toml")).expect("the game loads without it");
    // One undo puts both back, byte for byte.
    let undone = ask(&mut server, "project.undo", json!({}));
    assert_eq!(undone["result"]["wrote"], json!(["game.toml"]), "{undone}");
    assert_eq!(held(&folder), before);
    fs::remove_dir_all(&folder).unwrap();
}
