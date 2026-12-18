//! `frost export ios|android ... --play`: the app just written is installed on a phone that
//! is there and started, so that one command takes a game to a screen.
//!
//! Android: the device `frost devices` would choose (a phone before an emulator; `--device`
//! or `ANDROID_SERIAL` says which of several), or, when none is there, the first emulator
//! the SDK has (`emulator -list-avds`), started with no window; its process id and the
//! command that stops it are printed, and none is started while another is starting. At a
//! terminal the game's own lines are shown after it starts, until it ends or Ctrl-C. iOS: the
//! booted simulator, or, when none is booted, the newest iPhone among the simulators Xcode
//! has, booted with no window (the Simulator app is not opened: `open -a Simulator` shows
//! it). Nothing is made or downloaded: no emulator is created, and a phone that is not
//! there is said.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use frost_platform::slashed;

use crate::run::RunError;

/// What a step of `--play` could not do, as `E0529` says a failed program of a phone's SDK.
fn failed(tool: &str, said: String) -> RunError {
    RunError::Packing { tool: tool.into(), said }
}

/// Runs a program of a phone's SDK and returns what it printed; its failing is the error.
fn says(command: &mut Command, tool: &str) -> Result<String, RunError> {
    let output = command.output().map_err(|error| failed(tool, error.to_string()))?;
    let printed = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        return Ok(printed);
    }
    Err(failed(tool, String::from_utf8_lossy(&output.stderr).into_owned() + &printed))
}

/// The devices `adb devices` lists as ready, by serial.
pub(super) fn android_devices(listed: &str) -> Vec<&str> {
    fn ready(line: &str) -> Option<&str> {
        let mut parts = line.split_whitespace();
        let serial = parts.next()?;
        (parts.next() == Some("device")).then_some(serial)
    }
    listed.lines().skip(1).filter_map(ready).collect()
}

/// The emulators `adb devices` lists that are not ready yet (`offline`, or `device`
/// before the system has started), by serial: one is waited for, and no second is started.
pub(super) fn android_starting(listed: &str) -> Vec<&str> {
    fn starting(line: &str) -> Option<&str> {
        let mut parts = line.split_whitespace();
        let serial = parts.next()?;
        (serial.starts_with("emulator-") && parts.next() == Some("offline")).then_some(serial)
    }
    listed.lines().skip(1).filter_map(starting).collect()
}

/// How long an emulator is given to start before `--play` gives up on it.
const EMULATOR_START: Duration = Duration::from_secs(600);

