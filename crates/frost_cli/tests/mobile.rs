//! Games on phones: `frost export ios` in the iPhone simulator and `frost export android` in an
//! Android emulator, each held to `frost run`.
//!
//! Each test exports a fixture with its recording, starts the app held at a step of it
//! (`--hold N`), reads the line the player prints there (`holding at step N checksum X`)
//! and requires the world checksum `frost run --headless --steps N` prints, then takes the
//! screen's picture, keeps it in the test's scratch folder and requires the game's
//! colours on it. A phone scales the frame to its screen, so the picture is not compared
//! pixel for pixel.
//!
//! `FROST_IOS_TESTS=1` runs the iOS tests. They need Xcode with the iPhone simulator SDK and
//! `rustup target add aarch64-apple-ios-sim`. They make a simulator of their own
//! (`FROST_IOS_DEVICE`, "iPhone 17" when unset, on `FROST_IOS_RUNTIME`, such as `iOS-26-5`,
//! or else on the newest runtime of each iOS from 26 on that makes that device, one after
//! the other, a missing 26 or 27 said and skipped), boot it with no window (`simctl boot`; the
//! Simulator app is never opened), and delete it at the end; `FROST_IOS_SIMULATOR=UDID`
//! uses a booted one instead and leaves it. What the player prints is read through
//! `simctl launch --console-pty`. No touch is injected on iOS: `simctl` has no way to touch
//! the screen, and every tool that does opens the Simulator's window or needs a test
//! runner signed into the app.
//!
//! `FROST_ANDROID_TESTS=1` runs the Android test. It needs the Android SDK and NDK (as
//! `frost export android` does), `rustup target add aarch64-linux-android`, and an arm64
//! emulator, `FROST_ANDROID_AVD=NAME`, which it starts with no window and stops at its end
//! (or a running device `ANDROID_SERIAL` names, left running). The player's lines are read
//! from the system's log; the touch part taps the screen with `adb shell input`. Without
//! the variables each test prints `SKIPPED` and passes. `FROST_ANDROID_APK_TESTS=1` runs
//! the one Android test that needs no emulator: what Google Play asks of an apk, read from
//! exported apks with the SDK's and the NDK's own tools (`mobile/store.rs`, which also
//! holds what Android's Back does).
//!
//! What the Android test holds beyond the held checksums: the run's checksum (every
//! world from the start, what a project's `replay` holds) of `fixtures/2d` and of Embers'
//! whole recording; the player's own picture of a step (`--picture-at`, read back from
//! the app's folder, which needs an emulator that lets `adb root`) against `frost run`'s,
//! by the bound the browsers are held to; that a game which ends leaves no process and
//! starts again; that a save written by one start is read by the next; that `fixtures/bleed`
//! turned over on a screen with a cutout (`mobile/turned.rs`) is told its insets at the other end and plays on; that a setting changed under a running game (the font's size) does not
//! take its activity; and Embers sent away and brought back thirteen times with a finger
//! after it, holding after the last five what it held before them, and no crash in the log.

mod browser;

use browser::*;

/// Whether a phone's tests were asked for by `variable`. Prints the line a skipped test ends on.
fn allowed(variable: &str, test: &str, needs: &str) -> bool {
    let allowed = std::env::var_os(variable).is_some_and(|value| value == "1");
    if !allowed {
        println!("SKIPPED {test}: it needs {needs}; set {variable}=1 to run it");
    }
    allowed
}

/// A step of a game as `frost run --headless --steps N` has it.
struct Held {
    step: u32,
    /// The world's checksum there.
    checksum: String,
    /// The run's: every world from the start to there.
    run: String,
    /// Every colour of its picture with the share of it that colour covers, the most
    /// common first.
    colours: Vec<([u8; 3], f64)>,
}

impl Held {
    /// The two lines a player held there prints.
    fn lines(&self) -> [String; 2] {
        [
            format!("frost_player: holding at step {} checksum {}", self.step, self.checksum),
            format!("frost_player: run checksum {}", self.run),
        ]
    }
}

/// What `frost run --headless --steps N` says of the step, its picture kept as
/// `native-N.png` in `folder`.
fn native(game: &Path, step: u32, folder: &Path) -> Held {
    let shot = folder.join(format!("native-{step}.png"));
    let mut run = frost();
    run.args(["run", "--headless", "--steps", &step.to_string(), "--shot"]).arg(&shot).arg(game);
    let run = run.output().unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let printed = String::from_utf8(run.stdout).unwrap();
    let said = |name: &str| printed.lines().find_map(|line| line.strip_prefix(name)).unwrap().to_owned();
    let (checksum, run) = (said("world checksum: "), said("run checksum: "));
    Held { step, checksum, run, colours: shares(&fs::read(&shot).unwrap()) }
}

/// Every colour of a picture with the share of it that colour covers, the most common
/// first.
fn shares(png: &[u8]) -> Vec<([u8; 3], f64)> {
    let (width, height, pixels) = rgb(png);
    let mut counted: std::collections::BTreeMap<[u8; 3], u64> = Default::default();
    for pixel in pixels.as_chunks::<3>().0 {
        *counted.entry(*pixel).or_default() += 1;
    }
    let all = f64::from(width) * f64::from(height);
    let mut shares: Vec<_> =
        counted.into_iter().map(|(colour, count)| (colour, count as f64 / all)).collect();
    shares.sort_by(|a, b| b.1.total_cmp(&a.1));
    shares
}

