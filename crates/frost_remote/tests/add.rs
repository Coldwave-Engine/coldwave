//! `project.add`: a scene and a script added to a game on disk through the protocol, the
//! project file edited in place, and every refusal leaving the folder as it was.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::send;
use serde_json::{json, Value};

use frost_remote::{Dialect, Server, Session, Trust};

const PROJECT: &str = "\
# Lanterns: a small game.
scene = \"start.toml\"   # where it begins
scripts = [
    \"main.luau\", # the rules
]

[window]
size = [320, 180]
";

/// A game of its own, in a fresh folder of the build output.
fn game(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("game.toml"), PROJECT).unwrap();
    fs::write(folder.join("start.toml"), "[lamp]\nTransform = { x = 10, y = 10 }\n").unwrap();
    fs::write(folder.join("main.luau"), "function step(dt) state.steps = (state.steps or 0) + 1 end\n")
        .unwrap();
    folder.join("game.toml")
}

fn server(project: &Path, granted: Trust) -> Server {
    Server::new(Session::load(project).unwrap(), Dialect::Protocol, granted)
}

fn ask(server: &mut Server, params: Value) -> Value {
    send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": "project.add", "params": params}).to_string())
}

/// Every file of the folder with its text, to see that a refusal changed nothing.
fn files(folder: &Path) -> Vec<(String, String)> {
    let mut all: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .map(|path| {
            (path.file_name().unwrap().to_string_lossy().into_owned(), fs::read_to_string(&path).unwrap())
        })
        .collect();
    all.sort();
    all
}

