//! Apple's tools on a fake Mac, as `doctor`'s tests fake one: each program a small shell
//! script that notes how it was called and answers as the real one does. Held: the
//! commands a play runs and their order, the picture fetched back, and the refusals that
//! come before anything is signed or installed.

use std::fs;
use std::path::{Path, PathBuf};

use super::*;

/// A folder of the test's own.
fn folder(name: &str) -> PathBuf {
    let root = frost_platform::test_folder().join(format!("frost-iphone-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root.canonicalize().unwrap()
}

/// Writes a program that notes `NAME ARGS` in `log`, then runs `body`.
fn program(at: &Path, log: &Path, body: &str) -> PathBuf {
    let name = at.file_name().unwrap().to_string_lossy();
    fs::write(at, format!("#!/bin/sh\necho \"{name} $*\" >> \"{}\"\n{body}\n", frost_platform::slashed(log)))
        .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(at, fs::Permissions::from_mode(0o755)).unwrap();
    }
    at.to_owned()
}

/// The value after `flag` among a script's arguments, as shell.
const AFTER: &str = r#"after() { want="$1"; shift; while [ $# -gt 0 ]; do [ "$1" = "$want" ] && { echo "$2"; return; }; shift; done; }"#;

/// A Mac with one iPhone, `0001`, reached by cable; one development identity whose
/// certificate is the bytes `cert`; one profile for `dev.coldwave.pong` that lists the
/// phone. `locked` says whether the phone asks for its passcode.
fn mac(root: &Path, locked: bool) -> (Tools, PathBuf) {
    let log = root.join("calls");
    let bin = root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let devices = r#"{"result":{"devices":[{"connectionProperties":{"pairingState":"paired","tunnelState":"connected","transportType":"wired"},"deviceProperties":{"name":"Ada","osVersionNumber":"27.2","developerModeStatus":"enabled"},"hardwareProperties":{"reality":"physical","marketingName":"iPhone 18 Pro","productType":"iPhone19,2","udid":"0001"}}]}}"#;
    let xcrun = format!(
        r#"{AFTER}
out=$(after --json-output "$@")
case "$2 $3" in
  "list devices") echo '{devices}' > "$out" ;;
  "device info") echo '{{"result":{{"passcodeRequired":{locked}}}}}' > "$out" ;;
  "device install") ;;
  "device process") echo "frost_player: wrote step 30 to /var/mobile/x/Documents/pictures/p.png" ;;
  "device copy") echo PNG > "$(after --destination "$@")" ;;
esac"#
    );
    let identity =
        frost_remote::web_socket::sha1(b"cert").iter().map(|byte| format!("{byte:02X}")).collect::<String>();
    let security = format!(
        r#"{AFTER}
case "$1" in
  find-identity) echo '  1) {identity} "Apple Development: Ada (ABCDE12345)"'; echo '     1 valid identities found' ;;
  cms) cp "$(after -i "$@")" "$(after -o "$@")" ;;
esac"#
    );
    let plutil = format!(
        r#"{AFTER}
case "$1 $2" in
  "-convert xml1") cp "$5" "$4" ;;
  "-extract Entitlements") echo '{{"application-identifier":"TEAM000001.dev.coldwave.pong","get-task-allow":true}}' ;;
  "-extract ProvisionedDevices") echo '["0001"]' ;;
  "-extract DeveloperCertificates.0") echo Y2VydA== ;;
  "-extract Name") echo 'Pong dev' ;;
  "-extract TeamIdentifier.0") echo TEAM000001 ;;
  "-extract ExpirationDate") echo 2099-01-01T00:00:00Z ;;
  "-extract CFBundleIdentifier") echo dev.coldwave.pong ;;
  *) exit 1 ;;
esac"#
    );
    let home = root.join("home");
    let kept = home.join("Library/Developer/Xcode/UserData/Provisioning Profiles");
    fs::create_dir_all(&kept).unwrap();
    fs::write(kept.join("pong.mobileprovision"), "a profile").unwrap();
    let tools = Tools {
        xcrun: program(&bin.join("xcrun"), &log, &xcrun),
        security: program(&bin.join("security"), &log, &security),
        plutil: program(&bin.join("plutil"), &log, &plutil),
        codesign: program(&bin.join("codesign"), &log, ""),
        home,
    };
    (tools, log)
}

/// An app as `frost export ios --device` writes one, with a framework inside.
fn exported(root: &Path) -> PathBuf {
    let app = root.join("out/pong.app");
    fs::create_dir_all(app.join("Frameworks/Scripts.framework")).unwrap();
    fs::write(app.join("Info.plist"), "plist").unwrap();
    app
}

