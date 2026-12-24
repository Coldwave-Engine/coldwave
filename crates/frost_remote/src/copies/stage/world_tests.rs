//! The Stage of a real session: copies made, saves in their folders, and what `copy.stage` and
//! the Stage's own game say of them.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use serde_json::{json, Value};

use super::super::{together, way, Way};
use crate::catalogue::{call, Trust};
use crate::error::RemoteError;
use crate::server::Dialect;
use crate::session::Session;

pub(super) const SCENE: &str = "[ball]
Transform = { x = 0, y = 270 }
Rect = { w = 64, h = 64, color = 0x203040 }

[gate]
Transform = { x = 1000, y = 0 }
";

pub(super) const SCRIPT: &str = "state.steps = 0

local function speed()
    return 1
end

function step(dt)
    state.steps += 1
    local ball = find(\"ball\")
    set(ball, \"Transform\", \"x\", get(ball, \"Transform\", \"x\") + speed())
end
";

pub(super) struct Game {
    root: PathBuf,
    session: Session,
}

impl Game {
    /// A game of a moving ball at step 40, and a copy of it for each name.
    pub(super) fn new(test: &str, copies: &[&str]) -> Game {
        let project = "scene = \"s.toml\"\nscripts = [\"go.luau\"]\n";
        Game::of(test, &[("game.toml", project), ("s.toml", SCENE), ("go.luau", SCRIPT)], copies)
    }

    /// The game of these files at step 40, and a copy of it for each name.
    fn of(test: &str, files: &[(&str, &str)], copies: &[&str]) -> Game {
        let root = frost_platform::test_folder().join(format!("frost_stage_{test}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        for (name, text) in files {
            fs::write(root.join(name), text).unwrap();
        }
        let mut session = Session::load(&root.join("game.toml")).unwrap();
        session.seek(40).unwrap();
        let mut game = Game { root, session };
        for name in copies {
            game.call("copy.make", json!({"name": name})).unwrap();
        }
        game
    }

    pub(super) fn call(&mut self, command: &str, params: Value) -> Result<Value, RemoteError> {
        call(&mut self.session, Trust::Trusted, command, params.as_object().unwrap())
    }

    /// What `copy.stage` says.
    pub(super) fn stage(&mut self) -> Value {
        self.call("copy.stage", json!({})).unwrap()
    }

    /// A command sent to the Stage as a server sends it: its result, or its error.
    fn on_stage(&mut self, command: &str, params: Value) -> Result<Value, String> {
        self.on("stage", command, params)
    }

    /// The same of any copy.
    pub(super) fn on(&mut self, copy: &str, command: &str, mut params: Value) -> Result<Value, String> {
        params["copy"] = json!(copy);
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": command, "params": params}).to_string();
        let (reply, answer) = mpsc::channel();
        match way(&mut self.session, Dialect::Protocol, &line) {
            Way::There(there) => there.send(Dialect::Protocol, Trust::Trusted, reply),
            Way::Refused(error) => return Err(error.to_string()),
            Way::Here => panic!("{command} did not go to {copy}"),
        }
        let said: Value = serde_json::from_str(&answer.recv().unwrap().unwrap()).unwrap();
        said.get("result").cloned().ok_or_else(|| said["error"].to_string())
    }

    /// Lands a copy's change, but for its test, which is the command line's.
    pub(super) fn land(&mut self, copy: &str) {
        super::settle(&mut self.session);
        let over = together::merged(&self.session, &[copy.to_owned()], "copy.land").unwrap();
        together::write(&self.root, &over).unwrap();
        self.session.copies.log.landed += 1;
        super::super::land::on_own(&mut self.session, copy);
    }

    /// Ends the session, does `between`, and serves the game again.
    pub(super) fn again(&mut self, between: impl FnOnce(&Game)) {
        let project = self.root.join("game.toml");
        let steps = self.session.steps();
        // The first goes as its place is taken, and what it kept is on disk by then.
        self.session = Session::load(&self.root.join("game.toml")).unwrap();
        between(self);
        self.session = Session::load(&project).unwrap();
        self.session.seek(steps).unwrap();
    }

    /// How the Stage's game took in the last file.
    fn took(&mut self) -> String {
        let info = self.on_stage("game.info", json!({})).unwrap();
        info["taken_in"].as_array().unwrap().last().unwrap()["what"].as_str().unwrap().to_owned()
    }

    fn field(&mut self, entity: &str, component: &str, field: &str) -> f64 {
        let got = self.on_stage("world.get", json!({"entity": entity, "component": component})).unwrap();
        got["components"][component][field].as_f64().unwrap_or_else(|| panic!("{got}"))
    }

    pub(super) fn file(&self, copy: &str, name: &str) -> PathBuf {
        match copy {
            "" => self.root.join(name),
            copy => self.root.join(".frost/copies").join(copy).join(name),
        }
    }

    pub(super) fn read(&self, copy: &str, name: &str) -> String {
        fs::read_to_string(self.file(copy, name)).unwrap()
    }

    /// Has a file of a copy (or the game's, for no name) say `now` where it said `was`.
    pub(super) fn save(&self, copy: &str, name: &str, was: &str, now: &str) {
        let text = self.read(copy, name);
        assert!(text.contains(was), "{copy}/{name}: {text}");
        fs::write(self.file(copy, name), text.replacen(was, now, 1)).unwrap();
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn count(said: &Value, key: &str) -> usize {
    said[key].as_array().unwrap().len()
}

#[test]
fn every_copy_s_save_is_on_the_stage_at_the_next_ask_and_its_world_plays_on() {
    let mut game = Game::new("saves", &["a", "b", "c"]);
    let before = (game.session.steps(), game.session.checksum());
    let said = game.stage();
    assert_eq!((&said["n"], &said["step"]), (&json!(0), &json!(40)), "{said}");
    assert_eq!(said["checksum"], format!("{:016x}", before.1), "it starts where the game stands");
    game.on_stage("game.step", json!({"steps": 10})).unwrap();
    assert_eq!(game.field("ball", "Transform", "x"), 50.0);

    game.save("a", "s.toml", "w = 64", "w = 80");
    game.save("b", "go.luau", "return 1", "return 3");
    game.save("c", "s.toml", "x = 1000", "x = 900");
    let said = game.stage();
    assert_eq!((count(&said, "edits"), count(&said, "waits"), count(&said, "under")), (3, 0, 0), "{said}");
    let first = &said["edits"][0];
    assert_eq!(
        (&first["copy"], &first["what"], &first["to"]),
        (&json!("a"), &json!("changed"), &json!("w = 80"))
    );
    assert_eq!(first["at"], json!({"file": "s.toml", "thing": "ball", "part": "Rect", "field": "w"}));
    assert_eq!(said["edits"][1]["at"], json!({"file": "go.luau", "function": "speed"}));
    // No step was run, and what the script kept is kept.
    assert_eq!(said["step"], 50);
    assert_eq!((game.field("ball", "Rect", "w"), game.field("gate", "Transform", "x")), (80.0, 900.0));
    game.on_stage("game.step", json!({"steps": 1})).unwrap();
    assert_eq!(game.field("ball", "Transform", "x"), 53.0);
    let states = game.on_stage("script.state", json!({})).unwrap();
    assert!(states.to_string().contains("\"steps\":51"), "{states}");

    // Only what came after is asked for; a thing added is in the running world.
    game.save("a", "s.toml", "[gate]", "[lamp]\nTransform = { x = 5, y = 6 }\n\n[gate]");
    let n = said["n"].clone();
    let said = game.call("copy.stage", json!({"after": n})).unwrap();
    assert_eq!((count(&said, "edits"), &said["edits"][0]["what"]), (1, &json!("made")), "{said}");
    assert_eq!((&said["step"], game.field("lamp", "Transform", "x")), (&json!(51), 5.0));

    assert_eq!(game.took(), "swapped");

    // What landing each in turn would write is what the Stage shows.
    let of: Vec<String> = ["a", "b", "c"].map(str::to_owned).to_vec();
    let landed = together::merged(&game.session, &of, "copy.land").unwrap();
    assert_eq!(landed.len(), 2);
    for (path, bytes) in landed {
        assert_eq!(fs::read(game.file("stage", &path)).ok(), bytes, "{path}");
    }
    // The person's own game never moved.
    assert_eq!((game.session.steps(), game.session.checksum()), before);
    assert_eq!(game.read("", "s.toml"), SCENE);
}

#[test]
fn things_and_parts_come_and_go_in_the_running_world_unless_a_script_cannot_go_on() {
    let mut game = Game::new("goes_on", &["a", "b"]);
    game.on_stage("game.step", json!({"steps": 10})).unwrap();
    // The child is before what it is under by name, and one thing there gets a part.
    let made = "[arm]\nParent = { of = \"post\" }\nTransform = { x = 3 }\n\n[post]\nTransform = { x = 5, y = 6 }\n\n";
    game.save("a", "s.toml", "[gate]", &format!("{made}[gate]"));
    game.save("b", "s.toml", "x = 1000, y = 0 }\n", "x = 1000, y = 0 }\nOpacity = { alpha = 0.5 }\n");
    let said = game.stage();
    assert_eq!(
        (count(&said, "waits"), &said["step"], game.took().as_str()),
        (0, &json!(50), "swapped"),
        "{said}"
    );
    assert_eq!((game.field("arm", "Transform", "x"), game.field("gate", "Opacity", "alpha")), (3.0, 0.5));
    // What the run did of itself stands, and the two are the same as the game played from its start.
    assert_eq!(game.field("ball", "Transform", "x"), 50.0);
    game.save("b", "s.toml", "Opacity = { alpha = 0.5 }\n", "");
    game.save("a", "s.toml", made, "");
    assert_eq!((count(&game.stage(), "waits"), game.took().as_str()), (0, "swapped"));
    let gone = game.on_stage("world.get", json!({"entity": "arm"})).unwrap_err();
    assert!(gone.contains("arm"), "{gone}");
    // A script that kept the gate it found cannot go on without it: the game is played again.
    let keeps = "    state.gate = state.gate or find(\"gate\")\n    if state.gate then get(state.gate, \"Transform\", \"x\") end\n";
    game.save("b", "go.luau", "    state.steps += 1\n", &format!("    state.steps += 1\n{keeps}"));
    game.on_stage("game.step", json!({"steps": 1})).unwrap();
    game.save("a", "s.toml", "[gate]\nTransform = { x = 1000, y = 0 }\n", "");
    let said = game.stage();
    assert_eq!(
        (count(&said, "waits"), &said["step"], game.took().as_str()),
        (0, &json!(51), "restarted"),
        "{said}"
    );
}

#[test]
fn a_model_the_game_was_not_loaded_with_comes_into_the_running_world() {
    let project = "space = \"3d\"\nscene = \"s.toml\"\nmodels = [\"a.shape.toml\"]\n[physics]\n";
    let scene = "[camera]\nTransform = { z = 5 }\nCamera = {}\n";
    let shape = "[part.body]\nbox = [1, 2, 3]\n";
    let files = [("game.toml", project), ("s.toml", scene), ("a.shape.toml", shape), ("b.shape.toml", shape)];
    let mut game = Game::of("model", &files, &["a"]);
    game.on_stage("game.step", json!({"steps": 10})).unwrap();
    // Its collider is made of the model's own triangles, so the physics is given it too.
    let made = "[crate]\nTransform = { y = 1 }\nMesh = { file = \"b.shape.toml\" }\nCollider = { shape = \"hull\" }\n\n";
    game.save("a", "s.toml", "[camera]", &format!("{made}[camera]"));
    let said = game.stage();
    assert_eq!(
        (count(&said, "waits"), &said["step"], game.took().as_str()),
        (0, &json!(50), "swapped"),
        "{said}"
    );
    let shapes = game.on_stage("physics.read", json!({})).unwrap();
    let tall = shapes["shapes"][0]["size"][1].as_f64().unwrap();
    assert!((tall - 2.0).abs() < 1e-3, "{shapes}");
    // The model is one of the game's files from then on: its next save is taken in.
    game.save("a", "b.shape.toml", "[1, 2, 3]", "[1, 1, 1]");
    let said = game.stage();
    assert_eq!((count(&said, "waits"), &said["step"]), (0, &json!(50)), "{said}");
}

#[test]
fn a_script_that_does_not_load_waits_with_its_reason_and_joins_once_mended() {
    let mut game = Game::new("waits", &["a", "b", "c"]);
    game.on_stage("game.step", json!({"steps": 5})).unwrap();
    game.save("a", "go.luau", "return 1", "return (");
    game.save("b", "s.toml", "w = 64", "w = 80");
    game.save("c", "s.toml", "x = 1000", "x = 900");
    let said = game.stage();
    assert_eq!((count(&said, "edits"), count(&said, "waits")), (3, 1), "{said}");
    let waits = &said["waits"][0];
    assert_eq!((&waits["copy"], &waits["path"]), (&json!("a"), &json!("go.luau")));
    assert!(waits["why"].as_str().unwrap().contains("go.luau line 5"), "{waits}");
    assert_eq!((&said["step"], game.read("stage", "go.luau")), (&json!(45), SCRIPT.to_owned()));
    assert_eq!((game.field("ball", "Rect", "w"), game.field("gate", "Transform", "x")), (80.0, 900.0));

    // One that loads and fails the step after is no better, and moves nothing.
    game.save("a", "go.luau", "return (", "return nothing.here");
    let failing = game.stage();
    assert!(failing["waits"][0]["why"].as_str().unwrap().contains("nil"), "{failing}");
    assert_eq!((&failing["step"], &failing["checksum"]), (&said["step"], &said["checksum"]));

    game.save("a", "go.luau", "return nothing.here", "return 2");
    let said = game.stage();
    assert_eq!(count(&said, "waits"), 0, "{said}");
    game.on_stage("game.step", json!({"steps": 1})).unwrap();
    assert_eq!(game.field("ball", "Transform", "x"), 47.0);
}

#[test]
fn what_needs_another_file_joins_with_it_whoever_else_waits() {
    let mut game = Game::new("needs", &["a", "b"]);
    game.save("a", "go.luau", "return 1", "return (");
    // A script and the line that names it: neither is on the Stage without the other.
    fs::write(
        game.file("b", "jump.luau"),
        "function step()\n    set(find(\"gate\"), \"Transform\", \"y\", 7)\nend\n",
    )
    .unwrap();
    game.save("b", "game.toml", "\"go.luau\"", "\"go.luau\", \"jump.luau\"");
    let said = game.stage();
    assert_eq!((count(&said, "waits"), &said["waits"][0]["copy"]), (1, &json!("a")), "{said}");
    assert_eq!(said["step"], 40);
    game.on_stage("game.step", json!({"steps": 1})).unwrap();
    assert_eq!(game.field("gate", "Transform", "y"), 7.0);
}

#[test]
fn one_field_of_two_copies_is_the_later_s_and_a_copy_dropped_leaves_nothing() {
    let mut game = Game::new("under", &["a", "b"]);
    game.save("a", "s.toml", "w = 64", "w = 80");
    game.stage();
    game.save("b", "s.toml", "w = 64, h = 64", "w = 90, h = 32");
    let said = game.stage();
    let at = json!({"file": "s.toml", "thing": "ball", "part": "Rect", "field": "w"});
    assert_eq!(said["under"], json!([{"at": at, "copies": ["a", "b"], "shows": "b"}]));
    assert_eq!((game.field("ball", "Rect", "w"), game.field("ball", "Rect", "h")), (90.0, 32.0));

    game.call("copy.drop", json!({"copy": "b"})).unwrap();
    let said = game.stage();
    assert_eq!((count(&said, "under"), count(&said, "waits")), (0, 0), "{said}");
    assert_eq!(said["edits"].as_array().unwrap().last().unwrap()["what"], "back");
    assert_eq!((game.field("ball", "Rect", "w"), game.field("ball", "Rect", "h")), (80.0, 64.0));
    game.call("copy.drop", json!({"copy": "a"})).unwrap();
    game.stage();
    assert_eq!(game.read("stage", "s.toml"), SCENE);
}

#[test]
fn the_game_s_own_saves_are_on_it_and_a_stage_parked_goes_on_where_it_stood() {
    let mut game = Game::new("own", &["a"]);
    game.save("a", "s.toml", "w = 64", "w = 80");
    game.on_stage("game.step", json!({"steps": 3})).unwrap();
    game.save("", "s.toml", "x = 1000", "x = 700");
    game.save("", "go.luau", "return 1", "return )");
    let said = game.stage();
    assert_eq!((&said["waits"][0]["copy"], count(&said, "waits")), (&Value::Null, 1), "{said}");
    assert_eq!((game.field("gate", "Transform", "x"), game.field("ball", "Rect", "w")), (700.0, 80.0));

    game.call("copy.park", json!({"copy": "stage"})).unwrap();
    game.save("", "go.luau", "return )", "return 5");
    let woken = game.stage();
    assert_eq!((&woken["n"], &woken["step"], count(&woken, "waits")), (&json!(1), &json!(43), 0), "{woken}");
    game.on_stage("game.step", json!({"steps": 1})).unwrap();
    assert_eq!(game.field("ball", "Transform", "x"), 48.0);
}

#[test]
fn a_hand_in_a_copy_looks_at_the_stage_and_its_edits_carry_its_name() {
    let mut game = Game::new("hands", &["a", "b"]);
    let hello = json!({"who": "Red", "kind": "agent"});
    assert_eq!(game.call("session.hello", hello).unwrap()["hand"], 1);
    game.session.copies.named("a").unwrap().hand = Some(1);
    game.session.copies.hands.push((1, "a".into()));
    game.session.hands.enter(7, crate::hands::Came::Hand(1));
    game.save("a", "s.toml", "w = 64", "w = 80");
    game.save("b", "s.toml", "x = 1000", "x = 900");
    // Its own copy has its own change alone; the Stage has the other's too.
    assert_eq!((game.field("ball", "Rect", "w"), game.field("gate", "Transform", "x")), (80.0, 900.0));
    let said = game.stage();
    let edit = &said["edits"][0];
    assert_eq!(
        (&edit["copy"], &edit["hand"], &edit["who"]),
        (&json!("a"), &json!(1), &json!("Red")),
        "{said}"
    );
    let line = "{\"id\": 1, \"method\": \"game.info\", \"params\": {\"copy\": \"b\"}}";
    let other = way(&mut game.session, Dialect::Protocol, line);
    assert!(
        matches!(other, Way::Refused(error) if error.code() == "E0474"),
        "another's copy is not its to name"
    );
}

#[test]
fn the_stage_is_no_one_s_copy() {
    let mut game = Game::new("noones", &["a"]);
    let made = game.call("copy.make", json!({"name": "stage"})).unwrap_err();
    assert_eq!((made.code(), made.to_string().contains("the Stage")), ("E0476", true), "{made}");
    game.stage();
    for (command, params) in [
        ("copy.rebase", json!({"copy": "stage"})),
        ("copy.queue", json!({"copy": "stage", "says": ["ball"]})),
        ("copy.give", json!({"copy": "stage", "to": "x"})),
    ] {
        assert_eq!(game.call(command, params).unwrap_err().code(), "E0615", "{command}");
    }
    let of = game.call("copy.make", json!({"name": "t", "of": ["stage"]})).unwrap_err();
    assert_eq!(of.code(), "E0552", "{of}");
    let wrote = game.on_stage("project.add", json!({"kind": "script", "name": "x"})).unwrap_err();
    assert!(wrote.contains("Send the command to the copy you work in"), "{wrote}");
    // A token a session wrote into a folder is never shown.
    let join = "{\"address\": \"127.0.0.1:1\", \"token\": \"secret\"}";
    fs::write(game.file("a", "join.json"), join).unwrap();
    assert_eq!(count(&game.stage(), "edits"), 0);
    assert!(!game.file("stage", "join.json").exists());
    let folder: &Path = &game.file("stage", "");
    assert!(folder.exists());
    game.session = Session::load(&game.root.join("game.toml")).unwrap();
    assert!(!folder.exists(), "it goes with the session");
}
