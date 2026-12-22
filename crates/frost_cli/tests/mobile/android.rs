//! The Android half of the phone tests (`../mobile.rs` says what they need and hold): the
//! emulator, `adb`, the system's log, and each thing a game is held to there.

use super::*;
use holds::Holds;
use settings::{ErrorDialogs, FontScale};

#[path = "destroyed.rs"]
mod destroyed;
#[path = "fingers.rs"]
mod fingers;
#[path = "holds.rs"]
mod holds;
#[path = "memory.rs"]
mod memory;
#[path = "settings.rs"]
mod settings;
#[path = "store.rs"]
pub(super) mod store;
#[path = "tap.rs"]
mod tap;
#[path = "turned.rs"]
mod turned;

/// Held by each Android test while it runs: they share the device and the folder an
/// export leaves its apk's parts in.
pub(super) static DEVICE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// `adb`, for the device `ANDROID_SERIAL` names or the one there is.
fn adb() -> Command {
    let beside = sdk().map(|sdk| sdk.join("platform-tools/adb")).filter(|adb| adb.is_file());
    let mut adb = Command::new(beside.unwrap_or_else(|| PathBuf::from("adb")));
    if let Some(serial) = SERIAL.get() {
        adb.args(["-s", serial]);
    }
    adb
}

/// The Android SDK's folder.
fn sdk() -> Option<PathBuf> {
    let sdk = ["ANDROID_HOME", "ANDROID_SDK_ROOT"].into_iter().find_map(std::env::var_os).map(PathBuf::from);
    sdk.or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Android/sdk")))
}

/// The device every `adb` of the tests talks to.
static SERIAL: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// The emulator the Android tests run on: started here with no window and stopped when
/// dropped, or the device `ANDROID_SERIAL` names, which is left as it was.
pub(super) struct Emulator {
    started: Option<Child>,
    /// The system's error dialogs, hidden while the tests run.
    dialogs: Option<ErrorDialogs>,
}

impl Emulator {
    pub(super) fn start() -> Self {
        if let Ok(serial) = std::env::var("ANDROID_SERIAL") {
            let _ = SERIAL.set(serial);
            let kept = destroyed::KeepNone::said();
            assert_ne!(
                kept, "1",
                "the device keeps no activities (Settings, Developer options): the tests need it off"
            );
            return Self { started: None, dialogs: Some(ErrorDialogs::hidden()) };
        }
        let avd = std::env::var("FROST_ANDROID_AVD").expect(
            "FROST_ANDROID_AVD names the emulator to start (an arm64 AVD), or ANDROID_SERIAL a running device",
        );
        // A port of its own, so another emulator on the machine is not this one.
        let port = 5700 + 2 * (std::process::id() % 100);
        let _ = SERIAL.set(format!("emulator-{port}"));
        let emulator = sdk().unwrap().join("emulator/emulator");
        let mut start = Command::new(emulator);
        start.args(["-avd", &avd, "-port", &port.to_string(), "-no-window", "-no-audio", "-no-boot-anim"]);
        start.args(["-no-snapshot", "-gpu", "swiftshader_indirect"]);
        // What the emulator says is kept, and said when it does not boot: one that ends at
        // once (another emulator of the same AVD running, which it refuses with a FATAL
        // line) left `adb wait-for-device` waiting for ever, saying nothing.
        let log = scratch("android_emulator").join("emulator.log");
        let out = fs::File::create(&log).unwrap();
        let started = start.stdout(out.try_clone().unwrap()).stderr(out).spawn().unwrap();
        let mut emulator = Self { started: Some(started), dialogs: None };
        let said = |why: &str| {
            let log = fs::read_to_string(&log).unwrap_or_default();
            let last: Vec<&str> = log.lines().rev().take(40).collect();
            let last: Vec<&str> = last.into_iter().rev().collect();
            format!("{why}; the emulator ({avd}, port {port}) said:\n{}", last.join("\n"))
        };
        let until = Instant::now() + Duration::from_secs(240);
        loop {
            if let Some(ended) = emulator.started.as_mut().and_then(|child| child.try_wait().ok().flatten()) {
                emulator.started = None;
                panic!("{}", said(&format!("the emulator ended before it booted ({ended})")));
            }
            let booted = adb().args(["shell", "getprop", "sys.boot_completed"]).output();
            if booted.is_ok_and(|booted| String::from_utf8_lossy(&booted.stdout).trim() == "1") {
                break;
            }
            // Dropped, the guard stops the emulator.
            assert!(Instant::now() < until, "{}", said("the emulator did not boot in 240 seconds"));
            std::thread::sleep(Duration::from_secs(2));
        }
        // `adb root` starts the device's adb again: done now, so that no test's reading
        // meets it half way (a picture read as root came back as no picture).
        let _ = rooted();
        destroyed::settled(&said);
        // A test killed while no activity was kept never put the option back (its guard
        // was not dropped), and the emulator keeps settings from one boot to the next:
        // every game sent away would then be ended. An emulator the tests start is theirs
        // to put right.
        if destroyed::KeepNone::said() == "1" {
            println!("the emulator kept no activities (a test that was killed left it so): switched off");
            destroyed::KeepNone::call("0");
            assert_eq!(destroyed::KeepNone::said(), "0", "the option that keeps no activities is still on");
        }
        // The same for the text's size (`FontScale`): left at 1.3, setting it again is no
        // change, and the test of a setting the manifest does not name waits for nothing.
        let scale = adb_says(&["shell", "settings", "get", "system", "font_scale"]).trim().to_owned();
        if !matches!(&scale[..], "null" | "1.0") {
            println!("the emulator's text size was {scale} (a test that was killed left it so): put back");
            adb_says(&["shell", "settings", "delete", "system", "font_scale"]);
        }
        // The system's error dialogs are hidden while the tests run, and shown again after;
        // hidden now, a test that was killed left them so.
        adb_says(&["shell", "settings", "delete", "global", "hide_error_dialogs"]);
        emulator.dialogs = Some(ErrorDialogs::hidden());
        emulator
    }
}

