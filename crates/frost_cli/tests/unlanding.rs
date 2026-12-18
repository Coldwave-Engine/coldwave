//! Selective landing undo over standard streams, with no shots or sockets.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{json, Value};

struct Served {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
}

impl Served {
    fn start(project: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .arg("serve")
            .arg(project)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        Self { child, input, output }
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        writeln!(
            self.input.as_mut().unwrap(),
            "{}",
            json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
        )
        .unwrap();
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|_| panic!("{method}: {line:?}"))
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        let answer = self.ask(method, params);
        assert!(answer.get("error").is_none(), "{method}: {answer}");
        answer["result"].clone()
    }

    fn land(&mut self, name: &str, x: u32, y: u32, says: &str) {
        let made = self.call("copy.make", json!({"name": name}));
        let folder = PathBuf::from(made["folder"].as_str().unwrap());
        fs::write(folder.join("s.toml"), scene(x, y)).unwrap();
        let landed = self.call("copy.land", json!({"copy": name, "says": [says]}));
        assert_eq!(landed["landed"], true, "{landed}");
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        drop(self.input.take());
        self.child.wait().unwrap();
    }
}

fn scene(x: u32, y: u32) -> String {
    format!("[ball]\nTransform = {{ x = {x}, y = {y} }}\nRect = {{ w = 4, h = 4 }}\n")
}

fn made(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("unlanding_{name}"));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("s.toml"), scene(0, 0)).unwrap();
    fs::write(root.join("go.luau"), "function step(dt) end\n").unwrap();
    fs::write(root.join("game.toml"),
        "scene = \"s.toml\"\nscripts = [\"go.luau\"]\nreplay = { steps = 20, checksum = \"0000000000000000\" }\n").unwrap();
    let project = root.join("game.toml");
    let result =
        Command::new(env!("CARGO_BIN_EXE_frost")).args(["test", "--write"]).arg(&project).output().unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stdout));
    project
}

fn passes(project: &Path) {
    let result = Command::new(env!("CARGO_BIN_EXE_frost")).arg("test").arg(project).output().unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stdout));
}

#[test]
fn an_older_landing_is_reversed_without_losing_a_later_field_and_can_be_redone() {
    let project = made("independent");
    let home = project.parent().unwrap();
    let mut served = Served::start(&project);
    served.land("x", 10, 0, "ball.Transform.x");
    served.land("y", 10, 20, "ball.Transform.y");
    let before = fs::read(home.join("s.toml")).unwrap();
    let undone = served.call("project.undo", json!({"landing": 1}));
    assert_eq!(fs::read_to_string(home.join("s.toml")).unwrap(), scene(0, 20), "{undone}");
    assert_eq!(undone["landing"], 1);
    assert_eq!(served.call("copy.diff", json!({"landing": 1}))["undone"], true);
    assert_eq!(served.call("copy.diff", json!({"landing": 2}))["undone"], false);
    assert!(!home.join(".frost/undo-landing").exists(), "staging must be removed after success or refusal");
    passes(&project);
    // Undoing the inverse restores the exact files; redo applies that inverse again.
    served.call("project.undo", json!({"change": undone["change"]}));
    assert_eq!(fs::read(home.join("s.toml")).unwrap(), before);
    assert_eq!(served.call("copy.diff", json!({"landing": 1}))["undone"], false);
    assert!(!home.join(".frost/undo-landing").exists(), "staging must be removed after success or refusal");
    passes(&project);
    served.call("project.redo", json!({"change": undone["change"]}));
    assert_eq!(fs::read_to_string(home.join("s.toml")).unwrap(), scene(0, 20));
    assert!(!home.join(".frost/undo-landing").exists(), "staging must be removed after success or refusal");
    passes(&project);
    let again = served.ask("project.undo", json!({"landing": 1}));
    assert_eq!(again["error"]["data"]["code"], "E0470", "{again}");
}

