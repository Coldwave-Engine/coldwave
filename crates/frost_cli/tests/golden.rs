//! The golden-path CLI verbs use the protocol's proof and verdict. No git writes or
//! graphics adapter are needed by these tests.
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn frost(folder: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).current_dir(folder).args(args).output().unwrap()
}
fn out(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}
fn made(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("golden_{name}"));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("game.toml"), "scene = \"s.toml\"\nscripts = [\"go.luau\"]\nreplay = { steps = 30, checksum = \"0000000000000000\" }\n").unwrap();
    fs::write(folder.join("s.toml"), "[ball]\nTransform = { x = 0, y = 0 }\n").unwrap();
    fs::write(folder.join("go.luau"), script(1, true)).unwrap();
    let written = frost(&folder, &["test", "--write", "game.toml"]);
    assert!(written.status.success(), "{}", out(&written));
    folder
}
fn script(speed: u32, work: bool) -> String {
    format!("function step(dt)\n local ball = find(\"ball\")\n {}\n set(ball, \"Transform\", \"x\", get(ball, \"Transform\", \"x\") + {speed})\nend\n", if work { "local s = 0 for i = 1, 400 do s += i end" } else { "" })
}
fn serve(folder: &Path, method: &str, params: Value) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
        .current_dir(folder)
        .args(["serve", "game.toml"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(
        child.stdin.take().unwrap(),
        "{}",
        json!({"jsonrpc":"2.0","id":1,"method":method,"params":params})
    )
    .unwrap();
    let output = child.wait_with_output().unwrap();
    let reply: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(reply.get("error").is_none(), "{reply}");
    reply["result"].clone()
}

#[test]
fn prove_reports_then_gates_the_working_tree_without_writing_it() {
    let folder = made("prove");
    fs::write(folder.join("go.luau"), script(2, true)).unwrap();
    let project = fs::read(folder.join("game.toml")).unwrap();
    let source = fs::read(folder.join("go.luau")).unwrap();
    let report = frost(&folder, &["prove"]);
    assert!(report.status.success(), "{} {:?}", out(&report), report.stderr);
    let text = out(&report);
    assert!(text.lines().last().unwrap().starts_with("CHANGED:"), "{text}");
    assert!(text.contains("ball.Transform") && text.contains("go.luau:4"), "{text}");
    assert!(!text.contains("next:"));
    assert!(String::from_utf8_lossy(&report.stderr).starts_with("next:"));
    let gate = frost(&folder, &["prove", "--says", "", "--json"]);
    assert_eq!(gate.status.code(), Some(1), "{}", out(&gate));
    let held = frost(&folder, &["prove", "--says", "Transform.x", "--json"]);
    assert!(held.status.success(), "{} {:?}", out(&held), held.stderr);
    let answer: Value = serde_json::from_slice(&held.stdout).unwrap();
    assert_eq!(answer["passes"], true);
    assert_eq!(answer["baseline"], "accepted");
    assert!(held.stdout.len() <= 4096);
    assert_eq!(fs::read(folder.join("game.toml")).unwrap(), project);
    assert_eq!(fs::read(folder.join("go.luau")).unwrap(), source);
}

#[test]
fn optimize_uses_the_same_verdict_for_a_copy_and_an_accepted_baseline() {
    let folder = made("optimize");
    serve(&folder, "copy.make", json!({"name":"lean"}));
    fs::write(folder.join(".frost/copies/lean/go.luau"), script(1, false)).unwrap();
    let protocol = serve(&folder, "optimize.try", json!({"copy":"lean","metric":"work","rounds":1}));
    let copied =
        frost(&folder, &["optimize", "try", "--copy", "lean", "--metric", "work", "--rounds", "1", "--json"]);
    assert!(copied.status.success(), "{} {:?}", out(&copied), copied.stderr);
    let answer: Value = serde_json::from_slice(&copied.stdout).unwrap();
    assert_eq!(answer["verdict"], protocol["verdict"]);
    assert_eq!(answer["ab"]["identical"], true);
    fs::write(folder.join("go.luau"), script(1, false)).unwrap();
    let working =
        frost(&folder, &["optimize", "try", "--against", "accepted", "--metric", "work", "--rounds", "1"]);
    assert!(working.status.success(), "{} {:?}", out(&working), working.stderr);
    let text = out(&working);
    assert!(text.lines().last().unwrap().starts_with("ACCEPTED:") && text.contains("same game"), "{text}");
    assert!(
        text.contains("quartiles") && String::from_utf8_lossy(&working.stderr).trim() == "next: frost land"
    );
    fs::write(folder.join("go.luau"), script(2, false)).unwrap();
    let rejected =
        frost(&folder, &["optimize", "try", "--against", "accepted", "--metric", "work", "--rounds", "1"]);
    assert_eq!(rejected.status.code(), Some(1), "{}", out(&rejected));
    assert!(out(&rejected).lines().last().unwrap().starts_with("REJECTED:"));
}

#[test]
fn land_a_copy_and_review_an_empty_queue() {
    let folder = made("land");
    serve(&folder, "copy.make", json!({"name":"lean"}));
    fs::write(folder.join(".frost/copies/lean/go.luau"), script(1, false)).unwrap();
    let landed = frost(&folder, &["land", "--copy", "lean"]);
    assert!(landed.status.success(), "{} {:?}", out(&landed), landed.stderr);
    assert!(out(&landed).lines().last() == Some("LANDED"));
    assert_eq!(fs::read_to_string(folder.join("go.luau")).unwrap(), script(1, false));
    let review = frost(&folder, &["review"]);
    assert!(review.status.success());
    assert_eq!(out(&review), "REVIEW: 0 changed shots, 0 unaccepted\n");
}

#[test]
fn the_new_verbs_have_help_and_refuse_unknown_arguments() {
    let folder = made("help");
    for verb in ["profile", "optimize", "prove", "land", "review"] {
        let help = frost(&folder, &[verb, "--help"]);
        assert!(help.status.success(), "{verb}: {}", out(&help));
        let bad = frost(&folder, &[verb, "--not-an-option"]);
        assert_eq!(bad.status.code(), Some(2), "{verb}: {}", out(&bad));
    }
}

#[test]
fn review_only_accept_writes_the_exact_pending_pixels() {
    let folder = made("review");
    let project = fs::read_to_string(folder.join("game.toml")).unwrap();
    fs::write(folder.join("game.toml"), format!("shots = [{{ name = \"test\", step = 0 }}]\n{project}"))
        .unwrap();
    let png = |value| {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(&[value, 0, 0, 255, 0, 200, 0, 255]).unwrap();
        bytes
    };
    let (old, new) = (png(50), png(100));
    fs::create_dir(folder.join("shots")).unwrap();
    fs::write(folder.join("shots/test.png"), &old).unwrap();
    // Pending where a proof keeps it: in its own folder, never the game's.
    let pending = folder.join(".frost/prove/shots/test.new.png");
    fs::create_dir_all(pending.parent().unwrap()).unwrap();
    fs::write(&pending, &new).unwrap();
    for (choice, expected, code) in [("reject\n", &old, 1), ("skip\n", &old, 1), ("accept\n", &new, 0)] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .current_dir(&folder)
            .arg("review")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(choice.as_bytes()).unwrap();
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(code), "{} {:?}", out(&output), output.stderr);
        assert_eq!(fs::read(folder.join("shots/test.png")).unwrap(), *expected);
    }
    assert!(!pending.exists());
}

