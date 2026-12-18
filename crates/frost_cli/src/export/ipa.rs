//! The `.ipa` App Store Connect takes: the device export's app, told which tools it
//! was built with as Xcode tells an app it builds ([`stamp`]), signed ([`super::sign`]),
//! and zipped as `Payload/NAME.app` ([`zipped`]). [`inspected`] reads an `.ipa` back and
//! says of each thing the store refuses an upload without whether it is there, so `frost
//! store check ios --ipa FILE` says plainly what is missing before an upload is tried. No
//! certificate or key is made, asked for or read here: a signature is the keychain's
//! identity's, through `codesign`, or ad hoc (`-`), which no store takes and which proves
//! the rest of the package on a Mac with no identity.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use frost_platform::slashed;

use super::run::said;
use super::Tools;

/// The keys of an app's Info.plist without which App Store Connect refuses its upload: the
/// app's own (written by the export) and the tools' (by [`stamp`]).
pub(crate) const STORE_KEYS: [&str; 16] = [
    "CFBundleIdentifier",
    "CFBundleExecutable",
    "CFBundleShortVersionString",
    "CFBundleVersion",
    "CFBundleSupportedPlatforms",
    "MinimumOSVersion",
    "UIDeviceFamily",
    "UILaunchScreen",
    "CFBundleIcons",
    "DTPlatformName",
    "DTPlatformVersion",
    "DTPlatformBuild",
    "DTSDKName",
    "DTSDKBuild",
    "DTXcode",
    "DTXcodeBuild",
];

/// One requirement of the store: its name, whether it is met, and what it is or lacks.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Met {
    pub(crate) name: &'static str,
    pub(crate) ok: bool,
    pub(crate) says: String,
}

fn met(name: &'static str, ok: bool, says: impl Into<String>) -> Met {
    Met { name, ok, says: says.into() }
}

