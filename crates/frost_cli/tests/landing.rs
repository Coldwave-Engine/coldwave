//! Landing a copy of the game (`copy.land`, `copy.rebase`, `copy.landed`): a copy's
//! changes merged line by line onto the person's game as it is now, held to what they
//! said on the recording, and written as one change that `project.undo` takes back.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

/// Moves the ball right, `SPEED` a step; `extra` is put in after the move. Its first
/// lines are a comment, so two changes can be made on lines well apart.
fn go(speed: u32, extra: &str) -> String {
    format!(
        "-- The ball goes right.
--
-- Nothing else moves it.
local SPEED = {speed}

function step(dt)
    local ball = find(\"ball\")
    state.n = (state.n or 0) + 1
    local x = get(ball, \"Transform\", \"x\")
    set(ball, \"Transform\", \"x\", x + SPEED)
{extra}end
"
    )
}

/// From step 362 on, the ball moves one more a step.
const FASTER: &str = "    if state.n >= 362 then set(ball, \"Transform\", \"x\", x + SPEED + 1) end\n";

/// Turns the lamp once the ball is past the gate.
const LAMP: &str = "function step(dt)
    local past = get(find(\"ball\"), \"Transform\", \"x\") >= get(find(\"gate\"), \"Transform\", \"x\")
    if past then set(find(\"lamp\"), \"Rotation\", \"angle\", 90) end
end
";

fn scene(gate: u32) -> String {
    format!(
        "[ball]\nTransform = {{ x = 0, y = 270 }}\nRect = {{ w = 64, h = 64 }}\n\n\
         [gate]\nTransform = {{ x = {gate}, y = 0 }}\n\n\
         [lamp]\nTransform = {{ x = 900, y = 500 }}\nRotation = {{}}\nRect = {{ w = 8, h = 8 }}\n"
    )
}

const PROJECT: &str = "scene = \"s.toml\"
scripts = [\"go.luau\", \"lamp.luau\"]
shots = [{ name = \"mid\", step = 100 }, { name = \"late\", step = 500 }]
replay = { steps = 600, checksum = \"0000000000000000\" }
";

fn frost(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().unwrap()
}

/// A fresh game for a test: a ball that goes right, a gate it never reaches in the
/// recording's 600 steps, and a lamp that turns when it does; its run and its shots
/// written as `frost test --write` and `frost check --shots --write-shots` write them.
fn made(test: &str) -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("landing_{test}"));
    let _ = fs::remove_dir_all(&root);
    let folder = root.join("game");
    fs::create_dir_all(&folder).unwrap();
    for (name, text) in
        [("game.toml", PROJECT), ("s.toml", &scene(1000)), ("go.luau", &go(1, "")), ("lamp.luau", LAMP)]
    {
        fs::write(folder.join(name), text).unwrap();
    }
    let game = folder.join("game.toml");
    let game_path = game.to_str().unwrap();
    // Its shots are not there yet, so this run says they are new.
    frost(&["test", "--write", game_path]);
    let shots = frost(&["check", "--shots", "--write-shots", game_path]);
    if String::from_utf8_lossy(&shots.stderr).contains("E0201") {
        println!("SKIPPED {test}: its game has shots, and this machine has no graphics adapter (E0201)");
        return None;
    }
    assert!(shots.status.success());
    let tested = frost(&["test", game_path]);
    assert!(tested.status.success(), "{}", String::from_utf8_lossy(&tested.stdout));
    // `frost test --write` keeps what it accepted in .frost/; the copies begin from here.
    Some(game)
}

/// Every file under a game's folder with its bytes, sorted, leaving out the engine's own
/// `.frost` and the session's join files.
fn bytes_of(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(at) = folders.pop() {
        for entry in fs::read_dir(&at).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            match entry.file_type().unwrap().is_dir() {
                true if name == ".frost" => {}
                true => folders.push(entry.path()),
                false if name.starts_with("session.json") => {}
                false => found.push((entry.path(), fs::read(entry.path()).unwrap())),
            }
        }
    }
    found.sort();
    found
}

/// The game served on standard streams (the owner) and on a port for hands.
struct Served {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    join: PathBuf,
    id: u64,
}

impl Served {
    fn start(game: &Path) -> Self {
        Self::started(game, false)
    }

    /// Served by the bare file name from the game's folder, as `.mcp.json` starts it
    /// (`frost mcp game.toml`) when `bare`; else by its whole path.
    fn started(game: &Path, bare: bool) -> Self {
        let join = game.with_file_name("session.json");
        let named = match bare {
            true => game.file_name().unwrap().to_str().unwrap(),
            false => game.to_str().unwrap(),
        };
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .current_dir(game.parent().unwrap())
            .args(["serve", named, "--join-file", join.to_str().unwrap()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (input, output) = (child.stdin.take(), BufReader::new(child.stdout.take().unwrap()));
        Self { child, input, output, join, id: 0 }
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

    fn refused(&mut self, method: &str, params: Value, code: &str) -> String {
        let reply = self.ask(method, params);
        assert_eq!(reply["error"]["data"]["code"], code, "{method}: {reply}");
        reply["error"]["message"].as_str().unwrap_or_default().to_owned()
    }

    /// A copy made with `params`, and its folder.
    fn copy(&mut self, params: Value) -> PathBuf {
        PathBuf::from(self.call("copy.make", params)["folder"].as_str().unwrap())
    }

    fn port(&self) -> u16 {
        for _ in 0..500 {
            if let Ok(text) = fs::read_to_string(&self.join) {
                let said: Value = serde_json::from_str(&text).unwrap();
                return said["address"].as_str().unwrap().rsplit(':').next().unwrap().parse().unwrap();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no join file")
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        drop(self.input.take());
        let _ = self.child.wait();
    }
}

/// A hand on the port, joined by the token of a join file.
struct Hand {
    stream: TcpStream,
    reader: BufReader<TcpStream>,
}

impl Hand {
    fn join(port: u16, file: &str) -> Self {
        let said: Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let auth = json!({"jsonrpc": "2.0", "id": 0, "method": "auth", "params": {"token": said["token"]}});
        writeln!(stream, "{auth}").unwrap();
        let mut reply = String::new();
        reader.read_line(&mut reply).unwrap();
        Self { stream, reader }
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        writeln!(self.stream, "{request}").unwrap();
        let mut reply = String::new();
        self.reader.read_line(&mut reply).unwrap();
        serde_json::from_str(&reply).unwrap()
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        let reply = self.ask(method, params);
        assert!(reply.get("error").is_none(), "{method} failed: {reply}");
        reply["result"].clone()
    }
}

fn ball_x(served: &mut Served, copy: Option<&str>) -> Value {
    let mut asked = json!({"entity": "ball", "component": "Transform"});
    if let Some(copy) = copy {
        asked["copy"] = json!(copy);
    }
    served.call("world.get", asked)["components"]["Transform"]["x"].clone()
}

fn wrote(landed: &Value) -> Vec<String> {
    landed["wrote"].as_array().unwrap().iter().map(|one| one["path"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn a_change_that_differs_only_where_it_said_lands_and_the_game_takes_it_in() {
    let Some(game) = made("lands") else { return };
    let home = game.parent().unwrap().to_owned();
    let mut served = Served::start(&game);
    let folder = served.copy(json!({"name": "faster", "about": "a faster ball"}));
    fs::write(folder.join("go.luau"), go(1, FASTER)).unwrap();
    let landed = served.call("copy.land", json!({"copy": "faster", "says": ["Transform.x@362"]}));
    assert_eq!((&landed["landed"], &landed["landing"]), (&json!(true), &json!(1)), "{landed}");
    assert_eq!(landed["test"]["passes"], true, "{landed}");
    assert_eq!(landed["test"]["on"]["landing"], 0, "played on the game before this landing: {landed}");
    assert!(landed["change"].as_u64().is_some(), "{landed}");
    // The script, the project file with the run it now comes to, the shot it changed.
    let mut written = wrote(&landed);
    written.sort();
    assert_eq!(written, ["game.toml", "go.luau", "shots/late.png"], "{landed}");
    assert_eq!(fs::read_to_string(home.join("go.luau")).unwrap(), go(1, FASTER));
    // The game took it in: at step 500 its ball is where the copy's is.
    served.call("game.seek", json!({"step": 500}));
    served.call("game.seek", json!({"copy": "faster", "step": 500}));
    assert_eq!(ball_x(&mut served, None), ball_x(&mut served, Some("faster")));
    // The log, and the copy as it stands: on its own landing, nothing of it left to land.
    let log = served.call("copy.landed", json!({}));
    assert_eq!(log["landing"], 1, "{log}");
    let entry = &log["entries"][0];
    assert_eq!(
        (&entry["n"], &entry["landing"], &entry["copy"], &entry["about"], &entry["verdict"], &entry["by"]),
        (
            &json!(1),
            &json!(1),
            &json!("faster"),
            &json!("a faster ball"),
            &json!("landed"),
            &json!("the person")
        ),
        "{log}"
    );
    assert_eq!(entry["says"], json!(["Transform.x@362"]), "{log}");
    assert_eq!(entry["first"], json!([{"part": "Transform.x", "step": 362}]), "{log}");
    let listed = served.call("copy.list", json!({}));
    assert_eq!(listed["landing"], 1, "{listed}");
    let copy = &listed["copies"][0];
    assert_eq!((&copy["behind"], &copy["files"]), (&json!(0), &json!([])), "{listed}");
    assert!(served.call("copy.landed", json!({"after": 1}))["entries"].as_array().unwrap().is_empty());
}

/// What a picture check leaves in a copy (a held `frost test --write` there, or an older
/// proof: `shots/NAME.new.png`, `shots/NAME.diff.png`) is not its change: never listed or
/// landed, and the person's own left as it is (the Party film's Cy landed four of them).
#[test]
fn a_copy_s_picture_check_leftovers_are_never_listed_or_landed() {
    let Some(game) = made("leftovers") else { return };
    let home = game.parent().unwrap().to_owned();
    let mut served = Served::start(&game);
    let folder = served.copy(json!({"name": "faster"}));
    fs::write(folder.join("go.luau"), go(1, FASTER)).unwrap();
    for leftover in ["shots/late.new.png", "shots/late.diff.png"] {
        fs::copy(folder.join("shots/late.png"), folder.join(leftover)).unwrap();
    }
    fs::copy(home.join("shots/mid.png"), home.join("shots/mid.new.png")).unwrap();
    let listed = served.call("copy.list", json!({}));
    let files: Vec<&str> = listed["copies"][0]["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(files, ["go.luau"], "{listed}");
    let landed = served.call("copy.land", json!({"copy": "faster", "says": ["Transform.x@362"]}));
    assert_eq!(landed["landed"], true, "{landed}");
    let mut written = wrote(&landed);
    written.sort();
    assert_eq!(written, ["game.toml", "go.luau", "shots/late.png"], "{landed}");
    assert!(!home.join("shots/late.new.png").exists() && !home.join("shots/late.diff.png").exists());
    assert!(home.join("shots/mid.new.png").is_file(), "the person's own is theirs");
}

/// A game served by its bare file name, from its folder, as the `.mcp.json` that `frost
/// new` writes serves it: its copy has the game's files, and lands (`E0476` said the copy
/// had no game.toml, since its folder, the empty path, was read as none).
#[test]
fn a_game_served_by_its_bare_file_name_is_copied_and_lands() {
    let Some(game) = made("bare") else { return };
    let mut served = Served::started(&game, true);
    let folder = served.copy(json!({"name": "faster"}));
    let folder = game.parent().unwrap().join(folder);
    assert!(folder.join("game.toml").is_file(), "{}", folder.display());
    fs::write(folder.join("go.luau"), go(1, FASTER)).unwrap();
    let landed = served.call("copy.land", json!({"copy": "faster", "says": ["Transform.x@362"]}));
    assert_eq!(landed["landed"], true, "{landed}");
    assert_eq!(fs::read_to_string(game.with_file_name("go.luau")).unwrap(), go(1, FASTER));
}

/// A landing of the change a `change.test {copy}` just passed, said the same, plays
/// nothing again: it lands what that test accepted, and writes what a landing that tests
/// writes. A copy changed after its test is tested again.
#[test]
fn a_landing_reuses_the_test_that_just_passed_and_tests_again_after_a_change() {
    let (Some(fresh), Some(proved)) = (made("fresh"), made("proved")) else { return };
    let mut wrote_by = Vec::new();
    for (game, test_first) in [(&fresh, false), (&proved, true)] {
        let mut served = Served::start(game);
        let folder = served.copy(json!({"name": "faster"}));
        fs::write(folder.join("go.luau"), go(1, FASTER)).unwrap();
        if test_first {
            // Tested once as it was, changed, then tested as it is: only the last counts.
            fs::write(folder.join("go.luau"), go(1, "")).unwrap();
            fs::write(folder.join("lamp.luau"), LAMP.replace("90", "45")).unwrap();
            let first = served.call("change.test", json!({"copy": "faster", "says": ["Transform.x@362"]}));
            assert_eq!(first["passes"], true, "{first}");
            fs::write(folder.join("lamp.luau"), LAMP).unwrap();
            fs::write(folder.join("go.luau"), go(1, FASTER)).unwrap();
            let tested = served.call("change.test", json!({"copy": "faster", "says": ["Transform.x@362"]}));
            assert_eq!(tested["passes"], true, "{tested}");
        }
        let landed = served.call("copy.land", json!({"copy": "faster", "says": ["Transform.x@362"]}));
        assert_eq!(landed["landed"], true, "{landed}");
        assert_eq!(landed["test"]["reused"] == json!(true), test_first, "{landed}");
        let mut written = wrote(&landed);
        written.sort();
        wrote_by.push((written, landed["wrote"].clone()));
    }
    assert_eq!(wrote_by[0].0, ["game.toml", "go.luau", "shots/late.png"]);
    assert_eq!(wrote_by[0], wrote_by[1], "the same files, to the byte, as a landing that tests");
    assert_eq!(bytes_of(fresh.parent().unwrap()).len(), bytes_of(proved.parent().unwrap()).len());
}

/// Another copy tested on top of it writes the tested copy's staged folder again, without
/// the run its own test accepted there: its landing tests again and writes the run.
#[test]
fn a_landing_writes_the_run_though_another_copy_was_tested_on_top_of_it() {
    let Some(game) = made("on_top") else { return };
    let mut served = Served::start(&game);
    let faster = served.copy(json!({"name": "faster"}));
    let lamp = served.copy(json!({"name": "lamp"}));
    fs::write(faster.join("go.luau"), go(1, FASTER)).unwrap();
    fs::write(lamp.join("lamp.luau"), LAMP.replace("90", "45")).unwrap();
    let says = json!(["Transform.x@362"]);
    let alone = served.call("change.test", json!({"copy": "faster", "says": says}));
    assert_eq!(alone["passes"], true, "{alone}");
    served.call("change.test", json!({"copy": "lamp", "says": says, "with": [{"copy": "faster"}]}));
    let landed = served.call("copy.land", json!({"copy": "faster", "says": says}));
    assert_eq!(landed["landed"], true, "{landed}");
    assert!(wrote(&landed).iter().any(|path| *path == "game.toml"), "{landed}");
    drop(served);
    let tested = frost(&["test", game.to_str().unwrap()]);
    assert!(tested.status.success(), "{}", String::from_utf8_lossy(&tested.stdout));
}

#[test]
fn frost_test_passes_after_a_landing() {
    let Some(game) = made("frost_test") else { return };
    let mut served = Served::start(&game);
    let folder = served.copy(json!({"name": "faster"}));
    fs::write(folder.join("go.luau"), go(1, FASTER)).unwrap();
    served.call("copy.land", json!({"copy": "faster", "says": ["Transform.x@362"]}));
    drop(served);
    let tested = frost(&["test", game.to_str().unwrap()]);
    assert!(tested.status.success(), "{}", String::from_utf8_lossy(&tested.stdout));
}

/// A saved test of the game made by `made`: its project file, `NAME.toml` beside the
/// game's, playing `steps` steps with no shots, its run written by `frost test --write`;
/// `checksum` other than zeros is written over the one it comes to, so it fails.
fn saved(game: &Path, name: &str, steps: u32, checksum: Option<&str>) -> PathBuf {
    let path = game.with_file_name(format!("{name}.toml"));
    let text = format!(
        "test_of = \"game.toml\"\nscene = \"s.toml\"\nscripts = [\"go.luau\", \"lamp.luau\"]\nreplay = {{ steps = {steps}, checksum = \"0000000000000000\" }}\n"
    );
    fs::write(&path, text).unwrap();
    let wrote = frost(&["test", "--write", path.to_str().unwrap()]);
    assert!(wrote.status.success(), "{}", String::from_utf8_lossy(&wrote.stdout));
    if let Some(checksum) = checksum {
        let text = fs::read_to_string(&path).unwrap();
        let at = text.find("checksum = \"").unwrap() + "checksum = \"".len();
        fs::write(&path, format!("{}{checksum}{}", &text[..at], &text[at + 16..])).unwrap();
    }
    path
}

#[test]
fn a_landing_carries_each_saved_test_s_run_and_undo_takes_them_back() {
    let Some(game) = made("saved") else { return };
    let home = game.parent().unwrap().to_owned();
    // Both play past step 362, where the ball goes faster; neither reaches the gate.
    let short = saved(&game, "short", 400, None);
    let long = saved(&game, "long", 650, None);
    // One that was red before the landing stays as it was: it was never told it passed.
    let red = saved(&game, "red", 450, Some("0123456789abcdef"));
    let red_text = fs::read(&red).unwrap();
    let before = bytes_of(&home);
    let mut served = Served::start(&game);
    let folder = served.copy(json!({"name": "faster"}));
    fs::write(folder.join("go.luau"), go(1, FASTER)).unwrap();
    let landed = served.call("copy.land", json!({"copy": "faster", "says": ["Transform.x@362"]}));
    assert_eq!(landed["landed"], true, "{landed}");
    let mut written = wrote(&landed);
    written.sort();
    assert_eq!(written, ["game.toml", "go.luau", "long.toml", "short.toml", "shots/late.png"], "{landed}");
    let tests = &landed["test"]["saved"];
    assert_eq!(
        tests,
        &json!([
            {"run": "long.toml", "passes": true, "held": true, "wrote": true, "line": tests[0]["line"]},
            {"run": "red.toml", "passes": true, "held": false, "wrote": false, "line": tests[1]["line"]},
            {"run": "short.toml", "passes": true, "held": true, "wrote": true, "line": tests[2]["line"]},
        ]),
        "{landed}"
    );
    assert_eq!(fs::read(&red).unwrap(), red_text, "the red one as it was");
    // Every saved test that passed before passes after, and so does the game.
    for run in [&game, &short, &long] {
        let tested = frost(&["test", run.to_str().unwrap()]);
        assert!(tested.status.success(), "{}", String::from_utf8_lossy(&tested.stdout));
    }
    served.call("project.undo", json!({}));
    assert_eq!(bytes_of(&home), before, "one undo puts every run back, byte for byte");
}

#[test]
fn a_landing_that_moves_a_saved_test_where_it_did_not_say_is_held() {
    let Some(game) = made("saved_held") else { return };
    let home = game.parent().unwrap().to_owned();
    // Played 700 steps the faster ball passes the gate and turns the lamp: Rotation,
    // which the change did not say; the game's own 600 steps never get there.
    saved(&game, "far", 700, None);
    let before = bytes_of(&home);
    let mut served = Served::start(&game);
    let folder = served.copy(json!({"name": "faster"}));
    fs::write(folder.join("go.luau"), go(1, FASTER)).unwrap();
    let held = served.call("copy.land", json!({"copy": "faster", "says": ["Transform.x@362"]}));
    assert_eq!((&held["landed"], &held["test"]["passes"]), (&json!(false), &json!(false)), "{held}");
    let line = held["line"].as_str().unwrap();
    assert!(line.contains("far.toml") && line.contains("Rotation"), "{line}");
    assert_eq!(held["test"]["saved"][0]["passes"], false, "{held}");
    let stage =
        held["test"]["stages"].as_array().unwrap().iter().find(|stage| stage["name"] == "tests").cloned();
    assert_eq!(stage.map(|stage| stage["passes"].clone()), Some(json!(false)), "{held}");
    assert_eq!(bytes_of(&home), before, "nothing written");
}

#[test]
fn a_change_that_differs_elsewhere_writes_nothing() {
    let Some(game) = made("held") else { return };
    let home = game.parent().unwrap().to_owned();
    let before = bytes_of(&home);
    let mut served = Served::start(&game);
    let folder = served.copy(json!({"name": "faster"}));
    fs::write(folder.join("go.luau"), go(1, FASTER)).unwrap();
    let held = served.call("copy.land", json!({"copy": "faster", "says": []}));
    assert_eq!(
        (&held["landed"], &held["landing"], &held["change"]),
        (&json!(false), &Value::Null, &Value::Null),
        "{held}"
    );
    assert_eq!(held["test"]["passes"], false, "{held}");
    assert_eq!(held["test"]["differs"]["step"], 362, "{held}");
    assert!(held["line"].as_str().unwrap().contains("differs where the change did not say"), "{held}");
    assert_eq!(bytes_of(&home), before, "nothing written");
    let log = served.call("copy.landed", json!({}));
    assert_eq!((&log["landing"], &log["entries"][0]["verdict"]), (&json!(0), &json!("held")), "{log}");
    assert_eq!(log["entries"][0]["landing"], Value::Null, "{log}");
}

#[test]
fn a_landing_is_one_change_and_undo_puts_every_file_back() {
    let Some(game) = made("undo") else { return };
    let home = game.parent().unwrap().to_owned();
    let before = bytes_of(&home);
    let mut served = Served::start(&game);
    let folder = served.copy(json!({"name": "many"}));
    // A script changed, one taken away (and out of the project file), a picture added.
    fs::write(folder.join("go.luau"), go(1, FASTER)).unwrap();
    fs::remove_file(folder.join("lamp.luau")).unwrap();
    let project = fs::read_to_string(folder.join("game.toml")).unwrap();
    fs::write(folder.join("game.toml"), project.replace(", \"lamp.luau\"", "")).unwrap();
    fs::create_dir_all(folder.join("art")).unwrap();
    fs::write(folder.join("art/extra.png"), fs::read(home.join("shots/mid.png")).unwrap()).unwrap();
    let landed = served.call("copy.land", json!({"copy": "many", "says": ["Transform.x@362"]}));
    assert_eq!(landed["landed"], true, "{landed}");
    assert!(!home.join("lamp.luau").exists() && home.join("art/extra.png").is_file());
    assert_eq!(served.call("game.info", json!({}))["scripts"], json!(["go.luau"]));
    let undone = served.call("project.undo", json!({}));
    assert_eq!(undone["change"], landed["change"], "{undone}");
    assert_eq!(bytes_of(&home), before, "every file as it was, byte for byte");
    assert!(!home.join("art").exists(), "the folder it made is gone");
    assert_eq!(served.call("game.info", json!({}))["scripts"], json!(["go.luau", "lamp.luau"]));
    let log = served.call("copy.landed", json!({}));
    assert_eq!(log["entries"][0]["undone"], true, "{log}");
}

#[test]
fn the_second_of_two_that_fail_together_is_held_with_the_step_and_both_values() {
    let Some(game) = made("together") else { return };
    let mut served = Served::start(&game);
    let nearer = served.copy(json!({"name": "nearer", "for": "Ana"}));
    let faster = served.copy(json!({"name": "faster", "for": "Ben"}));
    fs::write(nearer.join("s.toml"), scene(700)).unwrap();
    fs::write(faster.join("go.luau"), go(1, FASTER)).unwrap();
    // Each alone differs only where it says.
    let says = json!(["Transform.x@362", "Rotation"]);
    let alone = served.call("change.test", json!({"copy": "faster", "says": says}));
    assert_eq!(alone["passes"], true, "{alone}");
    let landed = served.call("copy.land", json!({"copy": "nearer", "says": ["Transform.x"]}));
    assert_eq!(landed["landed"], true, "{landed}");
    // On top of it the faster ball reaches the gate: Rotation, as it said; but Transform.x,
    // which both said, is not what it was alone.
    let held = served.call("copy.land", json!({"copy": "faster", "says": says}));
    assert_eq!((&held["landed"], &held["test"]["passes"]), (&json!(false), &json!(false)), "{held}");
    let differs = &held["test"]["differs"];
    assert_eq!(
        (&differs["step"], &differs["entity"], &differs["component"], &differs["field"]),
        (&json!(362), &json!("gate"), &json!("Transform"), &json!("x")),
        "{held}"
    );
    assert_eq!((&differs["value"], &differs["was"]), (&json!(700.0), &json!(1000.0)), "{held}");
    let line = held["line"].as_str().unwrap();
    for said in ["landing 1", "Ana", "s.toml", "with the change alone", "copy.rebase"] {
        assert!(line.contains(said), "{said}: {line}");
    }
    let plays =
        held["test"]["stages"].as_array().unwrap().iter().find(|stage| stage["name"] == "plays").unwrap();
    assert_eq!(plays["passes"], false, "{held}");
    // Put on the landing, it lands.
    let rebased = served.call("copy.rebase", json!({"copy": "faster"}));
    assert_eq!(rebased["base"]["landing"], 1, "{rebased}");
    let landed = served.call("copy.land", json!({"copy": "faster", "says": says}));
    assert_eq!((&landed["landed"], &landed["landing"]), (&json!(true), &json!(2)), "{landed}");
}

#[test]
fn two_changes_to_one_file_on_other_lines_both_land() {
    let Some(game) = made("other_lines") else { return };
    let home = game.parent().unwrap().to_owned();
    let mut served = Served::start(&game);
    let faster = served.copy(json!({"name": "faster"}));
    let told = served.copy(json!({"name": "told"}));
    fs::write(faster.join("go.luau"), go(1, FASTER)).unwrap();
    let said = go(1, "").replacen("-- The ball goes right.", "-- The ball goes right, and only right.", 1);
    fs::write(told.join("go.luau"), &said).unwrap();
    assert_eq!(
        served.call("copy.land", json!({"copy": "faster", "says": ["Transform.x@362"]}))["landed"],
        true
    );
    let landed = served.call("copy.land", json!({"copy": "told", "says": []}));
    assert_eq!(landed["landed"], true, "{landed}");
    let both =
        go(1, FASTER).replacen("-- The ball goes right.", "-- The ball goes right, and only right.", 1);
    assert_eq!(fs::read_to_string(home.join("go.luau")).unwrap(), both);
}

#[test]
fn two_changes_to_the_same_lines_refuse_the_second_naming_them() {
    let Some(game) = made("same_lines") else { return };
    let home = game.parent().unwrap().to_owned();
    let mut served = Served::start(&game);
    let two = served.copy(json!({"name": "two"}));
    let three = served.copy(json!({"name": "three"}));
    // Twice as fast, the ball reaches the gate and the lamp turns: both say so.
    fs::write(two.join("go.luau"), go(2, "")).unwrap();
    fs::write(three.join("go.luau"), go(3, "")).unwrap();
    let landed = served.call("copy.land", json!({"copy": "two", "says": ["Transform.x", "Rotation"]}));
    assert_eq!(landed["landed"], true, "{landed}");
    let before = bytes_of(&home);
    let said =
        served.refused("copy.land", json!({"copy": "three", "says": ["Transform.x", "Rotation"]}), "E0477");
    for named in ["go.luau", "line 4", "landing 1", "\"two\""] {
        assert!(said.contains(named), "{named}: {said}");
    }
    assert_eq!(bytes_of(&home), before, "nothing written");
    let said = served.refused("copy.rebase", json!({"copy": "three"}), "E0477");
    assert!(said.contains("go.luau"), "{said}");
    assert_eq!(fs::read_to_string(three.join("go.luau")).unwrap(), go(3, ""), "the copy as it was");
}

#[test]
fn a_hand_not_free_is_told_it_waits_and_nothing_is_written() {
    let Some(game) = made("waits") else { return };
    let home = game.parent().unwrap().to_owned();
    let before = bytes_of(&home);
    let mut served = Served::start(&game);
    let made = served.call("copy.make", json!({"name": "lane", "for": "lane"}));
    let folder = PathBuf::from(made["folder"].as_str().unwrap());
    fs::write(folder.join("go.luau"), go(1, FASTER)).unwrap();
    let mut hand = Hand::join(served.port(), made["file"].as_str().unwrap());
    let waits = hand.call("copy.land", json!({"says": ["Transform.x@362"]}));
    assert_eq!((&waits["landed"], &waits["waits"]), (&json!(false), &json!("the person")), "{waits}");
    assert_eq!(waits["test"]["passes"], true, "{waits}");
    assert_eq!(bytes_of(&home), before, "nothing written");
    // In plan it only reads; free, it lands its own.
    served.call("session.mode", json!({"hand": made["hand"], "mode": "plan"}));
    assert_eq!(hand.ask("copy.land", json!({"says": ["Transform.x@362"]}))["error"]["data"]["code"], "E0447");
    served.call("session.mode", json!({"hand": made["hand"], "mode": "free"}));
    let landed = hand.call("copy.land", json!({"says": ["Transform.x@362"]}));
    assert_eq!(landed["landed"], true, "{landed}");
    assert_eq!(served.call("copy.landed", json!({}))["entries"][0]["by"], "itself");
}

#[test]
fn a_copy_behind_by_a_landing_is_rebased_and_keeps_its_own_changes() {
    let Some(game) = made("rebased") else { return };
    let mut served = Served::start(&game);
    let faster = served.copy(json!({"name": "faster"}));
    let told = served.copy(json!({"name": "told"}));
    fs::write(faster.join("go.luau"), go(1, FASTER)).unwrap();
    let said = go(1, "").replacen("-- The ball goes right.", "-- The ball goes right, and only right.", 1);
    fs::write(told.join("go.luau"), &said).unwrap();
    served.call("copy.land", json!({"copy": "faster", "says": ["Transform.x@362"]}));
    let listed = served.call("copy.list", json!({}));
    assert_eq!((&listed["copies"][1]["copy"], &listed["copies"][1]["behind"]), (&json!("told"), &json!(1)));
    // Nothing of the landing is in it until it asks.
    assert_eq!(fs::read_to_string(told.join("go.luau")).unwrap(), said);
    let rebased = served.call("copy.rebase", json!({"copy": "told"}));
    assert_eq!(rebased["base"]["landing"], 1, "{rebased}");
    assert_eq!(rebased["merged"], json!(["game.toml", "go.luau", "shots/late.png"]), "{rebased}");
    assert_eq!(rebased["untouched"], json!([]), "{rebased}");
    let both =
        go(1, FASTER).replacen("-- The ball goes right.", "-- The ball goes right, and only right.", 1);
    assert_eq!(fs::read_to_string(told.join("go.luau")).unwrap(), both);
    let copy = &served.call("copy.list", json!({}))["copies"][1];
    assert_eq!(copy["behind"], 0, "{copy}");
    assert_eq!(copy["base"]["landing"], 1, "{copy}");
    assert_eq!(copy["files"], json!([{"path": "go.luau", "line": 1, "added": 1, "removed": 1}]), "{copy}");
    // It plays the landing now: at step 500 its ball is where the game's is.
    served.call("game.seek", json!({"step": 500}));
    served.call("game.seek", json!({"copy": "told", "step": 500}));
    assert_eq!(ball_x(&mut served, None), ball_x(&mut served, Some("told")));
}

/// Repeated samples tolerate scheduling delays, with an early exit on success.
/// Prints the load, and fails past three times the design's budgets: a landing on Ballast (its test
/// of the whole recording, 2,009 steps, with the merge and the write) under 1 s, and a
/// rebase (a merge and a write, as a copy is made) under 25 ms.
#[test]
#[ignore = "a timing: run it in a release build on a quiet machine"]
fn landing_and_rebasing_are_within_three_times_their_budget() {
    let load =
        Command::new("uptime").output().map(|ran| String::from_utf8_lossy(&ran.stdout).trim().to_owned());
    println!("load: {}", load.unwrap_or_default());
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("landing_timed");
    let _ = fs::remove_dir_all(&root);
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ballast");
    let copied = Command::new("cp").args(["-R", from.to_str().unwrap(), root.to_str().unwrap()]).status();
    assert!(copied.unwrap().success());
    let game = root.join("game.toml");
    let mut served = Served::start(&game);
    let (mut land, mut rebase) = (f64::INFINITY, f64::INFINITY);
    for n in 0..5 {
        let (one, other) = (format!("a{n}"), format!("b{n}"));
        let first = served.copy(json!({"name": one}));
        let second = served.copy(json!({"name": other}));
        // Two comments on lines apart: the run is the same, so it says nothing.
        for (folder, line) in [(&first, 0), (&second, 40)] {
            let script = fs::read_to_string(folder.join("main.luau")).unwrap();
            let mut lines: Vec<String> = script.lines().map(str::to_owned).collect();
            lines.insert(line, format!("-- {one} {line}"));
            fs::write(folder.join("main.luau"), lines.join("\n") + "\n").unwrap();
        }
        let started = Instant::now();
        let landed = served.call("copy.land", json!({"copy": one, "says": []}));
        land = land.min(started.elapsed().as_secs_f64() * 1000.0);
        assert_eq!(landed["landed"], true, "{landed}");
        let started = Instant::now();
        served.call("copy.rebase", json!({"copy": other}));
        rebase = rebase.min(started.elapsed().as_secs_f64() * 1000.0);
        served.call("copy.drop", json!({"copy": one}));
        served.call("copy.drop", json!({"copy": other}));
        if land < 3.0 * 1000.0 && rebase < 3.0 * 25.0 {
            break;
        }
    }
    println!("copy.land: {land:.1} ms; copy.rebase: {rebase:.2} ms, best of at most 5");
    assert!(land < 3.0 * 1000.0, "copy.land took {land:.1} ms, past three times 1 s");
    assert!(rebase < 3.0 * 25.0, "copy.rebase took {rebase:.2} ms, past three times 25 ms");
}
