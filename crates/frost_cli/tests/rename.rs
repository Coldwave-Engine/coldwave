//! `project.rename` on the engine's own games: a fixture whose files are renamed over the
//! protocol plays as it did, is held by `frost test` and `frost check --shots`, and is the
//! fixture again, byte for byte, once each change is undone.

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use frost_platform::slashed;
use serde_json::{json, Value};

fn frost(args: &[&str]) -> String {
    let output =
        Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().expect("the frost binary runs");
    String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr)
}

/// A copy of the fixture `name`, to rename the files of.
fn copy(name: &str) -> PathBuf {
    copy_as(name, name)
}

/// A copy of the fixture `name` in a folder of the test's own, `tag`.
fn copy_as(name: &str, tag: &str) -> PathBuf {
    fn all(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().flatten() {
            match entry.path().is_dir() {
                true => all(&entry.path(), &to.join(entry.file_name())),
                false => drop(fs::copy(entry.path(), to.join(entry.file_name())).unwrap()),
            }
        }
    }
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rename-{tag}"));
    let _ = fs::remove_dir_all(&folder);
    all(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name), &folder);
    folder
}

/// Every file under `folder` with its bytes; a folder too, so one left behind is told.
fn held(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(folder: &Path, at: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(at).unwrap().flatten() {
            let (path, name) = (entry.path(), slashed(entry.path().strip_prefix(folder).unwrap()));
            if path.is_dir() {
                files.insert(name + "/", Vec::new());
                walk(folder, &path, files);
            } else {
                files.insert(name, fs::read(&path).unwrap());
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(folder, folder, &mut files);
    files
}

/// The game served on standard streams, asked one request at a time.
struct Served(Child, ChildStdin, BufReader<ChildStdout>);

impl Served {
    fn start(game: &Path) -> Self {
        Self::start_in(Path::new("."), game.to_str().unwrap())
    }

    /// The game served from `folder`, named as `game` is written: `frost serve game.toml`.
    fn start_in(folder: &Path, game: &str) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["serve", game])
            .current_dir(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("frost serve starts");
        let (stdin, stdout) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()));
        Served(child, stdin, stdout)
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        writeln!(self.1, "{}", json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}))
            .unwrap();
        let mut line = String::new();
        self.2.read_line(&mut line).unwrap();
        let reply: Value =
            serde_json::from_str(&line).unwrap_or_else(|error| panic!("{method}: {error}: {line}"));
        assert!(reply["error"].is_null(), "{method}: {reply}");
        reply["result"].clone()
    }

    fn rename(&mut self, from: &str, to: &str) {
        let done = self.ask("project.rename", json!({"from": from, "to": to}));
        assert_eq!((&done["reloaded"], &done["left"]), (&json!(true), &json!([])), "{from}: {done}");
    }

    /// Closes the game's standard input, which ends it, and waits for it.
    fn end(mut self) {
        drop(self.1);
        self.0.wait().unwrap();
    }
}

/// The run checksum the project's `replay` records.
fn recorded(folder: &Path) -> String {
    let text = fs::read_to_string(folder.join("game.toml")).unwrap();
    let at = text.find("checksum = \"").expect("the fixture records a run") + 12;
    text[at..at + 16].to_owned()
}

/// Whether `frost check --shots` found every picture the same; `None` with no adapter.
fn shots_the_same(folder: &Path) -> Option<bool> {
    let said = frost(&["check", "--shots", folder.join("game.toml").to_str().unwrap()]);
    let line = said.lines().find(|line| line.starts_with("checked ") && line.contains(" shot"))?;
    Some(line.contains(" 0 changed, 0 new, "))
}

#[test]
fn a_game_whose_scenes_are_renamed_holds_its_recorded_checksum_and_its_shots() {
    let folder = copy("scenes");
    let (before, checksum) = (held(&folder), recorded(&folder));
    let mut served = Served::start(&folder.join("game.toml"));
    // The scene the game starts in, and the one its script loads at step 30.
    served.rename("one.toml", "rooms/first.toml");
    served.rename("two.toml", "rooms/second.toml");
    assert!(fs::read_to_string(folder.join("show.luau"))
        .unwrap()
        .contains("scene.load(\"rooms/second.toml\")"));
    let said = frost(&["test", folder.to_str().unwrap()]);
    assert!(said.contains(&format!("ok: 90 steps to run checksum {checksum}")), "{said}");
    // With no graphics adapter the shots are skipped, and said so.
    let unseen = said.contains("2 shots skipped: this machine has no graphics adapter");
    assert!(!said.contains("shot") || said.contains("2 shots the same") || unseen, "{said}");
    served.ask("project.undo", json!({}));
    served.ask("project.undo", json!({}));
    served.end();
    assert_eq!(held(&folder), before, "undone, it is the fixture byte for byte");
}

