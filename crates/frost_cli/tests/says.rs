//! `frost test --says`: a change held to differ from the committed game only where it said.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().expect("the frost binary runs")
}

fn git(folder: &Path, args: &[&str]) -> bool {
    let identity =
        ["-c", "user.name=test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"];
    Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(identity)
        .args(args)
        .output()
        .is_ok_and(|ran| ran.status.success())
}

/// Moves the ball one to the right a step. `extra` is a line put in after the move.
fn script(extra: &str) -> String {
    format!(
        "function step(dt)
    local ball = find(\"ball\")
    state.n = (state.n or 0) + 1
    local x = get(ball, \"Transform\", \"x\")
    set(ball, \"Transform\", \"x\", x + 1)
{extra}end
"
    )
}

/// A square picture of one colour, 8 by 8.
fn picture(rgb: [u8; 3]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 8, 8);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&rgb.repeat(64)).unwrap();
    writer.finish().unwrap();
    bytes
}

/// A repository of its own with one committed game in it, a sprite on the ball and a
/// shot at step 100. `None`, after saying so, on a machine without git.
fn committed(test: &str) -> Option<PathBuf> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    if !git(&folder, &["init", "-q"]) {
        println!("SKIPPED {test}: this machine has no git");
        return None;
    }
    let game = folder.join("game.toml");
    let project = "scene = \"s.toml\"\nscripts = [\"go.luau\"]\nshots = [{ name = \"mid\", step = 100 }]\nreplay = { steps = 600, checksum = \"0000000000000000\" }\n";
    fs::write(&game, project).unwrap();
    fs::write(
        folder.join("s.toml"),
        "[ball]\nTransform = { x = 0, y = 270 }\nSprite = { image = \"ball.png\", w = 64, h = 64 }\n",
    )
    .unwrap();
    fs::write(folder.join("go.luau"), script("")).unwrap();
    fs::write(folder.join("ball.png"), picture([200, 40, 40])).unwrap();
    // Its replay is written; its shot has no picture kept, which --says does not read.
    frost(&["test", "--write", game.to_str().unwrap()]);
    assert!(git(&folder, &["add", "-A"]) && git(&folder, &["commit", "-q", "-m", "the game"]));
    Some(game)
}

fn says(game: &Path, args: &[&str]) -> (Option<i32>, String) {
    let mut all = vec!["test"];
    all.extend_from_slice(args);
    all.push(game.to_str().unwrap());
    let output = frost(&all);
    let said =
        String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr);
    (output.status.code(), said)
}

/// From step 362 on, the ball moves one more a step.
const FASTER: &str = "    if state.n >= 362 then set(ball, \"Transform\", \"x\", x + 2) end\n";

#[test]
fn a_change_that_differs_only_where_it_said_passes_and_one_that_differs_elsewhere_fails() {
    let Some(game) = committed("says_where") else { return };
    fs::write(game.with_file_name("go.luau"), script(FASTER)).unwrap();

    let (code, said) = says(&game, &["--says", "Transform.x@362"]);
    assert_eq!(code, Some(0), "{said}");
    assert!(
        said.contains(
            "ok: differs from the game as committed only where it said: Transform.x from step 362 (first at step 362); 600 steps"
        ),
        "{said}"
    );

    // Said of another field: what differs is named, with the line that wrote it.
    let (code, said) = says(&game, &["--says", "Transform.y"]);
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("FAILED: at step 362 ball.Transform.x is "), "{said}");
    assert!(said.contains("last written by") && said.contains("go.luau:6"), "{said}");
    assert!(said.contains("It differs where the change did not say (it said: Transform.y)."), "{said}");

    // Said from a later step: the change came before it.
    let (code, said) = says(&game, &["--says", "Transform.x@400"]);
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("FAILED: at step 362 ball.Transform.x"), "{said}");
    assert!(said.contains("(it said: Transform.x from step 400)"), "{said}");

    // Said of more than it changed: a warning, not a failure.
    let (code, said) = says(&game, &["--says", "Transform.x@362,state:go.luau"]);
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("warning: said state:go.luau, but it is the same at every step"), "{said}");

    // The answer for a program.
    let (code, said) = says(&game, &["--says", "Transform.y", "--json"]);
    assert_eq!(code, Some(1));
    let answer: Value = serde_json::from_str(said.lines().next().unwrap()).unwrap();
    assert_eq!(answer["passes"], false);
    assert_eq!(
        answer["said"],
        serde_json::json!([{"part": "Transform.y", "from": 0, "first_differs": null}])
    );
    let differs = &answer["differs"];
    assert_eq!(
        (&differs["step"], &differs["entity"], &differs["field"]),
        (&362.into(), &"ball".into(), &"x".into())
    );
    assert!(differs["writer"].as_str().unwrap().contains("go.luau:6"), "{answer}");
    assert!(answer["shots"].is_array());
}

