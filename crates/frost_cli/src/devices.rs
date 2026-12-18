//! `frost devices`: the phones, emulators and simulators a game can be played on, each by a
//! name a person knows, how it is connected and whether it is ready.
//!
//! ```text
//! Android
//!   Pixel 7 (Android 14)          USB       ready   28131FDH2000KX
//!   Android phone                 USB       waiting for you to allow USB debugging on the phone   R58M
//!   Pixel 8 API 35 (Android 15)   emulator  ready   emulator-5554
//! iOS simulators
//!   iPhone 17 (iOS 26.5)          booted
//! ```
//!
//! Android's devices are what the SDK's `adb` lists (`adb devices -l`), each asked for its
//! model and Android (`adb shell getprop`). With no phone connected it prints how to
//! connect one, once per phone: Developer options, USB debugging, Allow; or Wireless
//! debugging, which `--pair` does with adb's own discovery of phones on the Wi-Fi
//! (`adb mdns services`) and adb's own prompt for the code the phone shows: `frost` never
//! sees the code. `frost export android --play` chooses among the same devices
//! ([`choose`]): a phone before an emulator, `--device NAME|SERIAL` for another.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, IsTerminal};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use frost_platform::slashed;

use crate::run::RunError;

const USAGE: &str = "Usage: frost devices [--pair] [--json]";

/// How a device reaches this computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Link {
    Usb,
    WiFi,
    Emulator,
}

impl Link {
    pub(crate) fn said(self) -> &'static str {
        match self {
            Link::Usb => "USB",
            Link::WiFi => "Wi-Fi",
            Link::Emulator => "emulator",
        }
    }
}

/// Whether a device can take a game, as `adb devices` says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum State {
    Ready,
    /// The phone has not been told to trust this computer yet.
    Unauthorized,
    Offline,
    /// Anything else adb says (`no permissions`, `recovery`, `sideload`).
    Other(String),
}

impl State {
    pub(crate) fn said(&self) -> String {
        match self {
            State::Ready => "ready".into(),
            State::Unauthorized => "waiting for you to allow USB debugging on the phone".into(),
            State::Offline => "offline".into(),
            State::Other(state) => state.clone(),
        }
    }
}

/// One device `adb` has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Device {
    pub(crate) serial: String,
    pub(crate) state: State,
    pub(crate) link: Link,
    /// Its name for a person: the model (`Pixel 7`), or the emulator's (`Pixel 8 API 35`).
    pub(crate) name: String,
    /// Android's version and API level (`("14", 34)`), once the device is asked.
    pub(crate) android: Option<(String, u32)>,
}

impl Device {
    /// The name with its Android: `Pixel 7 (Android 14)`.
    pub(crate) fn titled(&self) -> String {
        match &self.android {
            Some((release, _)) => format!("{} (Android {release})", self.name),
            None => self.name.clone(),
        }
    }

    fn phone(&self) -> bool {
        self.link != Link::Emulator
    }
}

/// The words of `adb devices -l` after the state that say more of a device.
const FIELDS: [&str; 5] = ["usb:", "product:", "model:", "device:", "transport_id:"];

/// The devices `adb devices -l` lists, named by what it says of them (`model:`) until
/// they are asked ([`described`]).
pub(crate) fn listed(text: &str) -> Vec<Device> {
    let device = |line: &str| {
        let mut words = line.split_whitespace();
        let serial = words.next()?;
        let rest: Vec<&str> = words.collect();
        let state = match *rest.first()? {
            "device" => State::Ready,
            "unauthorized" => State::Unauthorized,
            "offline" => State::Offline,
            _ => {
                let said = rest.iter().take_while(|word| !FIELDS.iter().any(|key| word.starts_with(key)));
                State::Other(said.copied().collect::<Vec<_>>().join(" "))
            }
        };
        let field = |key: &str| rest.iter().find_map(|word| word.strip_prefix(key));
        let link = link_of(serial);
        let name = match (field("model:"), link) {
            (Some(model), _) => model.replace('_', " "),
            (None, Link::Emulator) => "Android emulator".to_owned(),
            (None, _) => "Android phone".to_owned(),
        };
        Some(Device { serial: serial.to_owned(), state, link, name, android: None })
    };
    let listing = |line: &&str| !line.starts_with("List of devices") && !line.starts_with('*');
    text.lines().filter(listing).filter_map(device).collect()
}

