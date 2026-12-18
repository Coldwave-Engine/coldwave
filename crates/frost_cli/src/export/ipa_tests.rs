//! The `.ipa` made with Apple's own tools on this Mac, signed ad hoc as a Mac with no
//! identity can: a program built for iPhones by `clang`, an app around it, stamped,
//! sealed by `codesign -s -`, zipped by `ditto` and read back. Skipped, saying so, on a Mac
//! without Xcode's iPhone SDK.

use std::fs;
use std::process::Command;

use super::super::{sign, Tools};
use super::*;

#[test]
fn an_ipa_signed_ad_hoc_has_all_a_store_reads_but_the_profile_and_the_signature() {
    let folder = frost_platform::test_folder().join(format!("frost-ipa-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    let app = folder.join("Out/Game.app");
    fs::create_dir_all(&app).unwrap();
    fs::write(folder.join("main.c"), "int main(void) { return 0; }\n").unwrap();
    let built = Command::new("xcrun")
        .args(["-sdk", "iphoneos", "clang", "-arch", "arm64", "-o"])
        .arg(app.join("Game"))
        .arg(folder.join("main.c"))
        .status();
    if !built.is_ok_and(|status| status.success()) {
        println!("SKIPPED: no Xcode iPhone SDK to build a program for iPhones with");
        let _ = fs::remove_dir_all(&folder);
        return;
    }
    let plist = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>Game</string>
<key>CFBundleIdentifier</key><string>com.example.game</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>1.2.0</string>
<key>CFBundleVersion</key><string>7</string>
<key>CFBundleSupportedPlatforms</key><array><string>iPhoneOS</string></array>
<key>MinimumOSVersion</key><string>17.0</string>
<key>UIDeviceFamily</key><array><integer>1</integer></array>
<key>UILaunchScreen</key><dict/>
<key>CFBundleIcons</key><dict><key>CFBundlePrimaryIcon</key><dict><key>CFBundleIconName</key><string>AppIcon</string></dict></dict>
</dict></plist>
"#;
    fs::write(app.join("Info.plist"), plist).unwrap();
    fs::write(app.join("Assets.car"), b"catalog").unwrap();
    fs::write(app.join("PrivacyInfo.xcprivacy"), b"<plist/>").unwrap();
    let tools = Tools::real();
    let ipa = folder.join("Out/Game.ipa");
    let look = |tools: &Tools| inspected(tools, &ipa, ("com.example.game", "1.2.0", 7));
    let state = |met: &[Met], name: &str| {
        met.iter().find(|met| met.name == name).map(|met| (met.ok, met.says.clone()))
    };

    // Before the tools are stamped, the plist says what it lacks.
    sign(&tools, &app, "com.example.game", None, (Some("-"), None)).unwrap();
    zipped(&app, &ipa).unwrap();
    let unstamped = look(&tools);
    let (ok, says) = state(&unstamped, "plist").unwrap();
    assert!(!ok && says.contains("DTPlatformName") && says.contains("DTXcode"), "{says}");

    stamp(&tools, &app).unwrap();
    sign(&tools, &app, "com.example.game", None, (Some("-"), None)).unwrap();
    zipped(&app, &ipa).unwrap();
    let met = look(&tools);
    for name in ["payload", "plist", "app", "platform", "icons", "launch", "privacy"] {
        let (ok, says) = state(&met, name).unwrap();
        assert!(ok, "{name}: {says}");
    }
    assert_eq!(state(&met, "payload").unwrap().1, "Payload/Game.app");
    let (ok, says) = state(&met, "profile").unwrap();
    assert!(!ok && says.contains("no embedded.mobileprovision"), "{says}");
    let (ok, says) = state(&met, "signature").unwrap();
    assert!(!ok && says.contains("signed ad hoc, which no store takes"), "{says}");

    // The project's numbers are the package's, or the check says to build again.
    let other = inspected(&tools, &ipa, ("com.example.game", "1.3.0", 8));
    assert!(!state(&other, "app").unwrap().0);
    // Not a zip at all.
    fs::write(&ipa, b"not a zip").unwrap();
    let (ok, says) = state(&look(&tools), "payload").unwrap();
    assert!(!ok && says.contains("is not a zip"), "{says}");
    let _ = fs::remove_dir_all(&folder);
}
