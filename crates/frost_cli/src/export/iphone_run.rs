//! Apple's tools run for a real iPhone, each through [`Tools`], which names them:
//! the system's for a person, small programs of a test's own for a test
//! (`iphone_run_tests.rs`), so every command and every refusal is held on any Mac.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use frost_platform::slashed;

use super::*;

/// The programs a real iPhone is reached with, and the folder Xcode keeps profiles under.
pub(crate) struct Tools {
    pub(crate) xcrun: PathBuf,
    pub(crate) security: PathBuf,
    pub(crate) plutil: PathBuf,
    pub(crate) codesign: PathBuf,
    /// The person's home folder, under which Xcode keeps the provisioning profiles.
    pub(crate) home: PathBuf,
}

impl Tools {
    /// The system's programs, found on `PATH`, and the person's home.
    pub(crate) fn real() -> Self {
        Self {
            xcrun: "xcrun".into(),
            security: "security".into(),
            plutil: "plutil".into(),
            codesign: "codesign".into(),
            home: std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default(),
        }
    }

    /// `xcrun devicectl ARGS`.
    fn devicectl(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.xcrun);
        command.arg("devicectl").args(args);
        command
    }
}

/// A file of its own in the system's folder for such files, for one JSON answer: of this
/// process and this call, since two asks can be at once.
fn scratch_file(name: &str) -> PathBuf {
    static ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = ASKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!("frost-{name}-{}-{n}.json", std::process::id()))
}

