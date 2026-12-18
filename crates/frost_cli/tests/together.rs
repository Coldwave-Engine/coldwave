//! A together copy (`copy.make {of}`): the game with several copies' changes merged on
//! top, to see before any lands; never landed or rebased, parked like any copy, dropped
//! when one of its copies changes (a read of it looks first, and is refused naming the copy
//! that changed), gone when the game is served again.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{json, Value};

fn frost(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().unwrap()
}

fn mark(i: usize, color: &str) -> String {
    format!(
        "[mark_{i}]\nTransform = {{ x = -2000, y = {} }}\nRect = {{ w = 4, h = 4, color = {color} }}\n",
        i * 8
    )
}

/// A ball that goes right and five still things, its run and its shot written.
fn made(test: &str) -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("together_{test}"));
    let _ = fs::remove_dir_all(&root);
    let folder = root.join("game");
    fs::create_dir_all(&folder).unwrap();
    let mut scene = "[ball]\nTransform = { x = 0, y = 270 }\nRect = { w = 64, h = 64 }\n".to_owned();
    for i in 0..5 {
        scene.push('\n');
        scene.push_str(&mark(i, "0x203040"));
    }
    let script = "function step(dt)\n    local ball = find(\"ball\")\n    set(ball, \"Transform\", \"x\", get(ball, \"Transform\", \"x\") + 1)\nend\n";
    let project = "scene = \"s.toml\"\nscripts = [\"go.luau\"]\nshots = [{ name = \"mid\", step = 100 }]\nreplay = { steps = 200, checksum = \"0000000000000000\" }\n";
    for (name, text) in [("game.toml", project), ("s.toml", scene.as_str()), ("go.luau", script)] {
        fs::write(folder.join(name), text).unwrap();
    }
    let game = folder.join("game.toml");
    let path = game.to_str().unwrap();
    frost(&["test", "--write", path]);
    let shots = frost(&["check", "--shots", "--write-shots", path]);
    if String::from_utf8_lossy(&shots.stderr).contains("E0201") {
        println!("SKIPPED {test}: its game has shots, and this machine has no graphics adapter (E0201)");
        return None;
    }
    assert!(shots.status.success());
    assert!(frost(&["test", path]).status.success());
    Some(game)
}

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
}

impl Drop for Served {
    fn drop(&mut self) {
        drop(self.input.take());
        let _ = self.child.wait();
    }
}

/// Changes mark `i`'s colour in the copy's scene.
fn paint(folder: &Path, i: usize, color: &str) {
    let path = folder.join("s.toml");
    let text = fs::read_to_string(&path).unwrap();
    let was = text.find(&format!("[mark_{i}]")).unwrap();
    let end = text[was..].find("\n\n").map_or(text.len(), |at| was + at + 1);
    fs::write(&path, format!("{}{}{}", &text[..was], mark(i, color), &text[end..])).unwrap();
}

fn color(served: &mut Served, copy: &str, thing: &str) -> Value {
    served.call("world.get", json!({"copy": copy, "entity": thing, "component": "Rect"}))["components"]
        ["Rect"]["color"]
        .clone()
}

#[test]
fn a_together_copy_shows_copies_merged_and_is_never_landed_and_goes_when_one_changes() {
    let Some(game) = made("together") else { return };
    let home = game.parent().unwrap().to_owned();
    let mut served = Served::start(&game);
    let folder = |served: &mut Served, name: &str| {
        PathBuf::from(served.call("copy.make", json!({"name": name}))["folder"].as_str().unwrap())
    };
    let (one, two) = (folder(&mut served, "a1"), folder(&mut served, "a2"));
    paint(&one, 1, "0x111111");
    paint(&two, 2, "0x222222");
    let made = served.call("copy.make", json!({"name": "both", "of": ["a1", "a2"]}));
    assert_eq!(made["copy"], "both", "{made}");
    assert_eq!(
        (color(&mut served, "both", "mark_1"), color(&mut served, "both", "mark_2")),
        (json!(0x111111), json!(0x222222))
    );
    let row = served.call("copy.list", json!({}))["copies"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["copy"] == "both")
        .unwrap()
        .clone();
    assert_eq!(
        (&row["of"], &row["files"], &row["state"]),
        (&json!(["a1", "a2"]), &json!([]), &json!("live")),
        "{row}"
    );
    // Never landed, rebased or queued.
    for (command, params) in [
        ("copy.land", json!({"copy": "both", "says": []})),
        ("copy.rebase", json!({"copy": "both"})),
        ("copy.queue", json!({"copy": "both"})),
    ] {
        let refused = served.ask(command, params);
        assert_eq!(refused["error"]["data"]["code"], "E0552", "{command}: {refused}");
    }
    // Two that changed one field: refused, naming it.
    let (three, four) = (folder(&mut served, "a3"), folder(&mut served, "a4"));
    paint(&three, 3, "0x333333");
    paint(&four, 3, "0x444444");
    let clash = served.ask("copy.make", json!({"name": "no", "of": ["a3", "a4"]}));
    assert_eq!(clash["error"]["data"]["code"], "E0477", "{clash}");
    assert!(clash["error"]["message"].as_str().unwrap().contains("mark_3.Rect.color"), "{clash}");
    // One of its copies changes: a read of it looks first, is refused naming that copy, and
    // it goes, which the events say.
    paint(&one, 1, "0x555555");
    let read = served.ask("world.get", json!({"copy": "both", "entity": "mark_1", "component": "Rect"}));
    assert_eq!(read["error"]["data"]["code"], "E0552", "{read}");
    assert!(read["error"]["message"].as_str().unwrap().contains("\"a1\""), "{read}");
    let listed = served.call("copy.list", json!({}));
    assert!(listed["copies"].as_array().unwrap().iter().all(|row| row["copy"] != "both"), "{listed}");
    let events = served.call("copy.events", json!({}));
    let gone = events["events"]
        .as_array()
        .unwrap()
        .iter()
        .any(|event| event["copy"] == "both" && event["what"] == "dropped");
    assert!(gone, "{events}");
    // Made again, it goes when the game is served again.
    served.call("copy.make", json!({"name": "again", "of": ["a1"]}));
    drop(served);
    let mut again = Served::start(&game);
    let listed = again.call("copy.list", json!({}));
    assert!(listed["copies"].as_array().unwrap().iter().all(|row| row["copy"] != "again"), "{listed}");
    assert!(!home.join(".frost/copies/again").exists());
}