/// Waits until an emulator `adb` lists has started its system, and returns its serial.
fn android_started(adb: &Path, apk: &Path) -> Result<String, RunError> {
    let began = Instant::now();
    loop {
        let listed = says(Command::new(adb).arg("devices"), "adb devices")?;
        let emulator = android_devices(&listed).into_iter().find(|serial| serial.starts_with("emulator-"));
        if let Some(serial) = emulator {
            let booted =
                Command::new(adb).args(["-s", serial, "shell", "getprop", "sys.boot_completed"]).output();
            if booted.is_ok_and(|output| String::from_utf8_lossy(&output.stdout).trim() == "1") {
                return Ok(serial.to_owned());
            }
        }
        if began.elapsed() > EMULATOR_START {
            return Err(failed(
                "--play",
                format!("the emulator had not started after {} seconds (`adb devices` says: {}). The app is written: {}", EMULATOR_START.as_secs(), listed.trim().replace('\n', "; "), slashed(apk)),
            ));
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// Starts the first emulator the SDK has, with no window, and returns its serial once its
/// system has started. One that is starting already is waited for in its place.
fn android_emulator(adb: &Path, emulator: &Path, apk: &Path, listed: &str) -> Result<String, RunError> {
    if let Some(serial) = android_starting(listed).first() {
        println!("no Android device is ready, and {serial} is starting: waiting for it (no second emulator is started)");
        return android_started(adb, apk);
    }
    let none = |why: String| {
        RunError::Device(format!(
            "no Android device is there to play on, and {why}.\n{}\nOr make an emulator in Android Studio's Device Manager. The app is written: {}",
            crate::devices::GUIDE,
            slashed(apk)
        ))
    };
    if !emulator.is_file() {
        return Err(none(format!("the SDK has no emulator ({} is not there)", slashed(emulator))));
    }
    let avds = says(Command::new(emulator).arg("-list-avds"), "emulator -list-avds")?;
    // A line that is not a name (the emulator prints `INFO | ...` there) is no emulator.
    let Some(avd) = avds.lines().map(str::trim).find(|line| !line.is_empty() && !line.contains(' ')) else {
        return Err(none("the SDK has no emulator made (`emulator -list-avds` lists none)".into()));
    };
    let mut command = Command::new(emulator);
    command.args(["-avd", avd, "-no-window", "-no-audio", "-no-boot-anim", "-gpu", "host"]);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // A group of its own: the emulator outlives this `frost`, and a Ctrl-C here does not end it.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let child = command.spawn().map_err(|error| failed("emulator", error.to_string()))?;
    println!(
        "no Android device is there: started the emulator {avd} with no window, process {}. It keeps running after this; `adb emu kill` (or `kill {}`) stops it",
        child.id(),
        child.id()
    );
    android_started(adb, apk)
}

/// How `frost export android --play` plays: on which device, and what it may do there.
#[derive(Clone, Debug, Default)]
pub(crate) struct Playing {
    /// `--device NAME|SERIAL` (or `ANDROID_SERIAL`): the device to play on.
    pub(crate) device: Option<String>,
    /// `--reinstall`: a copy of the game signed with another key is uninstalled, with its
    /// saves, for this one.
    pub(crate) reinstall: bool,
    /// `--sign IDENTITY`: the development identity an iPhone app is signed with, by part of
    /// its name or its hash, where the keychain has more than one.
    pub(crate) sign: Option<String>,
    /// `--profile FILE`: the provisioning profile, where more than one fits the app.
    pub(crate) profile: Option<PathBuf>,
    /// The words after `--`, given to the player on an iPhone (`-- --hold 600`).
    pub(crate) args: Vec<String>,
}

/// What an install that failed means, by the code `adb install` says (`Failure
/// [INSTALL_FAILED_...]`), with the fix; `None` for a code with no better words than adb's.
pub(crate) fn install_failed(said: &str, device: &str, package: &str) -> Option<String> {
    let code = said
        .split(|letter: char| !(letter.is_ascii_uppercase() || letter == '_'))
        .find(|word| word.starts_with("INSTALL_"))?;
    Some(match code {
        "INSTALL_FAILED_UPDATE_INCOMPATIBLE" | "INSTALL_FAILED_VERSION_DOWNGRADE" => format!(
            "{device} has a copy of {package} signed with another key (a store's, or another computer's export), and Android keeps it. `--reinstall` uninstalls it first, and the saves it holds with it."
        ),
        "INSTALL_FAILED_OLDER_SDK" => format!(
            "{device} runs an Android older than the game's, which needs Android 8.0 (API {}) or later: play on a newer phone or an emulator (`frost devices`, then `--device NAME`).",
            super::ANDROID_API
        ),
        "INSTALL_FAILED_NO_MATCHING_ABIS" | "INSTALL_FAILED_CPU_ABI_INCOMPATIBLE" => format!(
            "{device} is not an arm64 device, and the apk is for arm64 only: play on a phone from the last ten years, or an arm64 emulator."
        ),
        "INSTALL_FAILED_INSUFFICIENT_STORAGE" => format!("{device} has not the room for the game: free some space on it and play again."),
        "INSTALL_FAILED_USER_RESTRICTED" | "INSTALL_FAILED_ABORTED" => format!(
            "{device} refused the install. Press Install when the phone asks; on Xiaomi, Redmi and POCO turn on \"Install via USB\" in Developer options too."
        ),
        _ => return None,
    })
}

/// Installs the apk on the device chosen ([`crate::devices::choose`]: a phone before an
/// emulator, an emulator started for it when no device is there) and starts the game on
/// it; at a terminal, then shows what the game prints until it ends or Ctrl-C.
pub(crate) fn android(apk: &Path, package: &str, playing: &Playing) -> Result<(), RunError> {
    use crate::devices::{self, Pick};
    let tools = devices::tools()?;
    let adb = tools.adb.as_path();
    let found = devices::android(adb)?;
    let wanted = playing
        .device
        .clone()
        .or_else(|| std::env::var("ANDROID_SERIAL").ok().filter(|serial| !serial.is_empty()));
    let device = match devices::choose(&found, wanted.as_deref()).map_err(RunError::Device)? {
        Pick::Play(device, others) => {
            if let Some(other) = others.first() {
                println!(
                    "{} devices are ready: playing on {} ({}, {}). `--device NAME|SERIAL` picks another, like `--device {}`",
                    others.len() + 1,
                    device.titled(),
                    device.link.said(),
                    device.serial,
                    other.serial
                );
            }
            device.clone()
        }
        Pick::Wait(device) => devices::allowed(adb, device)?,
        Pick::Emulator => {
            if !found.iter().any(|device| device.link != devices::Link::Emulator) {
                println!("no Android phone is connected (`frost devices` says how to connect yours): playing on an emulator");
            }
            let listed = says(Command::new(adb).arg("devices"), "adb devices")?;
            let serial = android_emulator(adb, &tools.emulator, apk, &listed)?;
            let devices = devices::android(adb)?;
            devices
                .into_iter()
                .find(|device| device.serial == serial)
                .ok_or_else(|| failed("--play", format!("the emulator {serial} went away")))?
        }
    };
    if let Some((release, api)) = device.android.as_ref().filter(|(_, api)| *api < super::ANDROID_API) {
        return Err(RunError::Device(format!(
            "{} runs Android {release} (API {api}), and the game needs Android 8.0 (API {}) or later: play on a newer phone or an emulator (`frost devices`, then `--device NAME`). The app is written: {}",
            device.name,
            super::ANDROID_API,
            slashed(apk)
        )));
    }
    let serial = device.serial.as_str();
    let on = || {
        let mut command = Command::new(adb);
        command.args(["-s", serial]);
        command
    };
    println!("installing on {}", device.titled());
    let refused = |error: RunError| match &error {
        RunError::Packing { said, .. } => {
            install_failed(said, &device.titled(), package).map_or(error, RunError::Device)
        }
        _ => error,
    };
    match says(on().args(["install", "-r"]).arg(apk), "adb install").map_err(refused) {
        Err(RunError::Device(said)) if playing.reinstall && said.contains("`--reinstall`") => {
            println!(
                "uninstalling the copy of {package} signed with another key, and its saves (`--reinstall`)"
            );
            says(on().args(["uninstall", package]), "adb uninstall")?;
            says(on().args(["install"]).arg(apk), "adb install").map_err(refused)?;
        }
        done => {
            done?;
        }
    }
    let mark = devices::crash_mark(adb, serial);
    let activity = format!("{package}/{}", super::game_activity::ACTIVITY);
    let started = says(on().args(["shell", "am", "start", "-n", &activity]), "adb shell am start")?;
    if started.contains("Error") {
        return Err(failed("adb shell am start", started));
    }
    println!("playing on {}", device.titled());
    if std::io::IsTerminal::is_terminal(&std::io::stdout()) {
        return devices::follow(adb, serial, package, mark);
    }
    println!(
        "`adb -s {serial} logcat --pid=$(adb -s {serial} shell pidof {package})` shows what the game prints"
    );
    Ok(())
}

/// `frost play GAME.apk [--device NAME|SERIAL] [--reinstall]`: an apk already written
/// (by `frost export android`, here or on another machine) played as `--play` plays it.
pub(crate) fn apk(args: &[String]) -> Result<(), RunError> {
    const USAGE: &str = "Usage: frost play GAME.apk [--device NAME|SERIAL] [--reinstall]";
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let mut playing = Playing::default();
    let mut rest = args.iter();
    let apk = Path::new(rest.next().map(String::as_str).unwrap_or_default());
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--device" => {
                let named = rest.next().ok_or_else(|| {
                    wrong(
                        "`--device` needs a device's name or serial after it (`frost devices` lists them)."
                            .into(),
                    )
                })?;
                playing.device = Some(named.clone());
            }
            "--reinstall" => playing.reinstall = true,
            other => return Err(wrong(format!("`{other}` is not an option of `frost play GAME.apk`."))),
        }
    }
    if !apk.is_file() {
        return Err(wrong(format!("there is no apk at {}.", slashed(apk))));
    }
    let aapt2 = super::mobile::aapt2().ok_or(RunError::NoAndroidSdk {
        missing: "no build-tools with aapt2, which reads the apk's id, was found".into(),
    })?;
    let package = says(Command::new(aapt2).args(["dump", "packagename"]).arg(apk), "aapt2 dump packagename")?;
    android(apk, package.trim(), &playing)
}

