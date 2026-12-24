//! The Stage (`copy.stage`, `copy: "stage"`) through `frost serve` on its standard streams: three
//! copies' saves on one live world at the next ask, which plays on from where it stood; what it
//! shows is what landing them in turn writes; and, by hand, how long a save takes to be there.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

struct Served {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    id: u64,
}

impl Served {
    fn start(game: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["serve", game.to_str().unwrap()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (input, output) = (child.stdin.take(), BufReader::new(child.stdout.take().unwrap()));
        Self { child, input, output, id: 0 }
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        let reply = self.ask(method, params);
        assert!(reply.get("error").is_none(), "{method} failed: {reply}");
        reply["result"].clone()
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        let request = json!({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params});
        writeln!(self.input.as_mut().unwrap(), "{request}").unwrap();
        let mut reply = String::new();
        self.output.read_line(&mut reply).unwrap();
        serde_json::from_str(&reply).unwrap_or_else(|_| panic!("{method}: no reply: {reply:?}"))
    }

    /// A copy that follows the Stage.
    fn follower(&mut self, name: &str) -> PathBuf {
        let made = self.call("copy.make", json!({"name": name, "follow": true}));
        PathBuf::from(made["folder"].as_str().unwrap())
    }

    /// Has the Stage take in every save, and the copy `name` be given them.
    fn give(&mut self, name: &str) {
        self.call("copy.stage", json!({}));
        self.call("game.info", json!({"copy": name}));
    }

    fn copy(&mut self, name: &str) -> PathBuf {
        PathBuf::from(self.call("copy.make", json!({"name": name}))["folder"].as_str().unwrap())
    }

    fn field(&mut self, copy: Option<&str>, entity: &str, component: &str, field: &str) -> f64 {
        let mut params = json!({"entity": entity, "component": component});
        if let Some(copy) = copy {
            params["copy"] = json!(copy);
        }
        self.call("world.get", params)["components"][component][field].as_f64().unwrap()
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        drop(self.input.take());
        let _ = self.child.wait();
    }
}

/// Has the file say `now` where it said `was`.
fn save(file: &Path, was: &str, now: &str) {
    let text = fs::read_to_string(file).unwrap();
    assert!(text.contains(was), "{}: no {was:?}", file.display());
    fs::write(file, text.replacen(was, now, 1)).unwrap();
}

/// A ball that goes right, a lamp that counts and a gate, its run written.
fn made(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("stage_{test}"));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let scene = "[ball]\nTransform = { x = 0, y = 270 }\nRect = { w = 64, h = 64 }\n\n[gate]\nTransform = { x = 1000, y = 0 }\nRect = { w = 8, h = 90 }\n\n[lamp]\nTransform = { x = 0, y = 0 }\n";
    let script = "function speed()\n    return 1\nend\n\nfunction glow(lamp)\n    set(lamp, \"Transform\", \"y\", 1)\nend\n\nfunction step(dt)\n    local ball = find(\"ball\")\n    set(ball, \"Transform\", \"x\", get(ball, \"Transform\", \"x\") + speed())\n    glow(find(\"lamp\"))\nend\n";
    let project = "scene = \"s.toml\"\nscripts = [\"go.luau\"]\nreplay = { steps = 120, checksum = \"0000000000000000\" }\n";
    for (name, text) in [("game.toml", project), ("s.toml", scene), ("go.luau", script)] {
        fs::write(folder.join(name), text).unwrap();
    }
    let game = folder.join("game.toml");
    let wrote = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["test", "--write", game.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(wrote.status.success(), "{}", String::from_utf8_lossy(&wrote.stdout));
    game
}

#[test]
fn three_copies_saves_are_on_the_stage_at_the_next_ask_and_are_what_landing_them_writes() {
    let game = made("three");
    let home = game.parent().unwrap().to_owned();
    let mut served = Served::start(&game);
    let (a, b, c) = (served.copy("a"), served.copy("b"), served.copy("c"));
    served.call("game.step", json!({"copy": "stage", "steps": 30}));
    assert_eq!(served.field(Some("stage"), "ball", "Transform", "x"), 30.0);

    save(&a.join("s.toml"), "w = 8, h = 90", "w = 8, h = 45");
    save(&b.join("go.luau"), "return 1", "return 2");
    save(&c.join("go.luau"), "\"y\", 1", "\"y\", 9");
    // The next command on it, whichever it is, finds all three, and the world where it stood.
    assert_eq!(served.field(Some("stage"), "gate", "Rect", "h"), 45.0);
    let said = served.call("copy.stage", json!({}));
    assert_eq!(
        (&said["step"], &said["waits"], &said["under"]),
        (&json!(30), &json!([]), &json!([])),
        "{said}"
    );
    let of: Vec<&Value> = said["edits"].as_array().unwrap().iter().map(|edit| &edit["copy"]).collect();
    assert_eq!(of, ["a", "b", "c"], "{said}");
    served.call("game.step", json!({"copy": "stage", "steps": 5}));
    assert_eq!(served.field(Some("stage"), "ball", "Transform", "x"), 40.0);
    assert_eq!(served.field(Some("stage"), "lamp", "Transform", "y"), 9.0);
    assert_eq!(served.field(None, "ball", "Transform", "x"), 0.0, "the person's game never moved");

    // Landing them one after another writes what it shows, and leaves nothing of theirs on it.
    let stage = home.join(".frost/copies/stage");
    let read = |folder: &Path, name: &str| fs::read_to_string(folder.join(name)).unwrap();
    let shown = ["s.toml", "go.luau"].map(|name| read(&stage, name));
    for (copy, says) in [("a", "gate.Rect.h"), ("b", "ball.Transform.x"), ("c", "lamp.Transform.y")] {
        served.call("copy.rebase", json!({"copy": copy}));
        let landed = served.call("copy.land", json!({"copy": copy, "says": [says]}));
        assert_eq!(landed["landed"], true, "{landed}");
    }
    assert_eq!(["s.toml", "go.luau"].map(|name| read(&home, name)), shown);
    let after = served.call("copy.stage", json!({"after": said["n"]}));
    let what: Vec<&Value> = after["edits"].as_array().unwrap().iter().map(|edit| &edit["what"]).collect();
    assert_eq!(what, ["back", "back", "back"], "{after}");
    assert_eq!((&after["step"], &after["waits"]), (&json!(35), &json!([])), "{after}");
    for name in ["game.toml", "s.toml", "go.luau"] {
        assert_eq!(read(&stage, name), read(&home, name), "{name}");
    }
    assert!(!home.join(".frost/copies/stage.json").exists(), "it keeps no record");
    drop(served);
    assert!(!stage.exists(), "and goes with the session");
}

#[test]
fn a_copy_that_follows_lands_its_own_changes_alone_and_waits_for_what_they_are_made_on() {
    let game = made("follows");
    let home = game.parent().unwrap().to_owned();
    let mut served = Served::start(&game);
    let (a, b) = (served.follower("a"), served.follower("b"));
    let read = |folder: &Path, name: &str| fs::read_to_string(folder.join(name)).unwrap();
    save(&a.join("s.toml"), "h = 90", "h = 45");
    save(&a.join("go.luau"), "return 1", "return 2");
    served.give("b");
    assert_eq!(read(&b, "s.toml"), read(&a, "s.toml"));
    assert_eq!(read(&b, "go.luau"), read(&a, "go.luau"));
    save(&b.join("go.luau"), "\"y\", 1", "\"y\", 9");
    served.give("a");
    assert_eq!(read(&a, "go.luau"), read(&b, "go.luau"));

    // b's test plays its own change on the game as it is, and its landing writes that alone.
    let tested = served.call("change.test", json!({"copy": "b", "says": ["lamp.Transform.y"]}));
    assert_eq!(tested["passes"], true, "{tested}");
    let landed = served.call("copy.land", json!({"copy": "b", "says": ["lamp.Transform.y"]}));
    assert_eq!(landed["landed"], true, "{landed}");
    assert!(read(&home, "go.luau").contains("\"y\", 9") && read(&home, "go.luau").contains("return 1"));
    assert!(read(&home, "s.toml").contains("h = 90"));
    served.give("a");
    served.give("b");
    assert_eq!(read(&a, "go.luau"), read(&b, "go.luau"));

    // What b makes of a's change waits for a's to land.
    save(&b.join("s.toml"), "h = 45", "h = 30");
    let refused = served.ask("copy.land", json!({"copy": "b", "says": ["gate.Rect.h"]}));
    assert_eq!(refused["error"]["data"]["code"], "E0477", "{refused}");
    let why = refused["error"]["message"].as_str().unwrap();
    assert!(why.contains("land that one first"), "{why}");
    let says = json!(["ball.Transform.x", "gate.Rect.h"]);
    assert_eq!(served.call("copy.land", json!({"copy": "a", "says": says}))["landed"], true);
    // Over a value a landing said, as for any copy.
    let landed = served.call("copy.land", json!({"copy": "b", "says": ["gate.Rect.h!"]}));
    assert_eq!(landed["landed"], true, "{landed}");
    assert!(read(&home, "s.toml").contains("h = 30") && read(&home, "go.luau").contains("return 2"));

    // Served again it follows still, and its base says what is its own.
    save(&b.join("s.toml"), "w = 64", "w = 70");
    drop(served);
    let mut served = Served::start(&game);
    save(&a.join("go.luau"), "return 2", "return 4");
    served.give("b");
    assert!(read(&b, "go.luau").contains("return 4") && read(&b, "s.toml").contains("w = 70"));
    let rows = served.call("copy.list", json!({}));
    let row = rows["copies"].as_array().unwrap().iter().find(|row| row["copy"] == "b").unwrap().clone();
    assert_eq!((&row["follows"], row["files"].as_array().unwrap().len()), (&json!(true), 1), "{row}");
}

/// How long a save takes to be in the Stage's running world, with ten copies of Ballast: from the
/// save to the answer of the ask that found it.
#[test]
#[ignore = "a timing: run it in a release build on a quiet machine"]
fn how_long_a_save_takes_to_be_on_the_stage() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("stage_ballast");
    let _ = fs::remove_dir_all(&folder);
    copied(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ballast"), &folder);
    let mut served = Served::start(&folder.join("game.toml"));
    served.call("game.seek", json!({"step": 600}));
    let copies: Vec<PathBuf> = (0..10).map(|i| served.copy(&format!("c{i}"))).collect();
    let began = Instant::now();
    served.call("copy.stage", json!({}));
    println!(
        "ten copies of Ballast at step 600; the first ask, which makes the Stage: {:.1?}",
        began.elapsed()
    );
    let idle: Vec<Duration> = (0..20).map(|_| asked(&mut served).0).collect();
    println!("an ask that finds nothing new: {}", told(idle));

    let mut round = |what: &str, change: &dyn Fn(&Path, usize)| {
        let times = copies.iter().enumerate().map(|(i, copy)| {
            let before = asked(&mut served).1;
            change(copy, i);
            let (took, n) = asked(&mut served);
            assert!(n > before, "{what}: c{i}'s save was not found");
            took
        });
        println!("{what}: {}", told(times.collect()));
    };
    round("a field of a thing", &|copy, i| {
        save(&copy.join("room1.toml"), "Transform = { x = ", &format!("Transform = {{ x = {}", i + 1))
    });
    round("a function of the script", &|copy, i| {
        save(&copy.join("main.luau"), "\nfunction step", &format!("\n-- Seen by c{i}.\nfunction step"))
    });
    round("a thing added, which starts its game again and plays it to its step", &|copy, i| {
        let file = copy.join("room1.toml");
        let text = fs::read_to_string(&file).unwrap();
        fs::write(&file, format!("{text}\n[sign{i}]\nTransform = {{ x = {i}, y = 0 }}\n")).unwrap();
    });
    let said = served.call("copy.stage", json!({}));
    assert_eq!((&said["waits"], &said["step"]), (&json!([]), &json!(600)));

    // The same with ten that follow: from a save to another's folder and running game.
    let copies: Vec<PathBuf> = (0..10).map(|i| served.follower(&format!("f{i}"))).collect();
    (0..10).for_each(|i| served.give(&format!("f{i}")));
    // f0 only reads: nothing is given into a function a hand has changed itself.
    let times = (1..10).map(|i| {
        save(&copies[i].join("main.luau"), "\nfunction step", &format!("\n-- Seen by f{i}.\nfunction step"));
        let began = Instant::now();
        served.give("f0");
        let took = began.elapsed();
        let text = fs::read_to_string(copies[0].join("main.luau")).unwrap();
        assert!(text.contains(&format!("Seen by f{i}.")), "f0 was not given f{i}'s");
        took
    });
    println!(
        "from a save to the folder and the game of a copy that follows, beside ten that do not: {}",
        told(times.collect())
    );
}

/// An ask of the Stage: how long it took, and the number of the last edit.
fn asked(served: &mut Served) -> (Duration, u64) {
    let began = Instant::now();
    let said = served.call("copy.stage", json!({"limit": 1}));
    (began.elapsed(), said["n"].as_u64().unwrap())
}

fn told(mut times: Vec<Duration>) -> String {
    times.sort();
    format!("median {:.1?}, worst {:.1?} of {}", times[times.len() / 2], times[times.len() - 1], times.len())
}

fn copied(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let (from, to) = (entry.path(), to.join(entry.file_name()));
        match from.is_dir() {
            true => copied(&from, &to),
            false => drop(fs::copy(&from, &to).unwrap()),
        }
    }
}