/// Writes into the app's Info.plist the tools it was built with, as Xcode does for an app
/// it builds and App Store Connect reads (`DTXcode`, `DTSDKName` and the rest): the SDK's
/// version and build and Xcode's, asked of `xcrun` and `xcodebuild`.
pub(crate) fn stamp(tools: &Tools, app: &Path) -> Result<(), String> {
    let ask = |args: &[&str]| -> Result<String, String> {
        let mut command = Command::new(&tools.xcrun);
        said(command.args(args), &format!("xcrun {}", args.join(" "))).map(|text| text.trim().to_owned())
    };
    let version = ask(&["--sdk", "iphoneos", "--show-sdk-version"])?;
    let build = ask(&["--sdk", "iphoneos", "--show-sdk-build-version"])?;
    // "Xcode 26.5\nBuild version 17F42": 2650 and 17F42, as Xcode writes them.
    let xcode = ask(&["xcodebuild", "-version"])?;
    let mut lines = xcode.lines();
    let number = lines.next().and_then(|line| line.strip_prefix("Xcode ")).unwrap_or("").trim();
    let mut parts = number.split('.').map(|part| part.parse::<u32>().unwrap_or(0));
    let (major, minor, patch) =
        (parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    let xcode_build = lines.find_map(|line| line.strip_prefix("Build version ")).unwrap_or("").trim();
    if major == 0 || xcode_build.is_empty() {
        return Err(format!("xcodebuild -version said {xcode:?}, not Xcode's version and build"));
    }
    let plist = app.join("Info.plist");
    let keys = [
        ("DTPlatformName", "iphoneos".to_owned()),
        ("DTPlatformVersion", version.clone()),
        ("DTPlatformBuild", build.clone()),
        ("DTSDKName", format!("iphoneos{version}")),
        ("DTSDKBuild", build),
        ("DTXcode", format!("{major}{minor}{patch}0").chars().take(4).collect::<String>()),
        ("DTXcodeBuild", xcode_build.to_owned()),
        ("DTCompiler", "com.apple.compilers.llvm.clang.1_0".to_owned()),
    ];
    for (key, value) in keys {
        let mut replace = Command::new(&tools.plutil);
        said(replace.args(["-replace", key, "-string", &value]).arg(&plist), "plutil -replace")?;
    }
    Ok(())
}

/// Zips the signed `app` as `Payload/NAME.app` into `ipa`, as Xcode's export does.
pub(crate) fn zipped(app: &Path, ipa: &Path) -> Result<(), String> {
    let work = ipa.with_extension("payload");
    let _ = fs::remove_dir_all(&work);
    let payload = work.join("Payload");
    fs::create_dir_all(&payload).map_err(|error| format!("{}: {error}", slashed(&payload)))?;
    let name = app.file_name().ok_or("the app has no name")?;
    // ditto keeps what codesign wrote (its extended attributes and links) as it was.
    said(Command::new("ditto").arg(app).arg(payload.join(name)), "ditto")?;
    let _ = fs::remove_file(ipa);
    // No resource forks or extended attributes: an ipa with `._` files is refused.
    let mut zip = Command::new("ditto");
    zip.args(["-c", "-k", "--norsrc", "--noextattr", "--noacl", "--keepParent"]);
    let zipped = said(zip.arg(&payload).arg(ipa), "ditto -c");
    let _ = fs::remove_dir_all(&work);
    zipped.map(|_| ())
}

/// What the store asks of the `.ipa` at `ipa`, each thing read back from it: `app` is what
/// the project says it is (its id, version and build), which the package must say too.
pub(crate) fn inspected(tools: &Tools, ipa: &Path, app: (&str, &str, u32)) -> Vec<Met> {
    let work = ipa.with_extension("inspected");
    let _ = fs::remove_dir_all(&work);
    let looked = look(tools, ipa, &work, app);
    let _ = fs::remove_dir_all(&work);
    looked
}

fn look(tools: &Tools, ipa: &Path, work: &Path, (id, version, build): (&str, &str, u32)) -> Vec<Met> {
    let mut found = Vec::new();
    if let Err(error) = said(Command::new("ditto").args(["-x", "-k"]).arg(ipa).arg(work), "ditto -x") {
        found.push(met("payload", false, format!("{} is not a zip: {error}", slashed(ipa))));
        return found;
    }
    let top: Vec<String> = names(work);
    let apps: Vec<PathBuf> = match top.as_slice() {
        [payload] if payload == "Payload" => {
            names(&work.join("Payload")).into_iter().map(|name| work.join("Payload").join(name)).collect()
        }
        _ => Vec::new(),
    };
    let app = match apps.as_slice() {
        [app] if app.extension().is_some_and(|ending| ending == "app") => app.clone(),
        _ => {
            found.push(met(
                "payload",
                false,
                format!("the zip holds {top:?}, not Payload/ with one NAME.app"),
            ));
            return found;
        }
    };
    let named = app.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    found.push(met("payload", true, format!("Payload/{named}")));
    let plist = app.join("Info.plist");
    let key = |key: &str| -> Option<String> {
        let mut plutil = Command::new(&tools.plutil);
        said(plutil.args(["-extract", key, "raw", "-o", "-"]).arg(&plist), "plutil")
            .ok()
            .map(|text| text.trim().to_owned())
    };
    let has = |key: &str| -> bool {
        let mut plutil = Command::new(&tools.plutil);
        said(plutil.args(["-extract", key, "xml1", "-o", "-"]).arg(&plist), "plutil").is_ok()
    };
    let lacking: Vec<&str> = STORE_KEYS.iter().copied().filter(|name| !has(name)).collect();
    found.push(match lacking.as_slice() {
        [] => met("plist", true, format!("Info.plist has the {} keys the store reads", STORE_KEYS.len())),
        _ => met("plist", false, format!("Info.plist lacks {}", lacking.join(", "))),
    });
    let said_app = (key("CFBundleIdentifier"), key("CFBundleShortVersionString"), key("CFBundleVersion"));
    let wanted = (Some(id.to_owned()), Some(version.to_owned()), Some(build.to_string()));
    found.push(match said_app == wanted {
        true => met("app", true, format!("{id} {version} ({build})")),
        false => met(
            "app",
            false,
            format!("the package says {said_app:?}, the project {wanted:?}: build it again"),
        ),
    });
    let program = key("CFBundleExecutable").map(|name| app.join(name));
    let platform = program.as_ref().map(|program| {
        let mut vtool = Command::new(&tools.xcrun);
        said(vtool.args(["vtool", "-show-build"]).arg(program), "vtool").unwrap_or_default()
    });
    let built = platform.unwrap_or_default();
    let ios = built.lines().any(|line| line.trim() == "platform IOS");
    found.push(match (key("DTPlatformName").as_deref(), ios) {
        (Some("iphoneos"), true) => met("platform", true, "built for iPhones (iphoneos)"),
        (platform, _) => {
            let line = built.lines().find(|line| line.contains("platform")).unwrap_or("no program").trim();
            met(
                "platform",
                false,
                format!("built for {platform:?} ({line}), not iphoneos: export with --device"),
            )
        }
    });
    let icons = app.join("Assets.car").is_file() && has("CFBundleIcons");
    found.push(met(
        "icons",
        icons,
        match icons {
            true => "Assets.car, named in CFBundleIcons",
            false => "no Assets.car named in CFBundleIcons: the export's icon is not in the app",
        },
    ));
    found.push(match has("UILaunchScreen") {
        true => met("launch", true, "UILaunchScreen"),
        false => met("launch", false, "no UILaunchScreen: the store refuses an app with no launch screen"),
    });
    let privacy = app.join("PrivacyInfo.xcprivacy").is_file();
    found.push(met(
        "privacy",
        privacy,
        match privacy {
            true => "PrivacyInfo.xcprivacy beside the program",
            false => "no PrivacyInfo.xcprivacy: export the game again",
        },
    ));
    let profile = app.join("embedded.mobileprovision");
    found.push(match distribution_profile(tools, &profile, work) {
        Ok(name) => met("profile", true, format!("embedded: {name}, for distribution")),
        Err(why) => met("profile", false, why),
    });
    found.push(signature(tools, &app, id));
    found
}

/// The names in a folder, sorted.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The embedded profile's name when it is one for the App Store: not for development
/// (`get-task-allow`) and for no list of devices.
fn distribution_profile(tools: &Tools, profile: &Path, work: &Path) -> Result<String, String> {
    if !profile.is_file() {
        return Err("no embedded.mobileprovision: the app is signed with no profile".into());
    }
    let plist = work.join("profile.plist");
    let mut open = Command::new(&tools.security);
    said(open.args(["cms", "-D", "-i"]).arg(profile).arg("-o").arg(&plist), "security cms")
        .map_err(|_| "embedded.mobileprovision is not a provisioning profile Apple signed".to_owned())?;
    let extract = |key: &str| {
        let mut plutil = Command::new(&tools.plutil);
        said(plutil.args(["-extract", key, "raw", "-o", "-"]).arg(&plist), "plutil")
            .ok()
            .map(|text| text.trim().to_owned())
    };
    let name = extract("Name").unwrap_or_default();
    if extract("Entitlements.get-task-allow").as_deref() == Some("true") {
        return Err(format!("the profile {name:?} is for development: an App Store profile is made in your Apple Developer account"));
    }
    if extract("ProvisionedDevices").is_some() {
        return Err(format!("the profile {name:?} lists devices (ad hoc): an App Store profile lists none"));
    }
    Ok(name)
}

/// Whether the app is sealed whole, and by whom: an Apple Distribution identity's
/// signature, with entitlements for this app and none for development.
fn signature(tools: &Tools, app: &Path, id: &str) -> Met {
    let mut verify = Command::new(&tools.codesign);
    if let Err(error) = said(verify.args(["--verify", "--deep", "--strict"]).arg(app), "codesign --verify") {
        return met("signature", false, format!("not sealed whole: {error}"));
    }
    // What codesign says of a signature goes to its error stream.
    let shown = Command::new(&tools.codesign).args(["-d", "-vv"]).arg(app).output();
    let shown = shown.map(|output| String::from_utf8_lossy(&output.stderr).into_owned()).unwrap_or_default();
    if shown.contains("Signature=adhoc") {
        return met(
            "signature",
            false,
            "signed ad hoc, which no store takes: sign with an Apple Distribution identity",
        );
    }
    let authority = shown.lines().find_map(|line| line.strip_prefix("Authority=")).unwrap_or("");
    if !authority.starts_with("Apple Distribution") && !authority.starts_with("iPhone Distribution") {
        return met(
            "signature",
            false,
            format!("signed by {authority:?}, not an Apple Distribution identity"),
        );
    }
    let mut asked = Command::new(&tools.codesign);
    let entitlements = said(asked.args(["-d", "--entitlements", "-", "--xml"]).arg(app), "codesign -d");
    let entitlements = entitlements.unwrap_or_default();
    if entitlements.contains("<key>get-task-allow</key><true/>")
        || entitlements.contains("<key>get-task-allow</key>\n\t<true/>")
    {
        return met("signature", false, "its entitlements are for development (get-task-allow)");
    }
    if !entitlements.contains(&format!(".{id}</string>")) {
        return met("signature", false, format!("its entitlements are not for {id}"));
    }
    met(
        "signature",
        true,
        "sealed by an Apple Distribution identity (which is not shown), with this app's entitlements",
    )
}

#[cfg(test)]
#[path = "ipa_tests.rs"]
mod tests;
