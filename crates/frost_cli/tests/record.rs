//! `frost run --record`: the session record, from the real binary.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// Runs a game with a record and returns whether it worked, what it printed and the
/// record's lines.
fn recorded(game: &Path, steps: &str, file: &Path, more: &[&str]) -> (bool, String, Vec<Value>) {
    let mut args = vec!["run", "--headless", "--steps", steps, "--record", file.to_str().unwrap()];
    args.extend(more);
    args.push(game.to_str().unwrap());
    let output = Command::new(env!("CARGO_BIN_EXE_frost")).args(&args).output().unwrap();
    let lines = fs::read_to_string(file).unwrap();
    assert!(lines.ends_with('\n'));
    let lines = lines.lines().map(|line| serde_json::from_str(line).expect("every line is JSON")).collect();
    (output.status.success(), String::from_utf8(output.stdout).unwrap(), lines)
}

fn of_kind<'a>(lines: &'a [Value], kind: &str) -> Vec<&'a Value> {
    lines.iter().filter(|line| line["k"] == kind).collect()
}

#[test]
fn a_record_holds_the_input_events_sounds_and_checksums_of_a_run_on_the_game_s_clock() {
    let folder = scratch("record");
    let pong = root().join("fixtures/pong/game.toml");
    let (ok, printed, lines) = recorded(&pong, "2124", &folder.join("a.run.jsonl"), &[]);
    assert!(ok);

    // The header is a run file's, version 1, written by the game.
    assert_eq!(
        lines[0],
        json!({"robin.run": 1, "source": "game", "engine": "coldwave", "seed": 7, "step_hz": 60, "every": 60})
    );
    // Every record has its kind, its step, and that step's end in seconds, twice.
    for line in &lines[1..] {
        let (step, seconds) = (line["f"].as_u64().unwrap(), line["g"].as_f64().unwrap());
        assert!(line["k"].is_string() && line["t"] == line["g"], "{line}");
        assert!((seconds - step as f64 / 60.0).abs() < 1e-6, "{line}");
    }
    let steps: Vec<u64> = lines[1..].iter().map(|line| line["f"].as_u64().unwrap()).collect();
    assert!(steps.is_sorted(), "in the order it happened");

    // A sync at the start, every second and at the end, the last with the run's checksum.
    let syncs = of_kind(&lines, "sync");
    let at: Vec<u64> = syncs.iter().map(|sync| sync["f"].as_u64().unwrap()).collect();
    assert_eq!(at, (0..=35).map(|second| second * 60).chain([2124]).collect::<Vec<_>>());
    assert!(printed
        .contains(&format!("\nworld checksum: {}\n", syncs.last().unwrap()["checksum"].as_str().unwrap())));
    assert_eq!(syncs.last().unwrap()["checksum"], "c9017ffb53a25238");

    // The recorded match: the left paddle's first press and release, by player.
    let inputs = of_kind(&lines, "input");
    assert_eq!(
        *inputs[0],
        json!({"k": "input", "f": 61, "g": 1.016667, "t": 1.016667, "name": "move", "phase": "down", "value": -1.0, "player": 0})
    );
    assert_eq!(
        (&inputs[1]["phase"], &inputs[1]["f"], &inputs[1]["value"]),
        (&json!("up"), &json!(73), &json!(0.0))
    );
    assert!(inputs.iter().any(|input| input["player"] == 1));

    // What the script sent and asked to be heard, in the step it did.
    let beats = of_kind(&lines, "beat");
    let names: Vec<&str> = beats.iter().map(|beat| beat["name"].as_str().unwrap()).collect();
    assert_eq!(names.iter().filter(|name| **name == "point").count(), 6, "5 to 1");
    assert_eq!(names.last(), Some(&"win"));
    assert_eq!(
        (&beats[0]["name"], &beats[0]["f"], &beats[0]["entity"]),
        (&json!("serve"), &json!(45), &json!("e0.0"))
    );
    let sounds = of_kind(&lines, "sound");
    assert_eq!(
        **sounds.last().unwrap(),
        json!({"k": "sound", "f": 2117, "g": 35.283333, "t": 35.283333, "how": "play", "name": "sounds/win.wav", "volume": 1.0, "pitch": 1.0, "pan": 0.0})
    );

    // The same run writes the same bytes: nothing in it is read from a clock.
    recorded(&pong, "2124", &folder.join("b.run.jsonl"), &[]);
    assert_eq!(fs::read(folder.join("a.run.jsonl")).unwrap(), fs::read(folder.join("b.run.jsonl")).unwrap());
    // A shorter run agrees with it up to the last sync they share.
    let (_, _, short) = recorded(&pong, "130", &folder.join("c.run.jsonl"), &[]);
    let short_syncs = of_kind(&short, "sync");
    assert_eq!(short_syncs.len(), 4, "0, 60, 120 and the end at 130");
    assert_eq!(short_syncs[..3], syncs[..3]);
}

#[test]
fn a_record_notes_a_reload_and_the_error_that_stops_a_run() {
    let folder = scratch("record-stops");
    let fixture = root().join("fixtures/2d");
    let (game, script) = (folder.join("game.toml"), folder.join("demo.luau"));
    for file in ["game.toml", "demo.toml", "demo.luau"] {
        fs::copy(fixture.join(file), folder.join(file)).unwrap();
    }
    // A reload before step 30 of code that fails at its tenth step.
    let broken = folder.join("later").join("demo.luau");
    fs::create_dir_all(broken.parent().unwrap()).unwrap();
    fs::write(&broken, "state.n = 0\nfunction step(dt)\n  state.n += 1\n  if state.n == 10 then error(\"the floor gave way\") end\nend\n").unwrap();
    let flag = format!("30={}", broken.to_str().unwrap());
    let file = folder.join("stopped.run.jsonl");
    let (ok, _, lines) = recorded(&game, "100", &file, &["--reload", &flag]);
    assert!(!ok, "the run stopped");
    assert!(script.is_file());

    let logs = of_kind(&lines, "log");
    assert_eq!(
        *logs[0],
        json!({"k": "log", "f": 30, "g": 0.5, "t": 0.5, "level": "info", "text": "reloaded demo.luau"})
    );
    assert_eq!((&logs[1]["level"], &logs[1]["f"]), (&json!("error"), &json!(39)));
    let said = logs[1]["text"].as_str().unwrap();
    assert!(said.contains("E0302") && said.contains("the floor gave way"), "{said}");
    // The record ends where the run did, with the checksum there.
    let last = lines.last().unwrap();
    assert_eq!((&last["k"], &last["f"]), (&json!("sync"), &json!(39)));
    assert_eq!(logs.len(), 2);
}
