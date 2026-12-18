//! `optimize.try` under `frost serve`, which carries `change.test`: the engine's verdict
//! on a change made in a copy.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{json, Value};

/// Moves the ball by `by` a step; from step `from` on, also adds up 1 to 400 in a local,
/// which changes nothing of the world.
fn worker(from: u32, by: u32) -> String {
    format!(
        "function step(dt)\n    local ball = find(\"ball\")\n    state.n = (state.n or 0) + 1\n    if state.n >= {from} then local s = 0 for i = 1, 400 do s += i end end\n    set(ball, \"Transform\", \"x\", get(ball, \"Transform\", \"x\") + {by})\nend\n"
    )
}

/// The replies of `frost serve game` to `requests`, in order.
fn served(game: &Path, requests: &[(&str, Value)]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["serve", game.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for (id, (method, params)) in requests.iter().enumerate() {
        writeln!(input, "{}", json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn optimize_try_accepts_the_same_game_with_less_work_and_rejects_another_game() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_optimize_try");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    let project = "scene = \"s.toml\"\nscripts = [\"go.luau\"]\nreplay = { steps = 120, checksum = \"0000000000000000\" }\n";
    std::fs::write(&game, project).unwrap();
    std::fs::write(folder.join("s.toml"), "[ball]\nTransform = { x = 0, y = 0 }\n").unwrap();
    // The game as it is does needless work every step.
    std::fs::write(folder.join("go.luau"), worker(1, 1)).unwrap();
    let made =
        served(&game, &[("copy.make", json!({"name": "lean"})), ("copy.make", json!({"name": "other"}))]);
    assert!(made.iter().all(|reply| reply.get("error").is_none()), "{made:?}");
    let copies = folder.join(".frost/copies");
    std::fs::write(copies.join("lean/go.luau"), worker(1_000_000, 1)).unwrap();
    std::fs::write(copies.join("other/go.luau"), worker(1_000_000, 2)).unwrap();
    let replies = served(
        &game,
        &[
            ("optimize.levers", json!({})),
            ("optimize.try", json!({"copy": "lean", "metric": "work", "steps": 120, "rounds": 1})),
            ("optimize.try", json!({"copy": "other", "metric": "work", "steps": 120, "rounds": 1})),
        ],
    );
    assert!(replies[0]["result"]["levers"].is_array(), "{}", replies[0]);
    let lean = &replies[1]["result"];
    assert_eq!(lean["verdict"], "accepted", "{}", replies[1]);
    assert_eq!(lean["ab"]["identical"], true, "{lean}");
    let other = &replies[2]["result"];
    assert_eq!(other["verdict"], "rejected", "{}", replies[2]);
    assert!(other["why"].as_str().unwrap().contains("plays another game"), "{other}");
    // The 4 KB an agent's answer is held to.
    for reply in &replies[1..] {
        let bytes = reply["result"].to_string().len();
        assert!(bytes <= 4096, "{bytes} bytes: {reply}");
    }
}
