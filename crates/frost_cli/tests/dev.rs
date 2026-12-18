//! `frost dev` as a real process with a real window.
//!
//! These tests open a window, so they run only where there is a display and someone
//! asked for them: set `FROST_WINDOW_TESTS=1`. A hosted build machine has no display, and
//! a window test there would fail for a reason that says nothing about the code. Without
//! the variable each test prints `SKIPPED` and passes.
//!
//! A window that is behind another, hidden or minimised is given no frames to draw into.
//! The game must not care: it steps, answers the protocol and takes reloads all the same.
//! So nothing here waits for a picture. What needs one (the time to the screen, the
//! spans of drawing) is checked when the window showed a frame and printed as
//! `NOT MEASURED` when it did not, and the rest is required either way.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

/// How long a wait for something the window will do goes on: it only ends a test that
/// would never end, in words.
const PATIENCE: Duration = Duration::from_secs(60);

// A timing sample must not be covered by another window opened by this test binary.
static WINDOW: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Whether window tests were asked for. Prints the line a skipped test ends on.
fn windows_allowed(test: &str) -> bool {
    let allowed = std::env::var_os("FROST_WINDOW_TESTS").is_some_and(|value| value == "1");
    if !allowed {
        println!("SKIPPED {test}: it opens a window; set FROST_WINDOW_TESTS=1 to run it");
    }
    allowed
}

/// A copy of the 2D fixture in a folder of its own, so a test can edit the files.
fn project(name: &str) -> PathBuf {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_dev_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d");
    for file in ["game.toml", "demo.toml", "demo.luau"] {
        fs::copy(fixture.join(file), folder.join(file)).unwrap();
    }
    folder
}

/// A running `frost dev` and a connection to its protocol port.
struct Dev {
    child: Child,
    output: BufReader<std::process::ChildStdout>,
    stream: TcpStream,
    reader: BufReader<TcpStream>,
}

impl Dev {
    fn start(folder: &Path, seconds: &str) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["dev", folder.join("game.toml").to_str().unwrap(), "--exit-after", seconds])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let mut first = String::new();
        output.read_line(&mut first).unwrap();
        let (port, token) = first
            .trim()
            .strip_prefix("listening on 127.0.0.1:")
            .expect(&first)
            .split_once(" token ")
            .expect(&first);
        // The line after it names the process, for a debugger of the machine to attach to.
        let mut second = String::new();
        output.read_line(&mut second).unwrap();
        assert_eq!(second.trim(), format!("process {}", child.id()));
        let stream = TcpStream::connect(("127.0.0.1", port.parse::<u16>().unwrap())).unwrap();
        let reader = BufReader::new(stream.try_clone().unwrap());
        let mut dev = Self { child, output, stream, reader };
        // The port takes the token first.
        dev.call("auth", json!({"token": token}));
        dev
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        self.stream.write_all(format!("{request}\n").as_bytes()).unwrap();
        let mut reply = String::new();
        self.reader.read_line(&mut reply).unwrap();
        let reply: Value = serde_json::from_str(&reply).unwrap();
        assert!(reply.get("error").is_none(), "{method} failed: {reply}");
        reply["result"].clone()
    }

    fn step(&mut self) -> u64 {
        self.call("game.info", json!({}))["step"].as_u64().unwrap()
    }

    fn player_x(&mut self) -> f64 {
        let player = self.call("world.get", json!({"entity": "player", "component": "Transform"}));
        player["components"]["Transform"]["x"].as_f64().unwrap()
    }

    /// Waits until reload `number` has failed or a step has run its code. That step and
    /// the frame after it are answered for together, so when the window is showing
    /// frames the time to the screen is in the reply too.
    fn reload(&mut self, number: u64) -> Value {
        // Only ends a reload that never finishes: on a busy machine noticing the save and
        // building the script took longer than the 3 s once waited.
        let deadline = Instant::now() + PATIENCE;
        while Instant::now() < deadline {
            let reloads = self.call("script.reloads", json!({}));
            let found =
                reloads["reloads"].as_array().unwrap().iter().find(|reload| reload["number"] == number);
            if let Some(reload) =
                found.filter(|reload| reload["ok"] == false || reload["ms_to_step"].is_number())
            {
                return reload.clone();
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("reload {number} never finished");
    }

    /// Waits for the window to close by itself and returns what it printed and its errors.
    fn finish(mut self) -> (String, String) {
        drop(self.stream);
        let mut printed = String::new();
        std::io::Read::read_to_string(&mut self.output, &mut printed).unwrap();
        let output = self.child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(0), "the window closed cleanly");
        (printed, String::from_utf8(output.stderr).unwrap())
    }
}

