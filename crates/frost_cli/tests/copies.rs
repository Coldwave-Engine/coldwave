//! Copies of the game (`copy.make`, `copy.list`, `copy.drop`): each a folder and a game of
//! its own, on a thread of its own, in the engine that serves the person's game; and
//! `change.test {copy, with: [{copy}]}` on them.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

/// Every file under a folder with its bytes, sorted, leaving out the engine's own `.frost`
/// (where copies live).
fn bytes_of(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(at) = folders.pop() {
        for entry in fs::read_dir(&at).unwrap().flatten() {
            match entry.file_type().unwrap().is_dir() {
                true if entry.file_name() == ".frost" => {}
                true => folders.push(entry.path()),
                false => found.push((entry.path(), fs::read(entry.path()).unwrap())),
            }
        }
    }
    found.sort();
    found
}

/// A fixture copied into a folder of the test's own: its project file.
fn fixture(test: &str, name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("copies_{test}"));
    let _ = fs::remove_dir_all(&root);
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name);
    for (file, bytes) in bytes_of(&from) {
        let to = root.join("game").join(file.strip_prefix(&from).unwrap());
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::write(to, bytes).unwrap();
    }
    root.join("game/game.toml")
}

/// The game served on standard streams (the owner) and on a port for hands, as the
/// editor serves it: `frost serve GAME.toml --join-file PATH`.
struct Served {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    join: PathBuf,
    id: u64,
}

impl Served {
    fn start(game: &Path) -> Self {
        Self::with(game, &[])
    }

    fn with(game: &Path, env: &[(&str, &str)]) -> Self {
        let join = game.with_file_name("session.json");
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["serve", game.to_str().unwrap(), "--join-file", join.to_str().unwrap()])
            .envs(env.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (input, output) = (child.stdin.take(), BufReader::new(child.stdout.take().unwrap()));
        Self { child, input, output, join, id: 0 }
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        let request = json!({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params});
        writeln!(self.input.as_mut().unwrap(), "{request}").unwrap();
        let mut reply = String::new();
        self.output.read_line(&mut reply).unwrap();
        serde_json::from_str(&reply).unwrap_or_else(|_| panic!("{method}: no reply: {reply:?}"))
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        let reply = self.ask(method, params);
        assert!(reply.get("error").is_none(), "{method} failed: {reply}");
        reply["result"].clone()
    }

    fn refused(&mut self, method: &str, params: Value, code: &str) -> String {
        let reply = self.ask(method, params);
        assert_eq!(reply["error"]["data"]["code"], code, "{method}: {reply}");
        reply["error"]["message"].as_str().unwrap_or_default().to_owned()
    }