#[test]
fn a_later_change_to_the_same_field_refuses_the_inverse_without_writes() {
    let project = made("clash");
    let home = project.parent().unwrap();
    let mut served = Served::start(&project);
    served.land("first", 10, 0, "ball.Transform.x");
    served.land("second", 30, 0, "ball.Transform.x");
    let before = (fs::read(&project).unwrap(), fs::read(home.join("s.toml")).unwrap());
    let answer = served.ask("project.undo", json!({"landing": 1}));
    assert_eq!(answer["error"]["data"]["code"], "E0470", "{answer}");
    assert!(answer["error"]["message"].as_str().unwrap().contains("s.toml"));
    assert_eq!((fs::read(&project).unwrap(), fs::read(home.join("s.toml")).unwrap()), before);
    assert!(!home.join(".frost/undo-landing").exists(), "staging must be removed after success or refusal");
    passes(&project);
    drop(served);
    let mut served = Served::start(&project);
    let answer = served.ask("project.undo", json!({"landing": 1}));
    assert_eq!(answer["error"]["data"]["code"], "E0470", "{answer}");
    assert_eq!((fs::read(&project).unwrap(), fs::read(home.join("s.toml")).unwrap()), before);
}

#[test]
fn an_inverse_that_moves_a_later_scripts_unsaid_field_is_held_before_writing() {
    let project = made("dependent");
    let home = project.parent().unwrap();
    let mut served = Served::start(&project);
    served.land("x", 10, 0, "ball.Transform.x");
    let made = served.call("copy.make", json!({"name": "dependent"}));
    let folder = PathBuf::from(made["folder"].as_str().unwrap());
    fs::write(folder.join("go.luau"), "function step(dt)\nlocal b = find(\"ball\")\nset(b, \"Transform\", \"y\", get(b, \"Transform\", \"x\"))\nend\n").unwrap();
    let landed = served.call("copy.land", json!({"copy": "dependent", "says": ["ball.Transform.y"]}));
    assert_eq!(landed["landed"], true, "{landed}");
    let before = (fs::read(&project).unwrap(), fs::read(home.join("s.toml")).unwrap());
    let answer = served.ask("project.undo", json!({"landing": 1}));
    assert_eq!(answer["error"]["data"]["code"], "E0470", "{answer}");
    assert!(answer["error"]["message"].as_str().unwrap().contains("failed its test"), "{answer}");
    assert_eq!((fs::read(&project).unwrap(), fs::read(home.join("s.toml")).unwrap()), before);
    assert_eq!(served.call("copy.diff", json!({"landing": 1}))["undone"], false);
    assert!(!home.join(".frost/undo-landing").exists(), "staging must be removed after success or refusal");
    passes(&project);
}

#[test]
fn selective_undo_restores_removed_files_and_removes_added_binary_files() {
    let project = made("files");
    let home = project.parent().unwrap();
    fs::write(home.join("note.txt"), "keep these bytes\n").unwrap();
    let mut served = Served::start(&project);
    let made = served.call("copy.make", json!({"name": "files"}));
    let folder = PathBuf::from(made["folder"].as_str().unwrap());
    fs::remove_file(folder.join("note.txt")).unwrap();
    fs::write(folder.join("extra.bin"), [0, 255, 4, 0]).unwrap();
    let landed = served.call("copy.land", json!({"copy": "files", "says": []}));
    assert_eq!(landed["landed"], true, "{landed}");
    served.land("x", 10, 0, "ball.Transform.x");
    for params in [json!({"landing": 999}), json!({"landing": 1, "change": 1})] {
        let answer = served.ask("project.undo", params);
        assert_eq!(answer["error"]["data"]["code"], "E0470", "{answer}");
        assert!(!home.join("note.txt").exists());
        assert_eq!(fs::read(home.join("extra.bin")).unwrap(), [0, 255, 4, 0]);
    }
    let undone = served.call("project.undo", json!({"landing": 1}));
    assert_eq!(fs::read(home.join("note.txt")).unwrap(), b"keep these bytes\n");
    assert!(!home.join("extra.bin").exists());
    assert_eq!(fs::read_to_string(home.join("s.toml")).unwrap(), scene(10, 0));
    assert!(!home.join(".frost/undo-landing").exists(), "staging must be removed after success or refusal");
    passes(&project);
    served.call("project.undo", json!({"change": undone["change"]}));
    assert!(!home.join("note.txt").exists());
    assert_eq!(fs::read(home.join("extra.bin")).unwrap(), [0, 255, 4, 0]);
    assert!(!home.join(".frost/undo-landing").exists(), "staging must be removed after success or refusal");
    passes(&project);
}

