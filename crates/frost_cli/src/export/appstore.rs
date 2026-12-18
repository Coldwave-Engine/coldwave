//! What App Store Connect asks of an iOS app itself: the line the export says of
//! it ([`store_line`]), the asset catalog of its icon and its launch screen's colour
//! ([`ios_catalog`]), and the privacy manifest, `PrivacyInfo.xcprivacy` beside each program
//! of the app, which App Store Connect requires of every program that calls one of Apple's
//! "required reason" APIs. It is worked out from the program itself, never written by
//! hand: the functions it imports (`nm -u`) and the Objective-C names it holds (UIKit is
//! called through the runtime by name), against Apple's list ("Describing use of required
//! reason API", the categories of `NSPrivacyAccessedAPIType`, read 6 Dec 2026). Each
//! category the program uses is written with the one reason that is true of the engine;
//! a category with no such reason refuses the export, naming the call, so no app goes out
//! saying less than it does. No tracking and no data collected: the engine has neither.

use std::fs;
use std::path::Path;
use std::process::Command;

use frost_platform::slashed;

use frost_script::IOS_VERSION;

use super::mobile::{run, Release};
use super::written;
use crate::run::RunError;

/// The oldest iOS SDK App Store Connect takes an upload built with: iOS 26, since 28
/// April 2026 ("must be built with Xcode 26 or later using an SDK for iOS 26").
pub(super) const STORE_SDK: u32 = 26;

/// What the export says of what App Store Connect asks of the app itself.
pub(super) fn store_line(reasons: usize, sdk: &str, netted: bool, release: &Release) -> String {
    let plural = if reasons == 1 { "" } else { "s" };
    let major = sdk.split('.').next().and_then(|major| major.parse::<u32>().ok()).unwrap_or(0);
    let old = match major < STORE_SDK {
        true => format!(" (App Store Connect takes iOS {STORE_SDK} or later: update Xcode)"),
        false => String::new(),
    };
    let encryption = match netted {
        true => "export compliance is yours to answer (the game plays over a network)",
        false => "no encryption (ITSAppUsesNonExemptEncryption false)",
    };
    format!(
        "store: privacy manifest written ({reasons} reason{plural}); SDK iOS {sdk}{old}; {encryption}; launch screen in the game's background colour; version {} build {}; still yours: signing, upload",
        release.version, release.build
    )
}

/// Puts the icon and the launch screen's colour in the iOS app as Xcode does: an asset
/// catalog of one 1,024-pixel picture and one colour, compiled by `actool` into the app
/// (`Assets.car` and the home screen's sizes), and returns the Info.plist keys it says the
/// app needs. An `icon` that is an Icon Composer `.icon` (`[ios] icon`) is compiled as it
/// is in place of the picture: its layers, and its looks in dark, clear and tinted, are
/// the iPhone's to draw.
pub(super) fn ios_catalog(icon: &Path, background: u32, app: &Path, sdk: &str) -> Result<String, RunError> {
    let work = std::env::temp_dir().join(format!("frost-icon-{}", std::process::id()));
    // The launch screen's colour, which the plist's `UILaunchScreen` names: the game's
    // background, so the start does not flash another colour before the first frame.
    let colour = work.join("Assets.xcassets/LaunchBackground.colorset");
    fs::create_dir_all(&colour).map_err(written(&colour))?;
    fs::write(colour.join("Contents.json"), colour_set(background)).map_err(written(&colour))?;
    let layered = icon.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("icon"));
    if layered {
        // actool names the icon by its folder's name, which `--app-icon` gives.
        copy_folder(icon, &work.join("AppIcon.icon"))?;
    } else {
        let set = work.join("Assets.xcassets/AppIcon.appiconset");
        fs::create_dir_all(&set).map_err(written(&set))?;
        fs::copy(icon, set.join("icon.png")).map_err(written(&set))?;
        let contents = r#"{"images":[{"filename":"icon.png","idiom":"universal","platform":"ios","size":"1024x1024"}],"info":{"author":"xcode","version":1}}"#;
        fs::write(set.join("Contents.json"), contents).map_err(written(&set))?;
    }
    fs::write(work.join("Assets.xcassets/Contents.json"), r#"{"info":{"author":"xcode","version":1}}"#)
        .map_err(written(&work))?;
    let partial = work.join("partial.plist");
    let mut actool = Command::new("xcrun");
    actool.args(["actool", "--compile"]).arg(app).args([
        "--platform",
        sdk,
        "--minimum-deployment-target",
        IOS_VERSION,
    ]);
    actool.args(["--app-icon", "AppIcon", "--output-partial-info-plist"]).arg(&partial);
    actool.args(["--output-format", "human-readable-text"]).arg(work.join("Assets.xcassets"));
    if layered {
        actool.arg(work.join("AppIcon.icon"));
    }
    let ran = run(&mut actool, "xcrun actool");
    let text = fs::read_to_string(&partial).unwrap_or_default();
    let _ = fs::remove_dir_all(&work);
    ran?;
    // The keys inside the partial plist's one dictionary.
    let keys = text.find("<dict>").zip(text.rfind("</dict>")).map(|(from, to)| text[from + 6..to].to_owned());
    keys.ok_or_else(|| RunError::Packing {
        tool: "xcrun actool".into(),
        said: format!("it wrote no keys: {text}"),
    })
}