/// The colours that cover at least `share` of a picture.
fn colours(png: &[u8], share: f64) -> Vec<[u8; 3]> {
    shares(png).into_iter().filter(|(_, covers)| *covers >= share).map(|(colour, _)| colour).collect()
}

/// Exports `game` to `to` with its recording, and `more`, and returns the app's id the
/// export printed.
fn export(target: &str, game: &Path, to: &Path, more: &[&str]) -> String {
    let mut export = frost();
    export.args(["export", target, "--recording"]).arg(game).arg("--out").arg(to).args(more);
    // GameActivity's Java is fetched into the cache the first time, whichever cache
    // a test names.
    if target == "android" && !more.contains(&"--fetch") {
        export.arg("--fetch");
    }
    let export = export.output().unwrap();
    let said = String::from_utf8_lossy(&export.stdout).into_owned();
    assert!(export.status.success(), "{said}{}", String::from_utf8_lossy(&export.stderr));
    println!("{said}");
    said.lines().find_map(|line| line.strip_prefix("the app's id is ")).unwrap().to_owned()
}

/// How the picture of a held step is judged on a phone's screen ([`shows_the_game`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    /// A flat 2D game: every colour that covers 0.2% of the native picture covers 0.05% of
    /// the screen (a frame cut off by the screen's edge loses its ground).
    Flat,
    /// A lit 3D game, whose shading each GPU rounds its own way: the native picture's most
    /// common colour.
    Lit,
    /// Painted pictures in blocks, as [`Look::Flat`], each colour counted with those within
    /// [`NEAR`] levels of it: the device makes the blocks into its own kind (a phone has
    /// ASTC alone), and scaling the frame blends a painted colour into its neighbours.
    Painted,
}

/// How many levels of each channel apart a screen's colour may be from a native picture's
/// to count as it, for [`Look::Painted`]: blocks change a painted picture by a few levels
/// (`frost_assets::blocks`' guard holds them to 40 dB); a black screen, one colour or
/// another app's is tens of levels from every one.
const NEAR: u8 = 6;

/// Requires the picture a phone took of a held step to show the game, by `look`. And for
/// every game, at least three of the native picture's own colours, each on at least
/// 0.005% of the screen: a frame fitted inside the safe area leaves background
/// around it, so a small part of a nearly empty frame (Wheels' red: 0.049% natively,
/// 0.0225% of an iPhone's screen) covers about half its native share, while a black
/// screen, one colour or another app's has none of the native colours exactly.
fn shows_the_game(screen: &Path, native: &[([u8; 3], f64)], look: Look) {
    if let Some(why) = not_the_game(&fs::read(screen).unwrap(), native, look) {
        panic!("{}: {why}", screen.display());
    }
}

/// Why a picture does not show the game, as [`shows_the_game`] judges it, or `None`.
fn not_the_game(png: &[u8], native: &[([u8; 3], f64)], look: Look) -> Option<String> {
    let screen = shares(png);
    let exact: std::collections::HashMap<[u8; 3], f64> = screen.iter().copied().collect();
    // What of the screen a native colour covers: its own share, or for a painted game the
    // shares of every colour near it.
    let covers = |colour: &[u8; 3]| -> f64 {
        match look {
            Look::Painted => screen
                .iter()
                .filter(|(seen, _)| seen.iter().zip(colour).all(|(a, b)| a.abs_diff(*b) <= NEAR))
                .map(|(_, share)| share)
                .sum(),
            Look::Flat | Look::Lit => exact.get(colour).copied().unwrap_or(0.0),
        }
    };
    let seen = colours(png, 0.0005);
    let wanted = native.iter().take_while(|(_, covers)| *covers >= 0.002).take(if look == Look::Lit {
        1
    } else {
        usize::MAX
    });
    if let Some((colour, _)) = wanted.into_iter().find(|(colour, _)| covers(colour) < 0.0005) {
        return Some(format!("{colour:?} is not on it (it has {seen:?})"));
    }
    let own: Vec<_> =
        native.iter().map(|(colour, _)| *colour).filter(|colour| covers(colour) >= 0.00005).take(3).collect();
    (own.len() < 3).then(|| {
        format!(
            "only {} of the native picture's own colours are on 0.005% of it: {own:?} (it has {seen:?})",
            own.len()
        )
    })
}