    /// The port hands join by, from the session's join file.
    fn port(&self) -> u16 {
        for _ in 0..500 {
            if let Ok(text) = fs::read_to_string(&self.join) {
                let said: Value = serde_json::from_str(&text).unwrap();
                return said["address"].as_str().unwrap().rsplit(':').next().unwrap().parse().unwrap();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no join file at {}", self.join.display())
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        drop(self.input.take());
        let _ = self.child.wait();
    }
}

/// A hand on the port, joined by the token of a join file.
struct Hand {
    stream: TcpStream,
    reader: BufReader<TcpStream>,
}

impl Hand {
    fn join(port: u16, file: &str) -> Self {
        let said: Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let auth = json!({"jsonrpc": "2.0", "id": 0, "method": "auth", "params": {"token": said["token"]}});
        writeln!(stream, "{auth}").unwrap();
        let mut reply = String::new();
        reader.read_line(&mut reply).unwrap();
        let reply: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(reply["result"], json!({"hand": said["hand"]}), "{reply}");
        Self { stream, reader }
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        writeln!(self.stream, "{request}").unwrap();
        let mut reply = String::new();
        self.reader.read_line(&mut reply).unwrap();
        serde_json::from_str(&reply).unwrap()
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        let reply = self.ask(method, params);
        assert!(reply.get("error").is_none(), "{method} failed: {reply}");
        reply["result"].clone()
    }

    fn refused(&mut self, method: &str, params: Value, code: &str) -> String {
        let reply = self.ask(method, params);
        assert_eq!(reply["error"]["data"]["code"], code, "{method}: {reply}");
        reply["error"]["message"].as_str().unwrap_or_default().to_owned()
    }
}

fn x_of(answer: &Value) -> Value {
    answer["components"]["Transform"]["x"].clone()
}

fn player_x(params: Value) -> Value {
    let mut asked = json!({"entity": "player", "component": "Transform"});
    asked.as_object_mut().unwrap().extend(params.as_object().unwrap().clone());
    asked
}

fn set_x(x: f64) -> Value {
    json!({"entity": "player", "component": "Transform", "field": "x", "value": x})
}

#[test]
fn a_copy_stepped_as_the_game_is_has_its_checksum_at_every_step() {
    for workers in ["1", "4"] {
        for name in ["2d", "ballast", "platformer", "space"] {
            let game = fixture(&format!("lockstep_{name}_{workers}"), name);
            let mut served = Served::with(&game, &[("FROST_PHYSICS_WORKERS", workers)]);
            // One made at the start, one from the game part way through its recording.
            let first = served.call("copy.make", json!({"name": "first"}));
            assert_eq!(first["base"]["step"], 0, "{first}");
            let at = served.call("game.seek", json!({"step": 90}));
            let later = served.call("copy.make", json!({"name": "later"}));
            assert_eq!(
                (&later["base"]["step"], &later["base"]["checksum"]),
                (&json!(90), &at["checksum"]),
                "{name}"
            );
            served.call("game.seek", json!({"copy": "first", "step": 90}));
            for step in 91..=240 {
                let game = served.call("game.seek", json!({"step": step}))["checksum"].clone();
                for copy in ["first", "later"] {
                    let there = served.call("game.seek", json!({"copy": copy, "step": step}));
                    assert_eq!(
                        there["checksum"], game,
                        "{name} with {workers} workers: {copy} at step {step}"
                    );
                }
            }
            // On held input too, stepped from where each stands.
            if let Some(asked) =
                served_action(name).map(|action| json!({"player": 0, "action": action, "value": 1.0}))
            {
                served.call("input.set", asked.clone());
                let mut copied = asked;
                copied["copy"] = json!("later");
                served.call("input.set", copied);
            }
            for _ in 0..30 {
                let game = served.call("game.step", json!({}))["checksum"].clone();
                let there = served.call("game.step", json!({"copy": "later"}))["checksum"].clone();
                assert_eq!(there, game, "{name} with {workers} workers, on held input");
            }
        }
    }
}

/// An input action a fixture has: the 3D one has none.
fn served_action(name: &str) -> Option<&'static str> {
    match name {
        "2d" => Some("move_x"),
        "space" => None,
        _ => Some("move"),
    }
}

/// Everything asked of a copy in [`swept`]: every command of the catalogue but the
/// session's own (`copy.*`, `session.*`, `change.test`), most of them with parameters
/// that do something to the 2D fixture.
fn sweep() -> Vec<(&'static str, Value)> {
    let listed = Command::new(env!("CARGO_BIN_EXE_frost")).arg("protocol").output().unwrap();
    let names: Vec<String> = String::from_utf8(listed.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| line.split(' ').next().map(str::to_owned))
        .collect();
    let given: Vec<(&str, Value)> = vec![
        ("game.step", json!({"steps": 30})),
        ("game.seek", json!({"step": 200})),
        ("game.time", json!({"rate": 0.5})),
        ("game.restore", json!({"id": 1})),
        ("game.forget", json!({"id": 1})),
        ("game.try", json!({"inputs": [{"steps": 10, "move_x": 1}], "keep": true})),
        ("tuning.set", json!({"name": "jump", "value": 1})),
        ("input.set", json!({"player": 0, "action": "move_x", "value": 1.0})),
        ("world.get", json!({"entity": "player"})),
        (
            "world.series",
            json!({"entity": "player", "component": "Transform", "field": "x", "from": 0, "to": 60}),
        ),
        ("world.query", json!({"with": ["Player"]})),
        ("world.set", set_x(300.0)),
        ("world.spawn", json!({"name": "extra", "components": {"Transform": {"x": 1, "y": 2}}})),
        ("world.move", json!({"entity": "extra", "under": "player"})),
        ("world.despawn", json!({"entity": "note_1"})),
        ("world.insert", json!({"entity": "player", "component": "Note"})),
        ("world.remove", json!({"entity": "player", "component": "Note"})),
        ("world.apply", json!({"writes": [{"command": "world.set", "params": set_x(310.0)}]})),
        ("scene.load", json!({"name": "demo.toml"})),
        ("script.reload", json!({"name": "demo.luau", "source": "function step(dt) end"})),
        ("save.set", json!({"slot": "best", "data": {"time": 1}})),
        ("project.add", json!({"kind": "script", "name": "extra.luau"})),
        ("project.remove", json!({"kind": "script", "name": "extra.luau"})),
        ("project.refs", json!({"file": "demo.luau"})),
        ("project.rename", json!({"from": "demo.luau", "to": "moved.luau"})),
        ("frame.capture", json!({"width": 96, "height": 54})),
        ("frame.at", json!({"x": 10, "y": 10})),
        ("frame.in", json!({"x": 0, "y": 0, "w": 50, "h": 50})),
        ("ui.focus", json!({"entity": "player"})),
        ("blame.value", json!({"entity": "player", "component": "Transform", "field": "x"})),
        ("blame.entity", json!({"entity": "player"})),
        ("blame.gone", json!({"name": "note_1"})),
        ("blame.pixel", json!({"x": 10, "y": 10})),
        ("events.since", json!({"step": 0})),
        ("assets.from", json!({"path": "demo.luau"})),
        ("assets.cooked", json!({"path": "demo.luau"})),
        ("graph.uses", json!({"kind": "thing", "name": "player"})),
        ("script.complete", json!({"file": "moved.luau", "line": 1, "column": 1})),
    ];
    let mut asked = Vec::new();
    for name in &names {
        if name.starts_with("copy.") || name.starts_with("session.") || name == "change.test" {
            continue;
        }
        let name: &'static str = Box::leak(name.clone().into_boxed_str());
        let params =
            given.iter().find(|(known, _)| *known == name).map_or(json!({}), |(_, params)| params.clone());
        asked.push((name, params));
        // A change, and its undo and redo, once it was made.
        if name == "project.rename" {
            asked.extend([("project.undo", json!({})), ("project.redo", json!({}))]);
        }
        if name == "game.snapshot" {
            asked.push(("game.snapshot", json!({})));
        }
    }
    asked
}

/// What the person's game is, read without changing it, as `plain` keeps it: the same
/// questions in the same order whatever was asked of copies before them.
fn looked(served: &mut Served) -> Vec<Value> {
    let asked: [(&str, Value); 11] = [
        ("game.info", json!({})),
        ("world.checksum", json!({})),
        ("world.get", json!({"entity": "player"})),
        ("input.history", json!({})),
        ("log.since", json!({})),
        ("events.since", json!({"step": 0})),
        ("save.list", json!({})),
        ("session.hands", json!({})),
        ("game.seek", json!({"step": 450})),
        ("game.restore", json!({"id": 1})),
        ("game.snapshot", json!({})),
    ];
    asked.into_iter().map(|(method, params)| plain(&served.ask(method, params))).collect()
}

/// A reply less what took how long.
fn plain(reply: &Value) -> Value {
    let mut reply = reply.clone();
    reply.as_object_mut().unwrap().remove("id");
    for timed in ["ms", "since", "seconds", "took"] {
        if let Some(result) = reply["result"].as_object_mut() {
            result.remove(timed);
        }
    }
    if let Some(cooked) = reply["result"].get_mut("cooked").and_then(Value::as_object_mut) {
        cooked.remove("ms");
    }
    reply
}

/// The 2D fixture served twice: both times the game is moved, kept and a copy made, and
/// then every command is sent in that copy in one of them only. Answers what the game
/// looked like after, in each, and its files before and after.
#[allow(clippy::type_complexity)]
fn swept(test: &str) -> ((Vec<Value>, Vec<Value>), (Vec<(PathBuf, Vec<u8>)>, Vec<(PathBuf, Vec<u8>)>)) {
    let game = fixture(test, "2d");
    let folder = game.parent().unwrap().to_owned();
    let files = bytes_of(&folder);
    let mut seen = Vec::new();
    for sweeping in [true, false] {
        let mut served = Served::start(&game);
        served.call("game.seek", json!({"step": 100}));
        served.call("game.snapshot", json!({}));
        served.call("game.seek", json!({"step": 120}));
        served.call("copy.make", json!({"name": "sweep"}));
        if sweeping {
            for (method, mut params) in sweep() {
                params["copy"] = json!("sweep");
                let reply = served.ask(method, params);
                if method.starts_with("debug.") {
                    assert_eq!(reply["error"]["data"]["code"], "E0475", "{method}: {reply}");
                }
                assert!(reply.get("result").is_some() || reply.get("error").is_some(), "{method}: {reply}");
            }
            // The copy took its changes: a script renamed in its folder, a scene loaded.
            let copy = &served.call("copy.list", json!({}))["copies"][0];
            assert_eq!(copy["copy"], "sweep", "{copy}");
            assert!(copy["files"].as_array().is_some_and(|files| !files.is_empty()), "{copy}");
        }
        seen.push(looked(&mut served));
        drop(served);
        // The copy's folder stays when the session ends; the next is made afresh.
        fs::remove_dir_all(folder.join(".frost/copies")).unwrap();
    }
    let after = bytes_of(&folder);
    let mut seen = seen.into_iter();
    ((seen.next().unwrap(), seen.next().unwrap()), (files, after))
}

#[test]
fn nothing_a_copy_does_moves_the_game() {
    let ((swept, untouched), _) = swept("nothing_moves");
    for (swept, untouched) in swept.iter().zip(&untouched) {
        assert_eq!(swept, untouched);
    }
}

#[test]
fn the_person_s_files_are_byte_for_byte_after_any_copy_command() {
    let (_, (before, after)) = swept("byte_for_byte");
    assert_eq!(before.len(), after.len());
    for ((path, was), (_, is)) in before.iter().zip(&after) {
        assert!(was == is, "{} changed", path.display());
    }
}

#[test]
fn a_hand_s_token_is_its_copy_whatever_it_says() {
    let game = fixture("token", "2d");
    let mut served = Served::start(&game);
    let made = served.call("copy.make", json!({"name": "lane", "for": "lane 1", "about": "a faster player"}));
    assert_eq!((&made["copy"], &made["hand"]), (&json!("lane"), &json!(1)), "{made}");
    let file = made["file"].as_str().unwrap().to_owned();
    let port = served.port();
    let mut hand = Hand::join(port, &file);
    // Before it says anything, its writes are its copy's.
    hand.call("world.set", set_x(301.0));
    assert_eq!(x_of(&hand.call("world.get", player_x(json!({})))), 301.0);
    assert_eq!(x_of(&served.call("world.get", player_x(json!({})))), 120.0, "the person's game is as it was");
    assert_eq!(x_of(&served.call("world.get", player_x(json!({"copy": "lane"})))), 301.0);
    // Under any name it says, the owner's or another's, it is the copy's hand.
    assert_eq!(hand.call("session.hello", json!({"who": "Ana", "kind": "person"}))["hand"], 1);
    hand.call("game.step", json!({"steps": 10}));
    let blamed = {
        hand.call("blame.on", json!({}));
        hand.call("world.set", set_x(302.0));
        hand.call("blame.value", json!({"entity": "player", "component": "Transform", "field": "x"}))
    };
    assert!(blamed.to_string().contains("\"hand\":1"), "the copy's writes name the hand: {blamed}");
    assert_eq!(served.call("game.info", json!({}))["step"], 0, "only the copy stepped");
    // On a new connection too.
    let mut again = Hand::join(port, &file);
    assert_eq!(x_of(&again.call("world.get", player_x(json!({})))), 302.0);
    // Its mode is trial, as the editor gives a new copy's hand; planning, it reads in its copy.
    let hands = served.call("session.hands", json!({}));
    assert_eq!(hands["hands"][0]["mode"], "trial", "{hands}");
    served.call("session.mode", json!({"hand": 1, "mode": "plan"}));
    again.refused("world.set", set_x(303.0), "E0447");
    assert_eq!(x_of(&again.call("world.get", player_x(json!({})))), 302.0);
    // Listed with its hand and what it was made for.
    let listed = &served.call("copy.list", json!({}))["copies"][0];
    assert_eq!(
        (&listed["hand"], &listed["who"], &listed["about"], &listed["mode"], &listed["step"]),
        (&json!(1), &json!("Ana"), &json!("a faster player"), &json!("plan"), &json!(10)),
        "{listed}"
    );
    // Dropped, its hand acts nowhere: never in the person's game.
    served.call("session.mode", json!({"hand": 1, "mode": "trial"}));
    let dropped = served.call("copy.drop", json!({"copy": "lane"}));
    assert_eq!((&dropped["dropped"], &dropped["copies"]), (&json!("lane"), &json!(0)), "{dropped}");
    assert!(!Path::new(made["folder"].as_str().unwrap()).exists(), "its folder is gone");
    let said = hand.refused("world.set", set_x(304.0), "E0473");
    assert!(said.contains("was dropped"), "{said}");
    assert_eq!(x_of(&served.call("world.get", player_x(json!({})))), 120.0);
    served.refused("copy.make", json!({"name": "lane"}), "E0476");
}

#[test]
fn a_copy_s_hand_cannot_name_another_copy() {
    let game = fixture("another", "2d");
    let mut served = Served::start(&game);
    let said = served.refused("game.step", json!({"copy": "mine"}), "E0473");
    assert!(said.contains("this game has none"), "{said}");
    let file =
        served.call("copy.make", json!({"name": "mine", "for": "a"}))["file"].as_str().unwrap().to_owned();
    served.call("copy.make", json!({"name": "theirs"}));
    let mut hand = Hand::join(served.port(), &file);
    let said = hand.refused(
        "world.set",
        json!({"copy": "theirs", "entity": "player", "component": "Transform", "field": "x", "value": 1}),
        "E0474",
    );
    assert!(said.contains("this hand is in the copy \"mine\""), "{said}");
    hand.refused("copy.drop", json!({"copy": "theirs"}), "E0474");
    hand.refused("change.test", json!({"says": [], "copy": "theirs"}), "E0474");
    hand.refused("copy.make", json!({"name": "more"}), "E0474");
    // Its own, named or not, is its own; every copy is listed for it.
    hand.call(
        "world.set",
        json!({"copy": "mine", "entity": "player", "component": "Transform", "field": "x", "value": 7}),
    );
    assert_eq!(x_of(&served.call("world.get", player_x(json!({"copy": "mine"})))), 7.0);
    assert_eq!(x_of(&served.call("world.get", player_x(json!({"copy": "theirs"})))), 120.0);
    assert_eq!(hand.call("copy.list", json!({}))["copies"].as_array().unwrap().len(), 2);
    // A name that is no copy is said with the copies there are; a debugger is not for a copy.
    let said = served.refused("game.step", json!({"copy": "nobody"}), "E0473");
    assert!(said.contains("there are mine, theirs"), "{said}");
    served.refused("debug.attach", json!({"copy": "mine"}), "E0475");
    hand.refused("debug.attach", json!({}), "E0475");
    // And it drops its own.
    assert_eq!(hand.call("copy.drop", json!({}))["dropped"], "mine");
}

#[test]
fn a_copy_is_not_made_for_a_hand_that_works_in_another() {
    let game = fixture("for_another", "2d");
    let mut served = Served::start(&game);
    let file =
        served.call("copy.make", json!({"name": "mine", "for": "Ana"}))["file"].as_str().unwrap().to_owned();
    let said = served.refused("copy.make", json!({"name": "second", "for": "Ana"}), "E0480");
    assert!(said.contains("the copy \"mine\""), "{said}");
    assert!(!game.with_file_name(".frost/copies/second").exists(), "no folder was made");
    assert_eq!(served.call("copy.list", json!({}))["copies"].as_array().unwrap().len(), 1);
    // The hand is still in its own copy, and acts there.
    let mut hand = Hand::join(served.port(), &file);
    hand.call("world.set", set_x(7.0));
    assert_eq!(x_of(&served.call("world.get", player_x(json!({"copy": "mine"})))), 7.0);
    assert_eq!(x_of(&served.call("world.get", player_x(json!({})))), 120.0);
    // Once its copy is dropped the hand is in none, and may be made another.
    served.call("copy.drop", json!({"copy": "mine"}));
    served.call("copy.make", json!({"name": "second", "for": "Ana"}));
}

/// The 2D fixture's script with the run made faster: `run_speed = 240` is how fast it runs.
fn faster(script: &str) -> String {
    let changed = script.replacen("run_speed = 240", "run_speed = 300", 1);
    assert_ne!(changed, script, "the 2D fixture no longer says its speed as this test reads it");
    changed
}

#[test]
fn a_script_saved_in_a_copy_s_folder_is_swapped_there_and_nowhere_else() {
    let game = fixture("script", "2d");
    let mut served = Served::start(&game);
    served.call("game.seek", json!({"step": 60}));
    let folder = PathBuf::from(served.call("copy.make", json!({"name": "fast"}))["folder"].as_str().unwrap());
    let script = fs::read_to_string(folder.join("demo.luau")).unwrap();
    fs::write(folder.join("demo.luau"), faster(&script)).unwrap();
    // Taken in at the copy's next command: swapped, where it stands, its state kept.
    let reloads = served.call("script.reloads", json!({"copy": "fast"}));
    assert_eq!(reloads["reloads"][0]["script"], "demo.luau", "{reloads}");
    assert_eq!(reloads["reloads"][0]["step"], 60, "{reloads}");
    let line = script.lines().position(|line| line.contains("run_speed = 240")).unwrap() + 1;
    let listed = &served.call("copy.list", json!({}))["copies"][0];
    assert_eq!(
        (&listed["last_change"]["name"], &listed["last_change"]["line"], &listed["step"]),
        (&json!("demo.luau"), &json!(line), &json!(60)),
        "{listed}"
    );
    assert_eq!(listed["files"], json!([{"path": "demo.luau", "line": line, "added": 1, "removed": 1}]));
    // The copy runs faster from there; the person's game does not, and swapped nothing.
    let copy = served.call("game.seek", json!({"copy": "fast", "step": 90}));
    let game = served.call("game.seek", json!({"step": 90}));
    assert_ne!(copy["checksum"], game["checksum"]);
    assert_eq!(served.call("script.reloads", json!({}))["reloads"], json!([]));
    assert!(served.call("game.seek", json!({"step": 90}))["checksum"] == game["checksum"]);
}

#[test]
fn a_scene_saved_in_a_copy_s_folder_is_taken_into_that_copy_alone() {
    let game = fixture("scene", "2d");
    let mut served = Served::start(&game);
    served.call("game.seek", json!({"step": 60}));
    let folder =
        PathBuf::from(served.call("copy.make", json!({"name": "moved"}))["folder"].as_str().unwrap());
    let scene = fs::read_to_string(folder.join("demo.toml")).unwrap();
    let moved = scene.replacen("Transform = { x = 120, y = 118 }", "Transform = { x = 400, y = 118 }", 1);
    assert_ne!(moved, scene);
    fs::write(folder.join("demo.toml"), &moved).unwrap();
    let info = served.call("game.info", json!({"copy": "moved"}));
    assert_eq!(info["step"], 60, "a value written into the copy where it stands: {info}");
    assert_eq!(x_of(&served.call("world.get", player_x(json!({"copy": "moved"})))), 400.0);
    assert_eq!(served.call("game.info", json!({}))["step"], 60, "the person's game stands where it stood");
    assert_eq!(
        x_of(&served.call("world.get", player_x(json!({})))),
        x_of(&served.call("world.get", player_x(json!({}))))
    );
    let listed = &served.call("copy.list", json!({}))["copies"][0];
    assert_eq!(listed["last_change"]["name"], "demo.toml", "{listed}");
    // A thing added to the copy's scene loads that copy again from its files.
    fs::write(folder.join("demo.toml"), format!("{moved}\n[added]\nTransform = {{ x = 1, y = 1 }}\n"))
        .unwrap();
    assert_eq!(served.call("game.info", json!({"copy": "moved"}))["step"], 0, "loaded again from its files");
    assert_eq!(served.call("game.info", json!({}))["step"], 60, "the person's game stands where it stood");
}

#[test]
fn a_seek_in_a_copy_is_the_recording_on_the_copy_s_files() {
    let game = fixture("seek", "2d");
    let mut served = Served::start(&game);
    let folder = PathBuf::from(
        served.call("copy.make", json!({"name": "fast", "at": 30}))["folder"].as_str().unwrap(),
    );
    fs::write(folder.join("demo.luau"), faster(&fs::read_to_string(folder.join("demo.luau")).unwrap()))
        .unwrap();
    served.call("game.step", json!({"copy": "fast", "steps": 5}));
    let there = served.call("game.seek", json!({"copy": "fast", "step": 300}));
    // What `frost run` makes of the copy's folder, and of the game's.
    let run = |game: &Path| {
        let ran = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["run", "--headless", "--steps", "300", game.to_str().unwrap()])
            .output()
            .unwrap();
        let printed = String::from_utf8(ran.stdout).unwrap();
        printed.lines().find_map(|line| line.strip_prefix("world checksum: ")).unwrap().to_owned()
    };
    assert_eq!(there["checksum"], run(&folder.join("game.toml")));
    assert_ne!(there["checksum"], run(&game));
    assert_eq!(served.call("game.seek", json!({"step": 300}))["checksum"], run(&game));
}