/// The properties the tests have set on the device, each an app's arguments: emptied
/// when the emulator's guard is dropped, which a test that panics does too, so that no
/// game started on the device afterwards is held or asked for a picture by a test that
/// is over.
static ASKED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// The property an app's arguments are in, written down for [`ASKED`].
fn arguments_of(package: &str) -> String {
    let property = format!("debug.frost.args.{package}");
    let mut asked = ASKED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if !asked.contains(&property) {
        asked.push(property.clone());
    }
    property
}

impl Drop for Emulator {
    fn drop(&mut self) {
        drop(self.dialogs.take());
        let asked = std::mem::take(&mut *ASKED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
        for property in asked {
            let _ = adb().args(["shell", "setprop", &property, "' '"]).output();
        }
        let Some(mut started) = self.started.take() else { return };
        let _ = adb().args(["emu", "kill"]).output();
        let until = Instant::now() + Duration::from_secs(30);
        while started.try_wait().ok().flatten().is_none() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(500));
        }
        let _ = started.kill();
        let _ = started.wait();
    }
}

pub(super) fn adb_says(args: &[&str]) -> String {
    let output = adb().args(args).output().unwrap();
    assert!(output.status.success(), "adb {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Installs the apk and starts it with `args` after `game.toml` (the app's property,
/// `debug.frost.args.` and its id), with the system's log emptied first; hands back the player's lines.
fn android_launch(apk: &Path, package: &str, args: &str) -> Receiver<String> {
    // What a test that failed before left of the app goes first, its saves with it:
    // `install -r` would keep them, and a count of launches would start from theirs.
    let _ = adb().args(["uninstall", package]).output();
    adb_says(&["install", "-r", &apk.to_string_lossy()]);
    android_start(package, args, true)
}

/// Starts an installed app with `args`: `fresh` stops what is left of it first (`am
/// start -S`); without it the app is started as a person's tap on its icon starts it, in
/// the process the system still keeps if it keeps one.
fn android_start(package: &str, args: &str, fresh: bool) -> Receiver<String> {
    // An empty property is one adb cannot write; a space is as empty to the player.
    let said = if args.is_empty() { "' '".to_owned() } else { format!("'{args}'") };
    adb_says(&["shell", "setprop", &arguments_of(package), &said]);
    adb_says(&["logcat", "-c"]);
    let asked = package.to_owned();
    *WHY.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Box::new(move || state_of(&asked)));
    let activity = format!("{package}/com.google.androidgamesdk.GameActivity");
    match fresh {
        true => adb_says(&["shell", "am", "start", "-S", "-n", &activity]),
        false => adb_says(&["shell", "am", "start", "-n", &activity]),
    };
    // A start just after another app went away has been lost now and then on a busy
    // emulator, with nothing said. Before waiting for the player's lines the system is asked
    // whether the app's process runs and what its activity manager last said of the start,
    // and both are printed; only a start that is not running is asked for again, and that
    // is said, so each such loss is seen and counted. A game that has already ended (one
    // asked for a picture) has no process and was not lost: the player's lines in the log,
    // which was emptied before the start, say it ran.
    let ran = || {
        let log = adb().args(["logcat", "-d", "-s", "frost_player:I"]).output().unwrap();
        String::from_utf8_lossy(&log.stdout).contains(" frost_player: ")
    };
    let running = |seconds: u64| {
        let until = Instant::now() + Duration::from_secs(seconds);
        loop {
            let found = adb().args(["shell", "pidof", package]).output().unwrap();
            let pid = String::from_utf8_lossy(&found.stdout).trim().to_owned();
            if !pid.is_empty() || Instant::now() >= until || ran() {
                return pid;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    };
    let said = || {
        let log = adb()
            .args(["logcat", "-d", "-s", "ActivityManager:*", "ActivityTaskManager:*"])
            .output()
            .unwrap();
        let log = String::from_utf8_lossy(&log.stdout).into_owned();
        log.lines().rfind(|line| line.contains(package)).unwrap_or("(nothing)").to_owned()
    };
    let pid = running(20);
    println!(
        "{package}: process {}; the activity manager last said: {}",
        if pid.is_empty() { "none" } else { &pid },
        said()
    );
    if pid.is_empty() && !ran() {
        println!("{package}: launched a second time: the first start was lost");
        adb_says(&["shell", "am", "start", "-n", &activity]);
        let pid = running(30);
        println!(
            "{package}: process {}; the activity manager last said: {}",
            if pid.is_empty() { "none" } else { &pid },
            said()
        );
    }
    // The player's lines, and every warning and error of the system beside them (a crash,
    // the emulator's graphics, the activity manager), so a run that hears nothing says why.
    // The device ends it after five minutes, so adb ends with it even when this process
    // ends first (a thread here that killed it went with the test, and left an `adb
    // logcat` for each start running on); a reader no one listens to any more ends it now.
    let mut log = adb()
        .args(["exec-out", "timeout 300 logcat '*:W' frost_player:I ActivityManager:I -v monotonic"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let tagged = lines_of(log.stdout.take().unwrap());
    let (send, lines) = mpsc::channel();
    std::thread::spawn(move || {
        // A line is `SECONDS PID TID PRIORITY TAG: TEXT`; the player's lines go on as their
        // text, a slots line with the emulator's time after a tab, the rest whole.
        for line in tagged {
            let words: Vec<&str> = line.split_whitespace().collect();
            let player = words.len() > 4 && words[3] == "I" && words[4] == "frost_player:";
            let line = match player {
                true => {
                    let text = line.split_once("frost_player: ").map_or("", |(_, text)| text).to_owned();
                    if text.contains("slots ") {
                        format!("{text}\t@{}", words[0])
                    } else {
                        text
                    }
                }
                false => line,
            };
            if send.send(line).is_err() {
                break;
            }
        }
        let _ = log.kill();
        let _ = log.wait();
    });
    lines
}

/// The device as a wait for `package` ran out: whether its process is alive, the load and
/// memory, what the activity manager holds, the app's memory and the last 200 lines of the
/// log (the app's own, while it has a process). Kept in a file too, which it names.
fn state_of(package: &str) -> String {
    let shell = |command: &str| {
        let said = adb().args(["shell", command]).output().unwrap();
        String::from_utf8_lossy(&said.stdout).into_owned() + &String::from_utf8_lossy(&said.stderr)
    };
    let pid = shell(&format!("pidof {package}")).trim().to_owned();
    let alive = if pid.is_empty() { "no process".to_owned() } else { format!("process {pid}, alive") };
    let mut said = format!("--- the device as the wait ran out: {package}, {alive}\n");
    let log = match pid.is_empty() {
        true => "logcat -d -t 200 -v monotonic".to_owned(),
        false => format!("logcat -d -t 200 -v monotonic --pid {pid}"),
    };
    for (what, command) in [
        ("load", "cat /proc/loadavg".to_owned()),
        ("memory", "head -n 4 /proc/meminfo".to_owned()),
        ("activities", "dumpsys activity activities | head -n 120".to_owned()),
        ("the app's memory", format!("dumpsys meminfo {package} | head -n 60")),
        ("the log", log),
    ] {
        said += &format!("--- {what} ({command}):\n{}\n", shell(&command).trim_end());
    }
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let kept = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("android-{package}-{seconds}.txt"));
    match fs::write(&kept, &said) {
        Ok(()) => said + &format!("--- kept in {}\n", kept.display()),
        Err(error) => said + &format!("--- not kept: {error}\n"),
    }
}

fn android_stop(package: &str) {
    no_crash(package);
    let _ = adb().args(["shell", "am", "force-stop", package]).output();
    let _ = adb().args(["shell", "setprop", &arguments_of(package), "' '"]).output();
    let _ = adb().args(["uninstall", package]).output();
    // The next app is installed and started only once the package manager no longer
    // knows this one (`pm path` finds nothing): a start just after an uninstall has been
    // lost now and then on a busy emulator.
    let asked = Instant::now();
    let until = asked + Duration::from_secs(60);
    loop {
        let known = adb().args(["shell", "pm", "path", package]).output().unwrap();
        if String::from_utf8_lossy(&known.stdout).trim().is_empty() {
            println!("{package}: the package manager let it go in {:.1} s", asked.elapsed().as_secs_f64());
            return;
        }
        assert!(Instant::now() < until, "{package} is still installed a minute after its uninstall");
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// The emulator's own clock, seconds since it booted: the time the log's lines carry.
fn uptime() -> f64 {
    let said = adb_says(&["shell", "cat", "/proc/uptime"]);
    said.split_whitespace().next().unwrap().parse().unwrap()
}

/// [`held_on_android`] for a game that draws too little for its picture to be judged on a
/// phone's screen: the held step's world checksum and the run's, as `frost run` says them,
/// and no picture.
#[cfg(feature = "dotnet")]
pub(super) fn held_checksums_on_android(apk: &Exported) {
    let native = apk.held.as_ref().unwrap();
    let lines = android_launch(&apk.app, &apk.id, &format!("--hold {}", native.step));
    let held = [line_with(&lines, "holding at step", 120), line_with(&lines, "run checksum", 30)];
    android_stop(&apk.id);
    assert_eq!(held, native.lines());
    println!(
        "{} at step {}: checksum {}, run {} on Android",
        apk.name, native.step, native.checksum, native.run
    );
}

pub(super) fn held_on_android(apk: &Exported, look: Look) {
    let native = apk.held.as_ref().unwrap();
    let (step, checksum) = (native.step, &native.checksum);
    let lines = android_launch(&apk.app, &apk.id, &format!("--hold {step}"));
    // The player says its safe area again when it changes: a game started while the
    // device is still turned the launcher's way says it once that way, then again the
    // game's way. The one judged is the last said.
    let mut safe = line_with(&lines, "frost_player: safe area", 120);
    let until = Instant::now() + Duration::from_secs(120);
    let holding = loop {
        let left = until.saturating_duration_since(Instant::now()).as_secs().max(1);
        let line = line_with(&lines, "frost_player: ", left);
        if line.contains("frost_player: safe area") {
            safe = line;
        } else if line.contains("holding at step") {
            break line;
        }
    };
    let held = [holding, line_with(&lines, "run checksum", 30)];
    // The line is printed in the frame that drew the picture, and the screen shows it
    // when the system has put that frame together and turned to it, which an emulator
    // drawing in software on a busy machine has taken seconds to do (the screen still
    // black, or caught turning): the screen is looked at each second, ten times at most,
    // until it is turned as the last safe area said and shows the game, and that picture
    // is the one judged.
    let screen = apk.folder.join("screen.png");
    for _ in 0..10 {
        std::thread::sleep(Duration::from_secs(1));
        while let Ok(line) = lines.try_recv() {
            if line.contains("frost_player: safe area") {
                safe = line;
            }
        }
        let picture = adb().args(["exec-out", "screencap", "-p"]).output().unwrap();
        fs::write(&screen, &picture.stdout).unwrap();
        let (width, height, _) = rgb(&picture.stdout);
        if (width > height) == wide(&safe) && not_the_game(&picture.stdout, &native.colours, look).is_none() {
            break;
        }
    }
    android_stop(&apk.id);
    assert_eq!(held, native.lines());
    shows_the_game(&screen, &native.colours, look);
    fitted_in_the_safe_area(apk, &safe, &screen);
    println!(
        "{} at step {step}: checksum {checksum}, run checksum {} on Android; its screen is {}",
        apk.name,
        native.run,
        screen.display()
    );
}

/// Whether a `safe area [..] in W by H` line says a window wider than it is tall.
fn wide(said: &str) -> bool {
    let size = said.rsplit_once(" in ").map_or("", |(_, size)| size);
    match size.split_once(" by ").map(|(w, h)| (w.trim().parse::<u32>(), h.trim().parse::<u32>())) {
        Some((Ok(width), Ok(height))) => width > height,
        _ => panic!("no size in {said}"),
    }
}

/// `fixtures/saves` counts its launches in a save: started twice, each start a process
/// of its own, it keeps its saves in the app's own folder (which the system hands the
/// program; no `HOME` says it there) and the second start reads what the first wrote.
fn saves_are_kept_on_android(tally: &Exported) {
    let lines = android_launch(&tally.app, &tally.id, "");
    let kept = line_with(&lines, "frost_player: saves are kept in ", 60);
    let folder = kept.rsplit(' ').next().unwrap().to_owned();
    assert!(folder.contains(&format!("/{}/files/", tally.id)), "{kept}");
    line_with(&lines, "frost_player: safe area", 60);
    let lines = android_start(&tally.id, "", true);
    line_with(&lines, "frost_player: safe area", 60);
    // The save is written by a thread of its own, a moment after the step that asked.
    std::thread::sleep(Duration::from_secs(1));
    if rooted() {
        let profile = adb_says(&["shell", "cat", &format!("{folder}/profile.toml")]);
        assert!(profile.contains("launches = 2"), "after two starts the save says:\n{profile}");
    } else {
        println!("{}: adb is not root here, so the save in the app's folder is not read", tally.name);
    }
    // `--out` with a path, which the property could ask of a shipped game (the path of
    // its save, where the id is short enough for the property's 91 bytes to hold it), is
    // refused: nothing is written there, and the save is as it was.
    let aside = format!("/data/data/{}/files/aside.png", tally.id);
    let lines = android_start(&tally.id, &format!("--picture-at 1 --out {aside}"), true);
    line_with(&lines, "is not a file's name", 60);
    gone(&tally.id);
    if rooted() {
        let listed = adb().args(["shell", "ls", &aside]).output().unwrap();
        assert!(!listed.status.success(), "{aside} was written");
        let profile = adb_says(&["shell", "cat", &format!("{folder}/profile.toml")]);
        assert!(profile.contains("launches = 2"), "after a picture was asked for by a path:\n{profile}");
    }
    android_stop(&tally.id);
    println!("saves are kept in {folder} from one start to the next");
}

/// Waits until the app has no process, twenty seconds at most.
fn gone(package: &str) {
    let until = Instant::now() + Duration::from_secs(20);
    while let Some(pid) = pid_of(package) {
        assert!(Instant::now() < until, "{package}: process {pid} is still there after the program ended");
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// The last line a game prints before it ends reaches the log: twelve starts of a game
/// asked for a picture, whose last line is how long it took to start. The process ends
/// right after it; the player waits for its log's thread first (`android.rs`'s `end`).
/// With the forwarder the system's glue has, which cannot be waited for, four of twelve
/// such starts lost it.
fn the_last_line_reaches_the_log(apk: &Exported) {
    adb_says(&["install", "-r", &apk.app.to_string_lossy()]);
    for start in 1..=12 {
        let lines = android_start(&apk.id, "--picture-at 5 --out p.png", true);
        line_with(&lines, "frost_player: wrote step 5", 60);
        let last = line_with(&lines, "started in", 10);
        assert!(last.starts_with("started in "), "start {start}: {last}");
        gone(&apk.id);
    }
    android_stop(&apk.id);
    println!("{}: the last line printed reached the log in each of 12 starts", apk.name);
}

/// The apk again with the activity's launch mode left out, as it was before
/// `singleTask`, so that the system does make a second activity when asked and what
/// the player does then is what is tested.
fn without_single_task(apk: &Exported) -> PathBuf {
    relinked(apk, "plain", &|manifest| {
        let plain = manifest.replace(" android:launchMode=\"singleTask\"", "");
        assert_ne!(plain, manifest, "the manifest names no launch mode to leave out");
        plain
    })
}

/// The apk again, as `NAME.apk` beside it, with its manifest changed by `change`: put
/// together from the parts the export just left (its folder is the last export's), with
/// the same tools and key.
fn relinked(apk: &Exported, name: &str, change: &dyn Fn(&str) -> String) -> PathBuf {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let base = std::env::var_os("CARGO_TARGET_DIR").map_or(base, PathBuf::from).join("players");
    let parts = base.join("android-apk");
    let manifest = fs::read_to_string(parts.join("AndroidManifest.xml")).unwrap();
    assert!(manifest.contains(&format!("package=\"{}\"", apk.id)), "the parts are another app's");
    fs::write(parts.join("plain.xml"), change(&manifest)).unwrap();
    let sdk = sdk().unwrap();
    let newest = |folder: &str, holds: &str| {
        let number = |path: &PathBuf| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let parts =
                name.split(|letter: char| !letter.is_ascii_digit()).filter_map(|part| part.parse().ok());
            parts.collect::<Vec<u32>>()
        };
        let found = fs::read_dir(sdk.join(folder)).unwrap().flatten().map(|entry| entry.path());
        found.filter(|path| path.join(holds).is_file()).max_by_key(number).unwrap()
    };
    let (tools, jar) =
        (newest("build-tools", "aapt2"), newest("platforms", "android.jar").join("android.jar"));
    let run = |tool: &str, args: &[&str]| {
        let ran = Command::new(tools.join(tool)).args(args).current_dir(&parts).output().unwrap();
        assert!(ran.status.success(), "{tool}: {}", String::from_utf8_lossy(&ran.stderr));
    };
    let jar = jar.to_string_lossy().into_owned();
    // The export's compiled resources too: the manifest names their theme.
    let link = ["link", "-o", "plain.apk", "--manifest", "plain.xml", "-A", "assets", "-I", &jar, "res.zip"];
    // GameActivity's parts as the export made them in the cache, and the dex it made.
    let cache = PathBuf::from(std::env::var_os("FROST_CACHE").unwrap()).join("gameactivity");
    let made = fs::read_dir(cache).unwrap().flatten().map(|entry| entry.path());
    let newest = |made: &PathBuf| fs::metadata(made.join("parts.lock")).and_then(|kept| kept.modified()).ok();
    let ga = made.filter(|made| made.join("parts.lock").is_file()).max_by_key(newest);
    let mut more = vec!["--auto-add-overlay".to_owned(), "--extra-packages".to_owned()];
    more.push(fs::read_to_string(ga.as_ref().unwrap().join("packages.txt")).unwrap().trim().into());
    let mut flats: Vec<_> = fs::read_dir(ga.unwrap().join("flat")).unwrap().flatten().collect();
    flats.sort_by_key(|flat| flat.path());
    more.extend(flats.iter().flat_map(|flat| ["-R".to_owned(), flat.path().to_string_lossy().into()]));
    let more: Vec<&str> = more.iter().map(String::as_str).collect();
    run("aapt2", &[&link[..], &["--min-sdk-version", "26", "--target-sdk-version", "36"], &more].concat());
    let mut dex = Command::new("zip");
    let dex = dex.args(["-q", "-j", "-9", "plain.apk", "dex/classes.dex"]).current_dir(&parts);
    assert!(dex.status().unwrap().success(), "zip classes.dex");
    // Stored, as the export stores it: the manifest says the library is not extracted.
    let mut zip = Command::new("zip");
    zip.args(["-0", "-q", "plain.apk", "lib/arm64-v8a/libfrost_player.so"]).current_dir(&parts);
    let stored = zip.output().unwrap();
    assert!(stored.status.success(), "zip -0: {}", String::from_utf8_lossy(&stored.stderr));
    run("zipalign", &["-P", "16", "-f", "4", "plain.apk", "plain-aligned.apk"]);
    let (key, out) = (base.join("android-debug.keystore"), apk.folder.join(format!("{name}.apk")));
    let (key, to) = (key.to_string_lossy().into_owned(), out.to_string_lossy().into_owned());
    run("apksigner", &["sign", "--ks", &key, "--ks-pass", "pass:android", "--out", &to, "plain-aligned.apk"]);
    out
}

/// A second activity with nothing of the manifest's to stop it: in an apk whose activity
/// has no launch mode, a second activity asked for while the game runs is made. GameActivity
/// keeps one native side a process (its `onCreate` ends the one another activity has), so the
/// first run hears its activity destroyed and ends as for any destroyed activity, its saves
/// finished, and the game starts again in the second activity, in the same process, with no
/// crash. (Under NativeActivity both ran side by side and the player's guard turned the second
/// away.) The exported manifest's `singleTask` keeps this from happening at all:
/// [`a_second_start_reaches_the_running_game`].
fn a_second_activity_takes_the_game_over(apk: &Exported, plain: &Path) {
    let lines = android_launch(plain, &apk.id, "");
    line_with(&lines, "frost_player: playing", 60);
    let pid = pid_of(&apk.id).expect("the game runs");
    let activity = format!("{}/com.google.androidgamesdk.GameActivity", apk.id);
    adb_says(&["shell", "am", "start", "--activity-multiple-task", "-f", "0x18000000", "-n", &activity]);
    line_with(&lines, "frost_player: the activity was destroyed; the game ended", 30);
    line_with(&lines, &format!("frost_player: begun in process {pid}"), 30);
    line_with(&lines, "frost_player: playing", 60);
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(pid_of(&apk.id).as_deref(), Some(&pid[..]), "{}: the game's process", apk.id);
    no_crash(&apk.id);
    android_stop(&apk.id);
    println!("{}: a second activity took the game over in its process (process {pid})", apk.name);
}

/// The app's process, when it has one.
fn pid_of(package: &str) -> Option<String> {
    let found = adb().args(["shell", "pidof", package]).output().unwrap();
    let pid = String::from_utf8_lossy(&found.stdout).trim().to_owned();
    (!pid.is_empty()).then_some(pid)
}

/// Requires that the system's log, emptied when the app was started, has no crash and no
/// "not responding" of the app's: the head of a tombstone (a fatal signal, an abort), an ANR.
fn no_crash(package: &str) {
    let mut log = adb();
    log.args(["logcat", "-d", "-v", "brief", "DEBUG:F", "ActivityManager:E", "*:S"]);
    let log = String::from_utf8_lossy(&log.output().unwrap().stdout).into_owned();
    let (crashed, stuck) = (format!(">>> {package} <<<"), format!("ANR in {package}"));
    let bad: Vec<&str> =
        log.lines().filter(|line| line.contains(&crashed) || line.contains(&stuck)).collect();
    assert!(bad.is_empty(), "{package} crashed or stopped answering:\n{}", bad.join("\n"));
}

/// Whether `adb` is root on the device, made so where it can be: an emulator's image without the
/// Play Store gives it, a phone does not. Reading a file an app wrote in its own folder,
/// and its open descriptors, needs it.
fn rooted() -> bool {
    // Asked of the device each time: one test process starts an emulator per test, and
    // the second is not root because the first was.
    let user = || {
        let user = adb().args(["shell", "id", "-u"]).output().unwrap();
        String::from_utf8_lossy(&user.stdout).trim().to_owned()
    };
    if user() == "0" {
        return true;
    }
    let _ = adb().arg("root").output();
    // `adb root` starts the device's adb again; it answers once it is back.
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let user = user();
        if user == "0" || Instant::now() >= until {
            return user == "0";
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// The player's own picture of a step of the recording (`--picture-at`, drawn off-screen
/// at the frame's size by the phone's graphics) against `frost run`'s of that step. A flat
/// 2D picture is held pixel for pixel, as the browsers' are (`tests/web.rs`). A lit one
/// cannot be held to the browsers' lit bound (one level in at most 0.01% of the pixels),
/// which is a bound for one graphics card reached two ways: an emulator draws with a
/// rasterizer in software, which rounds a shade its own way (Embers' title: 3,206 of
/// 518,400 pixels, nearly all by one level) and covers a few pixels on a slanted edge
/// that Metal does not (58 of them by more than 20 levels). So a lit picture is held to
/// a bound of this test's own, for another rasterizer: at most 0.5% of the pixels differ
/// by more than 3 levels and at most 0.1% by more than 8, which a light, a shadow, a
/// glow or a fog that went missing would be far past. (The maintainers', 6 Dec: Embers'
/// step 30 on the API 36 emulator differs in 159,498 of 518,400 pixels, nearly all by one
/// or two levels of the emulator's own rounding, 205 by more than 3 and 23 by more than 8.
/// The bound was "at most 2% differ at all", which counted that rounding.) The program
/// ends when the picture is written, so this is also the game that ends by itself: its
/// process must be gone with no crash, and the app must start again by a plain start,
/// as a person's tap would start it. (Before the process ended with the program, the
/// system kept it and the second start aborted in it.)
fn picture_on_android(apk: &Exported, step: u32, lit: bool) {
    let game = fixture(apk.name).join("game.toml");
    let wanted = native(&game, step, &apk.folder);
    let (width, height, native) = rgb(&fs::read(apk.folder.join(format!("native-{step}.png"))).unwrap());
    // `--out` takes a name there, and the picture is in the app's own pictures folder.
    let on_device = format!("/data/data/{}/files/pictures/p.png", apk.id);
    let lines = android_launch(&apk.app, &apk.id, &format!("--picture-at {step} --out p.png"));
    line_with(&lines, &format!("frost_player: wrote step {step}"), 180);
    // The program has ended: its process goes with it, and stays gone. (A process that
    // ended under an activity the system still counted as shown was started again at
    // once, four times a second, each start writing the picture and ending: looked at
    // now and then there was often no process, so the eight seconds after are watched
    // for a second start's line and for a process.)
    let until = Instant::now() + Duration::from_secs(20);
    while let Some(pid) = pid_of(&apk.id) {
        assert!(Instant::now() < until, "{}: process {pid} is still there after the program ended", apk.id);
        std::thread::sleep(Duration::from_millis(250));
    }
    let until = Instant::now() + Duration::from_secs(8);
    while Instant::now() < until {
        if let Ok(line) = lines.recv_timeout(Duration::from_millis(250)) {
            assert!(
                !line.contains("frost_player: wrote step"),
                "{}: started again by itself: {line}",
                apk.id
            );
        }
        assert_eq!(pid_of(&apk.id), None, "{}: a process again after the program ended", apk.id);
    }
    no_crash(&apk.id);
    if rooted() {
        let read = adb().args(["exec-out", "cat", &on_device]).output().unwrap();
        let picture = read.stdout;
        assert!(
            picture.starts_with(b"\x89PNG"),
            "{on_device} came back from adb as no picture ({} bytes): {}{}",
            picture.len(),
            String::from_utf8_lossy(&picture[..picture.len().min(300)]),
            String::from_utf8_lossy(&read.stderr)
        );
        let kept = apk.folder.join(format!("android-{step}.png"));
        fs::write(&kept, &picture).unwrap();
        let (phone_width, phone_height, phone) = rgb(&picture);
        assert_eq!((phone_width, phone_height), (width, height), "{}", kept.display());
        let pairs = || phone.as_chunks::<3>().0.iter().zip(native.as_chunks::<3>().0);
        let by = || pairs().map(|(a, b)| (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0));
        let (differing, past) = (by().filter(|by| *by > 0).count(), by().filter(|by| *by > 3).count());
        let far = by().filter(|by| *by > 8).count();
        let (largest, pixels) = (by().max().unwrap_or(0), (width * height) as usize);
        println!(
            "{} at step {step}: {differing} of {pixels} pixels of Android's own picture differ from frost run's, {} by more than one level, {past} by more than 3, {far} by more than 8, at most by {largest} ({})",
            apk.name,
            by().filter(|by| *by > 1).count(),
            kept.display()
        );
        if lit {
            let (most, most_far) = (pixels / 200, pixels / 1000);
            assert!(
                past <= most && far <= most_far,
                "{}'s picture on Android is past the bound: {past} pixels differ by more than 3 levels (at most {most}), {far} by more than 8 (at most {most_far})",
                apk.name
            );
        } else {
            assert_eq!(
                differing, 0,
                "{}'s flat picture on Android differs from frost run's in {differing} pixels",
                apk.name
            );
        }
    } else {
        println!("{}: adb is not root here, so the picture in the app's folder is not read", apk.name);
    }
    // Started again as a tap starts it, and held: the same game as a first start's.
    let lines = android_start(&apk.id, &format!("--hold {step}"), false);
    let held = line_with(&lines, "holding at step", 120);
    android_stop(&apk.id);
    assert_eq!(held, format!("frost_player: holding at step {step} checksum {}", wanted.checksum));
    println!("{} ended by itself, left no process and started again", apk.name);
}

/// A second start of a game that runs, asked for as another app could ask (a new task,
/// and one more of the activity if the system allows): the manifest's `singleTask` makes
/// it the running activity's, so no second `android_main` is entered, the process is the
/// same one, and the game goes on (away at a step and back at it). Before, the second
/// entry ended the process under the game, which the system then started from its
/// beginning.
fn a_second_start_reaches_the_running_game(apk: &Exported) {
    let lines = android_launch(&apk.app, &apk.id, "");
    // The first start's own `playing`, said when its splash ends: its `safe area` is said
    // at the first frame, under the splash, so a wait for that took the late `playing` of
    // this start for a second one's.
    line_with(&lines, "frost_player: playing", 60);
    let pid = pid_of(&apk.id).expect("the game runs");
    let activity = format!("{}/com.google.androidgamesdk.GameActivity", apk.id);
    adb_says(&["shell", "am", "start", "--activity-multiple-task", "-f", "0x18000000", "-n", &activity]);
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until {
        if let Ok(line) = lines.recv_timeout(Duration::from_millis(250)) {
            assert!(
                !line.contains("a second activity") && !line.contains("frost_player: playing"),
                "{}: {line}",
                apk.id
            );
        }
        assert_eq!(pid_of(&apk.id).as_deref(), Some(&pid[..]), "{}: the game's process", apk.id);
    }
    adb_says(&["shell", "input", "keyevent", "KEYCODE_HOME"]);
    let away = step_of(&line_with(&lines, "frost_player: away at step", 30));
    adb_says(&["shell", "am", "start", "-n", &activity]);
    let back = step_of(&line_with(&lines, "frost_player: back at step", 30));
    assert!(away > 0 && back == away, "away at {away}, back at {back}");
    assert_eq!(pid_of(&apk.id).as_deref(), Some(&pid[..]), "{}: the game's process", apk.id);
    android_stop(&apk.id);
    println!("{}: a second start reached the running game (process {pid}, step {away})", apk.name);
}

/// One test, so that one emulator is started for all of it.
#[test]
fn games_play_to_frost_run_s_checksum_on_android_and_a_finger_reaches_their_finger_slots() {
    let test = "games_play_to_frost_run_s_checksum_on_android_and_a_finger_reaches_their_finger_slots";
    if !allowed("FROST_ANDROID_TESTS", test, "the Android SDK and NDK and an arm64 emulator") {
        return;
    }
    let _device = DEVICE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let flat = exported("android", "2d", Some(150));
    let plain = without_single_task(&flat);
    let lit = exported("android", "wheels", Some(600));
    // Pictures in blocks, made into the device's own as the game loads.
    let blocks = exported("android", "blocks", Some(90));
    let fingers = exported("android", "fingers", None);
    let tap = exported("android", "tap", None);
    let bleed = exported("android", "bleed", None);
    let pong = exported("android", "pong", Some(PONG_HELD));
    // Embers at the end of its recording: its run's checksum is the one its `replay` holds.
    let embers = exported("android", "embers", Some(2653));
    let tally = exported("android", "saves", None);
    let caught = super::caught::exported("android");
    let _emulator = Emulator::start();
    line_with(&android_launch(&caught.app, &caught.id, ""), super::caught::CAUGHT, 60);
    android_stop(&caught.id);
    held_on_android(&flat, Look::Flat);
    held_on_android(&lit, Look::Lit);
    held_on_android(&blocks, Look::Painted);
    held_on_android(&embers, Look::Lit);
    let replay = fs::read_to_string(fixture("embers").join("game.toml")).unwrap();
    let run = &embers.held.as_ref().unwrap().run;
    assert!(replay.contains(&format!("replay = {{ steps = 2653, checksum = \"{run}\"")), "{run}");
    picture_on_android(&flat, 150, false);
    // Embers' title, and the chase in its lit arena.
    picture_on_android(&embers, 30, true);
    picture_on_android(&embers, 1300, true);
    saves_are_kept_on_android(&tally);
    a_second_start_reaches_the_running_game(&flat);
    a_second_activity_takes_the_game_over(&flat, &plain);
    the_last_line_reaches_the_log(&flat);
    fingers::a_finger_reaches_the_finger_slots(&fingers);
    tap::a_tap_uses_a_button_and_a_thumb_drags_a_stick(&tap);
    turned::a_phone_turned_over_tells_the_game_its_new_insets(&bleed);
    memory::a_warning_of_low_memory_is_heard_and_the_game_plays_on(&tap);
    // Away is the home screen; back is the app started again, which brings it forward.
    let away = || drop(adb_says(&["shell", "input", "keyevent", "KEYCODE_HOME"]));
    let activity = format!("{}/com.google.androidgamesdk.GameActivity", pong.id);
    let back = || drop(adb_says(&["shell", "am", "start", "-n", &activity]));
    let shot = |to: &Path| {
        fs::write(to, adb().args(["exec-out", "screencap", "-p"]).output().unwrap().stdout).unwrap()
    };
    let lines = android_launch(&pong.app, &pong.id, "");
    away_and_back(&lines, &away, &back);
    let lines = android_start(&pong.id, &format!("--hold {PONG_HELD}"), true);
    let screen = pong.folder.join("back.png");
    held_after_away(&lines, &pong, &screen, &away, &back, &shot);
    android_stop(&pong.id);
    embers_by_touch(&embers);
}

/// Embers, the 3D template, played by its touch controls alone (`fingers` with a stick
/// and two buttons, `shown`): the start button leaves the title, and the stick held
/// forward walks the hero, each a picture that is not the one before. The pictures are
/// kept beside the export for a person to look at the drawn controls.
fn embers_by_touch(embers: &Exported) {
    let lines = android_launch(&embers.app, &embers.id, "");
    // Embers fills (`[window] fit = "fill"`): its frame takes the shape of the screen's
    // safe part when it starts, which the player says before it says it is playing. (The
    // system says where a window's content is a moment after it makes the window; a
    // player that started in between kept the project's 16 by 9 on every phone.)
    let filled = line_with(&lines, "frost_player: the frame fills the screen: ", 60);
    let sides: Vec<f64> =
        filled.rsplit(": ").next().unwrap().split(" by ").map(|side| side.trim().parse().unwrap()).collect();
    assert!(sides[1] == 540.0 && sides[0] > 960.0, "the frame keeps its height and grows wider: {filled}");
    // The player says its safe area at its first frame, after it says it is playing.
    let at = frame_on_screen(&settled_safe_area(&lines).0, sides[0] / sides[1]);
    // The screen's picture once it is `as_wanted`, looked at every two seconds for a
    // minute: the emulator draws in software, and how long after a line of the player's
    // its frame is on the screen is the machine's to say (a title read two seconds after
    // the safe area's line was a black screen on a loaded one). The last is returned
    // either way, and the assertion after it says what it was not.
    let shot = |name: &str, as_wanted: &dyn Fn(&[u8]) -> bool| {
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let to = embers.folder.join(name);
            fs::write(&to, adb().args(["exec-out", "screencap", "-p"]).output().unwrap().stdout).unwrap();
            let pixels = rgb(&fs::read(&to).unwrap()).2;
            if as_wanted(&pixels) || Instant::now() >= until {
                return pixels;
            }
        }
    };
    let drawn = |pixels: &[u8]| pixels.as_chunks::<3>().0.iter().any(|pixel| pixel[..] != pixels[..3]);
    let title = shot("title.png", &drawn);
    assert!(drawn(&title), "the screen is one colour a minute after the game said it plays");
    // The title's START, which the game draws: a slot there only while its panel is.
    let (x, y) = at(0.5, 0.5625);
    adb_says(&["shell", "input", "tap", &x, &y]);
    let started = shot("started.png", &|now| now != title);
    assert_ne!(title, started, "the start button left the title");
    let ((x0, y0), (x1, y1)) = (at(0.25, 0.5), at(0.25, 0.3));
    adb_says(&["shell", "input", "swipe", &x0, &y0, &x1, &y1, "2500"]);
    let walked = shot("walked.png", &|now| now != started);
    assert_ne!(started, walked, "the stick walked the hero");

    // A setting changed under the running game, the font's size: the app takes such a
    // change itself (its manifest says so), so its activity is not destroyed for it and
    // the game is not sent away. Destroyed, it would say `away` and never come back.
    let font = FontScale::set("1.15");
    let sent_away = |seconds| {
        let until = Instant::now() + Duration::from_secs(seconds);
        std::iter::from_fn(|| lines.recv_timeout(until.saturating_duration_since(Instant::now())).ok())
            .find(|line| line.contains("frost_player: away at step"))
    };
    assert_eq!(sent_away(5), None, "a font size changed in the settings took the game's activity");
    drop(font);
    assert_eq!(sent_away(5), None, "the font size put back took the game's activity");

    // Sent away and brought back thirteen times, the window's surface taken and made
    // again each time: the game goes on from the step it stopped at, and what it holds
    // is read after the third time, the eighth and the last. A game that left something
    // behind each time would hold more by the same amount over each five; this one holds
    // the program's own threads throughout, descriptors that come and go by three (126
    // to 129 over twelve times, measured on the emulator), and memory that takes one
    // step of some 6 MB in its first half minute, away or not (39.6 MB then 45.5,
    // measured with the game left alone), and then stays within 0.3 MB over twelve
    // times. So the last five times may add no more than 4 MB (a surface of this
    // screen's size is some 10 MB; one left each time would be 50), and all ten no more
    // than that step and as much again.
    let pid = pid_of(&embers.id).expect("Embers runs");
    let activity = format!("{}/com.google.androidgamesdk.GameActivity", embers.id);
    let mut held = Vec::new();
    for round in 1..=13 {
        adb_says(&["shell", "input", "keyevent", "KEYCODE_HOME"]);
        let away = step_of(&line_with(&lines, "frost_player: away at step", 30));
        std::thread::sleep(Duration::from_secs(1));
        adb_says(&["shell", "am", "start", "-n", &activity]);
        let back = step_of(&line_with(&lines, "frost_player: back at step", 30));
        assert_eq!(back, away, "round {round}: nothing is stepped while away");
        if [3, 8, 13].contains(&round) {
            std::thread::sleep(Duration::from_secs(2));
            held.push(Holds::of(&embers.id, &pid));
        }
    }
    assert_eq!(pid_of(&embers.id).as_deref(), Some(&pid[..]), "the same process all along");
    let back = shot("back.png", &drawn);
    println!("embers after 3, 8 and 13 times away and back: {held:?}");
    let [first, middle, last] = &held[..] else { unreachable!() };
    assert!(
        last.descriptors <= first.descriptors + 3 && last.threads == first.threads,
        "descriptors or threads were left behind: {held:?}"
    );
    assert!(
        last.kilobytes < middle.kilobytes + 4_000 && last.kilobytes < first.kilobytes + 12_000,
        "memory grew: {held:?}"
    );
    // A finger still reaches the game: the stick held the other way moves the picture.
    let ((x0, y0), (x1, y1)) = (at(0.25, 0.5), at(0.4, 0.5));
    adb_says(&["shell", "input", "swipe", &x0, &y0, &x1, &y1, "2500"]);
    let turned = shot("turned.png", &|now| now != back);
    android_stop(&embers.id);
    assert_ne!(back, turned, "the stick turned the hero after the game came back");
    assert!(colours_of(&back) > 2, "the screen after coming back is nearly one colour");
    println!("embers by touch: {}", embers.folder.display());
}

/// How many colours cover at least 0.05% of a picture given as RGB bytes.
fn colours_of(pixels: &[u8]) -> usize {
    let mut counted: std::collections::BTreeMap<[u8; 3], usize> = Default::default();
    for pixel in pixels.as_chunks::<3>().0 {
        *counted.entry(*pixel).or_default() += 1;
    }
    counted.values().filter(|count| **count * 2000 >= pixels.len() / 3).count()
}

/// Where a place in the frame is on an Android screen, for `adb shell input`: from the
/// player's `safe area [left, top, right, bottom] in W by H` line (its window), the
/// screen's size (`wm size`; the window is the screen less the cutout, which is on the left
/// of a phone turned on its side) and the frame's shape. The frame is fitted inside the
/// safe area at its shape, in the middle. `x` and `y` are fractions of the frame from its
/// top-left corner.
fn frame_on_screen(said: &str, shape: f64) -> impl Fn(f64, f64) -> (String, String) {
    let numbers: Vec<f64> = said
        .split(|letter: char| !letter.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().unwrap())
        .collect();
    let [left, top, right, bottom, window_w, window_h] = numbers[..] else { panic!("{said}") };
    let size = adb_says(&["shell", "wm", "size"]);
    let size = size.lines().last().unwrap().rsplit(' ').next().unwrap();
    let (a, b) = size.split_once('x').unwrap();
    let screen_w: f64 = a.trim().parse::<f64>().unwrap().max(b.trim().parse().unwrap());
    let (inner_w, inner_h) = (window_w - left - right, window_h - top - bottom);
    let (frame_w, frame_h) = (inner_w.min(inner_h * shape), inner_w.min(inner_h * shape) / shape);
    let x0 = (screen_w - window_w) + left + (inner_w - frame_w) / 2.0;
    let y0 = top + (inner_h - frame_h) / 2.0;
    move |x, y| ((x0 + x * frame_w).round().to_string(), (y0 + y * frame_h).round().to_string())
}