/// For `fixtures/2d`, whose ground runs the frame's whole width in a colour of its own:
/// the ground on the screen is as long as a frame fitted inside the safe area the player
/// said (`frost_player: safe area [left, top, right, bottom] in W by H`), to 1%, so the
/// frame is fitted inside it and not to the whole screen. A phone draws the made touch
/// controls over the frame from the start, and the stick lies over the ground's left end,
/// so the frame's width is twice the way from the safe area's middle (where the frame is
/// centred) to the ground's end that is farther from it. Other fixtures are not measured.
fn fitted_in_the_safe_area(app: &Exported, said: &str, screen: &Path) {
    println!("{}: {said}", app.name);
    if app.name != "2d" {
        return;
    }
    let numbers: Vec<f64> = said
        .split(|letter: char| !letter.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().unwrap())
        .collect();
    let [left, top, right, bottom, width, height] = numbers[..] else { panic!("{said}") };
    // `fixtures/2d` is held on its side: a phone keeps its island, notch or camera hole at
    // the turned screen's short sides and nothing at the top (iOS said the upright
    // phone's insets, the island's at the top, on a turned screen). An iPhone keeps the same
    // at left and right; an Android phone keeps its cutout at the one end it is at.
    assert!(width > height, "a landscape game on a screen {width} by {height}");
    assert!(top == 0.0, "a phone on its side keeps its island at its sides, not at the top: {said}");
    assert!(
        app.app.extension().is_some_and(|apk| apk == "apk") || left == right,
        "an iPhone's sides: {said}"
    );
    let (inner_w, inner_h) = (width - left - right, height - top - bottom);
    let wide = inner_w.min(inner_h * 16.0 / 9.0);
    let (columns, rows, pixels) = rgb(&fs::read(screen).unwrap());
    let ground = |at: usize| pixels[at * 3..at * 3 + 3] == [43, 47, 56];
    let (columns, rows) = (columns as usize, rows as usize);
    // The ground's first and last pixel along each row and each column (the phone's picture
    // may be turned), of the lines it crosses more than half a frame of.
    let ends = |along: Vec<usize>| {
        if along.len() as f64 > wide / 2.0 {
            Some((*along.first()?, *along.last()?))
        } else {
            None
        }
    };
    let in_rows = (0..rows).filter_map(|y| ends((0..columns).filter(|x| ground(y * columns + x)).collect()));
    let in_columns =
        (0..columns).filter_map(|x| ends((0..rows).filter(|y| ground(y * columns + x)).collect()));
    // The safe area's middle along the frame's width, from either end of the line (a turned
    // picture may read it from the right).
    let middles = [left + inner_w / 2.0, right + inner_w / 2.0];
    let measured: Vec<f64> = in_rows
        .chain(in_columns)
        .flat_map(|(first, last)| {
            middles.map(|middle| 2.0 * (middle - first as f64).max(last as f64 + 1.0 - middle))
        })
        .collect();
    assert!(
        measured.iter().any(|frame| (frame / wide - 1.0).abs() < 0.01),
        "the ground's ends make a frame of {measured:?} pixels, a frame in the safe area {wide}"
    );
}

/// One line the player printed that holds `wanted`, within `seconds`, from `lines`.
fn line_with(lines: &Receiver<String>, wanted: &str, seconds: u64) -> String {
    let until = Instant::now() + Duration::from_secs(seconds);
    let mut seen = Vec::new();
    loop {
        let left = until.saturating_duration_since(Instant::now());
        match lines.recv_timeout(left) {
            Ok(line) if line.contains(wanted) => return line,
            Ok(line) => {
                // The last sixty are enough to say why.
                if seen.len() == 60 {
                    seen.remove(0);
                }
                seen.push(line)
            }
            Err(_) => {
                let why =
                    WHY.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).as_ref().map(|why| why());
                let said = format!(
                    "the player printed no line with `{wanted}` in {seconds} s; it printed:\n{}\n{}",
                    seen.join("\n"),
                    why.unwrap_or_default()
                );
                // Printed as well as panicked with, so a harness that keeps a test's output
                // and not its panic's text still has it.
                eprintln!("{said}");
                panic!("{said}")
            }
        }
    }
}

/// What a wait that ran out adds to its failure: the device's state then, asked for by
/// the phone's test that is running (`android_start` names the app), or nothing.
static WHY: std::sync::Mutex<Option<Box<dyn Fn() -> String + Send>>> = std::sync::Mutex::new(None);

/// A simulator the tests run in: made here and deleted when dropped, or the booted one
/// `FROST_IOS_SIMULATOR` names.
struct Simulator {
    udid: String,
    ours: bool,
}

/// Where an iOS test plays: the booted simulator `FROST_IOS_SIMULATOR` names, or one to be
/// made of `device` on a runtime, for the reason given.
enum Place {
    Booted(String),
    Made { device: String, runtime: Runtime, why: String },
}

impl Place {
    /// A short name for the files a run keeps: `booted`, `ios-26-5`.
    fn tag(&self) -> String {
        match self {
            Place::Booted(_) => "booted".to_owned(),
            Place::Made { runtime, .. } => runtime.name.to_lowercase().replace([' ', '.'], "-"),
        }
    }
}

/// Where the iOS tests play: the booted simulator, else a simulator of `FROST_IOS_DEVICE`
/// ("iPhone 17") on each runtime [`runtimes_for`] picks, made in its turn.
fn places() -> Vec<Place> {
    if let Some(udid) = std::env::var_os("FROST_IOS_SIMULATOR") {
        return vec![Place::Booted(udid.to_string_lossy().into_owned())];
    }
    let device = std::env::var("FROST_IOS_DEVICE").unwrap_or_else(|_| "iPhone 17".to_owned());
    let picked = runtimes_for(&device);
    picked.into_iter().map(|(runtime, why)| Place::Made { device: device.clone(), runtime, why }).collect()
}

impl Simulator {
    /// The simulator of the newest runtime the tests pick (the tests of C# and of haptics
    /// play on one).
    fn start() -> Self {
        Self::at(places().pop().expect("a place to play"))
    }