#[test]
fn a_copy_s_changes_are_tested_alone_and_with_another_s() {
    let game = fixture("tested", "2d");
    let mut served = Served::start(&game);
    let fast = PathBuf::from(
        served.call("copy.make", json!({"name": "fast", "for": "Ana's"}))["folder"].as_str().unwrap(),
    );
    let still = PathBuf::from(served.call("copy.make", json!({"name": "still"}))["folder"].as_str().unwrap());
    let script = fs::read_to_string(fast.join("demo.luau")).unwrap();
    fs::write(fast.join("demo.luau"), faster(&script)).unwrap();
    // Alone, it differs where it says.
    let alone = served.call("change.test", json!({"says": ["Transform", "Rect", "Note", "Player", "state:demo.luau", "entities", "names"], "copy": "fast"}));
    assert_eq!(alone["passes"], true, "{alone}");
    let line = script.lines().position(|line| line.contains("run_speed = 240")).unwrap() + 1;
    assert_eq!(
        alone["hands"],
        json!([{"copy": "fast", "who": "Ana's", "lines": [{"path": "demo.luau", "from": line, "to": line}]}])
    );
    let listed = served.call("copy.list", json!({}));
    let kept = &listed["copies"][0];
    assert_eq!(
        kept["says"],
        json!(["Transform", "Rect", "Note", "Player", "state:demo.luau", "entities", "names"]),
        "{kept}"
    );
    assert_eq!(kept["test"]["passes"], true, "{kept}");
    assert!(kept["test"]["first"].as_array().is_some_and(|first| !first.is_empty()), "{kept}");
    // Its hand tests its own without naming it.
    let mut hand = Hand::join(served.port(), &kept_file(&game, 1));
    let own = hand.call(
        "change.test",
        json!({"says": ["Transform", "Rect", "Note", "Player", "state:demo.luau", "entities", "names"]}),
    );
    assert_eq!(own["passes"], true, "{own}");
    // A copy that changed nothing under it changes nothing; named in with, by its name.
    let scene = fs::read_to_string(still.join("demo.toml")).unwrap();
    fs::write(
        still.join("demo.toml"),
        scene.replacen("Transform = { x = 640, y = 172 }", "Transform = { x = 700, y = 172 }", 1),
    )
    .unwrap();
    let together = served.call("change.test", json!({"says": ["Transform", "Rect", "Note", "Player", "state:demo.luau", "entities", "names"], "copy": "fast", "with": [{"copy": "still"}]}));
    assert_eq!(together["on"], json!({"landing": 0, "with": ["still"]}), "{together}");
    assert_eq!(together["hands"][0]["copy"], "still", "{together}");
    assert_eq!(together["hands"][1]["copy"], "fast", "{together}");
    // Its own test of the platform moved fails where the platform differs, not said.
    let moved = served.call("change.test", json!({"says": [], "copy": "still"}));
    assert_eq!(moved["passes"], false, "{moved}");
    assert!(moved["line"].as_str().unwrap().contains("platform"), "{moved}");
}