#[test]
fn a_scene_and_a_script_are_written_and_named_in_the_project_file_with_its_comments_kept() {
    let project = game("add-both");
    let folder = project.parent().unwrap().to_owned();
    let mut server = server(&project, Trust::Trusted);

    let scene = ask(&mut server, json!({"kind": "scene", "name": "levels/cave"}));
    assert_eq!(
        scene["result"],
        json!({"file": "levels/cave.toml", "project": "game.toml", "change": 1}),
        "{scene}"
    );
    let script = ask(&mut server, json!({"kind": "script", "name": "hud.luau"}));
    assert_eq!(
        script["result"],
        json!({"file": "hud.luau", "project": "game.toml", "change": 2}),
        "{script}"
    );

    assert_eq!(
        fs::read_to_string(&project).unwrap(),
        "# Lanterns: a small game.\nscene = \"start.toml\"   # where it begins\nscripts = [\n    \"main.luau\", # the rules\n    \"hud.luau\",\n]\nscenes = [\"levels/cave.toml\"]\n\n[window]\nsize = [320, 180]\n"
    );
    let stub = fs::read_to_string(folder.join("hud.luau")).unwrap();
    assert!(
        stub.contains("function on_scene(name)\nend") && stub.contains("function step(dt)\nend"),
        "{stub}"
    );
    assert!(fs::read_to_string(folder.join("levels/cave.toml"))
        .unwrap()
        .lines()
        .all(|line| line.starts_with('#')));

    // The game loads with both: a reset reads the files again.
    let reset = send(&mut server, r#"{"jsonrpc":"2.0","id":2,"method":"game.reset","params":{}}"#);
    assert!(reset.get("error").is_none(), "{reset}");
    let info = send(&mut server, r#"{"jsonrpc":"2.0","id":3,"method":"game.info","params":{}}"#);
    assert_eq!(info["result"]["scripts"], json!(["main.luau", "hud.luau"]), "{info}");
    assert_eq!(info["result"]["scenes"], json!(["start.toml", "levels/cave.toml"]), "{info}");
    let load = send(
        &mut server,
        r#"{"jsonrpc":"2.0","id":4,"method":"scene.load","params":{"name":"levels/cave.toml"}}"#,
    );
    assert!(load.get("error").is_none(), "{load}");
}

#[test]
fn a_taken_name_a_path_that_is_not_plain_and_one_outside_are_refused_and_nothing_is_written() {
    let project = game("add-refused");
    let folder = project.parent().unwrap().to_owned();
    let before = files(&folder);
    let mut server = server(&project, Trust::Trusted);
    let refusals = [
        (json!({"kind": "script", "name": "main"}), "the name `main.luau` is taken"),
        (json!({"kind": "scene", "name": "start.toml"}), "the name `start.toml` is taken"),
        (json!({"kind": "scene", "name": "../elsewhere"}), "is outside the project"),
        (json!({"kind": "script", "name": "/tmp/x"}), "is outside the project"),
        (json!({"kind": "script", "name": "my rules"}), "is not a plain path"),
        (json!({"kind": "scene", "name": "boss.luau"}), "is not a scene"),
        (json!({"kind": "sound", "name": "x"}), "it is \"scene\" or \"script\""),
    ];
    for (params, says) in refusals {
        let reply = ask(&mut server, params.clone());
        let error = &reply["error"];
        assert_eq!(error["data"]["code"], "E0446", "{params}: {reply}");
        let message = error["message"].as_str().unwrap();
        assert!(
            message.starts_with("E0446: nothing was added: ") && message.contains(says),
            "{params}: {message}"
        );
    }
    // A file of that name that the project does not name is refused too.
    fs::write(folder.join("notes.luau"), "-- mine\n").unwrap();
    let taken = ask(&mut server, json!({"kind": "script", "name": "notes"}));
    assert!(taken["error"]["message"].as_str().unwrap().contains("a file is there already"), "{taken}");
    fs::remove_file(folder.join("notes.luau")).unwrap();
    assert_eq!(files(&folder), before, "a refusal changed no file");
    assert!(!folder.join("game.toml.adding").exists());
}

#[test]
fn only_a_trusted_client_writes_the_project() {
    let project = game("add-trust");
    let mut server = server(&project, Trust::Write);
    let reply = ask(&mut server, json!({"kind": "script", "name": "hud"}));
    assert_eq!(reply["error"]["data"]["code"], "E0417", "{reply}");
    assert!(!project.parent().unwrap().join("hud.luau").exists());
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
}

#[test]
fn a_scene_starts_as_a_copy_of_one_and_a_script_empty_and_one_undo_takes_each_back() {
    let project = game("add-from");
    let folder = project.parent().unwrap().to_owned();
    let room = "# The first room.\n[lamp]\nTransform = { x = 10, y = 10 } # by the door\n";
    fs::write(folder.join("start.toml"), room).unwrap();
    let before = files(&folder);
    let mut server = server(&project, Trust::Trusted);

    // The scene's file byte for byte, comments and all, under the new name.
    let copied = ask(&mut server, json!({"kind": "scene", "name": "levels/two", "from": "start"}));
    assert_eq!(
        copied["result"],
        json!({"file": "levels/two.toml", "project": "game.toml", "change": 1}),
        "{copied}"
    );
    assert_eq!(fs::read_to_string(folder.join("levels/two.toml")).unwrap(), room);
    let empty = ask(&mut server, json!({"kind": "script", "name": "hud", "empty": true}));
    assert_eq!(empty["result"]["change"], 2, "{empty}");
    assert_eq!(fs::read(folder.join("hud.luau")).unwrap(), b"");

    // The game loads with both, and the copy has the scene's things.
    assert!(call(&mut server, "game.reset", json!({})).get("error").is_none());
    let load = call(&mut server, "scene.load", json!({"name": "levels/two.toml"}));
    assert!(load.get("error").is_none(), "{load}");
    let lamp = call(&mut server, "world.get", json!({"entity": "lamp", "component": "Transform"}));
    assert_eq!(lamp["result"]["components"]["Transform"]["x"], 10.0, "{lamp}");

    // One undo each, the latest first: the file, its folder and the project file's line go.
    let undone = call(&mut server, "project.undo", json!({}));
    assert_eq!((&undone["result"]["change"], &undone["result"]["to"]), (&json!(2), &json!("hud.luau")));
    assert!(!folder.join("hud.luau").exists());
    let undone = call(&mut server, "project.undo", json!({}));
    assert_eq!(
        (&undone["result"]["change"], &undone["result"]["from"], &undone["result"]["to"]),
        (&json!(1), &json!("start.toml"), &json!("levels/two.toml")),
        "{undone}"
    );
    assert_eq!(undone["result"]["reloaded"], true, "{undone}");
    assert!(!folder.join("levels").exists());
    assert_eq!(files(&folder), before, "the folder as it was before both");
    // And made again.
    let redone = call(&mut server, "project.redo", json!({}));
    assert_eq!(redone["result"]["change"], 1, "{redone}");
    assert_eq!(fs::read_to_string(folder.join("levels/two.toml")).unwrap(), room);
}

#[test]
fn a_copy_of_no_scene_of_the_game_and_a_start_of_the_wrong_kind_are_refused_with_nothing_written() {
    let project = game("add-from-refused");
    let folder = project.parent().unwrap().to_owned();
    fs::write(folder.join("stray.toml"), "[rock]\nTransform = { x = 1, y = 1 }\n").unwrap();
    let before = files(&folder);
    let mut server = server(&project, Trust::Trusted);
    let refusals = [
        // A file the project does not name is not a scene of the game.
        (
            json!({"kind": "scene", "name": "two", "from": "stray"}),
            "`stray.toml` is not a scene of the game to copy: the project file names start.toml.",
        ),
        (json!({"kind": "scene", "name": "two", "from": "../start"}), "is outside the project"),
        (json!({"kind": "scene", "name": "start", "from": "start"}), "the name `start.toml` is taken"),
        (json!({"kind": "script", "name": "hud", "from": "start"}), "`from` copies a scene"),
        (json!({"kind": "scene", "name": "two", "empty": true}), "`empty` is for a script"),
        (json!({"kind": "scene", "name": "two", "from": "start", "empty": true}), "two ways to start"),
    ];
    for (params, says) in refusals {
        let reply = ask(&mut server, params.clone());
        assert_eq!(reply["error"]["data"]["code"], "E0446", "{params}: {reply}");
        let message = reply["error"]["message"].as_str().unwrap();
        assert!(message.starts_with("E0446: nothing was added: ") && message.contains(says), "{message}");
    }
    assert_eq!(files(&folder), before, "a refusal changed no file");
    let none = call(&mut server, "project.undo", json!({}));
    assert_eq!(none["error"]["data"]["code"], "E0470", "a refusal is no change: {none}");
}

#[test]
fn an_add_taken_back_by_project_remove_leaves_no_change_to_undo() {
    let project = game("add-remove-undo");
    let folder = project.parent().unwrap().to_owned();
    let before = files(&folder);
    let mut server = server(&project, Trust::Trusted);
    for params in
        [json!({"kind": "scene", "name": "two"}), json!({"kind": "script", "name": "hud", "empty": true})]
    {
        assert!(ask(&mut server, params.clone())["error"].is_null(), "{params}");
    }
    // An empty script still empty is taken back as a stub is: the project file is as the
    // scene's add left it.
    let removed = take_back(&mut server, json!({"kind": "script", "name": "hud"}));
    assert!(removed["error"].is_null(), "{removed}");
    // The latest change left is the scene's; the script's is not met on the way.
    let undone = call(&mut server, "project.undo", json!({}));
    assert_eq!(undone["result"]["to"], "two.toml", "{undone}");
    assert_eq!(files(&folder), before);
    assert_eq!(call(&mut server, "project.undo", json!({}))["error"]["data"]["code"], "E0470");
}

fn take_back(server: &mut Server, params: Value) -> Value {
    send(
        server,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "project.remove", "params": params}).to_string(),
    )
}