/// The newest iPhone among the simulators `xcrun simctl list devices available` prints,
/// as its name and UDID: the last iPhone of the last iOS listed (Xcode lists runtimes
/// oldest first).
pub(super) fn newest_iphone(listed: &str) -> Option<(String, String)> {
    let mut ios = false;
    let mut found = None;
    for line in listed.lines() {
        if let Some(runtime) = line.strip_prefix("-- ") {
            ios = runtime.starts_with("iOS ");
            continue;
        }
        let line = line.trim();
        // `iPhone 17 Pro (UDID) (Shutdown)`: the UDID is the first bracket of 36 letters.
        let udid = line.split(['(', ')']).find(|part| part.len() == 36 && part.matches('-').count() == 4);
        if let (true, true, Some(udid)) = (ios, line.starts_with("iPhone"), udid) {
            let name = line.split(" (").next().unwrap_or(line);
            found = Some((name.to_owned(), udid.to_owned()));
        }
    }
    found
}

/// Installs the app in the booted simulator, one booted for it when none is, and starts
/// the game there.
pub(super) fn ios(app: &Path, id: &str) -> Result<(), RunError> {
    let simctl = || {
        let mut xcrun = Command::new("xcrun");
        xcrun.arg("simctl");
        xcrun
    };
    let booted = says(simctl().args(["list", "devices", "booted"]), "xcrun simctl list")?;
    if !booted.contains("(Booted)") {
        let listed = says(simctl().args(["list", "devices", "available"]), "xcrun simctl list")?;
        let Some((name, udid)) = newest_iphone(&listed) else {
            return Err(failed(
                "--play",
                format!("Xcode has no iPhone simulator to play in (`xcrun simctl list devices available` lists none): add one in Xcode > Settings > Components. The app is written: {}", slashed(app)),
            ));
        };
        println!("no simulator is booted: booting {name} with no window");
        says(simctl().args(["boot", &udid]), "xcrun simctl boot")?;
        says(simctl().args(["bootstatus", &udid]), "xcrun simctl bootstatus")?;
    }
    says(simctl().args(["install", "booted"]).arg(app), "xcrun simctl install")?;
    says(simctl().args(["launch", "--terminate-running-process", "booted", id]), "xcrun simctl launch")?;
    // An app the system refuses quits as it starts and `launch` says nothing of it; the
    // reason is in the simulator's log.
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(500));
        let listed =
            says(simctl().args(["spawn", "booted", "launchctl", "list"]), "xcrun simctl spawn launchctl")?;
        if running(&listed, id) {
            continue;
        }
        let name = app.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let filter = format!("process == \"{name}\" AND messageType == error");
        let log = simctl()
            .args([
                "spawn",
                "booted",
                "log",
                "show",
                "--last",
                "1m",
                "--style",
                "compact",
                "--predicate",
                &filter,
            ])
            .output();
        let log = log.map(|output| String::from_utf8_lossy(&output.stdout).into_owned()).unwrap_or_default();
        let booted =
            says(simctl().args(["list", "devices", "booted"]), "xcrun simctl list").unwrap_or_default();
        let on = booted_runtime(&booted).unwrap_or_else(|| "the simulator".to_owned());
        let said = match refusal(&log) {
            Some(reason) => format!("the app quit as it started: refused by {on}: {reason}"),
            None => format!(
                "the app quit as it started on {on}, and the simulator's log gives no error for it: `xcrun simctl spawn booted log show --last 1m --predicate 'process == \"{name}\"'` shows all it said"
            ),
        };
        return Err(failed("--play", said));
    }
    println!("playing in the simulator: `xcrun simctl io booted screenshot shot.png` takes its picture, `xcrun simctl launch --console-pty booted {id}` starts it again and shows what the player prints");
    Ok(())
}