/// The join file written for hand `hand` beside the session's.
fn kept_file(game: &Path, hand: u32) -> String {
    game.with_file_name(format!("session.json.hand{hand}")).to_str().unwrap().to_owned()
}

/// Repeated samples tolerate scheduling delays, with an early exit on success.
/// Prints the load, and fails past three times the design's budgets: a copy of Ballast made in
/// under 25 ms; a command answered by a copy about as fast as by the game; the game's
/// step as fast with six copies stepping beside it as alone.
#[test]
#[ignore = "a timing: run it in a release build on a quiet machine"]
fn making_a_copy_and_a_command_to_one_are_within_three_times_their_budget() {
    let load =
        Command::new("uptime").output().map(|ran| String::from_utf8_lossy(&ran.stdout).trim().to_owned());
    println!("load: {}", load.unwrap_or_default());
    let game = fixture("timed", "ballast");
    let mut served = Served::start(&game);
    served.call("game.seek", json!({"step": 400}));
    let mut made = Vec::new();
    for n in 0..7 {
        let started = Instant::now();
        let copy = served.call("copy.make", json!({"name": format!("c{n}")}));
        made.push((copy["ms"].as_f64().unwrap(), started.elapsed().as_secs_f64() * 1000.0));
        if made.last().unwrap().0 < 3.0 * 25.0 {
            break;
        }
    }
    made.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (ms, wall) = made[0];
    println!("copy.make of Ballast at step 400: {ms:.2} ms in the engine (best of at most 7; least {:.2}, most {:.2}), {wall:.2} ms with the pipe; budget 25 ms", made[0].0, made.last().unwrap().0);
    // One command, the game's and a copy's: the router's cost.
    let mut round = |copy: Option<&str>, limit: f64| {
        let mut times = Vec::new();
        for _ in 0..200 {
            let params = copy.map_or(json!({}), |copy| json!({"copy": copy}));
            let started = Instant::now();
            served.call("world.checksum", params);
            times.push(started.elapsed().as_secs_f64() * 1000.0);
            if *times.last().unwrap() < limit {
                break;
            }
        }
        times.sort_by(f64::total_cmp);
        times[0]
    };
    // Calibrate with the minimum: an unusually slow reference must not hide routing work.
    let here = round(None, f64::NEG_INFINITY);
    let there = round(Some("c0"), 3.0 * here.max(0.1));
    println!(
        "world.checksum: {here:.3} ms from the game, {there:.3} ms from a copy (best of at most 200, with the pipe)"
    );
    // The game's step, alone and with six copies stepping on threads of their own.
    let stepped = |served: &mut Served, limit: f64| {
        let mut times = Vec::new();
        for _ in 0..60 {
            let started = Instant::now();
            served.call("game.step", json!({"steps": 10}));
            times.push(started.elapsed().as_secs_f64() * 1000.0 / 10.0);
            if *times.last().unwrap() < limit {
                break;
            }
        }
        times.sort_by(f64::total_cmp);
        times[0]
    };
    let alone = stepped(&mut served, f64::NEG_INFINITY);
    let port = served.port();
    let busy = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let mut stepping = Vec::new();
    for n in 1..7 {
        let file = served.call("copy.make", json!({"name": format!("h{n}"), "for": format!("h{n}")}))["file"]
            .as_str()
            .unwrap()
            .to_owned();
        let busy = busy.clone();
        stepping.push(std::thread::spawn(move || {
            let mut hand = Hand::join(port, &file);
            while busy.load(std::sync::atomic::Ordering::Relaxed) {
                hand.call("game.step", json!({"steps": 60}));
            }
        }));
    }
    std::thread::sleep(Duration::from_millis(200));
    let beside = stepped(&mut served, 3.0 * alone);
    busy.store(false, std::sync::atomic::Ordering::Relaxed);
    stepping.into_iter().for_each(|thread| thread.join().unwrap());
    println!("the game's step: {alone:.3} ms alone, {beside:.3} ms with six copies stepping (best of at most 60 calls of 10 steps, with the pipe)");
    assert!(ms < 3.0 * 25.0, "copy.make took {ms:.2} ms, past three times 25 ms");
    assert!(there < 3.0 * here.max(0.1), "a copy answered in {there:.3} ms, the game in {here:.3} ms");
    assert!(
        beside < 3.0 * alone,
        "the game's step went from {alone:.3} ms to {beside:.3} ms with six copies stepping"
    );
}