/// The project's `[ios] icon`, from the project file's folder: the folder Icon Composer
/// saves, which holds its `icon.json`.
pub(super) fn layered_icon(game: &Path, named: &str) -> Result<std::path::PathBuf, RunError> {
    let path = game.parent().unwrap_or(Path::new("")).join(named.trim_end_matches('/'));
    let why = if !path.is_dir() {
        Some("there is no such folder")
    } else if !path.join("icon.json").is_file() {
        Some("it holds no icon.json")
    } else {
        None
    };
    match why {
        Some(why) => Err(RunError::Icon { path, reason: why.to_owned() }),
        None => Ok(path),
    }
}

/// Copies a folder and everything in it, links left out.
fn copy_folder(from: &Path, to: &Path) -> Result<(), RunError> {
    fs::create_dir_all(to).map_err(written(to))?;
    for entry in fs::read_dir(from).map_err(written(from))?.flatten() {
        let (path, kind) = (entry.path(), entry.file_type().map_err(written(from))?);
        if kind.is_dir() {
            copy_folder(&path, &to.join(entry.file_name()))?;
        } else if kind.is_file() {
            fs::copy(&path, to.join(entry.file_name())).map_err(written(to))?;
        }
    }
    Ok(())
}

/// An asset catalog's colour set of one sRGB colour, 0xRRGGBB.
fn colour_set(rgb: u32) -> String {
    let [_, red, green, blue] = rgb.to_be_bytes();
    format!(
        r#"{{"colors":[{{"color":{{"color-space":"srgb","components":{{"alpha":"1.000","blue":"0x{blue:02X}","green":"0x{green:02X}","red":"0x{red:02X}"}}}},"idiom":"universal"}}],"info":{{"author":"xcode","version":1}}}}"#
    )
}

/// A category of Apple's list: its name, the functions and the Objective-C names in it,
/// and the reason the engine gives for it, when one is true.
struct Category {
    name: &'static str,
    calls: &'static [&'static str],
    names: &'static [&'static str],
    reason: Option<&'static str>,
}

const LIST: [Category; 5] = [
    // C617.1: the timestamps, size or other metadata of files inside the app container:
    // the game's own files (the watch looks at their times) and its saves.
    Category {
        name: "NSPrivacyAccessedAPICategoryFileTimestamp",
        calls: &[
            "stat",
            "fstat",
            "fstatat",
            "lstat",
            "getattrlist",
            "getattrlistbulk",
            "fgetattrlist",
            "getattrlistat",
        ],
        names: &[
            "NSFileCreationDate",
            "NSFileModificationDate",
            "fileModificationDate",
            "NSURLContentModificationDateKey",
            "NSURLCreationDateKey",
        ],
        reason: Some("C617.1"),
    },
    // 35F9.1: to measure the time between events within the app, and for timers: the
    // fixed step's clock and the profiler.
    Category {
        name: "NSPrivacyAccessedAPICategorySystemBootTime",
        calls: &["mach_absolute_time"],
        names: &["systemUptime"],
        reason: Some("35F9.1"),
    },
    // `getattrlist` and two of its kin are in both lists, since they read either; the
    // engine reads no disk space, so any call of this category refuses the export.
    Category {
        name: "NSPrivacyAccessedAPICategoryDiskSpace",
        calls: &["statfs", "statvfs", "fstatfs", "fstatvfs", "getattrlist", "fgetattrlist", "getattrlistat"],
        names: &[
            "NSURLVolumeAvailableCapacityKey",
            "NSURLVolumeAvailableCapacityForImportantUsageKey",
            "NSURLVolumeAvailableCapacityForOpportunisticUsageKey",
            "NSURLVolumeTotalCapacityKey",
            "NSFileSystemFreeSize",
            "NSFileSystemSize",
        ],
        reason: None,
    },
    Category {
        name: "NSPrivacyAccessedAPICategoryActiveKeyboards",
        calls: &[],
        names: &["activeInputModes"],
        reason: None,
    },
    // CA92.1: information only the app itself reads and writes.
    Category {
        name: "NSPrivacyAccessedAPICategoryUserDefaults",
        calls: &[],
        names: &["NSUserDefaults"],
        reason: Some("CA92.1"),
    },
];

