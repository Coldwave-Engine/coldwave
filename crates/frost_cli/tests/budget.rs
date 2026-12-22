//! The answer budget: what an agent reads of each core tool's answer, asked as an agent
//! first asks it, is at most 4 KB. Agents pay for every byte they read; Chrome DevTools'
//! MCP server answers a performance question in about 4 KB, and so do these. Measured on
//! Cinder, the platformer, standing at step 600 of its recording.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use frost_remote::CORE;
use serde_json::{json, Value};

/// At most this many bytes of text an agent reads of one answer.
const BUDGET: usize = 4096;

/// The core tools whose answers are held elsewhere, and why: none is left out silently.
const ELSEWHERE: &[(&str, &str)] = &[
    ("reference.read", "documentation: each page is held to its tokens by budgets.toml"),
    ("reference.search", "held to 4 KB for any words by frost_remote's reference/search.rs"),
    ("profile.steps", "the profiler's branch gives it a summary (profile.summary); held there"),
];

/// Cinder, copied where a copy of it may be made.
fn cinder() -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/platformer");
    let to = Path::new(env!("CARGO_TARGET_TMPDIR")).join("budget_cinder");
    let _ = fs::remove_dir_all(&to);
    copy(&from, &to);
    to.join("game.toml")
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let (path, name) = (entry.path(), entry.file_name());
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        match path.is_dir() {
            true => copy(&path, &to.join(&name)),
            false => {
                fs::copy(&path, to.join(&name)).unwrap();
            }
        }
    }
}

/// `frost mcp game.toml`, as `.mcp.json` starts it, from the game's folder.
struct Agent {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    id: u64,
}