#[test]
fn a_file_taken_away_in_a_copy_is_taken_away_in_its_test() {
    let game = fixture("taken_away", "2d");
    let mut served = Served::start(&game);
    let folder = PathBuf::from(served.call("copy.make", json!({"name": "less"}))["folder"].as_str().unwrap());
    fs::remove_file(folder.join("demo.luau")).unwrap();
    // The project file still names it: without it the copy's game does not load, and the
    // person's file is not read in its place.
    let tested = served.call("change.test", json!({"says": [], "copy": "less"}));
    assert_eq!(tested["passes"], false, "{tested}");
    assert_eq!(tested["stages"][0]["name"], "loads", "{tested}");
    assert_eq!(tested["stages"][0]["passes"], false, "{tested}");
    assert!(tested["line"].as_str().unwrap().contains("demo.luau"), "{tested}");
    assert_eq!(
        tested["hands"],
        json!([{"copy": "less", "who": null, "lines": [{"path": "demo.luau", "from": null, "to": null, "gone": true}]}]),
        "{tested}"
    );
    let listed = &served.call("copy.list", json!({}))["copies"][0];
    let lines = fs::read_to_string(game.with_file_name("demo.luau")).unwrap().lines().count();
    assert_eq!(listed["files"], json!([{"path": "demo.luau", "line": 1, "added": 0, "removed": lines}]));
}