#[test]
fn selective_undo_checks_shots_or_refuses_without_an_adapter() {
    let project = made("shots");
    let home = project.parent().unwrap();
    let text = fs::read_to_string(&project).unwrap();
    fs::write(&project, format!("shots = [{{ name = \"end\", step = 20 }}]\n{text}")).unwrap();
    // This is a fresh temporary game; no kept fixture picture is replaced.
    Command::new(env!("CARGO_BIN_EXE_frost")).args(["test", "--write"]).arg(&project).output().unwrap();
    let mut served = Served::start(&project);
    served.land("x", 10, 0, "ball.Transform.x");
    served.land("y", 10, 20, "ball.Transform.y");
    let before = (fs::read(&project).unwrap(), fs::read(home.join("s.toml")).unwrap());
    // The expected combined picture is drawn independently: x undone, y retained.
    let expected = home.join(".expected");
    fs::create_dir_all(&expected).unwrap();
    for name in ["game.toml", "go.luau"] {
        fs::copy(home.join(name), expected.join(name)).unwrap();
    }
    fs::write(expected.join("s.toml"), scene(0, 20)).unwrap();
    let shot = expected.join("wanted.png");
    let drawn = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["run", "--headless", "--steps", "20", "--shot"])
        .arg(&shot)
        .arg(expected.join("game.toml"))
        .output()
        .unwrap();
    let answer = served.ask("project.undo", json!({"landing": 1}));
    assert!(!home.join(".frost/undo-landing").exists(), "staging must leave even after an adapter refusal");
    if !drawn.status.success() {
        assert!(String::from_utf8_lossy(&drawn.stderr).contains("E0201"), "{drawn:?}");
        assert_eq!(answer["error"]["data"]["code"], "E0470", "{answer}");
        assert!(answer["error"]["message"].as_str().unwrap().contains("graphics adapter"), "{answer}");
        assert_eq!((fs::read(&project).unwrap(), fs::read(home.join("s.toml")).unwrap()), before);
        eprintln!("sandbox: inverse picture comparison needs a graphics adapter; refusal verified");
        return;
    }
    assert!(answer.get("error").is_none(), "{answer}");
    assert_eq!(fs::read(home.join("shots/end.png")).unwrap(), fs::read(shot).unwrap());
    assert!(!home.join(".frost/undo-landing").exists(), "staging must be removed after success or refusal");
    passes(&project);
}

#[test]
fn an_inverse_stays_undone_after_leaving_the_journal() {
    let project = made("evicted");
    let mut served = Served::start(&project);
    served.land("x", 10, 0, "ball.Transform.x");
    served.call("project.undo", json!({"landing":1}));
    for index in 0..65 {
        let (from, to) = if index % 2 == 0 { ("s.toml", "other.toml") } else { ("other.toml", "s.toml") };
        served.call("project.rename", json!({"from":from,"to":to}));
    }
    assert_eq!(served.call("copy.diff", json!({"landing":1}))["undone"], true);
    let landed = served.call("copy.landed", json!({}));
    assert_eq!(landed["entries"][0]["undone"], true, "{landed}");
}

#[test]
fn selective_undo_removes_a_shot_added_by_the_landing_and_redo_restores_it() {
    let project = made("added_shot");
    let home = project.parent().unwrap();
    let mut served = Served::start(&project);
    let made = served.call("copy.make", json!({"name":"shot"}));
    let folder = PathBuf::from(made["folder"].as_str().unwrap());
    let text = fs::read_to_string(folder.join("game.toml")).unwrap();
    // Outside the replay: no GPU is needed to verify the lifetime of this file.
    fs::write(folder.join("game.toml"), format!("shots = [{{name = \"later\", step = 21}}]\n{text}"))
        .unwrap();
    fs::create_dir_all(folder.join("shots")).unwrap();
    let png = b"kept picture bytes";
    fs::write(folder.join("shots/later.png"), png).unwrap();
    let landed = served.call("copy.land", json!({"copy":"shot","says":[]}));
    assert_eq!(landed["landed"], true, "{landed}");
    assert_eq!(fs::read(home.join("shots/later.png")).unwrap(), png);
    let undone = served.call("project.undo", json!({"landing":1}));
    assert!(!home.join("shots/later.png").exists(), "the added shot must leave with its project entry");
    assert!(!fs::read_to_string(&project).unwrap().contains("later"));
    served.call("project.undo", json!({"change":undone["change"]}));
    assert_eq!(fs::read(home.join("shots/later.png")).unwrap(), png);
    served.call("project.redo", json!({"change":undone["change"]}));
    assert!(!home.join("shots/later.png").exists());
}