#[test]
fn a_picture_that_changed_where_nothing_was_said_to_fails_with_the_shot_s_name() {
    let Some(game) = committed("says_shot") else { return };
    // The world is the same; what is drawn of it is not.
    fs::write(game.with_file_name("ball.png"), picture([40, 40, 200])).unwrap();
    let (code, said) = says(&game, &["--says", "Transform.x@500"]);
    if said.contains("E0201") {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("the shot mid at step 100 is not the picture of the game as committed"), "{said}");
    // A change said of the step the shot is at passes it.
    fs::write(game.with_file_name("go.luau"), script("    if state.n == 100 then state.flash = true end\n"))
        .unwrap();
    let (code, said) = says(&game, &["--says", "state:go.luau@100"]);
    assert_eq!(code, Some(0), "{said}");
}

#[test]
fn without_a_change_against_a_commit_it_says_so_and_exits_2() {
    let Some(game) = committed("says_nothing") else { return };
    let (code, said) = says(&game, &["--says", "Transform.x"]);
    assert_eq!(code, Some(2), "{said}");
    assert!(said.contains("help: git init && git add -A && git commit -m base"), "{said}");
    assert!(said.contains("E0523") && said.contains("nothing in its folder differs from `HEAD`"), "{said}");
    fs::write(game.with_file_name("go.luau"), script(FASTER)).unwrap();
    let (code, said) = says(&game, &["--says", "Transform.x", "--against", "no-such-commit"]);
    assert_eq!(code, Some(2), "{said}");
    assert!(said.contains("not in a git commit `no-such-commit`"), "{said}");
    let (code, said) = says(&game, &["--says", "Nothing.x"]);
    assert_eq!(code, Some(2), "{said}");
    assert!(said.contains("`Nothing.x` is not a part of this game"), "{said}");
}

/// Asks a served game (`frost serve`, or `frost mcp` when `mcp`) the lines and returns each
/// reply.
fn served(verb: &str, game: &Path, requests: &[Value]) -> Vec<Value> {
    use std::io::Write;
    let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args([verb, game.to_str().unwrap()])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let lines: Vec<String> = requests.iter().map(Value::to_string).collect();
    child.stdin.take().unwrap().write_all((lines.join("\n") + "\n").as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn a_change_is_held_to_what_it_said_over_the_protocol_and_mcp_as_by_the_command_line() {
    let Some(game) = committed("says_protocol") else { return };
    fs::write(game.with_file_name("go.luau"), script(FASTER)).unwrap();
    let ask = |id: u32, says: Value| serde_json::json!({"jsonrpc": "2.0", "id": id, "method": "change.test", "params": {"says": says}});
    let replies = served(
        "serve",
        &game,
        &[
            ask(1, serde_json::json!(["Transform.x@362"])),
            ask(2, serde_json::json!(["Transform.y"])),
            ask(3, serde_json::json!([])),
        ],
    );
    let held = &replies[0]["result"];
    assert_eq!(held["passes"], true, "{held}");
    assert!(
        held["line"]
            .as_str()
            .unwrap()
            .starts_with("differs from the game as committed only where it said: Transform.x from step 362"),
        "{held}"
    );
    assert_eq!(held["said"][0]["first_differs"], 362);
    let failed = &replies[1]["result"];
    assert_eq!(
        (&failed["passes"], &failed["differs"]["step"]),
        (&serde_json::json!(false), &serde_json::json!(362)),
        "{failed}"
    );
    assert_eq!(replies[2]["error"]["data"]["code"], "E0413", "{}", replies[2]);

    // The command line's answer is the same answer.
    let (_, line) = says(&game, &["--says", "Transform.x@362", "--json"]);
    let cli: Value = serde_json::from_str(line.lines().next().unwrap()).unwrap();
    for key in ["passes", "said", "differs", "shots"] {
        assert_eq!(cli[key], held[key], "{key}");
    }

    // An agent asks it as a tool.
    let call = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "change_test", "arguments": {"says": ["Transform.x@362"]}}});
    let tool = &served("mcp", &game, &[call])[0]["result"];
    assert_eq!(
        (&tool["isError"], &tool["structuredContent"]["passes"]),
        (&serde_json::json!(false), &serde_json::json!(true)),
        "{tool}"
    );
}