    fn at(place: Place) -> Self {
        let (device, runtime, why) = match place {
            Place::Booted(udid) => {
                println!("the iPhone simulator: {udid}, on {} (FROST_IOS_SIMULATOR)", runtime_of(&udid));
                return Self { udid, ours: false };
            }
            Place::Made { device, runtime, why } => (device, runtime, why),
        };
        println!("the iPhone simulator: {device} on {}, {why}", runtime.name);
        let name = format!("frost-test-{}", std::process::id());
        let made =
            Command::new("xcrun").args(["simctl", "create", &name, &device, &runtime.id]).output().unwrap();
        assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
        let simulator = Self { udid: String::from_utf8(made.stdout).unwrap().trim().to_owned(), ours: true };
        // `bootstatus -b` boots it and waits until it has; neither opens a window.
        simulator.simctl(&["bootstatus", &simulator.udid, "-b"]);
        simulator
    }

    fn simctl(&self, args: &[&str]) -> String {
        let output = Command::new("xcrun").arg("simctl").args(args).output().unwrap();
        assert!(output.status.success(), "simctl {args:?}: {}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    /// Installs the app, starts it with `args` and hands back its printed lines and the
    /// `simctl launch` that reads them, which ends when the app does.
    fn launch(&self, app: &Path, id: &str, args: &[&str]) -> (Receiver<String>, Child) {
        self.simctl(&["install", &self.udid, &app.to_string_lossy()]);
        // A wait that runs out says what the system logged as an error for the app: an iOS
        // that refuses it says why there and nowhere else.
        let (udid, name) = (self.udid.clone(), app.file_stem().unwrap().to_string_lossy().into_owned());
        *WHY.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) =
            Some(Box::new(move || errors_of(&udid, &name)));
        let mut launch = Command::new("xcrun");
        launch.args(["simctl", "launch", "--console-pty", "--terminate-running-process", &self.udid, id]);
        let mut child = launch.args(args).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        (lines_of(child.stdout.take().unwrap()), child)
    }

    fn stop(&self, id: &str, mut launch: Child) {
        let _ = Command::new("xcrun").args(["simctl", "terminate", &self.udid, id]).output();
        let _ = launch.kill();
        let _ = launch.wait();
        let _ = Command::new("xcrun").args(["simctl", "uninstall", &self.udid, id]).output();
    }
}

/// The errors the simulator `udid` logged in the last two minutes for the process `name`,
/// as `log show --style compact` prints them, or that it logged none.
fn errors_of(udid: &str, name: &str) -> String {
    let filter = format!("process == \"{name}\" AND messageType == error");
    let args = [
        "simctl",
        "spawn",
        udid,
        "log",
        "show",
        "--last",
        "2m",
        "--style",
        "compact",
        "--predicate",
        &filter,
    ];
    // A simulator booted moments ago writes its log a little after the app has quit.
    for _ in 0..5 {
        let said = Command::new("xcrun").args(args).output().map(|output| output.stdout).unwrap_or_default();
        let said = String::from_utf8_lossy(&said);
        let errors: Vec<&str> =
            said.lines().filter(|line| line.split_whitespace().nth(2) == Some("E")).collect();
        if !errors.is_empty() {
            return format!("the simulator logged for {name}:\n{}", errors.join("\n"));
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    format!("the simulator logged no error for {name} in the last two minutes")
}

/// A simulator runtime of this Mac, as `simctl list runtimes` has it.
#[derive(Clone)]
struct Runtime {
    /// `com.apple.CoreSimulator.SimRuntime.iOS-27-0`.
    id: String,
    /// `iOS 27.0`.
    name: String,
    version: Vec<u32>,
}

/// The iOS runtimes installed and available, each with the device types it makes.
fn runtimes() -> Vec<(Runtime, Vec<String>)> {
    let said = Command::new("xcrun").args(["simctl", "list", "runtimes", "-j"]).output().unwrap();
    let said: serde_json::Value =
        serde_json::from_slice(&said.stdout).expect("simctl lists its runtimes as JSON");
    let runtimes = said["runtimes"].as_array().cloned().unwrap_or_default();
    let ios =
        runtimes.into_iter().filter(|runtime| runtime["platform"] == "iOS" && runtime["isAvailable"] == true);
    ios.map(|runtime| {
        let text = |key: &str| runtime[key].as_str().unwrap_or_default().to_owned();
        let version = text("version").split('.').filter_map(|part| part.parse().ok()).collect();
        let types = runtime["supportedDeviceTypes"].as_array().cloned().unwrap_or_default();
        let types = types.iter().filter_map(|kind| kind["name"].as_str().map(str::to_owned)).collect();
        (Runtime { id: text("identifier"), name: text("name"), version }, types)
    })
    .collect()
}

/// The iOS versions the tests play on when no runtime is named: each refuses what another
/// lets by, so a change that breaks one alone is seen. One that is not
/// installed is said and skipped; a newer one installed is played too.
const IOS_PLAYED: [u32; 2] = [26, 27];

/// The runtimes the tests' simulators are made with, and why, oldest first: the one
/// `FROST_IOS_RUNTIME` names (its identifier, `iOS-26-5` or `26.5`), else the newest of
/// each iOS from 26 on that makes `device`.
fn runtimes_for(device: &str) -> Vec<(Runtime, String)> {
    let all = runtimes();
    let listed = all.iter().map(|(runtime, _)| runtime.name.as_str()).collect::<Vec<_>>().join(", ");
    let makes = |types: &[String]| types.iter().any(|kind| kind == device);
    if let Ok(asked) = std::env::var("FROST_IOS_RUNTIME") {
        let dotted = format!("iOS {}", asked.trim_start_matches("iOS-").replace('-', "."));
        let found = all.iter().find(|(runtime, _)| {
            runtime.id == asked || runtime.id.ends_with(&format!(".{asked}")) || runtime.name == dotted
        });
        let Some((runtime, types)) = found else {
            panic!("FROST_IOS_RUNTIME={asked} is not a runtime here; there are: {listed}")
        };
        assert!(makes(types), "{} makes no {device} (FROST_IOS_DEVICE)", runtime.name);
        return vec![(runtime.clone(), "as FROST_IOS_RUNTIME asks".to_owned())];
    }
    let major = |runtime: &Runtime| runtime.version.first().copied().unwrap_or(0);
    let newest_major = all.iter().filter(|(_, types)| makes(types)).map(|(runtime, _)| major(runtime)).max();
    let last = newest_major.unwrap_or(0).max(IOS_PLAYED[1]);
    let mut picked = Vec::new();
    for ios in IOS_PLAYED[0]..=last {
        let newest = all
            .iter()
            .filter(|(runtime, types)| major(runtime) == ios && makes(types))
            .max_by(|(one, _), (other, _)| one.version.cmp(&other.version));
        match newest {
            Some((runtime, _)) => picked.push((
                runtime.clone(),
                format!("the newest iOS {ios} here that makes it (FROST_IOS_RUNTIME names one)"),
            )),
            None if IOS_PLAYED.contains(&ios) => {
                println!("SKIPPED iOS {ios}: no runtime here makes an {device}; there are: {listed}")
            }
            None => {}
        }
    }
    assert!(
        !picked.is_empty(),
        "no iOS runtime from {} on here makes an {device}; there are: {listed}",
        IOS_PLAYED[0]
    );
    picked
}

/// The runtime of the simulator `udid`, by its name (`iOS 26.5`).
fn runtime_of(udid: &str) -> String {
    let said = Command::new("xcrun").args(["simctl", "list", "devices", "-j"]).output().unwrap();
    let said: serde_json::Value =
        serde_json::from_slice(&said.stdout).expect("simctl lists its devices as JSON");
    let found = said["devices"].as_object().into_iter().flatten().find(|(_, devices)| {
        devices.as_array().is_some_and(|devices| devices.iter().any(|device| device["udid"] == udid))
    });
    let id = found.map(|(id, _)| id.clone()).unwrap_or_else(|| "an unknown runtime".to_owned());
    runtimes().into_iter().find(|(runtime, _)| runtime.id == id).map_or(id, |(runtime, _)| runtime.name)
}

impl Drop for Simulator {
    fn drop(&mut self) {
        if self.ours {
            let _ = Command::new("xcrun").args(["simctl", "shutdown", &self.udid]).output();
            let _ = Command::new("xcrun").args(["simctl", "delete", &self.udid]).output();
        }
    }
}

/// The lines read from `from`, as they come.
fn lines_of(from: impl Read + Send + 'static) -> Receiver<String> {
    let (send, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(from).lines().map_while(Result::ok) {
            if send.send(line).is_err() {
                break;
            }
        }
    });
    lines
}

/// Plays an app in the simulator held at its step and requires `frost run`'s checksum and
/// the game on the screen.
fn held_in_the_simulator(simulator: &Simulator, app: &Exported, look: Look) {
    let native = app.held.as_ref().unwrap();
    let (step, checksum) = (native.step, &native.checksum);
    let (lines, launch) = simulator.launch(&app.app, &app.id, &["--hold", &step.to_string()]);
    let safe = line_with(&lines, "frost_player: safe area", 120);
    let held = [line_with(&lines, "holding at step", 120), line_with(&lines, "run checksum", 30)];
    let screen = app.folder.join("screen.png");
    // The line is printed in the frame that drew the picture; the screen shows it next.
    std::thread::sleep(Duration::from_secs(1));
    simulator.simctl(&["io", &simulator.udid, "screenshot", &screen.to_string_lossy()]);
    simulator.stop(&app.id, launch);
    assert_eq!(held, native.lines());
    shows_the_game(&screen, &native.colours, look);
    fitted_in_the_safe_area(app, &safe, &screen);
    println!(
        "{} at step {step}: checksum {checksum} in the simulator; its screen is {}",
        app.name,
        screen.display()
    );
}

/// [`held_in_the_simulator`] for a game that draws too little for its picture to be judged
/// on a phone's screen (`fixtures/csharp/calls`: a few pixels of shots, which the phone's
/// scaling blends away): its world's checksum at the held step and its run's, every world
/// from the start, as `frost run` says them, and no picture.
#[cfg(feature = "dotnet")]
fn held_checksums_in_the_simulator(simulator: &Simulator, app: &Exported) {
    let native = app.held.as_ref().unwrap();
    let (lines, launch) = simulator.launch(&app.app, &app.id, &["--hold", &native.step.to_string()]);
    let held = [line_with(&lines, "holding at step", 120), line_with(&lines, "run checksum", 30)];
    simulator.stop(&app.id, launch);
    assert_eq!(held, native.lines());
    println!(
        "{} at step {}: checksum {}, run {} in the simulator",
        app.name, native.step, native.checksum, native.run
    );
}

#[test]
fn a_2d_game_and_a_3d_game_with_physics_play_to_frost_run_s_checksum_in_the_iphone_simulator() {
    let test = "a_2d_game_and_a_3d_game_with_physics_play_to_frost_run_s_checksum_in_the_iphone_simulator";
    if !allowed("FROST_IOS_TESTS", test, "Xcode's iPhone simulator") {
        return;
    }
    let (flat, lit) = (exported("ios", "2d", Some(150)), exported("ios", "wheels", Some(600)));
    let pong = exported("ios", "pong", Some(PONG_HELD));
    // Pictures in blocks, made into the device's own as the game loads.
    let blocks = exported("ios", "blocks", Some(90));
    let embers = exported("ios", "embers", None);
    let caught = caught::exported("ios");
    // Played on each iOS the tests pick, one simulator at a time.
    for place in places() {
        let tag = place.tag();
        let simulator = Simulator::at(place);
        play_on_ios(&simulator, &tag, [&flat, &lit, &blocks, &pong, &embers, &caught]);
    }
}

/// The iOS test on one simulator; its pictures are named with `tag`, so each iOS keeps its
/// own.
fn play_on_ios(simulator: &Simulator, tag: &str, [flat, lit, blocks, pong, embers, caught]: [&Exported; 6]) {
    let (lines, launch) = simulator.launch(&caught.app, &caught.id, &[]);
    line_with(&lines, caught::CAUGHT, 60);
    simulator.stop(&caught.id, launch);
    held_in_the_simulator(simulator, flat, Look::Flat);
    held_in_the_simulator(simulator, lit, Look::Lit);
    held_in_the_simulator(simulator, blocks, Look::Painted);
    // Away is another app in front (the Settings app); back is the game's own launch,
    // which brings the running app forward.
    let udid = simulator.udid.clone();
    let away = || drop(simulator.simctl(&["launch", &udid, "com.apple.Preferences"]));
    let back = || drop(simulator.simctl(&["launch", &udid, &pong.id]));
    let shot = |to: &Path| drop(simulator.simctl(&["io", &udid, "screenshot", &to.to_string_lossy()]));
    let (lines, launch) = simulator.launch(&pong.app, &pong.id, &[]);
    away_and_back(&lines, &away, &back);
    simulator.stop(&pong.id, launch);
    let (lines, launch) = simulator.launch(&pong.app, &pong.id, &["--hold", &PONG_HELD.to_string()]);
    let screen = pong.folder.join(format!("back-{tag}.png"));
    held_after_away(&lines, pong, &screen, &away, &back, &shot);
    simulator.stop(&pong.id, launch);
    // Embers' touch controls are drawn by the path Android's touches are proven on; no
    // touch can be given here, so its pictures are kept for a person to look at: the
    // title, with nothing over it, and play, held at a step of its recording.
    for (name, args) in [("title.png", &[][..]), ("play.png", &["--hold", "900"][..])] {
        let (lines, launch) = simulator.launch(&embers.app, &embers.id, args);
        line_with(&lines, "frost_player: safe area", 60);
        std::thread::sleep(Duration::from_secs(3));
        let drawn = embers.folder.join(format!("{tag}-{name}"));
        simulator.simctl(&["io", &udid, "screenshot", &drawn.to_string_lossy()]);
        simulator.stop(&embers.id, launch);
        println!("embers on iOS: {}", drawn.display());
    }
}

/// The oldest iOS a Mach-O file says it runs on: its build version's `minos`, as `vtool`
/// reads it.
fn minos(file: &Path) -> String {
    let said = Command::new("xcrun").args(["vtool", "-show-build"]).arg(file).output().unwrap();
    let said = String::from_utf8_lossy(&said.stdout).into_owned();
    let line = said.lines().find_map(|line| line.trim().strip_prefix("minos "));
    line.unwrap_or_else(|| panic!("{} says no minos:\n{said}", file.display())).trim().to_owned()
}

/// A game with Box2D physics and one with Ogg sound, each exported for an iPhone: their
/// C, compiled by the `cc` crate, was compiled for the SDK's own iOS while the player was
/// linked for an older one, and the link failed on `___chkstk_darwin`. Now both
/// link, and the player says it runs on the iOS the app's `Info.plist` names. No iPhone
/// is needed: the app is built and read, not played.
#[test]
fn games_with_physics_or_ogg_sound_export_for_an_iphone() {
    let test = "games_with_physics_or_ogg_sound_export_for_an_iphone";
    if !allowed("FROST_IOS_TESTS", test, "Xcode's iPhone SDK and Rust's aarch64-apple-ios") {
        return;
    }
    for name in ["physics", "music"] {
        let app = exported_with("ios", name, None, &["--device"]);
        let player = app.app.join(app.app.file_stem().unwrap());
        assert_eq!(minos(&player), frost_script::IOS_VERSION, "{name}: the player's oldest iOS");
        let plist = fs::read_to_string(app.app.join("Info.plist")).unwrap();
        let named = format!("<key>MinimumOSVersion</key>\n\t<string>{}</string>", frost_script::IOS_VERSION);
        assert!(plist.contains(&named), "{name}: the Info.plist names another iOS:\n{plist}");
        println!("{name}: exported for an iPhone, linked for iOS {}", frost_script::IOS_VERSION);
    }
}

/// The safe area a live game is in once it plays and the system has said all of it: the
/// player says it at its first frame and again when it changes, and Android gives a window
/// its insets (the bar it keeps at the bottom) a moment after the window, so the first line
/// may be of the whole window. The last line said within two seconds of the first and before
/// the game plays, and the other lines printed until then. The first frames are the splash's,
/// and a finger given under it is not the game's: its end is waited for, sixty seconds at
/// most. For a game with a splash, which says it plays when that is over.
fn settled_safe_area(lines: &Receiver<String>) -> (String, Vec<String>) {
    let mut said = line_with(lines, "frost_player: safe area", 60);
    let mut others = Vec::new();
    let first = Instant::now();
    let mut plays = false;
    loop {
        let until = first + Duration::from_secs(if plays { 2 } else { 60 });
        match lines.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(line) if line.contains("frost_player: safe area") => said = line,
            Ok(line) => {
                plays |= line.contains("frost_player: playing");
                others.push(line);
            }
            Err(_) if plays => return (said, others),
            Err(_) => panic!("the game did not play in 60 s of its first frame; it printed: {others:?}"),
        }
    }
}

/// The step a line `frost_player: away at step N` or `back at step N` names.
fn step_of(line: &str) -> u64 {
    line.rsplit(' ').next().unwrap().parse().unwrap()
}

/// A game playing live (Pong, not held) sent away and brought back by `away` and `back`,
/// twice: it stops at the step it went away at, the five seconds are not played when it is
/// back (its clock starts again), and it goes on (about 120 steps in the two seconds
/// after). What its screen shows after it came back is [`held_after_away`]'s, on a held
/// game: a live match is no recorded moment to compare a picture with.
fn away_and_back(lines: &Receiver<String>, away: &dyn Fn(), back: &dyn Fn()) -> u64 {
    line_with(lines, "frost_player: playing", 60);
    std::thread::sleep(Duration::from_secs(2));
    away();
    let first = step_of(&line_with(lines, "frost_player: away at step", 30));
    std::thread::sleep(Duration::from_secs(5));
    back();
    let again = step_of(&line_with(lines, "frost_player: back at step", 30));
    let back_at = Instant::now();
    assert_eq!(again, first, "nothing is stepped while away");
    std::thread::sleep(Duration::from_secs(2));
    away();
    let second = step_of(&line_with(lines, "frost_player: away at step", 30));
    // The game was back for as long as this took to see (the way away is slow on a busy
    // machine), at 60 steps a second: at most a second more than that,
    // where the five seconds away played after all would add 300, and at least half.
    let back_for = back_at.elapsed().as_secs_f64();
    let stepped = (second - again) as f64;
    assert!(
        stepped <= 60.0 * (back_for + 1.0) && stepped >= 30.0 * back_for,
        "{again} to {second} in {back_for:.1} s back: the clock jumped or stood"
    );
    back();
    line_with(lines, "frost_player: back at step", 30);
    println!(
        "away at step {first}, back at {again}, away again at {second}, {back_for:.1} s after it was back"
    );
    second
}

/// The step Pong is held at on a phone.
const PONG_HELD: u32 = 600;

/// Pong held on its recording at [`PONG_HELD`] (`lines` from a launch with `--hold`),
/// sent away and brought back while held: it comes to `frost run`'s checksums
/// there, goes away and comes back at that step, and its screen then shows the picture
/// `frost run` draws at that step by the 2D rule (the game's colours, as `2d at step
/// 150` is held: a phone scales the frame, so a screen is not compared pixel for pixel),
/// wash and glow included, the same moment on both. A game drawn after coming back is
/// the game. Held, a game steps once a frame and not by the clock (the simulator draws
/// faster than 60 a second), so the clock is [`away_and_back`]'s, on a live game.
fn held_after_away(
    lines: &Receiver<String>,
    pong: &Exported,
    screen: &Path,
    away: &dyn Fn(),
    back: &dyn Fn(),
    shot: &dyn Fn(&Path),
) {
    let native = pong.held.as_ref().unwrap();
    let held = [line_with(lines, "holding at step", 120), line_with(lines, "run checksum", 30)];
    assert_eq!(held, native.lines(), "Pong held at step {PONG_HELD}");
    std::thread::sleep(Duration::from_secs(1));
    away();
    let gone = step_of(&line_with(lines, "frost_player: away at step", 30));
    std::thread::sleep(Duration::from_secs(2));
    back();
    let again = step_of(&line_with(lines, "frost_player: back at step", 30));
    assert_eq!((gone, again), (PONG_HELD.into(), PONG_HELD.into()), "Pong held across away and back");
    // Back: the screen shows the held picture again a moment after.
    std::thread::sleep(Duration::from_secs(2));
    shot(screen);
    shows_the_game(screen, &native.colours, Look::Flat);
    println!("pong held at step {PONG_HELD}, away and back at {again}: {}", screen.display());
}

/// A fixture exported for a phone, with what `frost run` says of its held step.
struct Exported {
    name: &'static str,
    folder: PathBuf,
    /// The `.app` or the `.apk`.
    app: PathBuf,
    /// The app's id.
    id: String,
    /// The step it is held at, as `frost run` has it.
    held: Option<Held>,
}

/// Exports `name` for `target` (`ios` or `android`), with its recording, before a
/// simulator or an emulator is started: the player's build takes minutes, and a device is
/// up only while it is tested on.
fn exported(target: &str, name: &'static str, step: Option<u32>) -> Exported {
    exported_with(target, name, step, &[])
}

/// [`exported`], with `more` given to the export.
fn exported_with(target: &str, name: &'static str, step: Option<u32>, more: &[&str]) -> Exported {
    exported_project(target, name, "game.toml", step, more)
}

/// [`exported_with`] for another project file of the fixture (`fusion.toml`).
fn exported_project(
    target: &str,
    name: &'static str,
    project: &str,
    step: Option<u32>,
    more: &[&str],
) -> Exported {
    let stem = project.trim_end_matches(".toml");
    let folder = scratch(&format!("{target}_{}_{stem}", name.replace('/', "_")));
    let game = fixture(name).join(project);
    let held = step.map(|step| native(&game, step, &folder));
    let id = export(target, &game, &folder.join("out"), more);
    let end = if target == "ios" { "app" } else { "apk" };
    let app = fs::read_dir(folder.join("out")).unwrap().flatten().map(|entry| entry.path());
    let app = app.into_iter().find(|path| path.extension().is_some_and(|found| found == end)).unwrap();
    Exported { name, folder, app, id, held }
}

/// A picture of one million pixels: `parts` colours with how many pixels each, the rest
/// `background`.
fn made_picture(background: [u8; 3], parts: &[([u8; 3], usize)]) -> Vec<u8> {
    let mut pixels: Vec<u8> = parts.iter().flat_map(|(colour, count)| colour.repeat(*count)).collect();
    pixels.extend(background.repeat(1_000_000 - pixels.len() / 3));
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 1000, 1000);
    encoder.set_color(png::ColorType::Rgb);
    encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
    png
}