#[test]
fn a_game_whose_picture_scene_and_script_are_renamed_draws_the_same_pictures() {
    let folder = copy("sprites");
    let (before, checksum) = (held(&folder), recorded(&folder));
    let mut served = Served::start(&folder.join("game.toml"));
    served.rename("walker.png", "art/hero.png");
    served.rename("scene.toml", "levels/first.toml");
    served.rename("walk.luau", "rules/go.luau");
    let check = frost(&["check", folder.join("game.toml").to_str().unwrap()]);
    assert!(check.contains("no problems"), "{check}");
    match shots_the_same(&folder) {
        Some(same) => assert!(same, "a shot changed"),
        None => eprintln!("SKIPPED: no graphics adapter, so no shot was taken"),
    }
    // The checksum is of the world, and the world holds the picture's name in each
    // sprite's `image` and the script's over its `state`: each rename writes what the run
    // comes to under the new name. Undone, the recorded checksum holds again.
    for _ in 0..3 {
        served.ask("project.undo", json!({}));
    }
    served.end();
    assert_eq!(held(&folder), before, "undone, it is the fixture byte for byte");
    let said = frost(&["test", folder.to_str().unwrap()]);
    assert!(said.contains(&format!("ok: 150 steps to run checksum {checksum}")), "{said}");
}

/// The `ok:` or `FAILED:` line `frost test` prints for the project file `file` of `folder`.
fn line_of(said: &str, file: &str) -> String {
    said.lines()
        .find(|line| line.contains(&format!("{file}: ")))
        .unwrap_or_else(|| panic!("{file}: {said}"))
        .to_owned()
}

#[test]
fn a_script_renamed_through_the_protocol_keeps_its_recorded_runs_and_undo_puts_back_every_byte() {
    // Ballast: its rules, main.luau, keep their `state`, and they take in kit.luau, which
    // the project lists as a library; glow.toml is a saved test that runs main.luau too.
    let folder = copy("ballast");
    let before = held(&folder);
    let said = frost(&["test", folder.to_str().unwrap()]);
    assert!(said.contains("all passed"), "{said}");
    let mut served = Served::start(&folder.join("game.toml"));
    // Keyframes kept with the state under its old name, before the rename.
    served.ask("game.seek", json!({"step": 700}));
    let done = served.ask("project.rename", json!({"from": "main.luau", "to": "rules/ballast.luau"}));
    assert_eq!((&done["reloaded"], &done["left"]), (&json!(true), &json!([])), "{done}");
    let runs =
        done["runs"].as_array().unwrap_or_else(|| panic!("the answer says the runs it carried: {done}"));
    let files: Vec<&str> = runs.iter().map(|run| run["file"].as_str().unwrap()).collect();
    assert_eq!(files, ["game.toml", "glow.toml"], "{done}");
    assert!(runs.iter().all(|run| run["written"] == json!(true) && run["was"] != run["now"]), "{done}");
    // A seek back after the rename puts back no world that keeps the state by the old name.
    served.ask("game.seek", json!({"step": 700}));
    served.ask("game.seek", json!({"step": 400}));
    let states = served.ask("script.state", json!({}))["states"].clone();
    let names: Vec<&String> = states.as_object().unwrap().keys().collect();
    assert_eq!(names, ["rules/ballast.luau"], "{states}");
    // The library the rules take in, renamed after them: no script keeps state under
    // its name, so no run moves for it.
    let done = served.ask("project.rename", json!({"from": "kit.luau", "to": "rules/kit.luau"}));
    assert_eq!((&done["reloaded"], &done["runs"]), (&json!(true), &json!([])), "{done}");
    assert!(fs::read_to_string(folder.join("rules/ballast.luau"))
        .unwrap()
        .contains("library(\"rules/kit.luau\")"));
    let said = frost(&["test", folder.to_str().unwrap()]);
    assert!(said.contains("all passed"), "renamed through the protocol, the game holds its runs: {said}");
    for file in ["game.toml", "glow.toml"] {
        assert!(line_of(&said, file).contains(": ok: "), "{said}");
    }
    served.ask("project.undo", json!({}));
    served.ask("project.undo", json!({}));
    served.end();
    assert_eq!(held(&folder), before, "undone, it is the fixture byte for byte");
}