#[test]
fn one_run_names_parts_that_first_differ_at_different_steps() {
    let Some(game) = committed("says_every_part") else { return };
    fs::write(game.with_file_name("go.luau"), script(
        "    if state.n >= 10 then set(ball, \"Transform\", \"x\", x + 2) end\n    if state.n >= 20 then set(ball, \"Transform\", \"y\", 271) end\n"
    )).unwrap();
    let (code, text) = says(&game, &["--says", "state:go.luau", "--json"]);
    assert_eq!(code, Some(1), "{text}");
    let answer: Value = serde_json::from_str(text.trim()).unwrap();
    let parts = answer["differs_all"].as_array().unwrap();
    assert!(parts.iter().any(|p| p["part"] == "Transform.x" && p["step"] == 10), "{answer}");
    assert!(parts.iter().any(|p| p["part"] == "Transform.y" && p["step"] == 20), "{answer}");
    assert!(parts.iter().all(|p| p["writer"].is_string()), "{answer}");
    assert_eq!(answer["says"], "state:go.luau,Transform.x,Transform.y");
    let (code, text) = says(&game, &["--says", "state:go.luau"]);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("help: if meant, --says state:go.luau,Transform.x,Transform.y"), "{text}");
}

#[test]
fn a_new_pong_without_git_has_a_baseline_and_names_both_unexpected_parts() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost-pong-without-git-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    let made = Command::new(env!("CARGO_BIN_EXE_frost"))
        .env("PATH", folder.join("no-programs"))
        .args(["new", folder.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    assert!(folder.join(".frost/accepted/game/manifest.json").is_file());
    let script = folder.join("pong.luau");
    let text = fs::read_to_string(&script).unwrap();
    assert!(text.contains("paddle_speed = 330"));
    fs::write(script, text.replace("paddle_speed = 330", "paddle_speed = 360")).unwrap();
    let game = folder.join("game.toml");
    let output = Command::new(env!("CARGO_BIN_EXE_frost"))
        .env("PATH", folder.join("no-programs"))
        .args(["test", "--says", "state:pong.luau", "--json", game.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", String::from_utf8_lossy(&output.stderr));
    let answer: Value = serde_json::from_slice(&output.stdout).unwrap();
    let parts = answer["differs_all"].as_array().unwrap();
    for part in ["Transform.y", "Ball.dx"] {
        assert!(parts.iter().any(|entry| entry["part"] == part), "{answer}");
        assert!(answer["says"].as_str().unwrap().split(',').any(|p| p == part), "{answer}");
    }
    let mut params = serde_json::json!({"says": ["state:pong.luau"]});
    let mut all = Vec::new();
    loop {
        let replies = served(
            "serve",
            &game,
            &[serde_json::json!({"jsonrpc":"2.0", "id":1,
            "method":"change.test", "params":params})],
        );
        let result = &replies[0]["result"];
        assert!(result.to_string().len() <= 4096, "{result}");
        let page = result["differs_all"].as_array().unwrap();
        assert!(!page.is_empty(), "{result}");
        all.extend(page.iter().cloned());
        if result["remaining"].as_u64().unwrap_or(0) == 0 {
            break;
        }
        params = result["next"][0]["args"].clone();
        assert_eq!(params["after"], all.len());
    }
    assert_eq!(serde_json::json!(all), answer["differs_all"]);
    let _ = fs::remove_dir_all(&folder);
}

/// Cinder committed in a repository of its own, then its jump made higher: the hero
/// leaves the ground faster at step 154 and the whole run on the recorded input follows.
fn cinder_with_a_higher_jump(test: &str) -> Option<PathBuf> {
    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().map(Result::unwrap) {
            let path = entry.path();
            if path.is_dir() {
                copy(&path, &to.join(entry.file_name()));
            } else {
                fs::copy(&path, to.join(entry.file_name())).unwrap();
            }
        }
    }
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = fs::remove_dir_all(&folder);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/platformer"), &folder);
    if !git(&folder, &["init", "-q"]) {
        println!("SKIPPED {test}: this machine has no git");
        return None;
    }
    assert!(git(&folder, &["add", "-A"]) && git(&folder, &["commit", "-q", "-m", "cinder"]));
    let main = folder.join("main.luau");
    let script = fs::read_to_string(&main).unwrap();
    let higher =
        script.replace("local JUMP, RISE, FALL, MAX_FALL = 262,", "local JUMP, RISE, FALL, MAX_FALL = 300,");
    assert_ne!(script, higher, "Cinder's jump is where this test changes it");
    fs::write(&main, higher).unwrap();
    Some(folder.join("game.toml"))
}

/// Everything a higher jump changes on Cinder's recorded run, from the hero's first
/// higher step on: the hero, where it stands, what is drawn and made after it.
const JUMP_SAYS: &[&str] = &[
    "entities",
    "Hero",
    "Transform",
    "state:main.luau",
    "Sprite",
    "random",
    "Rect",
    "Speck",
    "Burst",
    "Blend",
    "Opacity",
    "Shape",
    "Game",
    "Text",
    "Ember",
    "Crawler",
    "Glow",
    "Emitter.fired",
    "Screen",
    "Heart",
    "Lantern",
    "Platform",
    "names",
];

#[test]
fn a_higher_jump_that_moves_the_hero_lands_when_it_says_so_and_fails_when_it_does_not() {
    let Some(game) = cinder_with_a_higher_jump("says_higher_jump") else { return };
    let ask = |id: u32, says: Vec<&str>| serde_json::json!({"jsonrpc": "2.0", "id": id, "method": "change.test", "params": {"says": says}});
    let unsaid: Vec<&str> = JUMP_SAYS.iter().copied().filter(|part| *part != "Transform").collect();
    let replies = served(
        "serve",
        &game,
        &[
            ask(1, JUMP_SAYS.to_vec()),
            ask(2, unsaid),
            // A long engine sentence about the first unexpected part is answered whole,
            // never refused as too large to page.
            ask(3, vec!["Hero", "Transform", "Sprite", "state:main.luau", "entities"]),
        ],
    );
    let said = &replies[0]["result"];
    assert_eq!(said["passes"], true, "{}", replies[0]);
    let transform = said["said"].as_array().unwrap().iter().find(|part| part["part"] == "Transform").unwrap();
    assert_eq!(transform["first_differs"], 154, "{said}");

    let unsaid = &replies[1]["result"];
    assert_eq!(unsaid["passes"], false, "{}", replies[1]);
    assert_eq!(
        (&unsaid["differs"]["part"], &unsaid["differs"]["step"]),
        (&serde_json::json!("Transform.y"), &serde_json::json!(154))
    );

    let narrow = &replies[2]["result"];
    assert_eq!(narrow["passes"], false, "{}", replies[2]);
    assert_eq!(narrow["differs_all"][0]["part"], "random", "{narrow}");
    assert!(narrow["remaining"].as_u64().unwrap() > 0, "{narrow}");
}