#[test]
fn the_screen_shows_the_game_by_three_of_its_own_colours() {
    // Wheels at step 600: its five colours natively, and on an iPhone's screen
    // the shares they had there, each part about half its native share.
    let (back, ground, red, orange, blue) =
        ([21, 23, 28], [58, 65, 82], [255, 0, 77], [255, 163, 0], [41, 173, 255]);
    let native = [(back, 0.9795), (ground, 0.0194), (red, 0.00049), (blue, 0.00036), (orange, 0.00017)];
    let phone = made_picture(back, &[(ground, 9_300), (red, 225), (orange, 110), (blue, 102)]);
    assert_eq!(not_the_game(&phone, &native, Look::Lit), None);
    // Two of its colours, a screen of one colour, another app's: not the game.
    let two = made_picture(back, &[(ground, 9_300), (red, 40)]);
    let why = not_the_game(&two, &native, Look::Lit).unwrap();
    assert!(why.starts_with("only 2 of the native picture's own colours are on 0.005% of it"), "{why}");
    assert!(not_the_game(&made_picture(back, &[]), &native, Look::Lit).is_some());
    let elsewhere = made_picture([255, 255, 255], &[([0, 0, 0], 20_000), ([0, 120, 255], 5_000)]);
    assert!(not_the_game(&elsewhere, &native, Look::Lit).unwrap().contains("[21, 23, 28] is not on it"));
    // A flat 2D game keeps its rule: each colour on 0.2% natively is on 0.05% of the screen.
    let thin = made_picture(back, &[(ground, 400), (red, 225), (orange, 110), (blue, 102)]);
    assert!(not_the_game(&thin, &native, Look::Flat).unwrap().contains("[58, 65, 82] is not on it"));
    assert_eq!(not_the_game(&phone, &native, Look::Flat), None);
    // A painted picture in blocks: on the screen each colour is a level or two off, split
    // among its neighbours, which the painted rule counts and the flat one does not.
    let (sky, hill, stone) = ([44, 74, 142], [90, 130, 60], [120, 110, 100]);
    let painted = [(sky, 0.6), (hill, 0.2), (stone, 0.01)];
    let screen = made_picture(
        back,
        &[
            ([44, 73, 142], 200_000),
            ([45, 74, 143], 100_000),
            ([91, 130, 61], 90_000),
            ([120, 111, 99], 4_000),
        ],
    );
    assert_eq!(not_the_game(&screen, &painted, Look::Painted), None);
    assert!(not_the_game(&screen, &painted, Look::Flat).unwrap().contains("[44, 74, 142] is not on it"));
    assert!(
        not_the_game(&made_picture(back, &[]), &painted, Look::Painted).is_some(),
        "the background alone"
    );
    let far = made_picture(back, &[([54, 84, 152], 300_000), ([100, 140, 70], 90_000)]);
    assert!(not_the_game(&far, &painted, Look::Painted).is_some(), "ten levels off is another picture");
}

#[path = "mobile/android.rs"]
mod android;

#[path = "mobile/caught.rs"]
mod caught;

#[path = "mobile/haptics.rs"]
mod haptics;

#[cfg(feature = "dotnet")]
#[path = "mobile/csharp.rs"]
mod csharp;

/// Without the `dotnet` feature the C# phone tests are not built: said, so that a phone
/// stage run without it does not pass them unseen.
#[cfg(not(feature = "dotnet"))]
#[test]
fn a_game_in_csharp_plays_on_phones() {
    println!("SKIPPED a_game_in_csharp_plays_on_phones: it needs `--features dotnet`, which builds tests/mobile/csharp.rs");
}