impl Agent {
    fn start(game: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .current_dir(game.parent().unwrap())
            .args(["mcp", "game.toml"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (input, output) = (child.stdin.take(), BufReader::new(child.stdout.take().unwrap()));
        Self { child, input, output, id: 0 }
    }

    /// One tool's answer; a line that is no answer to it (the notice that the tool list
    /// changed) is passed over.
    fn tool(&mut self, name: &str, arguments: &Value) -> Value {
        self.id += 1;
        let line = json!({"jsonrpc": "2.0", "id": self.id, "method": "tools/call", "params": {"name": name, "arguments": arguments}});
        writeln!(self.input.as_mut().unwrap(), "{line}").unwrap();
        loop {
            let mut reply = String::new();
            self.output.read_line(&mut reply).unwrap();
            let reply: Value = serde_json::from_str(&reply).unwrap();
            if reply["id"] == self.id {
                assert!(reply.get("error").is_none(), "{name}: {reply}");
                return reply["result"].clone();
            }
        }
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        drop(self.input.take());
        let _ = self.child.wait();
    }
}

#[test]
fn every_core_answer_is_within_four_kilobytes() {
    let game = cinder();
    let home = game.parent().unwrap().to_owned();
    let jumped = home.join("jumped");
    fs::create_dir_all(&jumped).unwrap();
    let script = fs::read_to_string(home.join("main.luau")).unwrap();
    fs::write(jumped.join("main.luau"), script.replacen("262,", "300,", 1)).unwrap();
    let jumped = jumped.to_str().unwrap().to_owned();
    let mut agent = Agent::start(&game);
    agent.tool("game_seek", &json!({"step": 600}));
    let edit = json!([{"path": "main.luau", "find": "local JUMP, RISE, FALL, MAX_FALL = 262,", "replace": "local JUMP, RISE, FALL, MAX_FALL = 300,"}]);
    // Each core tool as an agent first asks it.
    let asked: Vec<(&str, Value)> = vec![
        ("tools.more", json!({"group": "world"})),
        ("game.info", json!({})),
        ("game.check", json!({})),
        ("game.step", json!({"steps": 60})),
        ("game.seek", json!({"step": 600})),
        (
            "game.try",
            json!({"inputs": [{"steps": 120, "move": 1}], "until": {"field": "Game.deaths", "op": ">", "value": 0}}),
        ),
        ("game.playtest", json!({})),
        ("input.set", json!({"action": "move", "value": 0})),
        ("world.query", json!({"with": ["Hero"]})),
        ("world.get", json!({"entity": "hero"})),
        (
            "world.series",
            json!({"entity": "hero", "component": "Transform", "field": "x", "to": 600, "buckets": 20}),
        ),
        ("frame.capture", json!({})),
        ("change.test", json!({"says": ["hero.Hero"], "folder": jumped})),
        ("change.prove", json!({"says": ["hero.Hero"], "edits": edit})),
        ("blame.value", json!({"entity": "hero", "component": "Transform", "field": "y", "step": 600})),
        ("copy.make", json!({"name": "budget"})),
        ("copy.land", json!({"copy": "budget", "says": []})),
    ];
    for command in CORE {
        let held = asked.iter().any(|(name, _)| name == command);
        let elsewhere = ELSEWHERE.iter().any(|(name, _)| name == command);
        assert!(held ^ elsewhere, "{command}: each core tool is held here or named in ELSEWHERE, once");
    }
    let mut over = Vec::new();
    let mut read = Vec::new();
    for (command, arguments) in &asked {
        if *command == "copy.land" {
            fs::write(home.join(".frost/copies/budget/main.luau"), format!("{script}-- a comment\n"))
                .unwrap();
        }
        let answer = agent.tool(&command.replace('.', "_"), arguments);
        if *command == "frame.capture" && answer["isError"] == true && answer.to_string().contains("E0201") {
            println!("SKIPPED frame.capture: this machine has no graphics adapter (E0201)");
            continue;
        }
        assert_eq!(answer["isError"], false, "{command} is answered, not refused: {answer}");
        // What a model reads: the text, not a picture's block.
        let text: usize = answer["content"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|block| block["text"].as_str())
            .map(str::len)
            .sum();
        read.push(format!("{command} {text}"));
        if text > BUDGET {
            over.push(format!("{command}: {text} bytes"));
        }
    }
    eprintln!("bytes read: {}", read.join(", "));
    assert!(over.is_empty(), "over {BUDGET} bytes: {}", over.join("; "));
}

#[test]
fn change_answers_page_whole_parts_without_losing_any() {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/platformer");
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("budget_pages");
    let _ = fs::remove_dir_all(&home);
    copy(&from, &home);
    let jumped = home.join("jumped");
    fs::create_dir_all(&jumped).unwrap();
    let script = fs::read_to_string(home.join("main.luau")).unwrap();
    fs::write(jumped.join("main.luau"), script.replacen("262,", "300,", 1)).unwrap();
    let mut agent = Agent::start(&home.join("game.toml"));
    for command in ["change_test", "change_prove"] {
        let mut args = if command == "change_prove" {
            json!({"says": ["hero.Hero"], "edits": [{"path": "main.luau", "find": "local JUMP, RISE, FALL, MAX_FALL = 262,", "replace": "local JUMP, RISE, FALL, MAX_FALL = 300,"}]})
        } else {
            json!({"says": ["hero.Hero"], "folder": jumped})
        };
        let mut found = Vec::new();
        let mut total = None;
        loop {
            let answer = agent.tool(command, &args);
            assert_eq!(answer["isError"], false, "{answer}");
            let bytes: usize = answer["content"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|block| block["text"].as_str())
                .map(str::len)
                .sum();
            assert!(bytes <= BUDGET, "{command}: {bytes} bytes: {answer}");
            let result = &answer["structuredContent"];
            let parts = result["differs_all"].as_array().unwrap();
            assert!(!parts.is_empty(), "a page must make progress: {result}");
            let expected = *total.get_or_insert(result["total"].as_u64().unwrap() as usize);
            for part in parts {
                assert!(!found.contains(part), "repeated part: {part}");
                assert!(part["part"].is_string() || part["parts"].is_array(), "{part}");
                assert!(part["step"].is_u64() || part["first"].is_u64(), "{part}");
                found.push(part.clone());
            }
            let remaining = result["remaining"].as_u64().unwrap() as usize;
            assert_eq!(found.len() + remaining, expected);
            if remaining == 0 {
                break;
            }
            let next = &result["next"][0];
            assert_eq!(next["tool"], command);
            args = next["args"].clone();
            assert_eq!(args["after"], found.len());
        }
        assert!(found.len() > 1, "{command}: exercises several unexpected parts");
    }
}