/// The calls the fake programs noted, each its program and first words, as `xcrun devicectl
/// device install`.
fn calls(log: &Path) -> Vec<String> {
    let text = fs::read_to_string(log).unwrap_or_default();
    text.lines()
        .map(|line| {
            let words: Vec<&str> = line.split(' ').collect();
            let take = if words[0] == "xcrun" { 4 } else { 2 };
            words[..take.min(words.len())].join(" ")
        })
        .collect()
}

#[test]
fn a_play_signs_what_is_inside_first_installs_starts_and_fetches_the_picture() {
    let root = folder("play");
    let (tools, log) = mac(&root, false);
    let app = exported(&root);
    let args: Vec<String> = ["--picture-at", "30", "--out", "p.png"].map(String::from).to_vec();
    app_play(&tools, &app, &args);
    let said = calls(&log);
    let order = [
        "xcrun devicectl list devices",
        "xcrun devicectl device info",
        "security find-identity",
        "security cms",
        "codesign --force",
        "codesign --force",
        "xcrun devicectl device install",
        "xcrun devicectl device process",
        "xcrun devicectl device copy",
    ];
    let mut at = said.iter();
    for wanted in order {
        assert!(at.any(|call| call == wanted), "{wanted} is not where it belongs in {said:#?}");
    }
    let text = fs::read_to_string(&log).unwrap();
    let launch = text.lines().find(|line| line.contains("process launch")).unwrap();
    assert!(launch.ends_with("--device 0001 dev.coldwave.pong --picture-at 30 --out p.png"), "{launch}");
    let codesigned: Vec<&str> = text.lines().filter(|line| line.starts_with("codesign")).collect();
    assert!(codesigned[0].ends_with("Frameworks/Scripts.framework"), "{codesigned:?}");
    assert!(
        codesigned[1].contains("--entitlements") && codesigned[1].ends_with("out/pong.app"),
        "{codesigned:?}"
    );
    let copy = text.lines().find(|line| line.contains("copy from")).unwrap();
    assert!(copy.contains("--domain-type appDataContainer --domain-identifier dev.coldwave.pong"), "{copy}");
    assert!(copy.contains("--source Documents/pictures/p.png"), "{copy}");
    assert_eq!(fs::read_to_string(root.join("out/p.png")).unwrap(), "PNG\n", "the picture is beside the app");
    assert_eq!(fs::read_to_string(app.join("embedded.mobileprovision")).unwrap(), "a profile");
    let _ = fs::remove_dir_all(&root);
}

fn app_play(tools: &Tools, app: &Path, args: &[String]) {
    let mut words = vec![app.to_string_lossy().into_owned(), "--".into()];
    words.extend(args.iter().cloned());
    super::app(tools, &words).unwrap();
}

#[test]
fn a_locked_phone_is_refused_before_anything_is_signed_or_installed() {
    let root = folder("locked");
    let (tools, log) = mac(&root, true);
    let app = exported(&root);
    let why = play(&tools, &app, "dev.coldwave.pong", None, (None, None), &[]).unwrap_err().to_string();
    assert!(why.contains("Ada is locked: unlock it"), "{why}");
    let said = calls(&log);
    assert!(!said.iter().any(|call| call.starts_with("codesign") || call.contains("install")), "{said:?}");
    assert!(!app.join("embedded.mobileprovision").exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_phones_are_read_from_devicectl_and_a_mac_with_no_xcode_has_none() {
    let root = folder("listed");
    let (tools, _) = mac(&root, false);
    let phones = iphones(&tools);
    assert_eq!(phones.len(), 1);
    assert_eq!((phones[0].name.as_str(), phones[0].link, phones[0].reach), ("Ada", "usb", Reach::Ready));
    let rows = rows(&phones);
    assert_eq!(
        rows[0],
        serde_json::json!({"kind": "ios", "name": "Ada", "udid": "0001", "model": "iPhone 18 Pro",
            "product": "iPhone19,2", "os": "27.2", "link": "usb", "state": "ready"})
    );
    let none = Tools { xcrun: root.join("no-such-xcrun"), ..tools };
    assert!(iphones(&none).is_empty());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn only_a_picture_s_name_alone_is_fetched() {
    let words = |text: &str| text.split(' ').map(String::from).collect::<Vec<_>>();
    assert_eq!(picture_asked(&words("--picture-at 30 --out p.png")), Some("p.png"));
    assert_eq!(picture_asked(&words("--hold 60")), None);
    assert_eq!(picture_asked(&words("--picture-at 30 --out /tmp/p.png")), None);
    assert_eq!(picture_asked(&words("--picture-at 30 --out .p.png")), None);
}
