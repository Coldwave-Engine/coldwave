//! What a copy changed, and what a landing wrote, line by line (`copy.diff`), and the
//! landing log's cells (`copy.landed`): for an editor's Landing panel, one row per agent.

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
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("diff_{test}"));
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
        Self::start_with(game, &[])
    }

    fn start_with(game: &Path, env: &[(&str, &str)]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["serve", game.to_str().unwrap()])
            .envs(env.iter().copied())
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

/// The diff's file at `path`.
fn file<'a>(diff: &'a Value, path: &str) -> &'a Value {
    diff["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|file| file["path"] == path)
        .unwrap_or_else(|| panic!("{path}: {diff}"))
}

#[test]
fn a_copy_s_diff_and_its_landing_s_are_the_same_lines_and_the_log_keeps_its_cells() {
    let Some(game) = made("same") else { return };
    let home = game.parent().unwrap().to_owned();
    let mut served = Served::start(&game);
    let folder = PathBuf::from(served.call("copy.make", json!({"name": "c"}))["folder"].as_str().unwrap());
    // One line changed and one taken away in the scene, two added to the script.
    let scene = fs::read_to_string(folder.join("s.toml")).unwrap();
    let scene = scene.replacen(&mark(0, "0x203040"), &mark(0, "0x111111"), 1).replacen(
        &format!("{}\n", mark(0, "0x111111")),
        &mark(0, "0x111111"),
        1,
    );
    fs::write(folder.join("s.toml"), scene).unwrap();
    let script = fs::read_to_string(folder.join("go.luau")).unwrap();
    fs::write(folder.join("go.luau"), format!("-- The ball.\n-- It goes right.\n{script}")).unwrap();
    let diff = served.call("copy.diff", json!({"copy": "c"}));
    assert_eq!(diff["truncated"], false, "{diff}");
    let (scene, script) = (file(&diff, "s.toml"), file(&diff, "go.luau"));
    assert_eq!(
        (&scene["added"], &scene["removed"], &scene["binary"]),
        (&json!(1), &json!(2), &json!(false)),
        "{diff}"
    );
    assert_eq!((&script["added"], &script["removed"]), (&json!(2), &json!(0)), "{diff}");
    assert_eq!(
        script["hunks"],
        json!([{"old_from": 1, "new_from": 1, "lines": [{"op": "+", "text": "-- The ball."}, {"op": "+", "text": "-- It goes right."}]}]),
        "{diff}"
    );
    let ops: Vec<&str> = scene["hunks"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|hunk| hunk["lines"].as_array().unwrap())
        .map(|line| line["op"].as_str().unwrap())
        .collect();
    assert_eq!(ops.iter().filter(|op| **op == "-").count(), 2, "{diff}");
    // The landing's diff: the same lines of the same files, and the run it wrote.
    let landed = served.call("copy.land", json!({"copy": "c", "says": ["mark_0.Rect.color"]}));
    assert_eq!(landed["landed"], true, "{landed}");
    let wrote = served.call("copy.diff", json!({"landing": 1}));
    for path in ["s.toml", "go.luau"] {
        assert_eq!(file(&wrote, path)["hunks"], file(&diff, path)["hunks"], "{path}: {wrote}");
    }
    assert!(wrote["files"].as_array().unwrap().iter().any(|file| file["path"] == "game.toml"), "{wrote}");
    assert_eq!(wrote["undone"], false, "{wrote}");
    // The log's cells: each file's counts, and the stages its test answered.
    let log = served.call("copy.landed", json!({}));
    let entry = &log["entries"][0];
    let files = entry["files"].as_array().unwrap();
    let scene = files.iter().find(|file| file["path"] == "s.toml").unwrap();
    assert_eq!((&scene["added"], &scene["removed"]), (&json!(1), &json!(2)), "{log}");
    let stages: Vec<&str> =
        entry["stages"].as_array().unwrap().iter().map(|stage| stage["name"].as_str().unwrap()).collect();
    assert_eq!(stages, ["loads", "plays", "said", "pictures", "put_back", "tests"], "{log}");
    assert!(entry["stages"].as_array().unwrap().iter().all(|stage| stage["passes"] == true), "{log}");
    // Taken back, the landing's diff says so.
    served.call("project.undo", json!({}));
    assert_eq!(served.call("copy.diff", json!({"landing": 1}))["undone"], true);
    // Served again, it is still answered from the landing log.
    drop(served);
    let mut again = Served::start(&game);
    let after = again.call("copy.diff", json!({"landing": 1}));
    assert_eq!(file(&after, "go.luau")["hunks"], file(&diff, "go.luau")["hunks"], "{after}");
    // One the engine can no longer answer is refused in words, never guessed.
    fs::remove_dir_all(home.join(".frost/copies/.texts")).unwrap();
    let refused = again.ask("copy.diff", json!({"landing": 1}));
    assert_eq!(refused["error"]["data"]["code"], "E0551", "{refused}");
    let refused = again.ask("copy.diff", json!({"landing": 9}));
    assert_eq!(refused["error"]["data"]["code"], "E0551", "{refused}");
}

