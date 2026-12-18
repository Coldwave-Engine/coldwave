//! A C# script saved while its game runs, as `frost dev`, `frost serve` and the editor take a
//! save (`Session::take_in`): the game goes on as a run that started with the new code
//! swapped in at that step (`frost run --reload`) goes, world for world; a save that does not
//! compile is refused at its line, with what it may have meant, the old code running on; and
//! a `[State]` struct saved with other fields says what it kept and what it let go.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{json, Value};

/// The fixture's game copied into a folder of the test's own.
fn copied(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/csharp/web");
    for file in ["game.toml", "scene.toml", "main.cs"] {
        fs::copy(fixture.join(file), folder.join(file)).unwrap();
    }
    folder
}

fn cache() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache")
}

/// `frost serve` on standard streams, asked one request at a time.
struct Served {
    child: Child,
    asks: ChildStdin,
    answers: BufReader<ChildStdout>,
    number: u64,
}

impl Served {
    fn new(game: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .arg("serve")
            .arg(game)
            .env("FROST_CACHE", cache())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("the frost binary runs");
        let (asks, answers) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()));
        Self { child, asks, answers, number: 0 }
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.number += 1;
        let asked = json!({"jsonrpc": "2.0", "id": self.number, "method": method, "params": params});
        writeln!(self.asks, "{asked}").unwrap();
        let mut line = String::new();
        self.answers.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).unwrap_or_else(|_| panic!("{method}: {line}"));
        assert!(answer["error"].is_null(), "{method}: {answer}");
        answer["result"].clone()
    }

    fn step(&mut self, steps: u32) -> String {
        self.ask("game.step", json!({"steps": steps}))["checksum"].as_str().unwrap().to_owned()
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Writes a file as an editor saves it, a moment after what it replaces, so its time is new.
fn save(file: &Path, text: &str) {
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(file, text).unwrap();
}

/// The world's checksum after `steps` steps of `frost run` on the game with no input, the
/// script swapped for `new` before step `at` when there is one.
fn run(game: &Path, steps: u32, swapped: Option<(u32, &Path)>) -> String {
    let input = game.with_file_name("none.toml");
    fs::write(&input, format!("recording = [\n    {{ steps = {steps} }},\n]\n")).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_frost"));
    command.args(["run", "--headless", "--steps", &steps.to_string(), "--input"]).arg(&input);
    if let Some((at, new)) = swapped {
        command.arg("--reload").arg(format!("{at}={}", new.display()));
    }
    let output = command.arg(game).env("FROST_CACHE", cache()).output().unwrap();
    let printed = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(output.status.success(), "{printed}{}", String::from_utf8_lossy(&output.stderr));
    printed.lines().find_map(|line| line.strip_prefix("world checksum: ")).unwrap().to_owned()
}

#[test]
fn a_csharp_script_saved_mid_run_plays_on_as_a_run_that_swapped_it_at_that_step_and_a_typo_is_refused_at_its_line(
) {
    let folder = copied("frost_test_csharp_saved");
    let (game, script) = (folder.join("game.toml"), folder.join("main.cs"));
    let old = fs::read_to_string(&script).unwrap();
    let new = old.replace("drifter.Vy[i] * dt;", "drifter.Vy[i] * dt * 1.5f;");
    assert_ne!(new, old);
    let kept = folder.join("new");
    fs::create_dir_all(&kept).unwrap();
    fs::write(kept.join("main.cs"), &new).unwrap();

    let mut served = Served::new(&game);
    served.step(120);
    save(&script, &new);
    // Taken in before the step after 120: what `--reload 121` swaps in.
    let mut held = Vec::new();
    for (to, steps) in [(121, 1), (150, 29), (200, 50)] {
        held.push((to, served.step(steps)));
    }
    let reloads = served.ask("script.reloads", json!({}));
    let reload = &reloads["reloads"][0];
    assert_eq!((reload["ok"].as_bool(), reload["step"].as_u64()), (Some(true), Some(120)), "{reloads}");
    assert!(reload["ms_compile"].as_f64().is_some_and(|ms| ms > 0.0), "the compile is timed: {reloads}");
    assert!(
        reload["ms_to_step"].as_f64() >= reload["ms_compile"].as_f64(),
        "and inside the reload's time: {reloads}"
    );

    // A typo: refused at its line, with the name it may have meant, and the old code runs on.
    let typo = new.replace("World.Find(\"tally\")", "World.Fnd(\"tally\")");
    let line = typo.lines().position(|line| line.contains("World.Fnd")).unwrap() + 1;
    save(&script, &typo);
    held.push((240, served.step(40)));
    let taken = served.ask("game.info", json!({}))["taken_in"].clone();
    let refused = taken.as_array().unwrap().last().unwrap();
    assert_eq!(refused["what"], "refused", "{taken}");
    let error = refused["error"].as_str().unwrap();
    assert!(
        error.contains("E0309") && error.contains(&format!("line {line}")) && error.contains("Find"),
        "{error}"
    );
    let reloads = served.ask("script.reloads", json!({}));
    assert!(reloads["reloads"][1]["ms_compile"].as_f64().is_some(), "a refusal is timed too: {reloads}");
    // The editor's Problems: `game.check` reads the files as they are now.
    let checked = served.ask("game.check", json!({}));
    let said = checked.to_string();
    assert!(said.contains("E0309") && said.contains("Find"), "{said}");
    drop(served);

    fs::write(&script, &old).unwrap();
    for (to, checksum) in &held {
        assert_eq!(
            run(&game, *to, Some((121, &kept.join("main.cs")))),
            *checksum,
            "the world after step {to}"
        );
    }
    assert_ne!(run(&game, 200, None), held[2].1, "the new code moves the game, so the test holds something");
}

#[test]
fn a_state_struct_saved_with_other_fields_keeps_what_fits_and_says_what_it_let_go() {
    let folder = copied("frost_test_csharp_reshaped");
    let (game, script) = (folder.join("game.toml"), folder.join("main.cs"));
    let old = fs::read_to_string(&script).unwrap();
    // `Made` goes, `Drift` becomes a whole number, `Wave` is new; `Steps` is as it was.
    let new = old
        .replace("    public int Made;\n", "    public int Wave;\n")
        .replace("public double Drift;", "public int Drift;")
        .replace("game.Made = 1;", "game.Wave = 1;")
        .replace("game.Made);\n            game.Made++;", "game.Wave);\n            game.Wave++;")
        .replace("game.Drift += dt * push;", "game.Drift += (int)push;");
    let mut served = Served::new(&game);
    served.step(60);
    let before = served.ask("script.state", json!({}))["states"]["main.cs"].clone();
    save(&script, &new);
    served.step(1);
    let reloads = served.ask("script.reloads", json!({}));
    let reload = &reloads["reloads"][0];
    assert_eq!(reload["ok"], true, "{reloads}");
    assert_eq!(
        reload["state"],
        json!([
            "Made let go: the struct has it no more",
            "Drift kept as i32, which was f64",
            "Wave new (i32), as written"
        ]),
        "{reloads}"
    );
    let after = served.ask("script.state", json!({}))["states"]["main.cs"].clone();
    assert_eq!(
        after["Steps"],
        before["Steps"].as_f64().unwrap() + 1.0,
        "what fits goes on: {before} {after}"
    );
    assert!(after.get("Made").is_none(), "{after}");
}