/// What `devicectl ARGS --json-output FILE` wrote, or nothing when it failed.
fn devicectl_json(tools: &Tools, args: &[&str], name: &str) -> String {
    let file = scratch_file(name);
    let ran = tools
        .devicectl(args)
        .args(["--quiet", "--json-output"])
        .arg(&file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let text = match ran {
        Ok(status) if status.success() => fs::read_to_string(&file).unwrap_or_default(),
        _ => String::new(),
    };
    let _ = fs::remove_file(&file);
    text
}

/// The devices the Mac knows now; none where there is no Xcode.
pub(crate) fn iphones(tools: &Tools) -> Vec<Iphone> {
    listed(&devicectl_json(tools, &["list", "devices"], "devices"))
}

/// Whether the device asks for its passcode now (`devicectl device info lockState`): a
/// locked phone takes an app but cannot start it. Not known is not locked.
fn locked(tools: &Tools, udid: &str) -> bool {
    let said = devicectl_json(tools, &["device", "info", "lockState", "--device", udid], "lock");
    let value: serde_json::Value = serde_json::from_str(&said).unwrap_or_default();
    value["result"]["passcodeRequired"] == true
}

/// What a program said on its standard output, or why it failed, as a sentence.
pub(super) fn said(command: &mut Command, tool: &str) -> Result<String, String> {
    let output =
        command.stdin(Stdio::null()).output().map_err(|error| format!("`{tool}` did not start: {error}"))?;
    match output.status.success() {
        true => Ok(String::from_utf8_lossy(&output.stdout).into_owned()),
        false => Err(format!("`{tool}` failed: {}", String::from_utf8_lossy(&output.stderr).trim())),
    }
}

/// A profile file read, through a plist decoded into `scratch`; `None` for one that is not.
fn read_profile(tools: &Tools, path: &Path, scratch: &Path) -> Option<Profile> {
    let plist = scratch.join("profile.plist");
    let mut open = Command::new(&tools.security);
    said(open.args(["cms", "-D", "-i"]).arg(path).arg("-o").arg(&plist), "security cms").ok()?;
    let extract = |key: &str, format: &str| {
        let mut plutil = Command::new(&tools.plutil);
        said(plutil.args(["-extract", key, format, "-o", "-"]).arg(&plist), "plutil")
            .ok()
            .map(|text| text.trim().to_owned())
    };
    let entitlements: serde_json::Value = serde_json::from_str(&extract("Entitlements", "json")?).ok()?;
    let devices: Vec<String> = extract("ProvisionedDevices", "json")
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let certificates = (0..)
        .map_while(|at| extract(&format!("DeveloperCertificates.{at}"), "raw"))
        .filter_map(|text| unbased(&text))
        .map(|der| frost_remote::web_socket::sha1(&der).iter().map(|byte| format!("{byte:02X}")).collect())
        .collect();
    Some(Profile {
        path: path.to_owned(),
        name: extract("Name", "raw")?,
        team: extract("TeamIdentifier.0", "raw")?,
        app_id: entitlements["application-identifier"].as_str()?.to_owned(),
        devices,
        every_device: extract("ProvisionsAllDevices", "raw").as_deref() == Some("true"),
        expires: extract("ExpirationDate", "raw")?,
        certificates,
        entitlements,
    })
}

/// The profiles Xcode keeps, and `file` when one is named.
fn profiles(tools: &Tools, file: Option<&Path>, scratch: &Path) -> Vec<Profile> {
    let folders = [
        "Library/Developer/Xcode/UserData/Provisioning Profiles",
        "Library/MobileDevice/Provisioning Profiles",
    ];
    let kept = folders
        .iter()
        .flat_map(|folder| fs::read_dir(tools.home.join(folder)).into_iter().flatten().flatten());
    let kept = kept.map(|entry| entry.path()).filter(|path| {
        path.extension()
            .is_some_and(|extension| extension == "mobileprovision" || extension == "provisionprofile")
    });
    let mut paths: Vec<PathBuf> = file.map(Path::to_owned).into_iter().chain(kept).collect();
    paths.sort();
    paths.dedup();
    paths.iter().filter_map(|path| read_profile(tools, path, scratch)).collect()
}

/// Signs the app `id` at `app` with the person's identity and profile, as `wanted` names
/// them or as one fits: for the device `udid` a development pair, for the App Store
/// (`None`) a distribution pair. Named `-`, the app is signed ad hoc, with no profile:
/// what no store and no iPhone takes, to check the rest of a package on a Mac with no
/// identity.
pub(crate) fn sign(
    tools: &Tools,
    app: &Path,
    id: &str,
    udid: Option<&str>,
    wanted: (Option<&str>, Option<&Path>),
) -> Result<(), RunError> {
    let scratch = scratch_file("sign").with_extension("");
    fs::create_dir_all(&scratch)
        .map_err(|error| RunError::Device(format!("{}: {error}", slashed(&scratch))))?;
    let signed = signed(tools, app, id, udid, wanted, &scratch);
    let _ = fs::remove_dir_all(&scratch);
    signed.map_err(RunError::Device)
}

fn signed(
    tools: &Tools,
    app: &Path,
    id: &str,
    udid: Option<&str>,
    wanted: (Option<&str>, Option<&Path>),
    scratch: &Path,
) -> Result<(), String> {
    if wanted.0 == Some("-") {
        seal(tools, app, "-", None)?;
        println!("signed ad hoc: no store and no iPhone takes this app");
        return Ok(());
    }
    let mut find = Command::new(&tools.security);
    let identities =
        identities(&said(find.args(["find-identity", "-v", "-p", "codesigning"]), "security find-identity")?);
    let profiles = profiles(tools, wanted.1, scratch);
    let (profile, identity) = signer(&profiles, &identities, wanted, id, udid, &now())?;
    let copied = app.join("embedded.mobileprovision");
    fs::copy(&profile.path, &copied).map_err(|error| format!("{}: {error}", slashed(&copied)))?;
    let json = scratch.join("entitlements.json");
    let plist = scratch.join("entitlements.plist");
    fs::write(&json, entitlements(profile, id).to_string())
        .map_err(|error| format!("{}: {error}", slashed(&json)))?;
    let mut convert = Command::new(&tools.plutil);
    said(convert.args(["-convert", "xml1", "-o"]).arg(&plist).arg(&json), "plutil -convert")?;
    seal(tools, app, &identity.hash, Some(&plist))?;
    println!("signed with {} (profile: {})", identity.name, profile.name);
    Ok(())
}

/// Signs what is inside the app, then the app with `entitlements`, by the identity `hash`.
fn seal(tools: &Tools, app: &Path, hash: &str, entitlements: Option<&Path>) -> Result<(), String> {
    // What is inside is signed first: a game in C# has its scripts as a framework.
    let mut inside: Vec<PathBuf> = fs::read_dir(app.join("Frameworks"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    inside.sort();
    for nested in inside {
        said(Command::new(&tools.codesign).args(codesign_args(hash, None, &nested)), "codesign")?;
    }
    said(Command::new(&tools.codesign).args(codesign_args(hash, entitlements, app)), "codesign")?;
    Ok(())
}

/// The picture `--picture-at N --out NAME` asks the player for, by its name, when the name
/// is one alone: the player writes it into the app's own `Documents/pictures`
/// (`frost_platform::picture_file`), from where it is fetched.
pub(crate) fn picture_asked(args: &[String]) -> Option<&str> {
    let at = |flag: &str| args.iter().position(|arg| arg == flag);
    at("--picture-at")?;
    let name = args.get(at("--out")? + 1)?;
    let plain =
        Path::new(name).file_name().is_some_and(|file| file == name.as_str()) && !name.starts_with('.');
    plain.then_some(name.as_str())
}

/// Signs the app, installs it on the device `device` names (or the only ready one) and
/// starts it with `args`, showing what the player prints until it ends or is stopped.
/// A picture the player was asked to write is fetched beside the app when it has ended.
pub(crate) fn play(
    tools: &Tools,
    app: &Path,
    id: &str,
    device: Option<&str>,
    wanted: (Option<&str>, Option<&Path>),
    args: &[String],
) -> Result<(), RunError> {
    let phones = iphones(tools);
    let phone = chosen(&phones, device).map_err(RunError::Device)?;
    let name = label(&phones, phone);
    if locked(tools, &phone.udid) {
        return Err(RunError::Device(format!(
            "{name} is locked: unlock it, keep it unlocked while the game starts, and play again"
        )));
    }
    sign(tools, app, id, Some(&phone.udid), wanted)?;
    let mut install = tools.devicectl(&["device", "install", "app", "--quiet", "--device", &phone.udid]);
    said(install.arg(app), "xcrun devicectl device install").map_err(RunError::Device)?;
    println!("installed on {name}; started (Ctrl-C stops showing its lines; the game goes on)");
    let mut launch =
        tools.devicectl(&["device", "process", "launch", "--console", "--terminate-existing", "--device"]);
    let started = launch.arg(&phone.udid).arg(id).args(args).status();
    match started {
        Ok(status) if status.success() => {}
        Ok(status) => return Err(RunError::Device(format!("the game on {name} ended with {status}"))),
        Err(error) => {
            return Err(RunError::Device(format!(
                "`xcrun devicectl device process launch` did not start: {error}"
            )))
        }
    }
    if let Some(picture) = picture_asked(args) {
        let to = app.parent().unwrap_or(Path::new(".")).join(picture);
        let source = format!("Documents/pictures/{picture}");
        let mut copy = tools.devicectl(&["device", "copy", "from", "--quiet", "--device", &phone.udid]);
        copy.args(["--domain-type", "appDataContainer", "--domain-identifier", id, "--source", &source]);
        said(copy.arg("--destination").arg(&to), "xcrun devicectl device copy from").map_err(|why| {
            RunError::Device(format!("the picture {source} did not come back from {name}: {why}"))
        })?;
        println!("picture: {}", slashed(&to));
    }
    Ok(())
}

/// `frost play GAME.app [--device NAME|UDID] [--sign IDENTITY] [--profile FILE] [-- ARGS]`: an
/// app `frost export ios --device` wrote, signed and played on an iPhone.
pub(crate) fn app(tools: &Tools, args: &[String]) -> Result<(), RunError> {
    const USAGE: &str =
        "Usage: frost play GAME.app [--device NAME|UDID] [--sign IDENTITY] [--profile FILE] [-- ARGS]";
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let mut rest = args.iter();
    let app = PathBuf::from(rest.next().map(String::as_str).unwrap_or_default());
    let (mut device, mut sign, mut profile, mut passed) = (None, None, None, Vec::new());
    while let Some(arg) = rest.next() {
        if arg == "--" {
            passed = rest.by_ref().cloned().collect();
            break;
        }
        let mut value =
            || rest.next().cloned().ok_or_else(|| wrong(format!("`{arg}` needs a name after it.")));
        match arg.as_str() {
            "--device" => device = Some(value()?),
            "--sign" => sign = Some(value()?),
            "--profile" => profile = Some(PathBuf::from(value()?)),
            other => return Err(wrong(format!("`{other}` is not an option of `frost play GAME.app`."))),
        }
    }
    if !app.join("Info.plist").is_file() {
        return Err(wrong(format!("there is no app at {}.", slashed(&app))));
    }
    let mut asked = Command::new(&tools.plutil);
    asked.args(["-extract", "CFBundleIdentifier", "raw", "-o", "-"]).arg(app.join("Info.plist"));
    let id = said(&mut asked, "plutil").map_err(RunError::Device)?;
    play(tools, &app, id.trim(), device.as_deref(), (sign.as_deref(), profile.as_deref()), &passed)
}

// The Mac tools these tests make up are shell scripts.
#[cfg(all(test, unix))]
#[path = "iphone_run_tests.rs"]
mod tests;