#[test]
fn a_copy_busy_with_a_long_command_is_listed_from_where_it_last_stood() {
    let game = fixture("busy", "ballast");
    let mut served = Served::start(&game);
    let file =
        served.call("copy.make", json!({"name": "long", "for": "long"}))["file"].as_str().unwrap().to_owned();
    let mut hand = Hand::join(served.port(), &file);
    hand.call("game.step", json!({"steps": 5}));
    // Thirty thousand steps of Ballast: a second or more, asked and not yet read.
    let request = json!({"jsonrpc": "2.0", "id": 2, "method": "game.step", "params": {"steps": 30000}});
    writeln!(hand.stream, "{request}").unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let started = Instant::now();
    let listed = served.call("copy.list", json!({}));
    let waited = started.elapsed();
    let copy = &listed["copies"][0];
    assert_eq!((&copy["busy"], &copy["step"]), (&json!(true), &json!(5)), "{listed}");
    // The person's game answers meanwhile too.
    assert_eq!(served.call("game.info", json!({}))["step"], 0);
    let mut reply = String::new();
    hand.reader.read_line(&mut reply).unwrap();
    let stepped: Value = serde_json::from_str(&reply).unwrap();
    assert_eq!(stepped["result"]["step"], 30005, "{stepped}");
    assert!(waited < started.elapsed(), "copy.list answered before the copy was done");
    let copy = &served.call("copy.list", json!({}))["copies"][0];
    assert_eq!((&copy["busy"], &copy["step"]), (&json!(false), &json!(30005)), "{copy}");
}