/// How the device of a serial is connected: an emulator's is `emulator-PORT`, a phone on
/// Wi-Fi's is `HOST:PORT` (`adb connect`) or adb's own discovered name.
fn link_of(serial: &str) -> Link {
    let port = serial.rsplit_once(':').is_some_and(|(_, port)| port.parse::<u16>().is_ok());
    match () {
        _ if serial.starts_with("emulator-") => Link::Emulator,
        _ if serial.contains("._adb-tls-connect.") || port => Link::WiFi,
        _ => Link::Usb,
    }
}

/// The properties `adb shell getprop` prints, `[key]: [value]` a line.
pub(crate) fn props(text: &str) -> HashMap<String, String> {
    let prop = |line: &str| {
        let (key, value) = line.trim().split_once("]: [")?;
        Some((key.strip_prefix('[')?.to_owned(), value.strip_suffix(']')?.to_owned()))
    };
    text.lines().filter_map(prop).collect()
}

/// A device's name and Android from its properties: an emulator by the name it was made
/// with, a phone by its maker and model (`Samsung SM-S911B`, `OnePlus 12` when the model
/// says the maker already, the name it is sold under where the phone says it).
pub(crate) fn described(mut device: Device, props: &HashMap<String, String>) -> Device {
    let get = |key: &str| props.get(key).map(|value| value.trim()).filter(|value| !value.is_empty());
    let avd = get("ro.boot.qemu.avd_name").or_else(|| get("ro.kernel.qemu.avd_name"));
    let model = get("ro.product.marketname").or_else(|| get("ro.product.model"));
    let name = match (device.link, avd, model) {
        (Link::Emulator, Some(avd), _) => Some(avd.replace('_', " ")),
        (_, _, Some(model)) => Some(match get("ro.product.manufacturer") {
            Some(maker) if !model.to_lowercase().starts_with(&maker.to_lowercase()) => {
                let mut letters = maker.chars();
                let first = letters.next().map(|letter| letter.to_uppercase().collect::<String>());
                format!("{}{} {model}", first.unwrap_or_default(), letters.as_str())
            }
            _ => model.to_owned(),
        }),
        _ => None,
    };
    if let Some(name) = name {
        device.name = name;
    }
    let api = get("ro.build.version.sdk").and_then(|api| api.parse().ok());
    device.android = get("ro.build.version.release").zip(api).map(|(release, api)| (release.to_owned(), api));
    device
}

/// What `--play` does with the devices there are.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Pick<'a> {
    /// Plays on this one; the others are ready too.
    Play(&'a Device, Vec<&'a Device>),
    /// Waits for the person to allow USB debugging on this phone, then plays on it.
    Wait(&'a Device),
    /// No phone can: an emulator is started (or one that is starting waited for).
    Emulator,
}

