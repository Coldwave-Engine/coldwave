//! Keeping copies of the game: a copy parked (its game let go, its folder and one moment
//! kept) and woken by the next command that reaches it; the limits (16 live, 256 kept);
//! `copy.give`; a copy dropped while busy; copies, their bases and the landing log kept on
//! disk, found again when the game is served again; and no token of the session in any
//! copy's folder, whatever is done to it.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

/// Moves the ball right, `SPEED` a step; `extra` is put in after the move. Its first
/// lines are a comment, so two changes can be made on lines well apart.
fn go(speed: u32, extra: &str) -> String {
    format!(
        "-- The ball goes right.
--
-- Nothing else moves it.
local SPEED = {speed}

function step(dt)
    local ball = find(\"ball\")
    state.n = (state.n or 0) + 1
    local x = get(ball, \"Transform\", \"x\")
    set(ball, \"Transform\", \"x\", x + SPEED)
{extra}end
"
    )
}

/// From step 362 on, the ball moves one more a step.
const FASTER: &str = "    if state.n >= 362 then set(ball, \"Transform\", \"x\", x + SPEED + 1) end\n";

/// Turns the lamp once the ball is past the gate.
const LAMP: &str = "function step(dt)
    local past = get(find(\"ball\"), \"Transform\", \"x\") >= get(find(\"gate\"), \"Transform\", \"x\")
    if past then set(find(\"lamp\"), \"Rotation\", \"angle\", 90) end
end
";

const SCENE: &str = "[ball]\nTransform = { x = 0, y = 270 }\nRect = { w = 64, h = 64 }\n\n\
     [gate]\nTransform = { x = 1000, y = 0 }\n\n\
     [lamp]\nTransform = { x = 900, y = 500 }\nRotation = {}\nRect = { w = 8, h = 8 }\n";

const PROJECT: &str = "scene = \"s.toml\"
scripts = [\"go.luau\", \"lamp.luau\"]
shots = [{ name = \"mid\", step = 100 }, { name = \"late\", step = 500 }]
replay = { steps = 600, checksum = \"0000000000000000\" }
";

fn frost(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().unwrap()
}

/// A fresh game for a test: a ball that goes right, a gate it never reaches in the
/// recording's 600 steps, and a lamp that turns when it does; its run and its shots
/// written as `frost test --write` and `frost check --shots --write-shots` write them.
fn made(test: &str) -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("keeping_{test}"));
    let _ = fs::remove_dir_all(&root);
    let folder = root.join("game");
    fs::create_dir_all(&folder).unwrap();
    for (name, text) in
        [("game.toml", PROJECT), ("s.toml", SCENE), ("go.luau", &go(1, "")), ("lamp.luau", LAMP)]
    {
        fs::write(folder.join(name), text).unwrap();
    }
    let game = folder.join("game.toml");
    let game_path = game.to_str().unwrap();
    frost(&["test", "--write", game_path]);
    let shots = frost(&["check", "--shots", "--write-shots", game_path]);
    if String::from_utf8_lossy(&shots.stderr).contains("E0201") {
        println!("SKIPPED {test}: its game has shots, and this machine has no graphics adapter (E0201)");
        return None;
    }
    assert!(shots.status.success());
    Some(game)
}

/// A fixture copied into a folder of the test's own: its project file.
fn fixture(test: &str, name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("keeping_{test}"));
    let _ = fs::remove_dir_all(&root);
    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().flatten() {
            match entry.path().is_dir() {
                true => copy(&entry.path(), &to.join(entry.file_name())),
                false => drop(fs::copy(entry.path(), to.join(entry.file_name())).unwrap()),
            }
        }
    }
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name), &root);
    // What tests left in the fixture's own folder is not the game's.
    let _ = fs::remove_dir_all(root.join(".frost"));
    root.join("game.toml")
}

/// Every file under a folder, with its bytes, sorted.
fn every_file(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(at) = folders.pop() {
        let Ok(entries) = fs::read_dir(&at) else { continue };
        for entry in entries.flatten() {
            match entry.file_type().unwrap().is_dir() {
                true => folders.push(entry.path()),
                false => found.push((entry.path(), fs::read(entry.path()).unwrap())),
            }
        }
    }
    found.sort();
    found
}

/// The game served on standard streams (the owner) and on a port for hands.
struct Served {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    join: PathBuf,
    id: u64,
}

impl Served {
    fn start(game: &Path) -> Self {
        let join = game.with_file_name("session.json");
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["serve", game.to_str().unwrap(), "--join-file", join.to_str().unwrap()])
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

    /// A copy made with `params`, and its folder.
    fn copy(&mut self, params: Value) -> PathBuf {
        PathBuf::from(self.call("copy.make", params)["folder"].as_str().unwrap())
    }

    /// The copy named `name` as `copy.list` lists it.
    fn listed(&mut self, name: &str) -> Value {
        let listed = self.call("copy.list", json!({}));
        let copies = listed["copies"].as_array().unwrap();
        copies
            .iter()
            .find(|copy| copy["copy"] == name)
            .unwrap_or_else(|| panic!("no {name}: {listed}"))
            .clone()
    }

    fn port(&self) -> u16 {
        for _ in 0..500 {
            if let Ok(text) = fs::read_to_string(&self.join) {
                let said: Value = serde_json::from_str(&text).unwrap();
                return said["address"].as_str().unwrap().rsplit(':').next().unwrap().parse().unwrap();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no join file")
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

#[test]
fn a_parked_copy_woken_goes_on_as_it_would_have() {
    let game = fixture("woken", "ballast");
    let mut served = Served::start(&game);
    served.call("game.seek", json!({"step": 90}));
    served.copy(json!({"name": "parked"}));
    served.copy(json!({"name": "awake"}));
    for copy in ["parked", "awake"] {
        served.call("game.step", json!({"copy": copy, "steps": 30}));
    }
    let parked = served.call("copy.park", json!({"copy": "parked"}));
    assert_eq!(
        (&parked["copy"], &parked["parked"], &parked["step"]),
        (&json!("parked"), &json!(true), &json!(120))
    );
    let listed = served.listed("parked");
    assert_eq!(
        (&listed["state"], &listed["step"], &listed["moment"]),
        (&json!("parked"), &json!(120), &json!(true))
    );
    assert_eq!(served.listed("awake")["state"], "live");
    // Parked a second time, it is parked already.
    assert_eq!(served.call("copy.park", json!({"copy": "parked"}))["parked"], true);
    // The next command to it wakes it where it stood, and it goes on as the other does.
    for _ in 0..90 {
        let there = served.call("game.step", json!({"copy": "parked"}));
        let awake = served.call("game.step", json!({"copy": "awake"}));
        assert_eq!((&there["step"], &there["checksum"]), (&awake["step"], &awake["checksum"]));
    }
    assert_eq!(served.listed("parked")["state"], "live");
    assert_eq!(served.call("game.info", json!({}))["step"], 90, "the game stood still");
}

#[test]
fn a_parked_copy_is_under_100_kb_beyond_its_folder() {
    let game = fixture("light", "ballast");
    let mut served = Served::start(&game);
    served.call("game.seek", json!({"step": 400}));
    served.copy(json!({"name": "light"}));
    served.call("copy.park", json!({"copy": "light"}));
    let listed = served.listed("light");
    let held = listed["held"].as_u64().unwrap_or_else(|| panic!("no held: {listed}"));
    assert!(held > 1000 && held < 100 * 1024, "a parked copy holds {held} bytes beyond its folder: {listed}");
    assert!(game.with_file_name(".frost/copies/light.json").is_file(), "its record is kept on disk");
}

#[test]
fn the_seventeenth_live_copy_parks_the_one_idle_longest() {
    let game = fixture("seventeen", "2d");
    let mut served = Served::start(&game);
    for n in 1..=16 {
        assert_eq!(served.call("copy.make", json!({"name": format!("c{n}")}))["parked"], Value::Null);
    }
    // Each asked something since, but the third.
    for n in (1..=16).filter(|n| *n != 3) {
        served.call("game.info", json!({"copy": format!("c{n}")}));
    }
    let made = served.call("copy.make", json!({"name": "c17"}));
    assert_eq!(made["parked"], "c3", "{made}");
    let listed = served.call("copy.list", json!({}));
    let live = listed["copies"].as_array().unwrap().iter().filter(|copy| copy["state"] == "live").count();
    assert_eq!(live, 16, "{listed}");
    assert_eq!(served.listed("c3")["state"], "parked");
    // Woken, it parks the one idle longest now.
    assert_eq!(served.call("game.info", json!({"copy": "c3"}))["step"], 0);
    assert_eq!(served.listed("c3")["state"], "live");
    assert_eq!(served.listed("c1")["state"], "parked");
}

#[test]
fn past_256_copies_kept_another_is_refused_naming_the_one_idle_longest() {
    let game = fixture("many", "2d");
    let mut served = Served::start(&game);
    for n in 1..=256 {
        served.call("copy.make", json!({"name": format!("c{n}")}));
    }
    served.call("game.info", json!({"copy": "c1"}));
    let said = served.refused("copy.make", json!({"name": "c257"}), "E0479");
    for named in ["256", "\"c2\"", "copy.drop"] {
        assert!(said.contains(named), "{named}: {said}");
    }
    assert!(!game.with_file_name(".frost/copies/c257").exists(), "nothing made");
    served.call("copy.drop", json!({"copy": "c2"}));
    served.call("copy.make", json!({"name": "c257"}));
}

#[test]
fn a_copy_given_to_another_hand_is_that_hand_s_and_no_longer_the_first_s() {
    let Some(game) = made("given") else { return };
    let mut served = Served::start(&game);
    let made = served.call("copy.make", json!({"name": "lane", "for": "Ana"}));
    let mut ana = Hand::join(served.port(), made["file"].as_str().unwrap());
    assert_eq!(ana.call("game.step", json!({"steps": 7}))["step"], 7);
    let given = served.call("copy.give", json!({"copy": "lane", "to": "Ben"}));
    assert_eq!((&given["copy"], &given["from"]), (&json!("lane"), &made["hand"]), "{given}");
    assert_ne!(given["hand"], made["hand"], "{given}");
    let mut ben = Hand::join(served.port(), given["file"].as_str().unwrap());
    assert_eq!(ben.call("game.info", json!({}))["step"], 7, "Ben is in the copy");
    let said = ana.refused("game.step", json!({}), "E0480");
    assert!(said.contains("Ben") && said.contains("lane"), "{said}");
    ana.refused("copy.land", json!({}), "E0480");
    assert_eq!(served.call("game.info", json!({}))["step"], 0, "Ana never reached the person's game");
    let listed = served.listed("lane");
    assert_eq!((&listed["hand"], &listed["who"]), (&given["hand"], &json!("Ben")), "{listed}");
    assert_eq!(listed["mode"], "trial", "{listed}");
    // Only the owner gives, and never a hand that is in another copy.
    served.copy(json!({"name": "other", "for": "Cy"}));
    served.refused("copy.give", json!({"copy": "lane", "to": "Cy"}), "E0480");
    ben.refused("copy.give", json!({"copy": "lane", "to": "Dee"}), "E0474");
    served.refused("copy.give", json!({"copy": "none", "to": "Dee"}), "E0473");
}

#[test]
fn a_copy_is_dropped_without_waiting_for_its_long_command() {
    let game = fixture("dropped_busy", "ballast");
    let mut served = Served::start(&game);
    let made = served.call("copy.make", json!({"name": "long", "for": "long"}));
    let folder = PathBuf::from(made["folder"].as_str().unwrap());
    let mut hand = Hand::join(served.port(), made["file"].as_str().unwrap());
    hand.call("game.step", json!({"steps": 5}));
    let request = json!({"jsonrpc": "2.0", "id": 2, "method": "game.step", "params": {"steps": 30000}});
    writeln!(hand.stream, "{request}").unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let started = Instant::now();
    let dropped = served.call("copy.drop", json!({"copy": "long"}));
    let waited = started.elapsed();
    assert_eq!(
        (&dropped["dropped"], &dropped["copies"], &dropped["busy"]),
        (&json!("long"), &json!(0), &json!(true)),
        "{dropped}"
    );
    assert!(served.call("copy.list", json!({}))["copies"].as_array().unwrap().is_empty());
    let mut reply = String::new();
    hand.reader.read_line(&mut reply).unwrap();
    assert!(waited < started.elapsed(), "copy.drop answered before the copy's command was done");
    // Its folder goes once that command is done.
    for _ in 0..500 {
        if !folder.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!folder.exists(), "{}", folder.display());
    hand.refused("game.info", json!({}), "E0473");
}

#[test]
fn copies_and_landings_are_there_after_a_restart() {
    let Some(game) = made("restart") else { return };
    let home = game.parent().unwrap().to_owned();
    let mut served = Served::start(&game);
    let faster = served.copy(json!({"name": "faster", "about": "a faster ball"}));
    let told = served.copy(json!({"name": "told", "about": "a better comment"}));
    fs::write(faster.join("go.luau"), go(1, FASTER)).unwrap();
    let said = go(1, "").replacen("-- The ball goes right.", "-- The ball goes right, and only right.", 1);
    fs::write(told.join("go.luau"), &said).unwrap();
    assert_eq!(
        served.call("copy.land", json!({"copy": "faster", "says": ["Transform.x@362"]}))["landing"],
        1
    );
    served.call("game.seek", json!({"copy": "told", "step": 50}));
    drop(served);
    // A folder left there by something else, with no record of its own.
    fs::create_dir_all(home.join(".frost/copies/stray")).unwrap();
    fs::write(home.join(".frost/copies/stray/note.txt"), "left here").unwrap();

    let mut served = Served::start(&game);
    let listed = served.call("copy.list", json!({}));
    assert_eq!(listed["landing"], 1, "{listed}");
    let told_now = served.listed("told");
    assert_eq!(
        (&told_now["state"], &told_now["step"], &told_now["moment"]),
        (&json!("parked"), &json!(50), &json!(false)),
        "{told_now}"
    );
    assert_eq!(
        (&told_now["about"], &told_now["behind"], &told_now["base"]["landing"]),
        (&json!("a better comment"), &json!(1), &json!(0))
    );
    assert_eq!(
        told_now["files"],
        json!([{"path": "go.luau", "line": 1, "added": 1, "removed": 1}]),
        "{told_now}"
    );
    let faster_now = served.listed("faster");
    assert_eq!(
        (&faster_now["state"], &faster_now["base"]["landing"], &faster_now["files"]),
        (&json!("parked"), &json!(0), &json!([])),
        "{faster_now}"
    );
    let stray = served.listed("stray");
    assert_eq!(
        (&stray["state"], &stray["base"], &stray["files"]),
        (&json!("parked"), &Value::Null, &Value::Null),
        "{stray}"
    );
    let log = served.call("copy.landed", json!({}));
    let entry = &log["entries"][0];
    assert_eq!(
        (&entry["landing"], &entry["copy"], &entry["verdict"], &entry["about"]),
        (&json!(1), &json!("faster"), &json!("landed"), &json!("a faster ball")),
        "{log}"
    );
    assert_eq!(
        (&entry["change"], &entry["undone"]),
        (&Value::Null, &Value::Null),
        "the journal was the last session's: {log}"
    );
    // Woken where it stood: played on the recording to its step.
    assert_eq!(served.call("game.info", json!({"copy": "told"}))["step"], 50);
    // Its base is kept: it lands on top of the first, as the second landing.
    let landed = served.call("copy.land", json!({"copy": "told", "says": []}));
    assert_eq!((&landed["landed"], &landed["landing"]), (&json!(true), &json!(2)), "{landed}");
    let both =
        go(1, FASTER).replacen("-- The ball goes right.", "-- The ball goes right, and only right.", 1);
    assert_eq!(fs::read_to_string(home.join("go.luau")).unwrap(), both);
    // The folder found with no record is never reused, landed or woken; dropped only when asked.
    served.refused("copy.make", json!({"name": "stray"}), "E0476");
    let said = served.refused("copy.land", json!({"copy": "stray"}), "E0481");
    assert!(said.contains("stray"), "{said}");
    served.refused("game.info", json!({"copy": "stray"}), "E0481");
    assert!(home.join(".frost/copies/stray/note.txt").is_file());
    served.call("copy.drop", json!({"copy": "stray"}));
    assert!(!home.join(".frost/copies/stray").exists());
    drop(served);
    let mut served = Served::start(&game);
    assert_eq!(served.call("copy.landed", json!({}))["landing"], 2);
}

/// The Party film: started again, each agent's copy came back with no hand and no name, and
/// the hand its conversation's tag asked for was given the person's game. A copy keeps whom it
/// was made for and the name its hand went by: after a restart it is listed by them, and the
/// hand of that tag is given the copy again, never the person's game.
#[test]
fn a_copy_keeps_whom_it_was_made_for_and_its_hand_s_name_across_a_restart() {
    let Some(game) = made("made_for") else { return };
    let mut served = Served::start(&game);
    let made = served.call("copy.make", json!({"name": "lane", "for": "t-ada"}));
    let mut ada = Hand::join(served.port(), made["file"].as_str().unwrap());
    ada.call("session.hello", json!({"who": "Ada", "kind": "agent", "tag": "t-ada"}));
    assert_eq!(ada.call("game.step", json!({"steps": 7}))["step"], 7);
    drop(ada);
    drop(served);

    let mut served = Served::start(&game);
    let token = served.call("session.token", json!({"tag": "t-ada"}));
    assert_eq!(token["copy"], "lane", "the token says the world it acts on: {token}");
    let mut ada = Hand::join(served.port(), token["file"].as_str().unwrap());
    assert_eq!(ada.call("game.step", json!({"steps": 3}))["step"], 10, "Ada is in her copy");
    assert_eq!(served.call("game.info", json!({}))["step"], 0, "the person's game never moved");
    // Listed by whom it was made for, and the name its hand went by.
    let lane = served.listed("lane");
    assert_eq!(
        (&lane["hand"], &lane["who"], &lane["for"]),
        (&token["hand"], &json!("Ada"), &json!("t-ada")),
        "{lane}"
    );
    assert_eq!(lane["mode"], "trial", "{lane}");
    // A tag no copy was made for is given the person's game, as before.
    let other = served.call("session.token", json!({"tag": "t-bo"}));
    assert_eq!(other["copy"], Value::Null, "{other}");
    let mut bo = Hand::join(served.port(), other["file"].as_str().unwrap());
    assert_eq!(bo.call("game.info", json!({}))["step"], 0);
}

/// A hand held to a copy is given that copy's token or none: asked with the copy it is held to,
/// in one ask, a hand of another tag is refused and given nothing. And a tag whose copy was
/// dropped, or given to another, is never given the person's game, in this session or the next.
#[test]
fn a_copy_s_tag_is_given_its_copy_or_nothing_never_the_person_s_game_even_after_a_restart() {
    let Some(game) = made("tag_held") else { return };
    let mut served = Served::start(&game);
    served.call("copy.make", json!({"name": "lane", "for": "t-ada"}));
    served.call("copy.make", json!({"name": "gone", "for": "t-cy"}));
    served.call("copy.give", json!({"copy": "lane", "to": "t-bo"}));
    let asked = served.call("session.token", json!({"tag": "t-bo", "copy": "lane"}));
    assert_eq!(asked["copy"], "lane", "{asked}");
    served.refused("session.token", json!({"tag": "t-dee", "copy": "lane"}), "E0473");
    served.call("copy.drop", json!({"copy": "gone"}));
    served.refused("session.token", json!({"tag": "t-cy"}), "E0473");
    drop(served);

    let mut served = Served::start(&game);
    for tag in ["t-ada", "t-cy"] {
        let said = served.refused("session.token", json!({"tag": tag}), "E0473");
        assert!(said.contains(tag), "{said}");
    }
    served.refused("session.token", json!({"tag": "t-ada", "copy": "lane"}), "E0473");
    assert_eq!(served.call("session.token", json!({"tag": "t-bo", "copy": "lane"}))["copy"], "lane");
}

/// A copy kept before the tags given copies were kept (no `.tags.json`) is still its tag's
/// after a restart: its record says whom it is for, and that tag is given it, not the game.
#[test]
fn a_copy_kept_before_its_tags_were_is_still_its_tag_s_after_a_restart() {
    let Some(game) = made("tag_record") else { return };
    let mut served = Served::start(&game);
    served.call("copy.make", json!({"name": "lane", "for": "t-ada"}));
    drop(served);
    let tags = game.parent().unwrap().join(".frost/copies/.tags.json");
    fs::remove_file(&tags).unwrap();

    let mut served = Served::start(&game);
    let token = served.call("session.token", json!({"tag": "t-ada"}));
    assert_eq!(token["copy"], "lane", "the record's tag is given its copy: {token}");
}

/// Every token in the session's join files and the hands' beside it, and in the one left
/// from an earlier session.
fn tokens(home: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for (path, bytes) in every_file(home) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if !name.starts_with("session.json") && name != "old.json" {
            continue;
        }
        let said: Value = serde_json::from_slice(&bytes).unwrap();
        for key in ["token", "read_token"] {
            if let Some(token) = said[key].as_str() {
                found.push(token.to_owned());
            }
        }
    }
    found
}

/// Fails naming any file under `.frost/copies` that holds a token of `tokens`.
fn swept(home: &Path, tokens: &[String], after: &str) {
    assert!(tokens.len() >= 3, "{tokens:?}");
    for (path, bytes) in every_file(&home.join(".frost/copies")) {
        let text = String::from_utf8_lossy(&bytes);
        for token in tokens {
            assert!(!text.contains(token.as_str()), "after {after}: {} holds a token", path.display());
        }
    }
}

#[test]
fn no_token_of_the_session_is_ever_in_a_copy_s_folder() {
    let Some(game) = made("tokens") else { return };
    let home = game.parent().unwrap().to_owned();
    // A join file an earlier session left behind.
    let old = json!({"address": "127.0.0.1:9", "token": "old-token-0000000000000000", "read_token": "old-read-0000000000000000"});
    fs::write(home.join("old.json"), old.to_string()).unwrap();
    let mut served = Served::start(&game);
    let made = served.call("copy.make", json!({"name": "lane", "for": "Ana"}));
    let folder = PathBuf::from(made["folder"].as_str().unwrap());
    let other = served.copy(json!({"name": "other", "for": "Cy"}));
    let all = tokens(&home);
    swept(&home, &all, "copy.make");
    assert!(!folder.join("old.json").exists(), "a join file is never copied");
    let mut ana = Hand::join(served.port(), made["file"].as_str().unwrap());
    fs::write(folder.join("go.luau"), go(1, FASTER)).unwrap();
    ana.call("game.step", json!({"steps": 3}));
    served.call("copy.land", json!({"copy": "lane", "says": ["Transform.x@362"]}));
    swept(&home, &all, "copy.land");
    served.call("copy.rebase", json!({"copy": "other"}));
    assert!(!other.join("old.json").exists());
    swept(&home, &all, "copy.rebase");
    served.call("copy.park", json!({"copy": "lane"}));
    swept(&home, &all, "copy.park");
    served.call("game.info", json!({"copy": "lane"}));
    swept(&home, &all, "the wake");
    served.call("copy.give", json!({"copy": "lane", "to": "Ben"}));
    let all = tokens(&home);
    swept(&home, &all, "copy.give");
    drop(served);
    swept(&home, &all, "the session's end");
}

/// Repeated samples tolerate scheduling delays, with an early exit on success.
/// Prints the load, and fails past three times the design's budgets: Ballast at step 400 parked,
/// and woken by a command, each under 25 ms (waking is making: load, put the moment in).
#[test]
#[ignore = "a timing: run it in a release build on a quiet machine"]
fn parking_and_waking_are_within_three_times_their_budget() {
    let load =
        Command::new("uptime").output().map(|ran| String::from_utf8_lossy(&ran.stdout).trim().to_owned());
    println!("load: {}", load.unwrap_or_default());
    let game = fixture("timed", "ballast");
    let mut served = Served::start(&game);
    served.call("game.seek", json!({"step": 400}));
    served.copy(json!({"name": "c0"}));
    // Calibrate awake command cost before measuring waking, with a minimum so a
    // delayed reference cannot subtract away a wake regression.
    let mut asked = f64::INFINITY;
    for _ in 0..7 {
        let started = Instant::now();
        served.call("world.checksum", json!({"copy": "c0"}));
        asked = asked.min(started.elapsed().as_secs_f64() * 1000.0);
    }
    let (mut park, mut wake) = (f64::INFINITY, f64::INFINITY);
    for n in 0..7 {
        let name = format!("c{n}");
        if n > 0 {
            served.copy(json!({"name": name}));
        }
        let parked = served.call("copy.park", json!({"copy": name}));
        park = park.min(parked["ms"].as_f64().unwrap());
        let started = Instant::now();
        served.call("world.checksum", json!({"copy": name}));
        wake = wake.min(started.elapsed().as_secs_f64() * 1000.0 - asked);
        // Parking and waking are a cycle; stop as soon as both promises passed.
        if park < 3.0 * 25.0 && wake < 3.0 * 25.0 {
            break;
        }
    }
    println!("park: {park:.2} ms; wake beyond awake command: {wake:.2} ms, best of at most 7");
    assert!(park < 3.0 * 25.0, "copy.park took {park:.2} ms, past three times 25 ms");
    assert!(wake < 3.0 * 25.0, "waking took {wake:.2} ms, past three times 25 ms");
}
