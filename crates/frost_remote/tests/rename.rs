//! `project.rename`: a file of the game moved, every name of it written again, as one
//! change that `project.undo` and `project.redo` take back and make again.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
}

/// Every file under `folder` with its bytes, by its path from there.
fn held(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(folder: &Path, at: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(at).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                // A folder is told too: an empty one left behind is a difference.
                files.insert(format!("{}/", path.strip_prefix(folder).unwrap().display()), Vec::new());
                walk(folder, &path, files);
            } else {
                files.insert(
                    path.strip_prefix(folder).unwrap().display().to_string(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(folder, folder, &mut files);
    files
}

const GAME: &str = "# The game.\nscene = \"levels/one.toml\"   # where it starts\nscenes = [\n    \"levels/two.toml\", # the second\n]\nscripts = [\"go.luau\"]\nlibraries = [\"kit.luau\"]\ndata = [\"waves.toml\"]\nimages = [\"./art/hero.png\", \"art/coin.png\"] # only scripts name these\nreplay = { steps = 3, checksum = \"0000000000000000\" }\n";
const WALK: &str = "test_of = \"game.toml\"\nscene = \"levels/two.toml\"\nscripts = [\"go.luau\"]\nlibraries = [\"kit.luau\"]\ndata = [\"waves.toml\"]\nimages = [\"art/hero.png\", \"art/coin.png\"]\nreplay = { steps = 3, checksum = \"0000000000000000\" }\n";
const ONE: &str = "# The first room.\n[hero]\nTransform = { x = 1 }\nSprite = { image = './art/hero.png' }   # the hero\n\n[coin]\nTransform = { x = 9 }\nSprite = { image = \"art/coin.png\" }\n";
const TWO: &str = "[door]\nTransform = { x = 2 }\n";
const WAVES: &str = "# What comes, and how it looks.\nfirst = { picture = \"art/hero.png\", count = 3 }\n";
const KIT: &str = "return { next = \"levels/two.toml\" }\n";
const GO: &str = "local kit = library(\"kit.luau\") -- shared\nlocal waves = data('waves.toml')\nfunction step(dt)\n    if false then scene.load(\"levels/two.toml\") end\n    if false then spawn({ Sprite = { image = \"art/hero.png\" } }) end\nend\n";

/// A small game in a folder of its own: two scenes, a script, a library, a file of
/// values, two pictures (one with a source note) and a saved test.
fn game(name: &str) -> PathBuf {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_rename_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("levels")).unwrap();
    fs::create_dir_all(folder.join("art")).unwrap();
    let png = fs::read(common::fixtures().join("../sprites/walker.png")).unwrap();
    for (file, text) in [
        ("game.toml", GAME),
        ("walk.toml", WALK),
        ("levels/one.toml", ONE),
        ("levels/two.toml", TWO),
        ("waves.toml", WAVES),
        ("kit.luau", KIT),
        ("go.luau", GO),
        ("art/hero.png.from.toml", "by = \"a person\"\nlicence = \"CC0\"\n"),
    ] {
        fs::write(folder.join(file), text).unwrap();
    }
    fs::write(folder.join("art/hero.png"), &png).unwrap();
    fs::write(folder.join("art/coin.png"), &png).unwrap();
    folder
}

fn served(folder: &Path) -> Server {
    Server::new(Session::load(&folder.join("game.toml")).unwrap(), Dialect::Protocol, Trust::Trusted)
}

fn text(folder: &Path, file: &str) -> String {
    fs::read_to_string(folder.join(file)).unwrap_or_else(|error| panic!("{file}: {error}"))
}

/// The refusal's code and sentence.
fn refused(reply: &Value) -> (String, String) {
    let error = &reply["error"];
    assert!(error.is_object(), "it was not refused: {reply}");
    (error["data"]["code"].as_str().unwrap().to_owned(), error["message"].as_str().unwrap().to_owned())
}

#[test]
fn a_picture_is_renamed_everywhere_in_each_place_s_own_spelling_and_undone_byte_for_byte() {
    let folder = game("picture");
    let mut server = served(&folder);
    let before = held(&folder);
    let params = json!({"from": "art/hero.png", "to": "art/cast/knight.png"});
    // A dry run answers what would be done, and nothing is.
    let mut dry = params.clone();
    dry["dry"] = json!(true);
    let would = ask(&mut server, "project.rename", dry)["result"].clone();
    assert_eq!(
        (&would["dry"], &would["change"], &would["reloaded"]),
        (&json!(true), &Value::Null, &json!(false))
    );
    assert_eq!(held(&folder), before, "a dry run changes nothing");
    let done = ask(&mut server, "project.rename", params)["result"].clone();
    assert_eq!(done["rewrote"], would["rewrote"], "a dry run answers the same list");
    assert_eq!(done["moved"], would["moved"]);
    assert_eq!((&done["from"], &done["to"]), (&json!("art/hero.png"), &json!("art/cast/knight.png")));
    assert_eq!(
        (&done["change"], &done["reloaded"], &done["problem"]),
        (&json!(1), &json!(true), &Value::Null)
    );
    assert_eq!(done["left"], json!([]));
    assert_eq!(
        done["moved"],
        json!([
            {"from": "art/hero.png", "to": "art/cast/knight.png"},
            {"from": "art/hero.png.from.toml", "to": "art/cast/knight.png.from.toml"},
        ]),
        "its source note goes with it"
    );
    let rewrote: Vec<(String, u64, String, String)> = done["rewrote"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            let text = |key: &str| one[key].as_str().unwrap().to_owned();
            (text("file"), one["line"].as_u64().unwrap(), text("was"), text("now"))
        })
        .collect();
    let said =
        |file: &str, line, was: &str, now: &str| (file.to_owned(), line, was.to_owned(), now.to_owned());
    assert_eq!(
        rewrote,
        [
            said("game.toml", 9, "./art/hero.png", "./art/cast/knight.png"),
            said("go.luau", 5, "art/hero.png", "art/cast/knight.png"),
            said("levels/one.toml", 4, "./art/hero.png", "./art/cast/knight.png"),
            said("walk.toml", 6, "art/hero.png", "art/cast/knight.png"),
            said("waves.toml", 2, "art/hero.png", "art/cast/knight.png"),
        ]
    );
    // Only the name's own text changed: every comment, quote and blank line is as written.
    assert_eq!(text(&folder, "game.toml"), GAME.replace("./art/hero.png", "./art/cast/knight.png"));
    assert_eq!(text(&folder, "levels/one.toml"), ONE.replace("'./art/hero.png'", "'./art/cast/knight.png'"));
    assert_eq!(text(&folder, "walk.toml"), WALK.replace("art/hero.png", "art/cast/knight.png"));
    assert_eq!(text(&folder, "waves.toml"), WAVES.replace("art/hero.png", "art/cast/knight.png"));
    assert_eq!(text(&folder, "go.luau"), GO.replace("art/hero.png", "art/cast/knight.png"));
    assert!(!folder.join("art/hero.png").exists() && folder.join("art/cast/knight.png").exists());
    let after = held(&folder);
    // The names are where the picture is now, and nowhere is the old one.
    let refs =
        ask(&mut server, "project.refs", json!({"file": "art/cast/knight.png"}))["result"]["refs"].clone();
    let places: Vec<(&str, u64)> = refs
        .as_array()
        .unwrap()
        .iter()
        .map(|one| (one["path"].as_str().unwrap(), one["line"].as_u64().unwrap()))
        .collect();
    assert_eq!(
        places,
        [("game.toml", 9), ("walk.toml", 6), ("levels/one.toml", 4), ("waves.toml", 2), ("go.luau", 5)]
    );
    assert_eq!(refused(&ask(&mut server, "project.refs", json!({"file": "art/hero.png"}))).0, "E0413");
    for (file, held) in &after {
        let old = String::from_utf8_lossy(held).contains("art/hero.png");
        assert!(!old, "{file} still names art/hero.png");
    }
    // The game was loaded again from the files as they are.
    let coin = ask(&mut server, "world.get", json!({"entity": "hero"}));
    assert_eq!(coin["result"]["components"]["Sprite"]["image"], "./art/cast/knight.png", "{coin}");
    // Undone: every file as it was, the folder it made gone.
    let undone = ask(&mut server, "project.undo", json!({}))["result"].clone();
    assert_eq!((&undone["change"], &undone["reloaded"]), (&json!(1), &json!(true)), "{undone}");
    assert_eq!(undone["moved"][0], json!({"from": "art/cast/knight.png", "to": "art/hero.png"}));
    assert_eq!(held(&folder), before, "an undo puts every file back byte for byte");
    // Made again: every file as the rename left it.
    let redone = ask(&mut server, "project.redo", json!({"change": 1}))["result"].clone();
    assert_eq!((&redone["change"], &redone["reloaded"]), (&json!(1), &json!(true)), "{redone}");
    assert_eq!(held(&folder), after, "a redo makes the same change");
    assert_eq!(refused(&ask(&mut server, "project.redo", json!({}))).0, "E0470", "nothing is undone now");
    ask(&mut server, "project.undo", json!({}));
    assert_eq!(held(&folder), before);
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_scene_a_script_a_library_and_a_file_of_values_are_renamed_where_scripts_and_tests_name_them() {
    let folder = game("texts");
    let mut server = served(&folder);
    let before = held(&folder);
    let rename = |server: &mut Server, from: &str, to: &str| {
        let reply = ask(server, "project.rename", json!({"from": from, "to": to}));
        assert_eq!(reply["result"]["reloaded"], true, "{from}: {reply}");
        reply["result"].clone()
    };
    let scene = rename(&mut server, "levels/two.toml", "levels/cellar.toml");
    let files: Vec<&str> =
        scene["rewrote"].as_array().unwrap().iter().map(|one| one["file"].as_str().unwrap()).collect();
    // The project's list, the script's scene.load, the library's plain string, the test's scene.
    assert_eq!(files, ["game.toml", "go.luau", "kit.luau", "walk.toml"]);
    assert_eq!(text(&folder, "game.toml"), GAME.replace("levels/two.toml", "levels/cellar.toml"));
    rename(&mut server, "kit.luau", "lib/kit.luau");
    rename(&mut server, "waves.toml", "waves_1.toml");
    rename(&mut server, "go.luau", "rules/go.luau");
    // The saved test is a file of the game as well: the game's own names it by `test_of` only.
    rename(&mut server, "walk.toml", "jump.toml");
    assert_eq!(
        text(&folder, "rules/go.luau"),
        GO.replace("kit.luau", "lib/kit.luau")
            .replace("waves.toml", "waves_1.toml")
            .replace("levels/two.toml", "levels/cellar.toml")
    );
    assert_eq!(
        text(&folder, "jump.toml"),
        WALK.replace("levels/two.toml", "levels/cellar.toml")
            .replace("go.luau", "rules/go.luau")
            .replace("kit.luau", "lib/kit.luau")
            .replace("waves.toml", "waves_1.toml")
    );
    // The game still loads, from its files alone, and plays.
    let mut fresh = served(&folder);
    assert_eq!(ask(&mut fresh, "game.step", json!({"steps": 3}))["result"]["step"], 3);
    // Each change is undone in turn, the latest first, back to the game as it was.
    let refused_out_of_turn = refused(&ask(&mut server, "project.undo", json!({"change": 2})));
    assert_eq!(refused_out_of_turn.0, "E0470");
    assert!(refused_out_of_turn.1.contains("change 5 is"), "{}", refused_out_of_turn.1);
    for change in (1..=5).rev() {
        assert_eq!(ask(&mut server, "project.undo", json!({}))["result"]["change"], change);
    }
    assert_eq!(held(&folder), before);
    assert_eq!(refused(&ask(&mut server, "project.undo", json!({}))).0, "E0470", "nothing is left to undo");
    // Two made again, then another change: the three still undone can be made again no more.
    ask(&mut server, "project.redo", json!({}));
    ask(&mut server, "project.redo", json!({}));
    assert_eq!(rename(&mut server, "art/coin.png", "art/gem.png")["change"], 6);
    assert_eq!(refused(&ask(&mut server, "project.redo", json!({}))).0, "E0470");
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_rename_is_refused_in_words_with_nothing_changed() {
    let folder = game("refused");
    fs::create_dir_all(folder.join("tests")).unwrap();
    let mut server = served(&folder);
    let before = held(&folder);
    for (from, to, code, says) in [
        ("art/hero.png", "art/coin.png", "E0463", "is there already"),
        ("art/hero.png", "art/hero.png", "E0463", "is the name the file has"),
        ("art/hero.png", "kit.luau/hero.png", "E0463", "\"kit.luau\" is a file"),
        ("art/none.png", "art/some.png", "E0464", "there is no file \"art/none.png\""),
        ("art", "pictures", "E0464", "is a folder"),
        ("../x.png", "art/x.png", "E0465", "leaves the project's folder"),
        ("art/hero.png", "../hero.png", "E0465", "leaves the project's folder"),
        ("art/hero.png", "/tmp/hero.png", "E0465", "is not a path from the project file's folder"),
        ("art/hero.png", "art/./hero2.png", "E0465", "is not a plain path"),
        ("art/hero.png", "art/my hero.png", "E0465", "letters, digits"),
        ("art/hero.png", ".frost/hero.png", "E0465", "the engine's own"),
        ("art/hero.png", "", "E0465", "is empty"),
        ("art/hero.png", "art/hero.wav", "E0466", "ends in `.png`"),
        ("go.luau", "go.toml", "E0466", "ends in `.luau`"),
        ("waves.toml", "waves.atlas.toml", "E0466", "`.atlas.toml`"),
        ("game.toml", "main.toml", "E0468", "is the game's project file"),
        ("walk.toml", "tests/walk.toml", "E0468", "stays beside the game"),
    ] {
        let reply = ask(&mut server, "project.rename", json!({"from": from, "to": to}));
        let (was, said) = refused(&reply);
        assert_eq!(was, code, "{from} to {to}: {said}");
        assert!(said.contains(says), "{from} to {to}: {said}");
    }
    assert_eq!(held(&folder), before, "a refusal changes nothing");
    assert_eq!(refused(&ask(&mut server, "project.undo", json!({}))).0, "E0470", "and is no change to undo");
    // A game with no files has none to rename.
    let files = [("game.toml", "scene = \"one.toml\"\n"), ("one.toml", "[hero]\nTransform = { x = 1 }\n")];
    let memory =
        Session::from_files(Path::new("game.toml"), files.map(|(name, text)| (name.to_owned(), text)))
            .unwrap();
    let mut page = Server::new(memory, Dialect::Protocol, Trust::Trusted);
    let (code, said) =
        refused(&ask(&mut page, "project.rename", json!({"from": "one.toml", "to": "two.toml"})));
    assert_eq!(code, "E0469", "{said}");
    // Reading is not enough to rename.
    let mut reader =
        Server::new(Session::load(&folder.join("game.toml")).unwrap(), Dialect::Protocol, Trust::Read);
    let reply =
        ask(&mut reader, "project.rename", json!({"from": "art/coin.png", "to": "art/gem.png", "dry": true}));
    assert_eq!(refused(&reply).0, "E0417", "{reply}");
    assert_eq!(held(&folder), before);
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_name_that_cannot_be_written_over_refuses_the_rename_unless_forced_and_is_then_left() {
    let folder = game("left");
    // A name made as the script runs, one written with an escape, an atlas's pattern and
    // sheet, and a model that names its picture.
    let go = "local dir = \"levels/\"\nfunction step(dt)\n    if false then scene.load(dir .. \"two.toml\") end\n    if false then scene.load(\"levels\\47two.toml\") end\n    if false then sound.play(dir) end\nend\n";
    fs::write(folder.join("go.luau"), go).unwrap();
    fs::write(folder.join("kit.luau"), "return {}\n").unwrap();
    fs::write(folder.join("art/all.atlas.toml"), "pictures = [\"co*.png\"]\n").unwrap();
    fs::write(folder.join("art/sheet.atlas.toml"), "# cut\nsheet = \"hero.png\"\ngrid = [8, 8]\n").unwrap();
    fs::write(folder.join("art/ship.gltf"), "{\n  \"images\": [\n    {\"uri\": \"coin.png\"}\n  ]\n}\n")
        .unwrap();
    let mut server = served(&folder);
    let before = held(&folder);
    let scene = json!({"from": "levels/two.toml", "to": "levels/cellar.toml"});
    let (code, said) = refused(&ask(&mut server, "project.rename", scene.clone()));
    assert_eq!(code, "E0467", "{said}");
    assert!(said.contains("go.luau:3 (a name made as the script runs)"), "{said}");
    assert!(said.contains("go.luau:4 (written with an escape or over several lines)"), "{said}");
    assert!(!said.contains("go.luau:5"), "a sound made as the script runs is no scene: {said}");
    assert!(said.contains("`force: true`"), "{said}");
    assert_eq!(held(&folder), before, "refused, nothing is changed");
    // A dry run lists them without refusing nothing: it is refused the same.
    let mut dry = scene.clone();
    dry["dry"] = json!(true);
    assert_eq!(refused(&ask(&mut server, "project.rename", dry)).0, "E0467");
    // Forced, the file is renamed, what could be written over is, and the rest is answered.
    let mut forced = scene;
    forced["force"] = json!(true);
    let done = ask(&mut server, "project.rename", forced)["result"].clone();
    let left: Vec<(&str, u64, &str)> = done["left"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (one["file"].as_str().unwrap(), one["line"].as_u64().unwrap(), one["why"].as_str().unwrap())
        })
        .collect();
    assert_eq!(
        left,
        [
            ("go.luau", 3, "a name made as the script runs"),
            ("go.luau", 4, "written with an escape or over several lines"),
        ]
    );
    assert_eq!(done["left"][0]["text"], "if false then scene.load(dir .. \"two.toml\") end");
    assert_eq!(done["rewrote"].as_array().unwrap().len(), 2, "the project file and the saved test: {done}");
    assert!(folder.join("levels/cellar.toml").exists());
    assert_eq!(text(&folder, "go.luau"), go, "what is left is left as written");
    ask(&mut server, "project.undo", json!({}));
    assert_eq!(held(&folder), before);
    // An atlas's pattern takes the coin, and a model names it: neither is written over.
    let (code, said) =
        refused(&ask(&mut server, "project.rename", json!({"from": "art/coin.png", "to": "art/gem.png"})));
    assert_eq!(code, "E0467", "{said}");
    assert!(said.contains("art/all.atlas.toml:1 (an atlas's pattern takes it"), "{said}");
    assert!(said.contains("art/ship.gltf:3 (a model's `uri`"), "{said}");
    // An atlas's sheet is a name from the atlas's own folder, and is written over as one.
    let done = ask(&mut server, "project.rename", json!({"from": "art/hero.png", "to": "art/knight.png"}))
        ["result"]
        .clone();
    let sheet: Vec<&Value> = done["rewrote"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["file"] == "art/sheet.atlas.toml")
        .collect();
    assert_eq!(
        sheet,
        [&json!({"file": "art/sheet.atlas.toml", "line": 2, "was": "hero.png", "now": "knight.png"})]
    );
    assert_eq!(text(&folder, "art/sheet.atlas.toml"), "# cut\nsheet = \"knight.png\"\ngrid = [8, 8]\n");
    // Out of the atlas's folder, the sheet cannot be named from it.
    let (code, said) =
        refused(&ask(&mut server, "project.rename", json!({"from": "art/knight.png", "to": "knight.png"})));
    assert_eq!(code, "E0467", "{said}");
    assert!(said.contains("art/sheet.atlas.toml:2 (an atlas names its sheet from its own folder"), "{said}");
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn an_undo_is_refused_when_a_file_has_changed_since_and_loses_nothing() {
    let folder = game("since");
    let mut server = served(&folder);
    let before = held(&folder);
    let done = ask(&mut server, "project.rename", json!({"from": "art/hero.png", "to": "art/knight.png"}));
    assert_eq!(done["result"]["change"], 1, "{done}");
    // A person writes in a file the change wrote.
    let written = text(&folder, "waves.toml") + "second = { count = 5 }\n";
    fs::write(folder.join("waves.toml"), &written).unwrap();
    let now = held(&folder);
    let (code, said) = refused(&ask(&mut server, "project.undo", json!({})));
    assert_eq!(code, "E0470");
    assert!(said.contains("waves.toml has changed since") && said.contains("change 1"), "{said}");
    assert_eq!(held(&folder), now, "nothing was undone, and what was written is kept");
    // Put as the change left it, the undo goes through.
    fs::write(folder.join("waves.toml"), written.replace("second = { count = 5 }\n", "")).unwrap();
    assert_eq!(ask(&mut server, "project.undo", json!({}))["result"]["change"], 1);
    assert_eq!(held(&folder), before);
    // And a redo is refused the same way when the file to move is gone.
    fs::rename(folder.join("art/hero.png"), folder.join("art/gone.png")).unwrap();
    let (code, said) = refused(&ask(&mut server, "project.redo", json!({})));
    assert_eq!(code, "E0470");
    assert!(said.contains("art/hero.png is not there any more"), "{said}");
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_hand_that_is_planning_is_refused_and_told_what_it_tried() {
    let folder = game("planning");
    let mut server = served(&folder);
    let before = held(&folder);
    let hello = ask(&mut server, "session.hello", json!({"who": "Planner", "kind": "agent", "mode": "plan"}));
    assert_eq!(hello["result"]["mode"], "plan", "{hello}");
    for (method, params) in [
        ("project.rename", json!({"from": "art/hero.png", "to": "art/knight.png"})),
        ("project.rename", json!({"from": "art/hero.png", "to": "art/knight.png", "dry": true})),
        ("project.undo", json!({})),
        ("project.redo", json!({})),
    ] {
        let reply = ask(&mut server, method, params);
        assert_eq!(refused(&reply).0, "E0447", "{method}: {reply}");
    }
    let reply = ask(&mut server, "project.rename", json!({"from": "art/hero.png", "to": "art/knight.png"}));
    assert_eq!(
        reply["error"]["data"],
        json!({"code": "E0447", "command": "project.rename", "tried": {"from": "art/hero.png", "to": "art/knight.png"}})
    );
    assert!(
        refused(&reply).1.starts_with(
            "E0447: project.rename with from \"art/hero.png\", to \"art/knight.png\" is refused"
        ),
        "{reply}"
    );
    // It still reads what names the file.
    assert!(ask(&mut server, "project.refs", json!({"file": "art/hero.png"}))["result"]["refs"].is_array());
    assert_eq!(held(&folder), before);
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn on_a_disk_that_takes_two_cases_for_one_file_a_name_in_another_case_is_found_and_kept_in_its_own() {
    let folder = game("cases");
    if !folder.join("ART/HERO.PNG").exists() {
        eprintln!("SKIPPED: this disk tells letters' cases apart, so no name in another case is the file");
        // There, such a name is another file's, and is not touched. The file is made, or
        // the game would not load.
        fs::create_dir_all(folder.join("Art")).unwrap();
        fs::copy(folder.join("art/hero.png"), folder.join("Art/Hero.png")).unwrap();
        fs::write(folder.join("levels/one.toml"), ONE.replace("art/coin.png", "Art/Hero.png")).unwrap();
        let mut server = served(&folder);
        ask(&mut server, "project.rename", json!({"from": "art/hero.png", "to": "art/knight.png"}));
        assert!(text(&folder, "levels/one.toml").contains("\"Art/Hero.png\""));
        fs::remove_dir_all(&folder).unwrap();
        return;
    }
    // The coin's sprite names the hero's picture in capitals: the same file here.
    fs::write(folder.join("levels/one.toml"), ONE.replace("art/coin.png", "Art/Hero.png")).unwrap();
    let mut server = served(&folder);
    let before = held(&folder);
    let refs = ask(&mut server, "project.refs", json!({"file": "art/hero.png"}))["result"]["refs"].clone();
    assert!(
        refs.as_array().unwrap().iter().any(|one| one["path"] == "levels/one.toml" && one["line"] == 8),
        "a name in another case is listed: {refs}"
    );
    // `from` in another case is the file as the disk names it.
    let done = ask(&mut server, "project.rename", json!({"from": "ART/Hero.png", "to": "art/knight.png"}))
        ["result"]
        .clone();
    assert_eq!(done["from"], "art/hero.png", "{done}");
    let one: Vec<&Value> =
        done["rewrote"].as_array().unwrap().iter().filter(|one| one["file"] == "levels/one.toml").collect();
    assert_eq!(
        one,
        [
            &json!({"file": "levels/one.toml", "line": 4, "was": "./art/hero.png", "now": "./art/knight.png"}),
            &json!({"file": "levels/one.toml", "line": 8, "was": "Art/Hero.png", "now": "Art/knight.png"}),
        ],
        "each keeps the folder as it spelled it"
    );
    ask(&mut server, "project.undo", json!({}));
    assert_eq!(held(&folder), before);
    // A change of case alone is a rename: the name is not taken by the file itself.
    let done = ask(&mut server, "project.rename", json!({"from": "art/coin.png", "to": "art/Coin.png"}))
        ["result"]
        .clone();
    assert_eq!(done["change"], 2, "{done}");
    assert!(held(&folder).contains_key("art/Coin.png") && !held(&folder).contains_key("art/coin.png"));
    assert_eq!(ask(&mut server, "project.undo", json!({}))["result"]["change"], 2);
    assert_eq!(held(&folder), before);
    fs::remove_dir_all(&folder).unwrap();
}