#[test]
fn a_scene_or_script_added_and_taken_back_leaves_the_folder_byte_for_byte_as_it_was() {
    let project = game("remove-undo");
    let folder = project.parent().unwrap().to_owned();
    let before = files(&folder);
    let mut server = server(&project, Trust::Trusted);
    for (kind, name) in [("script", "ai/boss"), ("scene", "level2"), ("script", "rules")] {
        let added = ask(&mut server, json!({"kind": kind, "name": name}));
        assert!(added["error"].is_null(), "{added}");
    }
    // Taken back in any order, by the name add was given or the file it answered.
    for (kind, name) in [("script", "rules.luau"), ("scene", "level2"), ("script", "ai/boss")] {
        let removed = take_back(&mut server, json!({"kind": kind, "name": name}));
        assert!(removed["error"].is_null(), "{removed}");
        assert_eq!(removed["result"]["project"], "game.toml");
    }
    assert_eq!(files(&folder), before, "the project file and the folder as they were");
    assert!(!folder.join("ai/boss.luau").exists());
    // Read or write trust cannot: it changes the game's files.
    let mut writer = self::server(&project, Trust::Write);
    let denied = take_back(&mut writer, json!({"kind": "script", "name": "main"}));
    assert_eq!(denied["error"]["data"]["code"], "E0417", "{denied}");
}

#[test]
fn nothing_a_person_wrote_is_taken_back() {
    let project = game("remove-refused");
    let folder = project.parent().unwrap().to_owned();
    let mut server = server(&project, Trust::Trusted);
    assert!(ask(&mut server, json!({"kind": "script", "name": "rules"}))["error"].is_null());
    assert!(ask(&mut server, json!({"kind": "scene", "name": "two"}))["error"].is_null());
    let refused = |server: &mut Server, kind: &str, name: &str, says: &str| {
        let kept = files(&folder);
        let reply = take_back(server, json!({"kind": kind, "name": name}));
        assert_eq!(reply["error"]["data"]["code"], "E0446", "{reply}");
        let message = reply["error"]["message"].as_str().unwrap();
        assert!(message.starts_with("E0446: nothing was removed: "), "{message}");
        assert!(message.contains(says), "{message}");
        assert_eq!(files(&folder), kept, "a refusal changes nothing");
    };
    // A script written in since it was added; one the person wrote; the starting scene.
    fs::write(folder.join("rules.luau"), "function step(dt) end\n").unwrap();
    refused(&mut server, "script", "rules", "has changed since it was added");
    refused(&mut server, "script", "main", "has changed since it was added");
    refused(&mut server, "scene", "start", "is the scene the game starts in");
    refused(&mut server, "scene", "nowhere", "does not name `nowhere.toml`");
    // A stub something else names: a script that loads it.
    fs::write(folder.join("main.luau"), "function step(dt) if false then scene.load(\"two.toml\") end end\n")
        .unwrap();
    refused(&mut server, "scene", "two", "`main.luau` names `two.toml`");
}