/// Writes a manifest for the app's player (`app/NAME`) and one into each framework of the
/// app (`Frameworks/X.framework`, whose program is `X`: a game in C#): Apple asks one of
/// each bundle that holds a program. Gives the files written, from `app`, and how many
/// reasons the player's says.
pub(super) fn write_all(app: &Path, player: &str) -> Result<(Vec<String>, usize), RunError> {
    let reasons = write(&app.join(player), app)?;
    let mut files = vec!["PrivacyInfo.xcprivacy".to_owned()];
    let frameworks = fs::read_dir(app.join("Frameworks")).into_iter().flatten().flatten();
    let mut frameworks: Vec<_> = frameworks.map(|entry| entry.file_name()).collect();
    frameworks.sort();
    for folder in frameworks {
        let folder = folder.to_string_lossy();
        let Some(name) = folder.strip_suffix(".framework") else { continue };
        let bundle = app.join("Frameworks").join(&*folder);
        if bundle.join(name).is_file() {
            write(&bundle.join(name), &bundle)?;
            files.push(format!("Frameworks/{folder}/PrivacyInfo.xcprivacy"));
        }
    }
    Ok((files, reasons))
}

/// Writes `PrivacyInfo.xcprivacy` into `bundle` for the program at `program`, and gives
/// how many reasons it says.
fn write(program: &Path, bundle: &Path) -> Result<usize, RunError> {
    let wrong = |said: String| RunError::Packing { tool: "the privacy manifest".into(), said };
    let listed = Command::new("xcrun").args(["nm", "-u", "-j"]).arg(program).output();
    let listed = listed.map_err(|error| wrong(format!("xcrun nm: {error}")))?;
    if !listed.status.success() {
        return Err(wrong(String::from_utf8_lossy(&listed.stderr).into_owned()));
    }
    let imports: Vec<String> = String::from_utf8_lossy(&listed.stdout).lines().map(str::to_owned).collect();
    let bytes = fs::read(program).map_err(|error| wrong(error.to_string()))?;
    let (text, reasons) = manifest(&imports, &bytes).map_err(wrong)?;
    let file = bundle.join("PrivacyInfo.xcprivacy");
    fs::write(&file, text).map_err(|error| wrong(format!("{}: {error}", slashed(&file))))?;
    Ok(reasons)
}

