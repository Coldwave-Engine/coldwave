//! `change.prove`: a change given as edits, held to what it says and played to the end of
//! the recording beside the game, so the answer says how the run's ending changed (an
//! agent made a hero jump higher; the recorded run then no longer won, and nothing said so).

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{json, Value};

/// The ball goes right `SPEED` a step, and the game is won once it is past 500.
fn go(speed: &str) -> String {
    format!(
        "local SPEED = {speed}

function step(dt)
    local ball = find(\"ball\")
    local x = get(ball, \"Transform\", \"x\") + SPEED
    set(ball, \"Transform\", \"x\", x)
    if x >= 500 then set(find(\"game\"), \"Game\", \"mode\", \"win\") end
end
"
    )
}

const PROJECT: &str = "scene = \"s.toml\"
scripts = [\"go.luau\"]
replay = { steps = 600, checksum = \"0000000000000000\" }

[components]
Game = { mode = \"play\" }
";

const SCENE: &str = "[ball]\nTransform = { x = 0, y = 270 }\nRect = { w = 8, h = 8 }\n\n[game]\nGame = {}\n";

fn made(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("prove_{test}"));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    for (name, text) in [("game.toml", PROJECT), ("s.toml", SCENE), ("go.luau", &go("1"))] {
        fs::write(folder.join(name), text).unwrap();
    }
    let game = folder.join("game.toml");
    let written = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["test", "--write", game.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(written.status.success(), "{}", String::from_utf8_lossy(&written.stdout));
    game
}

/// The game served on standard streams, by its bare file name from its folder.
struct Served {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    id: u64,
}

impl Served {
    fn start(game: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .current_dir(game.parent().unwrap())
            .args(["serve", "game.toml"])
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
        serde_json::from_str(&reply).unwrap()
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

fn slower() -> Value {
    json!([{"path": "go.luau", "find": "local SPEED = 1", "replace": "local SPEED = 0.5"}])
}

#[test]
fn a_change_that_moves_the_run_s_ending_says_so_first_and_names_every_part_it_moved() {
    let game = made("ending");
    let before = fs::read(game.with_file_name("go.luau")).unwrap();
    let mut served = Served::start(&game);
    let proved = served.call("change.prove", json!({"says": ["ball.Transform"], "edits": slower()}));
    assert_eq!(proved["passes"], false, "{proved}");
    let line = proved["line"].as_str().unwrap();
    assert!(
        line.starts_with("The recorded run ends otherwise at step 600: Game.mode play (was win)."),
        "{line}"
    );
    assert_eq!(
        proved["outcome"],
        json!([{"what": "Game.mode", "thing": "game", "was": "win", "now": "play"}])
    );
    let parts: Vec<&str> =
        proved["differs_all"].as_array().unwrap().iter().filter_map(|one| one["part"].as_str()).collect();
    assert_eq!(parts, ["game.Game"], "{proved}");
    assert_eq!(proved["differs_all"][0]["first"], 500, "the original run wins at step 500");
    // The next ask says every part it moved and holds the run to the ending it had.
    let next = &proved["next"][0];
    assert_eq!(next["tool"], "change_prove", "{proved}");
    assert_eq!(next["args"]["says"], json!(["ball.Transform", "game.Game"]));
    assert_eq!(next["args"]["expect"], json!([{"field": "Game.mode", "value": "win"}]));
    // Made as said, it differs only where it says, and still does not win.
    let mut asked = next["args"].clone();
    asked["edits"] = slower();
    let again = served.call("change.prove", asked);
    assert_eq!((&again["passes"], &again["test"]["passes"]), (&json!(false), &json!(true)), "{again}");
    assert_eq!(again["expect"], json!([{"expect": "Game.mode = \"win\"", "holds": false, "now": "play"}]));
    // The recording cannot win the changed game: who can say whether anyone can is named.
    assert!(again["next"][0]["why"].as_str().unwrap().contains("pilot does (game_playtest)"), "{again}");
    // Nothing of the game was written.
    assert_eq!(fs::read(game.with_file_name("go.luau")).unwrap(), before);
    let answer = serde_json::to_string(&proved).unwrap();
    assert!(answer.len() < 4096, "one answer within 4 KB: {} bytes", answer.len());
}

#[test]
fn a_change_that_says_nothing_and_moves_nothing_passes_and_a_find_not_there_names_the_nearest_line() {
    let game = made("nothing");
    let mut served = Served::start(&game);
    let edits =
        json!([{"path": "go.luau", "find": "local SPEED = 1", "replace": "local SPEED = 1 -- a step"}]);
    let proved = served.call("change.prove", json!({"says": [], "edits": edits}));
    assert_eq!(proved["passes"], true, "{proved}");
    assert!(proved["next"][0]["why"].as_str().unwrap().contains("frost test --write"), "{proved}");
    let refused = served.ask(
        "change.prove",
        json!({"says": [], "edits": [{"path": "go.luau", "find": "local SPEED = 2", "replace": "x"}]}),
    );
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("\"find\" is not in go.luau (the line most like it is 1: `local SPEED = 1`)"),
        "{message}"
    );
    let outside =
        served.ask("change.prove", json!({"says": [], "edits": [{"path": "../x.luau", "text": ""}]}));
    assert!(outside["error"]["message"].as_str().unwrap().contains("a file of the game"), "{outside}");
}

/// The answers of the loop end with the ask to make next: a test that fails, the proof of
/// every part; a try that misses its goal, where the goal stood; a try that reaches it,
/// the input that did; a value's writer, its line and its history.
#[test]
fn the_loop_s_answers_name_the_next_ask() {
    let game = made("next");
    let edits = game.with_file_name("edits");
    fs::create_dir_all(&edits).unwrap();
    fs::write(edits.join("go.luau"), go("0.5")).unwrap();
    let mut served = Served::start(&game);
    let folder = edits.to_str().unwrap();
    let tested = served.call("change.test", json!({"says": ["ball.Transform"], "folder": folder}));
    assert_eq!(tested["passes"], false, "{tested}");
    assert_eq!(tested["next"][0]["tool"], "change_prove", "{tested}");
    assert_eq!(tested["next"][0]["args"], json!({"says": ["ball.Transform"], "folder": folder}));
    assert_eq!(tested["next"][1]["tool"], "blame_value", "{tested}");
    assert_eq!(tested["next"][1]["args"]["step"], tested["differs"]["step"]);
    let held = served.call("change.test", json!({"says": ["ball.Transform", "game.Game"], "folder": folder}));
    assert_eq!(held["passes"], true, "{held}");
    assert!(held["next"][0]["why"].as_str().unwrap().contains("frost test --write"), "{held}");

    let checked = served.call("game.check", json!({}));
    assert_eq!(checked["next"][1]["tool"], "game_playtest", "{checked}");
    let goal = json!({"field": "Game.mode", "value": "win"});
    let missed = served.call("game.try", json!({"inputs": [{"steps": 100}], "until": goal}));
    assert_eq!((&missed["reached"], &missed["at_end"]), (&json!(false), &json!(["play"])), "{missed}");
    assert!(
        missed["next"][0]["why"].as_str().unwrap().contains("it stood at [\"play\"] at step 100"),
        "{missed}"
    );
    let reached = served.call("game.try", json!({"inputs": [{"steps": 500}], "until": goal}));
    assert_eq!(reached["reached"], true, "{reached}");
    assert!(reached.get("at_end").is_none(), "{reached}");
    assert_eq!(reached["next"][0]["tool"], "input_history", "{reached}");
    let history = served.call("input.history", json!({}));
    assert!(history["next"][0]["why"].as_str().unwrap().contains("replay = { steps = 500"), "{history}");

    let blamed = served
        .call("blame.value", json!({"entity": "game", "component": "Game", "field": "mode", "step": 550}));
    assert_eq!(blamed["next"][0]["why"], "read go.luau:7, the line that wrote it", "{blamed}");
    assert_eq!(blamed["next"][1]["tool"], "world_series", "{blamed}");
}

/// The Party film: an agent's proof in the person's game wrote the frame now and what changed
/// of each shot that changed into the game's `shots/`, and a landing took them along. A proof
/// keeps them in its own folder, never among the game's files, and `frost review` accepts the
/// frame from there.
#[test]
fn a_proof_keeps_what_it_found_of_a_shot_out_of_the_game() {
    let game = made("pictures");
    let project = fs::read_to_string(&game).unwrap();
    fs::write(&game, format!("shots = [{{ name = \"end\", step = 600 }}]\n{project}")).unwrap();
    let took = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["test", "--write", game.to_str().unwrap()])
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&took.stdout);
    if said.contains("no graphics adapter") {
        eprintln!("SKIPPED: no graphics adapter to take the shot with");
        return;
    }
    let folder = game.parent().unwrap();
    let shots = || {
        let mut names: Vec<String> = fs::read_dir(folder.join("shots"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    };
    assert_eq!(shots(), ["end.png"], "{said}");
    let mut served = Served::start(&game);
    let proved =
        served.call("change.prove", json!({"says": ["ball.Transform", "game.Game"], "edits": slower()}));
    let found = &proved["test"]["shots"][0];
    assert_eq!((&found["name"], &found["changed"]), (&json!("end"), &json!(true)), "{proved}");
    assert_eq!(
        (found["new"].as_str().unwrap(), found["diff"].as_str().unwrap()),
        (".frost/prove/shots/end.new.png", ".frost/prove/shots/end.diff.png")
    );
    assert_eq!(shots(), ["end.png"], "nothing of the proof is the game's");
    drop(served);

    let pending = fs::read(folder.join(".frost/prove/shots/end.new.png")).unwrap();
    let mut review = Command::new(env!("CARGO_BIN_EXE_frost"))
        .current_dir(folder)
        .arg("review")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    review.stdin.take().unwrap().write_all(b"accept\n").unwrap();
    let reviewed = review.wait_with_output().unwrap();
    assert!(reviewed.status.success(), "{}", String::from_utf8_lossy(&reviewed.stdout));
    assert_eq!(fs::read(folder.join("shots/end.png")).unwrap(), pending);
    assert_eq!(shots(), ["end.png"]);
}