/// Chooses the device to play on: the one `wanted` names (its serial, or a part of its
/// name), else a ready phone before an emulator (USB before Wi-Fi), else a phone that
/// waits to be allowed, else an emulator to start. The error is the sentence to say.
pub(crate) fn choose<'a>(devices: &'a [Device], wanted: Option<&str>) -> Result<Pick<'a>, String> {
    let mut ready: Vec<&Device> = devices.iter().filter(|device| device.state == State::Ready).collect();
    ready.sort_by_key(|device| device.link);
    let Some(wanted) = wanted else {
        if let Some((first, others)) = ready.split_first() {
            return Ok(Pick::Play(first, others.to_vec()));
        }
        let waiting = devices.iter().find(|device| device.state == State::Unauthorized && device.phone());
        return Ok(waiting.map_or(Pick::Emulator, Pick::Wait));
    };
    let plain = |text: &str| text.to_lowercase().replace('_', " ");
    let by_serial = devices.iter().find(|device| device.serial == wanted);
    let by_name: Vec<&Device> = match by_serial {
        Some(device) => vec![device],
        None => devices.iter().filter(|device| plain(&device.titled()).contains(&plain(wanted))).collect(),
    };
    let device = match by_name.as_slice() {
        [device] => *device,
        [] => {
            let there: Vec<String> =
                devices.iter().map(|device| format!("{} ({})", device.titled(), device.serial)).collect();
            return Err(match there.is_empty() {
                true => format!("`--device {wanted}` names no device, and adb has none: `frost devices` says how to connect a phone."),
                false => format!("`--device {wanted}` names none of the devices adb has: {}. Give a part of a name or a serial (`frost devices` lists them).", there.join(", ")),
            });
        }
        several => {
            let serials: Vec<&str> = several.iter().map(|device| device.serial.as_str()).collect();
            return Err(format!(
                "`--device {wanted}` names {} devices: give a serial in its place, one of {}.",
                several.len(),
                serials.join(", ")
            ));
        }
    };
    match &device.state {
        State::Ready => {
            Ok(Pick::Play(device, ready.into_iter().filter(|other| other.serial != device.serial).collect()))
        }
        State::Unauthorized => Ok(Pick::Wait(device)),
        State::Offline => Err(format!("{} is offline: {}", device.titled(), OFFLINE)),
        State::Other(state) => {
            Err(format!("{} is not ready (adb says \"{state}\"): {}", device.titled(), OTHER))
        }
    }
}

/// What to do for a phone adb says is offline.
const OFFLINE: &str = "unplug it and plug it in again (on Wi-Fi: turn Wireless debugging off and on). If it stays offline, `adb kill-server` and try again.";
/// What to do for a device adb says something else of.
const OTHER: &str = "on Linux, `no permissions` wants a udev rule for the phone (`sudo apt install android-sdk-platform-tools-common`, then plug it in again); a phone in recovery is restarted normally.";
/// What to do for a phone that waits for its person.
pub(crate) const ALLOW: &str = "unlock the phone and press Allow on \"Allow USB debugging?\" (tick \"Always allow from this computer\" to be asked once). No question on the screen? Unplug it and plug it in again, or in Developer options press \"Revoke USB debugging authorizations\" and plug it in again.";