/// Whether `launchctl list`, as the simulator prints it, has the app `id` running: its
/// line (`UIKitApplication:ID[...]`) with a process number, not `-`.
pub(super) fn running(listed: &str, id: &str) -> bool {
    let label = format!("UIKitApplication:{id}[");
    listed.lines().any(|line| {
        let mut parts = line.split_whitespace();
        let pid = parts.next().unwrap_or("-");
        pid.parse::<u32>().is_ok() && parts.nth(1).is_some_and(|name| name.starts_with(&label))
    })
}

/// The system's reason in the errors the simulator logged for an app that quit as it
/// started (`log show --style compact`): the last error's message, from what its writer
/// says the failure is (`... : Application failed to launch: UIScene life cycle is
/// required ...`). `None` when it logged none.
pub(super) fn refusal(log: &str) -> Option<String> {
    let line = log.lines().rfind(|line| line.split_whitespace().nth(2) == Some("E"))?;
    let message = line.split_once("] ").map_or(line, |(_, message)| message);
    let message = message.rsplit_once(") : ").map_or(message, |(_, reason)| reason);
    Some(message.trim().to_owned())
}

/// The runtime of the booted simulator in `simctl list devices booted` (`iOS 27.0`).
pub(super) fn booted_runtime(listed: &str) -> Option<String> {
    let mut runtime = None;
    for line in listed.lines() {
        if let Some(name) = line.strip_prefix("-- ").and_then(|line| line.strip_suffix(" --")) {
            runtime = Some(name.to_owned());
        } else if line.contains("(Booted)") {
            return runtime;
        }
    }
    None
}