#[test]
fn a_report_still_fails_when_a_later_step_crashes() {
    let folder = made("late_failure");
    let source = script(2, false).replace(
        " local ball",
        " state.n = (state.n or 0) + 1\n if state.n == 20 then error(\"broken later\") end\n local ball",
    );
    fs::write(folder.join("go.luau"), source).unwrap();
    let output = frost(&folder, &["prove", "--json"]);
    assert_eq!(output.status.code(), Some(1), "{} {:?}", out(&output), output.stderr);
    let answer: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(answer["verdict"], "FAILED");
    assert_eq!(answer["test"]["failed"], "plays");
}

#[test]
fn saying_one_field_does_not_hide_another_field_of_the_same_component() {
    let folder = made("two_fields");
    let source = script(2, false).replace("\nend", "\n set(ball, \"Transform\", \"y\", 10)\nend");
    fs::write(folder.join("go.luau"), source).unwrap();
    let output = frost(&folder, &["prove", "--says", "Transform.x", "--json"]);
    assert_eq!(output.status.code(), Some(1), "{} {:?}", out(&output), output.stderr);
    let answer: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        answer["differs_all"].as_array().unwrap().iter().any(|part| part["part"] == "ball.Transform"),
        "{answer}"
    );
}

#[test]
fn a_changed_binary_without_historical_bytes_is_not_proved_as_the_same_picture() {
    let folder = made("binary_baseline");
    let path = folder.join(".frost/accepted/game/manifest.json");
    let mut manifest: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    manifest["files"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"old.wav", "kept":null, "hash":"old bytes"}));
    fs::write(&path, manifest.to_string()).unwrap();
    fs::write(folder.join("old.wav"), b"new bytes").unwrap();
    let output = frost(&folder, &["prove"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Use --against HEAD"));
}

#[test]
fn proof_pages_keep_every_whole_part_and_writer_beyond_twelve() {
    let folder = made("pages");
    let names: Vec<_> = (0..35).map(|n| format!("thing_{n:02}_{}", "long_name".repeat(5))).collect();
    let scene =
        names.iter().map(|name| format!("[{name}]\nTransform = {{ x = 0, y = 0 }}\n")).collect::<String>();
    fs::write(folder.join("s.toml"), scene).unwrap();
    fs::write(folder.join("go.luau"), "function step(dt) end\n").unwrap();
    assert!(frost(&folder, &["test", "--write", "game.toml"]).status.success());
    let script = names
        .iter()
        .map(|name| format!(" set(find(\"{name}\"), \"Transform\", \"x\", 1)\n"))
        .collect::<String>();
    fs::write(folder.join("go.luau"), format!("function step(dt)\n{script}end\n")).unwrap();
    let mut after = 0;
    let mut seen = Vec::new();
    loop {
        let output = frost(&folder, &["prove", "--json", "--after", &after.to_string()]);
        assert!(output.status.success(), "{} {:?}", out(&output), output.stderr);
        assert!(output.stdout.len() <= 4096);
        let answer: Value = serde_json::from_slice(&output.stdout).unwrap();
        let parts = answer["differs_all"].as_array().unwrap();
        assert!(!parts.is_empty());
        for part in parts {
            assert_eq!(part["first"], 1);
            assert_eq!(part["writer"]["file"], "go.luau");
            seen.push(part["part"].as_str().unwrap().to_owned());
        }
        after += parts.len();
        if answer["remaining"].as_u64().unwrap_or(0) == 0 {
            break;
        }
        assert!(answer["next"].as_str().unwrap().contains(&format!("--after {after}")));
        assert!(after < names.len());
    }
    let expected: Vec<_> = names.iter().map(|name| format!("{name}.Transform")).collect();
    seen.sort();
    assert_eq!(seen, expected);
}