#[test]
fn a_diff_is_bounded_and_says_what_it_left_out() {
    let Some(game) = made("bounded") else { return };
    let mut served = Served::start(&game);
    let folder = PathBuf::from(served.call("copy.make", json!({"name": "big"}))["folder"].as_str().unwrap());
    let long = "x".repeat(1000);
    let text: String =
        (0..500).map(|n| format!("{n} {}\n", if n == 0 { long.as_str() } else { "" })).collect();
    fs::write(folder.join("notes.txt"), text).unwrap();
    fs::write(folder.join("blob.bin"), [0u8, 1, 2, 3, 255, 0]).unwrap();
    let diff = served.call("copy.diff", json!({"copy": "big", "context": 2}));
    assert_eq!(diff["truncated"], true, "{diff}");
    let notes = file(&diff, "notes.txt");
    assert_eq!(notes["added"], 500, "the counts are whole");
    let lines: Vec<&Value> = notes["hunks"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|hunk| hunk["lines"].as_array().unwrap())
        .collect();
    assert!(lines.len() <= 400, "{}", lines.len());
    assert_eq!(lines[0]["cut"], true, "a line over 400 characters is cut and says so");
    assert!(lines[0]["text"].as_str().unwrap().chars().count() <= 400);
    let blob = file(&diff, "blob.bin");
    assert_eq!((&blob["binary"], &blob["hunks"]), (&json!(true), &json!([])), "{diff}");
    // Nothing was added to the copy's folder.
    let mut names: Vec<String> = fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    assert_eq!(names, ["blob.bin", "game.toml", "go.luau", "notes.txt", "s.toml", "shots"]);
}

/// Run with the measuring build (`--features party-test`), which reads how many landings'
/// texts are kept from `FROST_LANDING_TEXTS`: the shipped number is 256.
#[cfg(feature = "party-test")]
#[test]
fn the_texts_of_the_most_recent_landings_are_kept_and_an_older_one_s_diff_says_so() {
    let Some(game) = made("pruned") else { return };
    let home = game.parent().unwrap().to_owned();
    let mut served = Served::start_with(&game, &[("FROST_LANDING_TEXTS", "2")]);
    for i in 0..3 {
        let folder = PathBuf::from(
            served.call("copy.make", json!({"name": format!("c{i}")}))["folder"].as_str().unwrap(),
        );
        let scene = fs::read_to_string(folder.join("s.toml")).unwrap();
        fs::write(folder.join("s.toml"), scene.replacen(&mark(i, "0x203040"), &mark(i, "0x0f0f0f"), 1))
            .unwrap();
        let landed = served
            .call("copy.land", json!({"copy": format!("c{i}"), "says": [format!("mark_{i}.Rect.color")]}));
        assert_eq!(landed["landed"], true, "{landed}");
        served.call("copy.drop", json!({"copy": format!("c{i}")}));
    }
    // The two most recent are answered; the first is past what is kept, said in words.
    for landing in [2, 3] {
        served.call("copy.diff", json!({"landing": landing}));
    }
    let refused = served.ask("copy.diff", json!({"landing": 1}));
    assert_eq!(refused["error"]["data"]["code"], "E0551", "{refused}");
    assert!(
        refused["error"]["message"].as_str().unwrap().contains("the most recent 2 landings"),
        "{refused}"
    );
    // Its entry stays, counts and stages; its texts are gone from the store.
    let log = served.call("copy.landed", json!({}));
    let first = &log["entries"][0];
    assert_eq!((&first["landing"], first["stages"].as_array().unwrap().len()), (&json!(1), 6), "{log}");
    assert!(first["files"].as_array().unwrap().iter().any(|file| file["added"] == 1), "{log}");
    let kept: Value = serde_json::from_slice(&fs::read(home.join(".frost/landings.json")).unwrap()).unwrap();
    assert_eq!(kept["entries"][0]["texts"], "pruned", "{kept}");
}