/// How to connect a phone the first time, once per phone.
pub(crate) const GUIDE: &str = "\
No Android phone is connected. To play on yours (once per phone):
  1. Settings > About phone: tap \"Build number\" 7 times, until it says you are a
     developer (Samsung: About phone > Software information; Xiaomi: \"OS version\").
  2. Settings > System > Developer options: turn on \"USB debugging\".
  3. Plug the phone in with a cable that carries data, unlock it and press \"Allow\" when
     it asks \"Allow USB debugging?\".
Then `frost devices` lists it, and `frost export android GAME.toml --out DIR --play` plays on it.
No cable? Wireless debugging (Android 11 and later, the phone on this computer's Wi-Fi):
`frost devices --pair`.";

/// How to pair a phone over Wi-Fi.
const PAIRING: &str = "\
To pair a phone over Wi-Fi (Android 11 and later, on the same Wi-Fi as this computer):
  1. Developer options on (Settings > About phone: tap \"Build number\" 7 times).
  2. Settings > System > Developer options > Wireless debugging: turn it on, open it,
     and tap \"Pair device with pairing code\".
The phone shows a six-digit code; adb asks for it below. Waiting for the phone (3 minutes)...";

/// The programs of the Android SDK `frost` talks to a phone with: `adb`, and the emulator,
/// which may not be there.
pub(crate) struct Tools {
    pub(crate) adb: PathBuf,
    pub(crate) emulator: PathBuf,
}

/// Finds `adb` where `frost export android` finds the SDK, else on `PATH`.
pub(crate) fn tools() -> Result<Tools, RunError> {
    let sdk = crate::export::sdk_folder();
    let emulator =
        sdk.as_ref().map_or_else(|| PathBuf::from("emulator"), |sdk| sdk.join("emulator/emulator"));
    let adb = sdk.as_ref().map(|sdk| sdk.join("platform-tools/adb")).filter(|adb| adb.is_file());
    let adb = adb.or_else(|| crate::export::program_on_path("adb")).ok_or_else(|| {
        let looked = sdk.map_or_else(
            || "no Android SDK was found (ANDROID_HOME, ANDROID_SDK_ROOT, ~/Library/Android/sdk, ~/Android/Sdk)".to_owned(),
            |sdk| format!("the SDK in {} has no platform-tools/adb", slashed(&sdk)),
        );
        RunError::Device(format!(
            "playing on a phone needs adb, Android's program for talking to phones, and {looked} and none is on PATH. Install Android Studio and in its SDK Manager > SDK Tools tick \"Android SDK Platform-Tools\" (or `brew install --cask android-platform-tools`); set ANDROID_HOME when the SDK is somewhere else."
        ))
    })?;
    Ok(Tools { adb, emulator })
}

/// Runs a program and returns what it printed; its failing is the error.
pub(crate) fn says(command: &mut Command, what: &str) -> Result<String, RunError> {
    let output = command
        .stdin(Stdio::null())
        .output()
        .map_err(|error| RunError::Device(format!("`{what}` did not run: {error}")))?;
    let printed = String::from_utf8_lossy(&output.stdout).into_owned();
    match output.status.success() {
        true => Ok(printed),
        false => Err(RunError::Device(format!(
            "`{what}` failed: {}",
            (String::from_utf8_lossy(&output.stderr).into_owned() + &printed).trim()
        ))),
    }
}

/// The devices `adb` has, each ready one asked for its name and Android.
pub(crate) fn android(adb: &Path) -> Result<Vec<Device>, RunError> {
    let text = says(Command::new(adb).args(["devices", "-l"]), "adb devices -l")?;
    let ask = |device: Device| {
        if device.state != State::Ready {
            return device;
        }
        let asked =
            Command::new(adb).args(["-s", &device.serial, "shell", "getprop"]).stdin(Stdio::null()).output();
        let text =
            asked.map(|output| String::from_utf8_lossy(&output.stdout).into_owned()).unwrap_or_default();
        described(device, &props(&text))
    };
    Ok(listed(&text).into_iter().map(ask).collect())
}

/// The iOS simulators that are booted, as `xcrun simctl list devices booted` prints them:
/// each name with its iOS. Only read: `frost` never shuts one down that it did not boot.
pub(crate) fn booted_simulators(text: &str) -> Vec<String> {
    let mut system = String::new();
    let mut found = Vec::new();
    for line in text.lines() {
        if let Some(runtime) = line.strip_prefix("-- ") {
            system = runtime.trim_end_matches(" --").to_owned();
        } else if line.contains("(Booted)") {
            let name = line.trim().split(" (").next().unwrap_or_default();
            found.push(format!("{name} ({system})"));
        }
    }
    found
}

/// The lines of a table, its first column as wide as its widest.
fn table(rows: &[[String; 4]]) -> String {
    let widths: Vec<usize> =
        (0..3).map(|column| rows.iter().map(|row| row[column].chars().count()).max().unwrap_or(0)).collect();
    let line = |row: &[String; 4]| {
        format!(
            "  {:<a$}  {:<b$}  {:<c$}  {}\n",
            row[0],
            row[1],
            row[2],
            row[3],
            a = widths[0],
            b = widths[1],
            c = widths[2]
        )
    };
    rows.iter().map(|row| line(row).trim_end().to_owned() + "\n").collect()
}

/// What `frost devices` prints of the devices there are: a table, then what to do next.
pub(crate) fn report(devices: &[Device], avds: &[String], simulators: &[String]) -> String {
    let mut said = String::from("Android\n");
    let rows: Vec<[String; 4]> = devices
        .iter()
        .map(|device| {
            [device.titled(), device.link.said().to_owned(), device.state.said(), device.serial.clone()]
        })
        .collect();
    match rows.is_empty() {
        true => said.push_str("  none connected\n"),
        false => said.push_str(&table(&rows)),
    }
    if !avds.is_empty() {
        said.push_str(&format!(
            "  emulators made, not running: {} (`--play` starts one when no phone is there)\n",
            avds.join(", ")
        ));
    }
    if !simulators.is_empty() {
        said.push_str("iOS simulators\n");
        said.extend(simulators.iter().map(|simulator| format!("  {simulator}  booted\n")));
    }
    said.push('\n');
    let phones = devices.iter().filter(|device| device.phone());
    if let Some(device) = devices.iter().find(|device| device.state == State::Unauthorized) {
        said.push_str(&format!("{} is waiting for you: {ALLOW}\n", device.titled()));
    } else if let Some(device) =
        devices.iter().find(|device| device.state == State::Offline && device.phone())
    {
        said.push_str(&format!("{} is offline: {OFFLINE}\n", device.titled()));
    } else if phones.clone().next().is_none() {
        said.push_str(GUIDE);
        said.push('\n');
    }
    if let Ok(Pick::Play(device, others)) = choose(devices, None) {
        said.push_str(&format!(
            "`frost export android GAME.toml --out DIR --play` plays on {}",
            device.titled()
        ));
        match others.is_empty() {
            true => said.push_str(".\n"),
            false => said.push_str(", the first ready phone; `--device NAME|SERIAL` picks another.\n"),
        }
    }
    said
}

/// `frost devices [--pair]`.
pub(crate) fn devices(args: &[String]) -> Result<(), RunError> {
    let (mut pairing, mut json) = (false, false);
    for arg in args {
        match arg.as_str() {
            "--pair" => pairing = true,
            "--json" => json = true,
            other => {
                return Err(RunError::Usage(format!("`{other}` is not an option of `frost devices`."), USAGE))
            }
        }
    }
    let tools = tools()?;
    if pairing {
        pair(&tools.adb)?;
    }
    let devices = android(&tools.adb)?;
    let avds = match tools.emulator.is_file() && !devices.iter().any(|device| device.link == Link::Emulator) {
        true => emulators_made(&tools.emulator),
        false => Vec::new(),
    };
    let simulators =
        Command::new("xcrun").args(["simctl", "list", "devices", "booted"]).stdin(Stdio::null()).output();
    let simulators = simulators
        .map(|output| booted_simulators(&String::from_utf8_lossy(&output.stdout)))
        .unwrap_or_default();
    let iphones = crate::export::iphones(&crate::export::IphoneTools::real());
    if json {
        let mut all = rows(&devices, &avds, &simulators);
        all.extend(crate::export::iphone_rows(&iphones));
        with_screens(&mut all, &tools.adb);
        println!("{}", serde_json::Value::Array(all));
        return Ok(());
    }
    print!("{}", report(&devices, &avds, &simulators));
    print!("{}", crate::export::iphones_report(&iphones));
    Ok(())
}

/// `frost devices --json`'s rows of Android phones and emulators, emulators made and not
/// running, and booted simulators: `{kind, name, model, os, link, state}`, null where it
/// is not known, and `screen` (`frost devices` adds it). Each row of a kind has the same
/// keys.
pub(crate) fn rows(devices: &[Device], avds: &[String], simulators: &[String]) -> Vec<serde_json::Value> {
    let state = |device: &Device| match &device.state {
        State::Ready => "ready".to_owned(),
        State::Unauthorized => "unauthorized".into(),
        State::Offline => "offline".into(),
        State::Other(said) => said.clone(),
    };
    let android = devices.iter().map(|device| {
        let (kind, link) = match device.link {
            Link::Emulator => ("emulator", "emulator"),
            Link::Usb => ("android", "usb"),
            Link::WiFi => ("android", "wifi"),
        };
        let os = device.android.as_ref().map(|(release, _)| release.clone());
        serde_json::json!({"kind": kind, "name": device.name, "serial": device.serial, "model": device.name,
            "os": os, "link": link, "state": state(device)})
    });
    let made = avds.iter().map(|avd| {
        serde_json::json!({"kind": "emulator", "name": avd, "serial": null, "model": null, "os": null,
            "link": null, "state": "stopped"})
    });
    let booted = simulators.iter().map(|name| {
        serde_json::json!({"kind": "simulator", "name": name, "model": null, "os": null, "link": null,
            "state": "booted"})
    });
    android.chain(made).chain(booted).collect()
}

/// Gives each row its `screen` (see [`screen`]): an Android device that is ready is asked
/// for its own, a simulator and an iPhone have their model's from Xcode, and a row whose
/// screen is not known (an emulator not running, a phone not allowed) has null.
fn with_screens(rows: &mut [serde_json::Value], adb: &Path) {
    let apple = screen::Apple::read();
    for row in rows {
        let text = |key: &str| row[key].as_str().unwrap_or_default().to_owned();
        let found = match text("kind").as_str() {
            "android" | "emulator" if text("state") == "ready" => screen::android(adb, &text("serial")),
            "simulator" => apple.simulator(&text("name")),
            "ios" => apple.model(&text("product")),
            _ => None,
        };
        row["screen"] = screen::Screen::json(found.as_ref());
    }
}

/// The emulators the SDK has made, by name: a line of `emulator -list-avds` that is not
/// a name (the emulator prints `INFO | ...` there) is none.
pub(crate) fn emulators_made(emulator: &Path) -> Vec<String> {
    let listed = Command::new(emulator).arg("-list-avds").stdin(Stdio::null()).output();
    let text = listed.map(|output| String::from_utf8_lossy(&output.stdout).into_owned()).unwrap_or_default();
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.contains(' '))
        .map(str::to_owned)
        .collect()
}

/// What adb's discovery says it sees on the network.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Service {
    /// The phone's name on the network (`adb-28131FDH2000KX-lTDTsL`).
    pub(crate) name: String,
    /// It waits to be paired (`_adb-tls-pairing`), else it is paired and can be connected.
    pub(crate) pairing: bool,
    /// `HOST:PORT`.
    pub(crate) address: String,
}

/// The phones `adb mdns services` lists with Wireless debugging on.
pub(crate) fn services(text: &str) -> Vec<Service> {
    let service = |line: &str| {
        let words: Vec<&str> = line.split_whitespace().collect();
        let [name, kind, address] = words[..] else { return None };
        let pairing = kind.starts_with("_adb-tls-pairing.");
        (pairing || kind.starts_with("_adb-tls-connect.")).then(|| Service {
            name: name.to_owned(),
            pairing,
            address: address.to_owned(),
        })
    };
    text.lines().filter_map(service).collect()
}

/// How long `--pair` waits for the phone to show itself, and then to connect.
const PAIR_WAIT: Duration = Duration::from_secs(180);
const CONNECT_WAIT: Duration = Duration::from_secs(30);

/// Pairs a phone over Wi-Fi: waits for it to offer pairing on the network, runs
/// `adb pair` (adb itself asks for the code), then connects to it.
fn pair(adb: &Path) -> Result<(), RunError> {
    let manual = "On the phone, tap \"Pair device with pairing code\" and run `adb pair IP:PORT` with the address it shows (adb asks for the code), then `adb connect IP:PORT` with the address on the Wireless debugging screen.";
    let check = Command::new(adb).args(["mdns", "check"]).stdin(Stdio::null()).output();
    let check = check.map(|output| String::from_utf8_lossy(&output.stdout).into_owned()).unwrap_or_default();
    if !check.contains("mdns daemon") {
        return Err(RunError::Device(format!(
            "adb on this computer cannot look for phones on the Wi-Fi (`adb mdns check` says: {}). {manual}",
            check.trim()
        )));
    }
    println!("{PAIRING}");
    let look = || {
        let text = Command::new(adb).args(["mdns", "services"]).stdin(Stdio::null()).output();
        services(&text.map(|output| String::from_utf8_lossy(&output.stdout).into_owned()).unwrap_or_default())
    };
    let began = Instant::now();
    let offered = loop {
        if let Some(found) = look().into_iter().find(|service| service.pairing) {
            break found;
        }
        if began.elapsed() > PAIR_WAIT {
            return Err(RunError::Device(format!("no phone offered pairing on this Wi-Fi in {} minutes: check the phone and this computer are on the same Wi-Fi (a guest network keeps them apart). {manual}", PAIR_WAIT.as_secs() / 60)));
        }
        std::thread::sleep(Duration::from_secs(1));
    };
    println!(
        "found {} at {}: type the six-digit code the phone shows, then Enter",
        offered.name, offered.address
    );
    let paired = Command::new(adb).args(["pair", &offered.address]).status();
    if !paired.is_ok_and(|status| status.success()) {
        return Err(RunError::Device("the phone was not paired: tap \"Pair device with pairing code\" again for a new code, and run `frost devices --pair` again.".into()));
    }
    // A paired phone connects by itself when adb sees it; else it is connected here.
    let began = Instant::now();
    while began.elapsed() < CONNECT_WAIT {
        let devices = android(adb)?;
        if devices.iter().any(|device| device.link == Link::WiFi && device.state == State::Ready) {
            return Ok(());
        }
        let connectable = look().into_iter().filter(|service| !service.pairing).collect::<Vec<_>>();
        let ours = connectable.iter().find(|service| service.name == offered.name).or(
            match connectable.as_slice() {
                [one] => Some(one),
                _ => None,
            },
        );
        if let Some(service) = ours {
            let _ = Command::new(adb).args(["connect", &service.address]).stdin(Stdio::null()).output();
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    println!("paired, but the phone has not connected yet: keep Wireless debugging open on it and run `frost devices` again");
    Ok(())
}

/// Waits until the phone adb lists as `serial` is allowed, and returns it described.
pub(crate) fn allowed(adb: &Path, waiting: &Device) -> Result<Device, RunError> {
    println!("{} is connected and {}: {ALLOW}", waiting.titled(), waiting.state.said());
    let began = Instant::now();
    loop {
        let devices = android(adb)?;
        match devices.into_iter().find(|device| device.serial == waiting.serial) {
            Some(device) if device.state == State::Ready => return Ok(device),
            Some(_) if began.elapsed() < Duration::from_secs(120) => {}
            Some(_) => {
                return Err(RunError::Device(format!(
                    "{} was not allowed in two minutes: {ALLOW}",
                    waiting.titled()
                )))
            }
            None => {
                return Err(RunError::Device(format!(
                    "{} was unplugged while it waited: plug it in again, and {ALLOW}",
                    waiting.titled()
                )))
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// A line of the game's process that says nothing of the game: logcat's own heading, and
/// what Android's runtime says of every app it does not debug, in red.
pub(crate) fn noise(line: &str) -> bool {
    line.starts_with("--------- beginning of ")
        || line.ends_with("Not starting debugger since process cannot load the jdwp agent.")
}

/// A line of the game's log as `adb logcat -v tag` prints it (`E/frost_player: ...`), with
/// errors in red and warnings in yellow when `colour`.
pub(crate) fn painted(line: &str, colour: bool) -> String {
    let style = match line.get(..2) {
        Some("E/" | "F/") => "\x1b[1;31m",
        Some("W/") => "\x1b[33m",
        _ => return line.to_owned(),
    };
    match colour {
        true => format!("{style}{line}\x1b[0m"),
        false => line.to_owned(),
    }
}

/// The process the game runs in on the device, by its package, when it runs.
fn pid(adb: &Path, serial: &str, package: &str) -> Option<String> {
    let output = Command::new(adb)
        .args(["-s", serial, "shell", "pidof", package])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let pid = String::from_utf8_lossy(&output.stdout).split_whitespace().next()?.to_owned();
    pid.parse::<u32>().is_ok().then_some(pid)
}

/// Shows what the game started on `serial` prints, its own lines only (by its process;
/// Android's own at information and above, its debugging chatter left out),
/// until it ends or Ctrl-C; then what Android's crash log says of it past `mark`
/// ([`crash_mark`], taken before the game was started).
pub(crate) fn follow(adb: &Path, serial: &str, package: &str, mark: usize) -> Result<(), RunError> {
    let began = Instant::now();
    let pid = loop {
        if let Some(pid) = pid(adb, serial, package) {
            break pid;
        }
        if began.elapsed() > Duration::from_secs(10) {
            let crash = crashed(adb, serial, package, mark);
            return Err(RunError::Device(format!(
                "the game was installed and started, and stopped at once.{crash}"
            )));
        }
        std::thread::sleep(Duration::from_millis(250));
    };
    let colour =
        std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty());
    println!("the game's lines follow. Ctrl-C stops showing them; the game keeps playing (`adb -s {serial} shell am force-stop {package}` stops it)");
    let mut logcat = Command::new(adb)
        .args(["-s", serial, "logcat", "-v", "tag", &format!("--pid={pid}"), "*:I"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| RunError::Device(format!("`adb logcat` did not run: {error}")))?;
    let out = logcat.stdout.take();
    let shown = std::thread::spawn(move || {
        for line in out.map(BufReader::new).into_iter().flat_map(BufRead::lines).map_while(Result::ok) {
            if !noise(&line) {
                println!("{}", painted(&line, colour));
            }
        }
    });
    while self::pid(adb, serial, package).as_deref() == Some(&pid) {
        std::thread::sleep(Duration::from_secs(2));
    }
    let _ = logcat.kill();
    let _ = logcat.wait();
    let _ = shown.join();
    println!("the game has ended.{}", crashed(adb, serial, package, mark));
    Ok(())
}

/// Android's crash log as `adb logcat -b crash` prints it.
fn crash_log(adb: &Path, serial: &str) -> String {
    let output = Command::new(adb)
        .args(["-s", serial, "logcat", "-d", "-b", "crash", "-v", "tag"])
        .stdin(Stdio::null())
        .output();
    output.map(|output| String::from_utf8_lossy(&output.stdout).into_owned()).unwrap_or_default()
}

/// How many lines the crash log has now: what [`follow`] says of a crash is after them,
/// not a crash of an earlier start.
pub(crate) fn crash_mark(adb: &Path, serial: &str) -> usize {
    crash_log(adb, serial).lines().count()
}

/// The lines of a crash log past `mark` that name the game's package, as lines after a
/// sentence, the last 20 of them; or nothing.
pub(crate) fn crash_said(log: &str, package: &str, mark: usize) -> String {
    let lines: Vec<&str> = log.lines().skip(mark).filter(|line| line.contains(package)).collect();
    match lines.is_empty() {
        true => String::new(),
        false => {
            format!(" Android's crash log says:\n{}", lines[lines.len().saturating_sub(20)..].join("\n"))
        }
    }
}

fn crashed(adb: &Path, serial: &str, package: &str, mark: usize) -> String {
    crash_said(&crash_log(adb, serial), package, mark)
}

#[path = "devices/screen.rs"]
mod screen;

#[cfg(test)]
#[path = "devices/tests.rs"]
mod tests;
