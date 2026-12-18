//! What the party's tests share: a ball and fifty still marks in one scene, a script
//! that makes and takes away specks no one names, the game served on standard streams,
//! and the edits a copy's tests make.

#![allow(dead_code)]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{json, Value};

/// The still things of the scene: off the frame, so no shot shows them.
pub const MARKS: usize = 50;

pub fn mark(i: usize, x: i32, y: usize, w: u32, color: &str) -> String {
    format!("[mark_{i}]\nTransform = {{ x = {x}, y = {y} }}\nRect = {{ w = {w}, h = 4, color = {color} }}\n")
}

pub fn first(i: usize) -> String {
    mark(i, -2000, i * 8, 4, "0x203040")
}

/// The ball goes right, and every tenth step a speck no one names is made off the frame,
/// which keeps its own life (`Speck.life`) and is taken away 25 steps on: a thing added to
/// the scene moves every speck to another slot and another number, and nothing in `state`
/// keeps a speck's number.
pub const SCRIPT: &str = "function step(dt)
    local ball = find(\"ball\")
    set(ball, \"Transform\", \"x\", get(ball, \"Transform\", \"x\") + 1)
    state.n = (state.n or 0) + 1
    if state.n % 10 == 0 then
        local e = spawn(\"Speck\", { Transform = { x = -500, y = state.n }, Rect = { w = 1, h = 1 } })
        set(e, \"Speck\", \"life\", 25)
    end
    for _, e in ipairs(each(\"Speck\")) do
        local life = get(e, \"Speck\", \"life\") - 1
        if life <= 0 then
            despawn(e)
        else
            set(e, \"Speck\", \"life\", life)
        end
    end
end
";

/// A ball that goes right, and `MARKS` still things after it in the one scene file.
pub fn made(test: &str) -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("party_{test}"));
    let _ = fs::remove_dir_all(&root);
    let folder = root.join("game");
    fs::create_dir_all(&folder).unwrap();
    let mut scene =
        "# The ball.\n[ball]\nTransform = { x = 0, y = 270 }\nRect = { w = 64, h = 64 }\n".to_owned();
    for i in 0..MARKS {
        scene.push('\n');
        scene.push_str(&first(i));
    }
    let project = "scene = \"s.toml\"\nscripts = [\"go.luau\"]\nshots = [{ name = \"mid\", step = 100 }]\nreplay = { steps = 300, checksum = \"0000000000000000\" }\n\n[components]\nSpeck = { life = 0 }\n";
    for (name, text) in [("game.toml", project), ("s.toml", &scene), ("go.luau", SCRIPT)] {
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
    let tested = frost(&["test", path]);
    assert!(tested.status.success(), "{}", String::from_utf8_lossy(&tested.stdout));
    Some(game)
}

pub fn frost(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().unwrap()
}

/// The game served on standard streams: the owner, who makes and lands every copy.
pub struct Served {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    id: u64,
}

impl Served {
    pub fn start(game: &Path) -> Self {
        let join = game.with_file_name("session.json");
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["serve", game.to_str().unwrap(), "--join-file", join.to_str().unwrap()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (input, output) = (child.stdin.take(), BufReader::new(child.stdout.take().unwrap()));
        Self { child, input, output, id: 0 }
    }

    pub fn ask(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        let request = json!({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params});
        writeln!(self.input.as_mut().unwrap(), "{request}").unwrap();
        let mut reply = String::new();
        self.output.read_line(&mut reply).unwrap();
        serde_json::from_str(&reply).unwrap_or_else(|_| panic!("{method}: no reply: {reply:?}"))
    }

    pub fn call(&mut self, method: &str, params: Value) -> Value {
        let reply = self.ask(method, params);
        assert!(reply.get("error").is_none(), "{method} failed: {reply}");
        reply["result"].clone()
    }

    pub fn copy(&mut self, name: &str) -> PathBuf {
        PathBuf::from(self.call("copy.make", json!({"name": name}))["folder"].as_str().unwrap())
    }

    /// `copy.events` after `after`, once each of `copies` copies that saved shows as
    /// working. One ask looks at the copies' folders for 20 ms at most and at one copy at
    /// least, going on where the last stopped (`copies/events.rs`): on a busy machine a
    /// save shows an ask later, not in the first. Every copy is looked at within as many
    /// asks as there are copies, so that many are asked at most: nothing waits on a
    /// clock, and a save that never shows still fails whoever asserts on the answer.
    pub fn events_of_saves(&mut self, after: u64, copies: usize) -> Value {
        let mut events = Value::Null;
        for _ in 0..copies.max(1) {
            events = self.call("copy.events", json!({"after": after}));
            if events["events"].as_array().is_some_and(|events| events.len() >= copies) {
                break;
            }
        }
        events
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        drop(self.input.take());
        let _ = self.child.wait();
    }
}

/// Changes `from` to `to` in the copy's scene file.
pub fn edit(folder: &Path, from: &str, to: &str) {
    let path = folder.join("s.toml");
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains(from), "{from}");
    fs::write(&path, text.replacen(from, to, 1)).unwrap();
}

/// The game made by `made`, its script keeping `kept` in `state` too, its run written again.
pub fn keeping(test: &str, kept: &str) -> Option<PathBuf> {
    let game = made(test)?;
    let script = game.with_file_name("go.luau");
    let text = fs::read_to_string(&script).unwrap();
    fs::write(
        &script,
        text.replacen(
            "    state.n = (state.n or 0) + 1\n",
            &format!("    state.n = (state.n or 0) + 1\n{kept}"),
            1,
        ),
    )
    .unwrap();
    let path = game.to_str().unwrap();
    frost(&["test", "--write", path]);
    let tested = frost(&["test", path]);
    assert!(tested.status.success(), "{}", String::from_utf8_lossy(&tested.stdout));
    Some(game)
}

/// Puts `[aaa]` first in a copy's scene: every thing after it moves one slot on.
pub fn add_aaa(folder: &Path) {
    let scene = folder.join("s.toml");
    let text = fs::read_to_string(&scene).unwrap();
    fs::write(&scene, format!("[aaa]\nRect = {{ w = 2, h = 2 }}\n\n{text}")).unwrap();
}

/// Puts `line` into a copy's go.luau as its fusion line, after `state.n` is counted.
pub fn fusion_line(folder: &Path, line: &str) {
    let script = folder.join("go.luau");
    let text = fs::read_to_string(&script).unwrap();
    let at = "    state.n = (state.n or 0) + 1\n";
    fs::write(&script, text.replacen(at, &format!("{at}{line}\n"), 1)).unwrap();
}