/// The manifest for a program that imports `imports` (as `nm -u -j` names them) and holds
/// `bytes`, and how many reasons it says; or the call no true reason covers.
fn manifest(imports: &[String], bytes: &[u8]) -> Result<(String, usize), String> {
    // `_stat$INODE64` is `stat`: the symbol's name less its underscore and its variant.
    let called: Vec<&str> = imports
        .iter()
        .map(|symbol| symbol.strip_prefix('_').unwrap_or(symbol))
        .map(|symbol| symbol.split('$').next().unwrap_or(symbol))
        .collect();
    let held = |name: &str| bytes.windows(name.len()).any(|window| window == name.as_bytes());
    let mut types = String::new();
    let mut reasons = 0;
    for category in &LIST {
        let mut used = category.calls.iter().filter(|call| called.contains(call));
        let first = used.next().copied().or_else(|| category.names.iter().copied().find(|name| held(name)));
        let Some(first) = first else { continue };
        let Some(reason) = category.reason else {
            return Err(format!(
                "the player uses `{first}`, which Apple lists under {}, and the engine has no reason for it that is true; App Store Connect refuses an app that does not give one",
                category.name
            ));
        };
        types += &format!(
            "\t\t<dict>\n\t\t\t<key>NSPrivacyAccessedAPIType</key>\n\t\t\t<string>{}</string>\n\t\t\t<key>NSPrivacyAccessedAPITypeReasons</key>\n\t\t\t<array><string>{reason}</string></array>\n\t\t</dict>\n",
            category.name
        );
        reasons += 1;
    }
    let text = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n\t<key>NSPrivacyTracking</key>\n\t<false/>\n\t<key>NSPrivacyTrackingDomains</key>\n\t<array/>\n\t<key>NSPrivacyCollectedDataTypes</key>\n\t<array/>\n\t<key>NSPrivacyAccessedAPITypes</key>\n\t<array>\n{types}\t</array>\n</dict>\n</plist>\n"
    );
    Ok((text, reasons))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layered_icon_is_a_folder_with_its_icon_json() {
        let root = frost_platform::test_folder().join(format!("frost-layered-icon-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("art/Empty.icon")).unwrap();
        fs::create_dir_all(root.join("art/AppIcon.icon/Assets")).unwrap();
        fs::write(root.join("art/AppIcon.icon/icon.json"), "{}").unwrap();
        let game = root.join("game.toml");
        assert_eq!(layered_icon(&game, "art/AppIcon.icon/").unwrap(), root.join("art/AppIcon.icon"));
        for (named, why) in [("art/Gone.icon", "no such folder"), ("art/Empty.icon", "no icon.json")] {
            let said = layered_icon(&game, named).unwrap_err().to_string();
            assert!(
                said.contains(why) && said.contains("[ios] icon") && said.contains("Icon Composer"),
                "{said}"
            );
        }
        let _ = fs::remove_dir_all(&root);
    }

    fn imports(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn the_privacy_manifest_says_a_reason_for_each_category_the_player_uses() {
        // What the iOS player imports today (`nm -u` of the 2D fixture's, 6 Dec 2026).
        let (text, reasons) =
            manifest(&imports(&["_fstat", "_mach_absolute_time", "_stat", "_write"]), b"").unwrap();
        assert_eq!(reasons, 2);
        for said in [
            "<string>NSPrivacyAccessedAPICategoryFileTimestamp</string>",
            "<array><string>C617.1</string></array>",
            "<string>NSPrivacyAccessedAPICategorySystemBootTime</string>",
            "<array><string>35F9.1</string></array>",
            "<key>NSPrivacyTracking</key>\n\t<false/>",
            "<key>NSPrivacyCollectedDataTypes</key>\n\t<array/>",
        ] {
            assert!(text.contains(said), "{said}: {text}");
        }
        assert!(!text.contains("UserDefaults") && !text.contains("DiskSpace"), "{text}");
        // A variant of a call is the call; a name UIKit is reached by counts as a call.
        let (text, _) = manifest(&imports(&["_lstat$INODE64"]), b"..NSUserDefaults..").unwrap();
        assert!(text.contains("C617.1") && text.contains("CA92.1"), "{text}");
        // Nothing listed: no category, and still a manifest (no tracking, no data).
        let (text, reasons) = manifest(&imports(&["_write"]), b"").unwrap();
        assert_eq!(reasons, 0);
        assert!(text.contains("<key>NSPrivacyAccessedAPITypes</key>\n\t<array>\n\t</array>"), "{text}");
        assert_eq!(
            colour_set(0x15171c),
            r#"{"colors":[{"color":{"color-space":"srgb","components":{"alpha":"1.000","blue":"0x1C","green":"0x17","red":"0x15"}},"idiom":"universal"}],"info":{"author":"xcode","version":1}}"#
        );
        // A call with no true reason refuses the export, naming it.
        assert_eq!(
            store_line(2, "26.5", false, &Release { version: "1.2.0", build: 7, backup: true }),
            "store: privacy manifest written (2 reasons); SDK iOS 26.5; no encryption (ITSAppUsesNonExemptEncryption false); launch screen in the game's background colour; version 1.2.0 build 7; still yours: signing, upload"
        );
        let old = store_line(1, "18.2", true, &Release { version: "1.0", build: 1, backup: true });
        assert!(
            old.contains("(1 reason)")
                && old.contains("SDK iOS 18.2 (App Store Connect takes iOS 26 or later: update Xcode)"),
            "{old}"
        );
        assert!(old.contains("export compliance is yours to answer"), "{old}");
        let refused = manifest(&imports(&["_statfs"]), b"").unwrap_err();
        assert!(refused.contains("`statfs`") && refused.contains("DiskSpace"), "{refused}");
        let refused = manifest(&imports(&["_getattrlist"]), b"").unwrap_err();
        assert!(refused.contains("DiskSpace"), "{refused}");
        let refused = manifest(&imports(&[]), b"activeInputModes").unwrap_err();
        assert!(refused.contains("ActiveKeyboards"), "{refused}");
    }
}