#[test]
fn the_windowed_game_runs_in_real_time_and_answers_the_protocol() {
    if !windows_allowed("the_windowed_game_runs_in_real_time_and_answers_the_protocol") {
        return;
    }
    let _window = WINDOW.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let folder = project("realtime");
    let mut dev = Dev::start(&folder, "5");

    let before = dev.step();
    while dev.step() == before {
        std::thread::yield_now();
    }

    // A client holds input while the clock runs, and the player moves.
    let x = dev.player_x();
    dev.call("input.set", json!({"player": 0, "action": "move_x", "value": 1}));
    // Asked until it has moved, not after 300 ms: how many steps the clock runs in a
    // given time is the machine's.
    let deadline = Instant::now() + PATIENCE;
    while dev.player_x() <= x + 40.0 {
        assert!(Instant::now() < deadline, "held input never moved the player");
        std::thread::sleep(Duration::from_millis(10));
    }

    // Every part of the frame is timed, and a frame is about one display refresh.
    let frame = dev.call("profile.frame", json!({}));
    let names: Vec<_> =
        frame["spans"].as_array().unwrap().iter().map(|span| span["name"].as_str().unwrap()).collect();
    for name in ["input", "protocol", "watch", "render.build", "gpu.acquire"] {
        assert!(names.contains(&name), "{name} is missing from {names:?}");
    }
    // The display gave this frame a picture to draw into, or it did not: a window behind
    // another gets none. Drawn, it was submitted and presented, in one draw call.
    let drawn = ["gpu.submit", "gpu.present"].map(|name| names.contains(&name));
    assert_eq!(drawn[0], drawn[1], "a frame is submitted and presented, or neither: {names:?}");
    // A frame counts more than its drawing (the work of a step's scripts, the bytes of its
    // instances) and may come to count more yet: what is held is the two that say what
    // was drawn, among whatever else is there.
    let counted = |name: &str| {
        let counters = frame["counters"].as_array().unwrap();
        counters.iter().find(|counter| counter["name"] == name).map(|counter| counter["value"].clone())
    };
    let drew = (counted("quads"), counted("draw_calls"));
    match drawn[0] {
        true => assert_eq!(drew, (Some(json!(8)), Some(json!(1))), "{frame}"),
        false => {
            println!("NOT MEASURED: the window showed no frame, so drawing was not timed: {names:?}");
            assert_eq!(drew, (None, None), "nothing was drawn, so no drawing was counted: {frame}");
        }
    }

    let picture = dev.call("frame.capture", json!({}));
    assert_eq!((picture["width"].as_u64(), picture["height"].as_u64()), (Some(960), Some(540)));
    dev.finish();
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_saved_script_is_on_screen_within_the_budget_and_a_broken_one_changes_nothing() {
    if !windows_allowed("a_saved_script_is_on_screen_within_the_budget_and_a_broken_one_changes_nothing") {
        return;
    }
    let _window = WINDOW.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let folder = project("reload");
    let script = folder.join("demo.luau");
    let original = fs::read_to_string(&script).unwrap();
    let mut dev = Dev::start(&folder, "8");
    // Save once the game is running, so the time measured is a reload and not the start-up.
    while dev.step() < 10 {
        std::thread::sleep(Duration::from_millis(10));
    }

    // The new rules pin the player to x = 777, so the reload shows in the world at once.
    fs::write(&script, "function step(dt) set(each(\"Player\")[1], \"Transform\", \"x\", 777) end").unwrap();
    let reload = dev.reload(1);
    assert_eq!((reload["ok"].as_bool(), reload["source"].as_str()), (Some(true), Some("file")), "{reload}");
    // The new code runs in the step after the change is noticed, window or no window.
    let to_step = reload["ms_to_step"].as_f64().unwrap();
    assert_eq!(dev.player_x(), 777.0);
    // The budget is to the screen, so it is measured when the window is showing frames.
    let shown = reload["ms_to_screen"].is_number();
    match (reload["ms_from_save"].as_f64(), reload["ms_to_screen"].as_f64()) {
        (Some(from_save), Some(from_notice)) => {
            println!("reload: {from_save:.1} ms from save to screen, {from_notice:.1} ms from notice");
            assert!(from_notice <= from_save + 1.0, "{reload}");
            assert!(to_step <= from_notice, "it ran before it was shown: {reload}");
        }
        _ => println!("NOT MEASURED: the window showed no frame, so save to screen was not timed: {reload}"),
    }

    // A save that does not compile: reported, and the game goes on with the code it had.
    fs::write(&script, "function step(dt)\n  oops(\n").unwrap();
    let broken = dev.reload(2);
    assert_eq!(broken["ok"], false);
    assert!(broken["error"].as_str().unwrap().starts_with("E0301 demo.luau line 3: "), "{broken}");
    let before = dev.step();
    let deadline = Instant::now() + PATIENCE;
    while dev.step() <= before {
        assert!(Instant::now() < deadline, "the game no longer steps");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(dev.player_x(), 777.0, "with the last code that loaded");

    // A script that fails while running pauses time; a good save starts it again.
    fs::write(&script, "function step(dt)\n  local nothing = nil\n  return nothing.x\nend\n").unwrap();
    assert_eq!(dev.reload(3)["ok"], true);
    std::thread::sleep(Duration::from_millis(200));
    let paused = dev.step();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(dev.step(), paused, "time stands still while the script fails");
    fs::write(&script, &original).unwrap();
    assert_eq!(dev.reload(4)["ok"], true);
    std::thread::sleep(Duration::from_millis(200));
    assert!(dev.step() > paused, "and moves again after the fix");

    // A changed scene restarts the game from its files.
    let scene = fs::read_to_string(folder.join("demo.toml")).unwrap();
    let moved = scene.replace("Transform = { x = 120, y = 118 }", "Transform = { x = 400, y = 118 }");
    assert_ne!(moved, scene, "the player is where the test expects it in the scene");
    let step = dev.step();
    fs::write(folder.join("demo.toml"), moved).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(dev.step() < step, "the step count started again");
    assert_eq!(dev.player_x(), 400.0);

    let (printed, errors) = dev.finish();
    // Every reload that worked is printed, in order, whether or not it was seen.
    assert_eq!(printed.matches("reloaded demo.luau at step ").count(), 3, "{printed}");
    match shown {
        true => assert!(printed.contains(" ms from save to screen, "), "{printed}"),
        false => assert!(printed.contains("; the window is showing no frames"), "{printed}"),
    }
    assert!(printed.contains("restarted from the files: demo.toml changed"), "{printed}");
    assert!(
        errors.contains("frost dev: demo.luau was not reloaded; the game runs the code it had.\n  E0301"),
        "{errors}"
    );
    assert!(errors.contains("frost dev: the game is paused at step "), "{errors}");
    assert!(errors.contains("E0302 demo.luau line 3"), "{errors}");
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn dev_refuses_a_bad_command_line_without_opening_a_window() {
    let output = Command::new(env!("CARGO_BIN_EXE_frost")).args(["dev", "--windowed"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    let errors = String::from_utf8(output.stderr).unwrap();
    assert!(
        errors.starts_with("frost dev: E0501: `--windowed` is not an option of `frost dev`."),
        "{errors}"
    );

    let missing =
        Command::new(env!("CARGO_BIN_EXE_frost")).args(["dev", "no/such/game.toml"]).output().unwrap();
    assert_eq!(missing.status.code(), Some(2));
    assert!(String::from_utf8(missing.stderr)
        .unwrap()
        .starts_with("frost dev: E0401: cannot read no/such/game.toml"));
}

/// Window timing promises run with the other window tests (FROST_WINDOW_TESTS=1).
/// Best of at most seven samples, ending each measurement as soon as it passes.
#[test]
fn window_pacing_frames_and_reload() {
    if !windows_allowed("window_pacing_frames_and_reload") {
        return;
    }
    let _window = WINDOW.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let folder = project("timed_window");
    let mut dev = Dev::start(&folder, "30");
    let (mut rate, mut frame, mut ran, mut shown) = (0.0, f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut reload_number = 0;
    for n in 1..=7 {
        if !(50.0..70.0).contains(&rate) {
            let (before, started) = (dev.step(), Instant::now());
            std::thread::sleep(Duration::from_secs(1));
            rate = (dev.step() - before) as f64 / started.elapsed().as_secs_f64();
        }
        if frame >= 100.0 {
            // Give the window another frame when only its timing needs a retry.
            if n > 1 {
                std::thread::sleep(Duration::from_millis(20));
            }
            frame = frame.min(dev.call("profile.frame", json!({}))["total_ms"].as_f64().unwrap());
        }
        if ran >= 100.0 || shown >= 200.0 {
            reload_number += 1;
            fs::write(folder.join("demo.luau"), format!("-- sample {n}\nfunction step(dt) end\n")).unwrap();
            let reload = dev.reload(reload_number);
            assert_eq!(reload["ok"], true, "{reload}");
            ran = ran.min(reload["ms_to_step"].as_f64().unwrap());
            if let Some(ms) = reload["ms_from_save"].as_f64() {
                shown = shown.min(ms);
            }
        }
        if (50.0..70.0).contains(&rate) && frame < 100.0 && ran < 100.0 && shown < 200.0 {
            break;
        }
    }
    // End our window now, rather than paying the 30-second watchdog on a passing sample.
    dev.child.kill().unwrap();
    dev.child.wait().unwrap();
    fs::remove_dir_all(folder).unwrap();
    assert!((50.0..70.0).contains(&rate), "[50, 70) steps/s, at most 7 samples: {rate}");
    assert!(frame < 100.0, "frame, best of at most 7: {frame} ms");
    assert!(ran < 100.0, "reload to step, best of at most 7: {ran} ms");
    assert!(shown < 200.0, "save to screen, best of at most 7: {shown} ms (requires a visible window)");
}