#[test]
fn a_rename_carries_the_game_as_accepted_so_a_later_change_is_told_by_its_own_value() {
    let folder = copy_as("blank", "blank-accepted");
    let said = frost(&["test", "--write", folder.to_str().unwrap()]);
    assert!(said.contains("kept as accepted"), "{said}");
    let accepted = held(&folder);
    let mut served = Served::start(&folder.join("game.toml"));
    served.rename("main.luau", "rules.luau");
    let manifest = fs::read_to_string(folder.join(".frost/accepted/game/manifest.json")).unwrap();
    assert!(manifest.contains("\"rules.luau\"") && !manifest.contains("\"main.luau\""), "{manifest}");
    served.end();
    let said = frost(&["test", folder.to_str().unwrap()]);
    assert!(said.contains("all passed"), "{said}");
    // A change of what the game does, made after the rename, is told as itself.
    let rules = fs::read_to_string(folder.join("rules.luau")).unwrap();
    fs::write(folder.join("rules.luau"), rules.replace("state.steps += 1", "state.steps += 2")).unwrap();
    let said = frost(&["test", folder.to_str().unwrap()]);
    let line = line_of(&said, "game.toml");
    assert!(line.contains("FAILED: at step 1 `state.steps` of rules.luau is 2 and was 1"), "{said}");
    assert!(!line.contains("renamed"), "{said}");
    assert_ne!(held(&folder), accepted);
}

#[test]
fn a_script_renamed_by_hand_fails_its_test_naming_both_files_and_the_two_ways_on() {
    let folder = copy_as("blank", "blank-by-hand");
    let said = frost(&["test", "--write", folder.to_str().unwrap()]);
    assert!(said.contains("all passed"), "{said}");
    fs::rename(folder.join("main.luau"), folder.join("rules.luau")).unwrap();
    let game = fs::read_to_string(folder.join("game.toml")).unwrap();
    fs::write(
        folder.join("game.toml"),
        game.replace("scripts = [\"main.luau\"]", "scripts = [\"rules.luau\"]"),
    )
    .unwrap();
    let said = frost(&["test", folder.to_str().unwrap()]);
    let line = line_of(&said, "game.toml");
    assert!(line.contains("FAILED: at step ") && line.contains(" the `state` of main.luau is kept by rules.luau now: the script was renamed from main.luau: run `frost test --write` or rename it through project.rename"), "{said}");
    let json = frost(&["test", "--json", folder.to_str().unwrap()]);
    let answer: Value = serde_json::from_str(json.lines().next().unwrap()).unwrap();
    let differs = &answer["runs"][0]["differs"];
    assert_eq!(
        (&differs["part"], &differs["was"], &differs["now"]),
        (&json!("state:main.luau"), &json!("main.luau"), &json!("rules.luau")),
        "{answer}"
    );
}

#[test]
fn a_game_served_by_its_bare_file_name_renames_and_takes_back_its_files() {
    let folder = copy_as("sprites", "bare");
    let before = held(&folder);
    // `frost serve game.toml` from the game's folder: the project file has no folder.
    let mut served = Served::start_in(&folder, "game.toml");
    let refs = served.ask("project.refs", json!({"file": "walker.png"}));
    assert!(!refs["refs"].as_array().unwrap().is_empty(), "{refs}");
    served.rename("walker.png", "art/hero.png");
    assert!(folder.join("art/hero.png").is_file() && !folder.join("walker.png").exists());
    let added = served.ask("project.add", json!({"kind": "script", "name": "extra.luau"}));
    assert!(folder.join("extra.luau").is_file(), "{added}");
    served.ask("project.remove", json!({"file": "extra.luau"}));
    assert!(!folder.join("extra.luau").exists());
    served.ask("project.undo", json!({}));
    // The script added is taken back before the rename, which wrote the project file too.
    served.ask("project.remove", json!({"kind": "script", "name": "extra.luau"}));
    served.ask("project.undo", json!({}));
    served.ask("project.redo", json!({}));
    served.ask("project.undo", json!({}));
    served.end();
    assert_eq!(held(&folder), before, "undone, it is the fixture byte for byte");
}

#[test]
fn a_picture_renamed_through_the_protocol_keeps_its_recorded_runs() {
    let folder = copy_as("sprites", "picture-runs");
    let (before, checksum) = (held(&folder), recorded(&folder));
    let mut served = Served::start(&folder.join("game.toml"));
    // Each sprite's `image` holds the picture's name, which the checksum covers: the run
    // is summed again with the new name and written in the same change.
    let done = served.ask("project.rename", json!({"from": "walker.png", "to": "art/hero.png"}));
    assert_eq!((&done["reloaded"], &done["left"]), (&json!(true), &json!([])), "{done}");
    let runs = done["runs"].as_array().unwrap();
    let files: Vec<&str> = runs.iter().map(|run| run["file"].as_str().unwrap()).collect();
    assert_eq!(files, ["game.toml"], "{done}");
    assert!(runs[0]["written"] == json!(true) && runs[0]["was"] == json!(checksum), "{done}");
    assert_ne!(recorded(&folder), checksum, "the run is what it comes to under the new name");
    let said = frost(&["test", folder.to_str().unwrap()]);
    assert!(said.contains("all passed"), "renamed through the protocol, the picture holds the run: {said}");
    served.ask("project.undo", json!({}));
    served.end();
    assert_eq!(held(&folder), before, "undone, it is the fixture byte for byte");
}
