//! The doctor on fake machines: a folder of its own with programs that are small shell
//! scripts, the variables a test gives and a GPU a test says. What is held: each line's
//! shape in text and JSON, the 4 KB answer, that a check late is a skip with what to run,
//! and that nothing is changed (no file of the game or the machine, no program asked to
//! do anything but answer).

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use frost_gfx::probe::Adapter;
use frost_platform::slashed;
use serde_json::Value;

use super::env::Gpu;
use super::*;

fn gpu_full() -> Gpu {
    Ok(Adapter {
        name: "Test GPU".into(),
        backend: "Metal".into(),
        kind: "integrated".into(),
        driver: String::new(),
        timestamps: true,
        floats: true,
        msaa4: true,
    })
}

fn gpu_bare() -> Gpu {
    Ok(Adapter {
        name: "Old GPU".into(),
        backend: "Gl".into(),
        kind: "integrated".into(),
        driver: String::new(),
        timestamps: false,
        floats: false,
        msaa4: false,
    })
}

fn gpu_none() -> Gpu {
    Err("no adapter was found".into())
}

/// How long the slow GPU check takes: far past the 0.3 s it is given, so a busy machine
/// cannot make the test's bound (half of it) look like a wait for it.
const SLOW: Duration = Duration::from_secs(10);

fn gpu_slow() -> Gpu {
    std::thread::sleep(SLOW);
    gpu_full()
}

/// A fresh folder for one test.
fn folder(name: &str) -> PathBuf {
    let root = frost_platform::test_folder().join(format!("frost-doctor-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root.canonicalize().unwrap()
}

/// Writes a program: a shell script that notes how it was called in `log`, then runs `body`.
fn program(at: &Path, log: &Path, body: &str) {
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    let name = at.file_name().unwrap().to_string_lossy();
    let script = format!("#!/bin/sh\necho \"{name} $*\" >> \"{}\"\n{body}\n", slashed(log));
    fs::write(at, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(at, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// A machine with nothing on it but `frost` in a download's folder, outside `PATH`.
fn bare(root: &Path, os: &'static str, gpu: fn() -> Gpu) -> Env {
    let log = root.join("log/calls");
    fs::create_dir_all(root.join("log")).unwrap();
    let frost = root.join("machine/download/frost");
    program(&frost, &log, "exit 0");
    let bin = root.join("machine/bin");
    fs::create_dir_all(&bin).unwrap();
    let mut env = Env::fake(frost, vec![bin], os, gpu);
    env.vars.insert("HOME".into(), OsString::from(root.join("machine/home")));
    env.here = root.join("machine");
    // A program just written is slow to start the first time on a busy Mac (the system
    // looks at it): the fake programs are given long enough, and the test's time is not
    // the doctor's.
    env.patience = Duration::from_secs(10);
    env
}

/// A port nothing listens on: adb's server is not running.
fn closed_port() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port().to_string()
}

/// A JDK's home of `version` at `home`: `bin/keytool` and the `release` file that says it.
fn jdk(home: &Path, version: &str) {
    fs::create_dir_all(home.join("bin")).unwrap();
    fs::write(home.join("bin/keytool"), "").unwrap();
    fs::write(home.join("release"), format!("JAVA_VERSION=\"{version}\"\n")).unwrap();
}

/// A Mac with everything: Xcode, simulators, a signing identity, the Android SDK, Java,
/// an emulator, two browsers, Claude Code and Codex, and a roomy disk.
fn full_mac(root: &Path) -> Env {
    let mut env = bare(root, "macos", gpu_full);
    let log = root.join("log/calls");
    let m = root.join("machine");
    let bin = m.join("bin");
    let apps = m.join("Applications");
    let developer = apps.join("Xcode.app/Contents/Developer");
    fs::create_dir_all(&developer).unwrap();
    fs::write(
        apps.join("Xcode.app/Contents/version.plist"),
        "<?xml version=\"1.0\"?><plist><dict><key>CFBundleShortVersionString</key><string>26.1</string></dict></plist>",
    )
    .unwrap();
    for (app, version) in [("Google Chrome.app", "142.0.7444.60"), ("Safari.app", "26.1")] {
        let plist = apps.join(app).join("Contents/Info.plist");
        fs::create_dir_all(plist.parent().unwrap()).unwrap();
        fs::write(&plist, format!("<plist><dict><key>CFBundleShortVersionString</key>\n\t<string>{version}</string></dict></plist>")).unwrap();
    }
    env.apps = vec![apps];
    program(&bin.join("xattr"), &log, "exit 1");
    program(&bin.join("xcode-select"), &log, &format!("echo \"{}\"", slashed(&developer)));
    let simulators = r#"{"runtimes":[{"name":"iOS 26.1","platform":"iOS","isAvailable":true}],"devices":{"com.apple.CoreSimulator.SimRuntime.iOS-26-1":[{"name":"iPhone 17","state":"Booted","isAvailable":true},{"name":"iPhone Air","state":"Shutdown","isAvailable":true}]}}"#;
    program(
        &bin.join("xcrun"),
        &log,
        &format!("case \"$1\" in --sdk) echo 26.1;; simctl) echo '{simulators}';; *) exit 1;; esac"),
    );
    program(
        &bin.join("security"),
        &log,
        "echo '  1) 0123456789ABCDEF \"Apple Development: Secret Person (TEAM123)\"'\necho '     1 valid identities found'",
    );
    program(
        &bin.join("df"),
        &log,
        "echo 'Filesystem 1024-blocks Used Available Capacity Mounted on'\necho '/dev/disk3 999999999 1 524288000 1% /'",
    );
    program(&bin.join("claude"), &log, "echo '2.1.333 (Claude Code)'");
    program(&bin.join("codex"), &log, "echo 'codex-cli 0.167.0'");
    let sdk = m.join("android-sdk");
    for (file, text) in [
        ("build-tools/36.0.0/aapt2", ""),
        ("platforms/android-36/android.jar", ""),
        ("ndk/27.2.12479018/source.properties", "Pkg.Desc = Android NDK\nPkg.Revision = 27.2.12479018\n"),
    ] {
        fs::create_dir_all(sdk.join(file).parent().unwrap()).unwrap();
        fs::write(sdk.join(file), text).unwrap();
    }
    fs::create_dir_all(sdk.join("ndk/27.2.12479018/toolchains/llvm/prebuilt/darwin-x86_64/bin")).unwrap();
    program(
        &sdk.join("platform-tools/adb"),
        &log,
        "echo 'Android Debug Bridge version 1.0.41'\necho 'Version 36.0.0-13206524'",
    );
    program(&sdk.join("emulator/emulator"), &log, "exit 0");
    let java = m.join("jdk");
    jdk(&java, "21.0.5");
    let avd = m.join("home/.android/avd");
    fs::create_dir_all(&avd).unwrap();
    fs::write(avd.join("Pixel_8.ini"), "").unwrap();
    for (name, value) in [
        ("ANDROID_HOME", sdk.into_os_string()),
        ("JAVA_HOME", java.into_os_string()),
        ("FROST_CACHE", m.join("cache").into_os_string()),
        ("ANDROID_ADB_SERVER_PORT", OsString::from(closed_port())),
    ] {
        env.vars.insert(name.into(), value);
    }
    fs::create_dir_all(m.join("cache/ab")).unwrap();
    fs::write(m.join("cache/ab/abcdef"), vec![7; 4096]).unwrap();
    env
}

fn run(env: Env, game: Option<Game>) -> Report {
    let limit = Duration::from_secs(20);
    examine(Arc::new(env), game.map(Arc::new), &Phone::ALL, None, limit)
}

fn line<'a>(report: &'a Report, name: &str) -> &'a Line {
    &report.checks.iter().find(|checked| checked.name == name).unwrap_or_else(|| panic!("no {name}")).line
}

/// Every printed line is a check's (status, name, words), a fix under one, a part's
/// (every part of the table, in its order, after the checks), or the sum.
fn holds_text_shape(report: &Report) {
    let text = text(report);
    let lines: Vec<&str> = text.lines().collect();
    let (sum, rest) = lines.split_last().unwrap();
    assert!(
        sum.starts_with("frost is ready (") || sum.ends_with("explains one") && sum.contains("to fix ("),
        "{sum}"
    );
    let (mut names, mut parts) = (Vec::new(), Vec::new());
    for line in rest {
        if let Some(fix) = line.strip_prefix(&" ".repeat(17)) {
            assert!(!fix.starts_with(' ') && !fix.is_empty(), "a fix line: {line:?}");
            continue;
        }
        let (status, after) = line.split_at(5);
        if status == "part " {
            let said = after[12..].starts_with("here: ") || after[12..].starts_with("not here (");
            assert!(said && names.len() == report.checks.len(), "{line:?}");
            parts.push(after[..12].trim_end());
            continue;
        }
        assert!(["ok   ", "FIX  ", "warn ", "skip "].contains(&status), "{line:?}");
        let name = after[..12].trim_end();
        assert!(!name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '-'), "{line:?}");
        assert!(!after[12..].trim().is_empty(), "{line:?} says nothing");
        names.push(name.to_owned());
    }
    let expected: Vec<&str> = report.checks.iter().map(|checked| checked.name).collect();
    assert_eq!(names, expected);
    assert_eq!(parts, crate::parts::PARTS.iter().map(|part| part.name).collect::<Vec<_>>());
    let fixes = report.checks.iter().filter(|checked| checked.line.status == Status::Fix);
    assert!(
        fixes.clone().all(|checked| checked.line.fix.as_deref().is_some_and(|fix| !fix.is_empty())),
        "every FIX says how"
    );
}

/// The JSON is the same report: its keys, one entry a check, and 4 KB at most.
fn holds_json_shape(report: &Report) -> Value {
    let value = json(report, None);
    let text = value.to_string();
    assert!(text.len() <= ANSWER_BYTES, "{} bytes", text.len());
    let keys: Vec<&str> = value.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["checks", "fixes", "frost", "next", "parts", "ready", "took_ms", "why"]);
    assert_eq!(value["fixes"], report.fixes());
    assert_eq!(value["ready"], report.fixes() == 0);
    let checks = value["checks"].as_array().unwrap();
    assert_eq!(checks.len(), report.checks.len());
    for (check, checked) in checks.iter().zip(&report.checks) {
        assert_eq!(check["name"], checked.name);
        assert_eq!(check["status"], checked.line.status.json());
        assert!(check
            .as_object()
            .unwrap()
            .keys()
            .all(|key| ["name", "status", "said", "fix"].contains(&key.as_str())));
        assert_eq!(check["fix"].is_string(), checked.line.fix.is_some(), "{check}");
    }
    value
}

#[test]
fn a_bare_machine_says_what_to_fix_in_every_line() {
    let root = folder("bare");
    let report = run(bare(&root, "linux", gpu_none), None);
    holds_text_shape(&report);
    holds_json_shape(&report);
    let names: Vec<&str> = report.checks.iter().map(|checked| checked.name).collect();
    let machine: Vec<&str> =
        CHECKS.iter().filter(|check| check.of != Of::Game).map(|check| check.name).collect();
    assert_eq!(names, machine, "no game: the machine's checks, and mcp saying to name one");
    assert_eq!(line(&report, "path").status, Status::Fix);
    assert!(line(&report, "path").fix.as_deref().unwrap().starts_with("export PATH="));
    assert_eq!(line(&report, "gpu").status, Status::Fix);
    assert!(line(&report, "gpu").fix.as_deref().unwrap().contains("Vulkan"));
    assert_eq!(line(&report, "gpu-timing").status, Status::Skip);
    assert_eq!(line(&report, "android-sdk").status, Status::Fix);
    assert_eq!(line(&report, "java").status, Status::Fix);
    for mac in ["quarantine", "xcode", "simulators", "signing"] {
        assert_eq!(line(&report, mac).status, Status::Skip, "{mac} on Linux");
    }
    assert_eq!(line(&report, "mcp").status, Status::Skip);
    assert!(text(&report).lines().last().unwrap().contains("things to fix"));
    // On Windows the line to paste is PowerShell's.
    let report = run(bare(&root, "windows", gpu_none), None);
    assert!(line(&report, "path").fix.as_deref().unwrap().starts_with("$env:Path = \""));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_full_mac_is_ready_and_shows_no_secret() {
    let root = folder("mac");
    let mut env = full_mac(&root);
    // On PATH, as this frost.
    #[cfg(unix)]
    std::os::unix::fs::symlink(&env.program, env.path[0].join("frost")).unwrap();
    env.checkout = None;
    let report = run(env, None);
    holds_text_shape(&report);
    holds_json_shape(&report);
    let said = text(&report);
    for checked in &report.checks {
        let expected = match checked.name {
            // No players and no checkout in a fake download; no C# in a plain build.
            "templates" | "players" => Status::Fix,
            "dotnet" if cfg!(feature = "dotnet") => Status::Fix,
            "dotnet" => Status::Skip,
            "rust" | "emsdk" | "devices" | "mcp" => Status::Skip,
            _ => Status::Ok,
        };
        assert_eq!(checked.line.status, expected, "{}: {:?}\n{said}", checked.name, checked.line);
    }
    assert!(!said.contains("Secret Person") && !said.contains("0123456789ABCDEF"), "{said}");
    assert!(line(&report, "signing").said.contains("not shown"));
    assert!(line(&report, "browser").said.contains("Chrome 142.0.7444.60"), "{said}");
    assert!(line(&report, "simulators").said.contains("iOS 26.1"), "{said}");
    assert!(line(&report, "xcode").said.contains("Xcode 26.1"), "{said}");
    assert!(line(&report, "devices").said.contains("does not start it"), "{said}");
    assert!(line(&report, "disk").said.starts_with("500 GB free on /"), "{said}");
    assert!(line(&report, "agents").said.contains("Claude Code 2.1.333, Codex 0.167.0"), "{said}");
    // adb was asked its version only: with no server running, nothing else.
    let calls = fs::read_to_string(root.join("log/calls")).unwrap();
    let adb: Vec<&str> = calls.lines().filter(|call| call.starts_with("adb ")).collect();
    assert_eq!(adb, ["adb version"], "{calls}");
    assert!(!calls.lines().any(|call| call.starts_with("emulator")), "no emulator is started: {calls}");
    assert!(
        calls
            .lines()
            .filter(|call| call.starts_with("xcrun simctl"))
            .all(|call| call.starts_with("xcrun simctl list")),
        "{calls}"
    );
    let _ = fs::remove_dir_all(&root);
}

/// The `dotnet` line says how a game's C# goes to the web from this machine: interpreted,
/// or compiled ahead of time when .NET's tools for WebAssembly are somewhere, and where.
#[cfg(feature = "dotnet")]
#[test]
fn the_dotnet_line_says_whether_csharp_is_compiled_ahead_of_time_for_the_web_and_with_what() {
    let root = folder("webtools");
    let sdk = root.join("machine/dotnet");
    let shared = sdk.join("shared/Microsoft.NETCore.App");
    fs::create_dir_all(&shared).unwrap();
    let said = |named: Option<&Path>| {
        let mut env = bare(&root, "macos", gpu_full);
        let body = format!(
            "case \"$1\" in --version) echo 11.0.100;; --list-runtimes) echo \"Microsoft.NETCore.App 11.0.0 [{}]\";; esac",
            slashed(&shared)
        );
        program(&root.join("machine/bin/dotnet"), &root.join("log/calls"), &body);
        env.vars.insert("FROST_CACHE".into(), OsString::from(root.join("machine/cache")));
        if let Some(named) = named {
            env.vars.insert("FROST_CSHARP_AOT_PACKS".into(), OsString::from(named));
        }
        let report = run(env, None);
        let line = line(&report, "dotnet");
        assert_eq!(line.status, Status::Ok, "{}", line.said);
        line.said.clone()
    };
    let none = said(None);
    assert!(
        none.starts_with(".NET SDK 11.0.100: games in C# compile; for the web they run interpreted: "),
        "{none}"
    );
    let named = said(Some(&root));
    assert!(
        named.ends_with("(.NET's tools for WebAssembly: the folder FROST_CSHARP_AOT_PACKS names)"),
        "{named}"
    );
    for pack in
        ["Microsoft.NET.Runtime.WebAssembly.Sdk", "Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.osx-arm64"]
    {
        fs::create_dir_all(sdk.join("packs").join(pack)).unwrap();
    }
    let installed = said(None);
    assert!(
        installed.ends_with("for the web they are compiled ahead of time (.NET's tools for WebAssembly: the SDK's `wasm-tools` workload)"),
        "{installed}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn an_ios_sdk_of_27_says_whether_the_app_has_the_scene_life_cycle() {
    // iOS 27 refuses an app built with SDK 27 that has no UIScene life cycle: the
    // doctor says so beside the SDK while the export writes no scene manifest.
    let root = folder("sdk27");
    let env = full_mac(&root);
    let log = root.join("log/calls");
    let simulators = r#"{"runtimes":[],"devices":{}}"#;
    program(
        &root.join("machine/bin/xcrun"),
        &log,
        &format!("case \"$1\" in --sdk) echo 27.1;; simctl) echo '{simulators}';; *) exit 1;; esac"),
    );
    let report = run(env, None);
    let xcode = line(&report, "xcode");
    assert!(xcode.said.contains("iOS SDK 27.1"), "{xcode:?}");
    if crate::export::scenes_adopted() {
        assert_eq!(xcode.status, Status::Ok, "{xcode:?}");
    } else {
        assert_eq!(xcode.status, Status::Warn, "{xcode:?}");
        assert!(xcode.said.contains("UIScene") && xcode.fix.is_some(), "{xcode:?}");
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn java_is_found_where_a_mac_keeps_it_and_the_stub_is_not_java() {
    // No JAVA_HOME, and /usr/libexec/java_home finds nothing.
    let mac = |name: &str| {
        let root = folder(name);
        let mut env = full_mac(&root);
        env.vars.remove("JAVA_HOME");
        (root, env)
    };
    // Only the stub: a keytool on PATH with no JDK around it.
    let (root, env) = mac("java-stub");
    program(
        &root.join("machine/bin/keytool"),
        &root.join("log/calls"),
        "echo 'Unable to locate a Java Runtime.'; exit 1",
    );
    let java = line(&run(env, None), "java").clone();
    let _ = fs::remove_dir_all(&root);
    assert_eq!(java.status, Status::Fix, "{java:?}");
    assert!(java.fix.as_deref().unwrap().contains("brew install openjdk@21"), "{java:?}");
    // Homebrew's kegs, keg-only: the newest of 17 or later, never an older one.
    let (root, mut env) = mac("java-brew");
    let opt = root.join("machine/homebrew/opt");
    jdk(&opt.join("openjdk@11/libexec/openjdk.jdk/Contents/Home"), "11.0.25");
    jdk(&opt.join("openjdk@21/libexec/openjdk.jdk/Contents/Home"), "21.0.5");
    jdk(&opt.join("openjdk@17/libexec/openjdk.jdk/Contents/Home"), "17.0.13");
    env.brew = vec![root.join("machine/homebrew")];
    let java = line(&run(env, None), "java").clone();
    let _ = fs::remove_dir_all(&root);
    assert_eq!(java.status, Status::Ok, "{java:?}");
    assert!(java.said.starts_with("Java 21.0.5 at ") && java.said.ends_with("(Homebrew's)"), "{java:?}");
    assert!(java.said.contains("openjdk@21"), "{java:?}");
    // Android Studio's own, before Homebrew's.
    let (root, mut env) = mac("java-studio");
    jdk(&env.apps[0].join("Android Studio.app/Contents/jbr/Contents/Home"), "21.0.6");
    jdk(&root.join("machine/homebrew/opt/openjdk/libexec/openjdk.jdk/Contents/Home"), "23.0.1");
    env.brew = vec![root.join("machine/homebrew")];
    let java = line(&run(env, None), "java").clone();
    let _ = fs::remove_dir_all(&root);
    assert!(
        java.said.starts_with("Java 21.0.6 at ") && java.said.ends_with("(Android Studio's)"),
        "{java:?}"
    );
}

#[test]
fn an_sdk_with_no_android_16_platform_is_told_which_to_install() {
    // The apk targets Android 16 (API 36) and is linked against a platform at least that
    // new: with Android 15's alone the export refuses (E0535), and the doctor says the fix.
    let root = folder("old-platform");
    let env = full_mac(&root);
    let platforms = root.join("machine/android-sdk/platforms");
    fs::rename(platforms.join("android-36"), platforms.join("android-35")).unwrap();
    let report = run(env, None);
    let sdk = line(&report, "android-sdk");
    assert_eq!(sdk.status, Status::Fix, "{sdk:?}");
    assert!(sdk.said.contains("android-35") && sdk.said.contains("API 36"), "{sdk:?}");
    // This SDK has no sdkmanager, so the fix is Android Studio's.
    assert!(sdk.fix.as_deref().unwrap().ends_with("SDK Platforms: Android 16"), "{sdk:?}");
    assert!(line(&report, "ndk").said.starts_with("NDK 27.2.12479018 at "));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn what_the_gpu_lacks_is_said_with_what_it_means() {
    let root = folder("gpu");
    let report = run(bare(&root, "macos", gpu_bare), None);
    let timing = line(&report, "gpu-timing");
    assert_eq!(timing.status, Status::Warn);
    assert!(timing.said.contains("GPU times are null"), "{timing:?}");
    let targets = line(&report, "gpu-targets");
    assert_eq!(targets.status, Status::Warn);
    assert!(targets.said.contains("render.msaa = 1") && targets.said.contains("half-float"), "{targets:?}");
    assert_eq!(line(&report, "gpu").status, Status::Ok);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_check_that_does_not_answer_in_time_is_skipped_with_what_to_run() {
    let root = folder("late");
    let env = bare(&root, "linux", gpu_slow);
    let started = Instant::now();
    let report = examine(Arc::new(env), None, &Phone::ALL, None, Duration::from_millis(300));
    // Not waited for: what is asked is that the slow check is left, not how fast the
    // machine is (1.2 s against a check of 1.5 s measured the machine).
    assert!(started.elapsed() < SLOW / 2, "{:?}", started.elapsed());
    let gpu = line(&report, "gpu");
    assert_eq!(gpu.status, Status::Skip);
    assert_eq!(gpu.said, "did not answer in 0.3 s: run `frost run GAME.toml --steps 1`");
    assert_eq!(line(&report, "version").status, Status::Ok, "the others answered");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_program_that_hangs_is_stopped() {
    let root = folder("hang");
    let mut env = bare(&root, "linux", gpu_full);
    // By its full path: the fake machine's PATH holds only its own programs, and a bare
    // `sleep` was not found there, so the program ended at once and the test passed only
    // when the shell was too slow to reach that line in 0.2 s.
    program(&env.path[0].join("claude"), &root.join("log/calls"), "/bin/sleep 30");
    env.patience = Duration::from_millis(200);
    let started = Instant::now();
    assert_eq!(env.run("claude", &["--version"]), super::env::Ran::Late);
    // Stopped, not waited for: well under the program's 30 s, whatever the machine's load.
    assert!(started.elapsed() < Duration::from_secs(15), "{:?}", started.elapsed());
    assert_eq!(env.run("nothing-of-the-name", &[]), super::env::Ran::Missing);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_json_answer_fits_4_kb_however_much_is_wrong() {
    let long = |word: &str| format!("{word} ").repeat(80);
    // Every check of a game, each with a long line, and all but a few failing.
    let checks = CHECKS
        .iter()
        .enumerate()
        .map(|(at, check)| Checked {
            name: check.name,
            line: match at % 8 {
                0 => ok(long("fine")),
                _ => fix(long("broken"), long("fix")),
            },
        })
        .collect();
    let report = Report {
        frost: "0.0.1 r999 +csharp +dotnet".into(),
        checks,
        parts: Vec::new(),
        took: Duration::from_millis(1234),
    };
    let value = holds_json_shape(&report);
    assert_eq!(value["ready"], false);
    assert!(value["checks"]
        .as_array()
        .unwrap()
        .iter()
        .all(|check| check["status"] != "ok" || check.get("said").is_none()));
    assert!(value["checks"]
        .as_array()
        .unwrap()
        .iter()
        .all(|check| check["status"] != "fix" || check["fix"].as_str().unwrap().ends_with('…')));
    // A little over: an ok line's words are cut before any is left out.
    let some = Report {
        frost: "0.0.1".into(),
        checks: CHECKS.iter().map(|check| Checked { name: check.name, line: ok(long("fine")) }).collect(),
        parts: Vec::new(),
        took: Duration::ZERO,
    };
    let value = holds_json_shape(&some);
    assert!(
        value["checks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|check| check["said"].as_str().is_some_and(|said| said.ends_with('…'))),
        "{value}"
    );
    let one = Report {
        frost: "0.0.1".into(),
        checks: vec![Checked { name: "gpu", line: ok("Test GPU") }],
        parts: Vec::new(),
        took: Duration::ZERO,
    };
    let why = json(&one, Some(long("why")));
    assert!(why.to_string().len() <= ANSWER_BYTES && why["why"].as_str().unwrap().starts_with("why why"));
    // A short report keeps every word.
    let short = Report {
        frost: "0.0.1".into(),
        checks: vec![Checked { name: "version", line: ok("frost") }],
        parts: Vec::new(),
        took: Duration::ZERO,
    };
    assert_eq!(json(&short, None)["checks"][0]["said"], "frost");
}

/// What a folder holds: each file's bytes and time, each link's target, each folder.
fn snapshot(root: &Path) -> BTreeMap<PathBuf, (Vec<u8>, Option<SystemTime>)> {
    let mut found = BTreeMap::new();
    let mut waiting = vec![root.to_owned()];
    while let Some(folder) = waiting.pop() {
        for entry in fs::read_dir(&folder).unwrap().flatten() {
            let meta = fs::symlink_metadata(entry.path()).unwrap();
            let bytes = match meta.is_file() {
                true => fs::read(entry.path()).unwrap(),
                false => Vec::new(),
            };
            if meta.is_dir() {
                waiting.push(entry.path());
            }
            found.insert(entry.path(), (bytes, meta.modified().ok()));
        }
    }
    found
}

/// Copies a fixture's game to `to`.
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        match path.is_dir() {
            true => copy(&path, &to.join(entry.file_name())),
            false => {
                fs::copy(&path, to.join(entry.file_name())).unwrap();
            }
        }
    }
}

#[test]
fn a_game_is_looked_at_and_nothing_is_changed() {
    let root = folder("game");
    let mut env = full_mac(&root);
    let log = root.join("log/calls");
    // This frost replays a recording as `frost test` would, and says it passes.
    program(&env.program, &log, "echo 'passes'");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let game_folder = root.join("machine/game");
    copy(&fixtures.join("duel"), &game_folder);
    fs::write(
        game_folder.join(".mcp.json"),
        "{\"mcpServers\": {\"frost\": {\"type\": \"stdio\", \"command\": \"frost\", \"args\": [\"mcp\", \"game.toml\"]}}}\n",
    )
    .unwrap();
    env.checkout = None;
    let game = game_at(&env, Path::new("game")).unwrap();
    assert_eq!(game.replay("steps").as_deref(), Some("1200"));
    assert!(game.replay("engine").is_some_and(|engine| engine.starts_with("0.0.1 r")));
    let before = snapshot(&root.join("machine"));
    let report = run(env, Some(game));
    let after = snapshot(&root.join("machine"));
    assert!(
        before == after,
        "the doctor changed {:?}",
        after.keys().filter(|path| before.get(*path) != after.get(*path)).collect::<Vec<_>>()
    );
    holds_text_shape(&report);
    holds_json_shape(&report);
    let said = text(&report);
    assert_eq!(line(&report, "check").status, Status::Ok, "{said}");
    assert_eq!(line(&report, "recording").status, Status::Ok, "{said}");
    assert!(line(&report, "recording").said.starts_with("1200 steps replay"), "{said}");
    assert_eq!(line(&report, "pin").status, Status::Ok, "{said}");
    let mcp = line(&report, "mcp");
    assert_eq!(mcp.status, Status::Fix, "{said}");
    assert!(mcp.said.contains("not an absolute path"), "{said}");
    assert!(mcp.fix.as_deref().unwrap().ends_with("skills --here"), "{said}");
    assert_eq!(line(&report, "skills").status, Status::Warn, "{said}");
    assert_eq!(line(&report, "csharp").status, Status::Skip, "{said}");
    // The replay was played with the cook cache off, and nothing else of frost was run.
    let calls = fs::read_to_string(&log).unwrap();
    let frost: Vec<&str> = calls.lines().filter(|call| call.starts_with("frost ")).collect();
    assert_eq!(frost, [format!("frost test {}", slashed(&root.join("machine/game/game.toml")))], "{calls}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn each_check_is_named_once_and_explained() {
    let mut names: Vec<&str> = CHECKS.iter().map(|check| check.name).collect();
    for check in CHECKS {
        assert!(
            check.name.chars().all(|c| c.is_ascii_lowercase() || c == '-') && check.name.len() < 12,
            "{}",
            check.name
        );
        assert!(check.why.len() > 120 && check.why.ends_with('.'), "{}: {}", check.name, check.why);
        assert!(!check.instead.is_empty());
    }
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), CHECKS.len());
    let wrong = doctor(&["--why".into(), "gpu-timng".into()]).unwrap_err().to_string();
    assert!(wrong.contains("Did you mean \"gpu-timing\"") || wrong.contains("gpu-timing"), "{wrong}");
    let wrong = doctor(&["--colour".into()]).unwrap_err().to_string();
    assert!(wrong.contains("`--colour` is not an option"), "{wrong}");
    let root = folder("why");
    let env = bare(&root, "linux", gpu_bare);
    let report = examine(Arc::new(env), None, &[], Some("gpu-timing"), Duration::from_secs(3));
    assert_eq!(report.checks.len(), 1);
    let explained = explained(named("gpu-timing").unwrap(), &report);
    assert!(explained.contains("why is my GPU time null") && explained.contains("Now: warn"), "{explained}");
    let _ = fs::remove_dir_all(&root);
}

/// The phones' checks, by phone.
fn of_phone(phone: Phone) -> Vec<&'static str> {
    CHECKS.iter().filter(|check| check.of == Of::Phone(phone)).map(|check| check.name).collect()
}

/// A Mac made for the desktop and the web, as a stranger's is: a download's frost on
/// PATH with its templates and players, Xcode, and nothing for Android.
fn no_android(root: &Path) -> Env {
    let mut env = full_mac(root);
    for name in ["ANDROID_HOME", "JAVA_HOME"] {
        env.vars.remove(name);
    }
    fs::remove_dir_all(root.join("machine/home/.android")).unwrap();
    let download = env.program.parent().unwrap().to_owned();
    fs::create_dir_all(download.join("templates")).unwrap();
    fs::create_dir_all(download.join("players")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&env.program, env.path[0].join("frost")).unwrap();
    env.checkout = None;
    env
}

#[test]
fn a_machine_with_no_phone_tools_is_ready_and_says_how_to_look_at_a_phone() {
    let root = folder("nophone");
    let env = Arc::new(no_android(&root));
    let wanted = phones(&env, &[], None);
    assert_eq!(wanted, []);
    let report = examine(env.clone(), None, &wanted, None, Duration::from_secs(20));
    holds_text_shape(&report);
    holds_json_shape(&report);
    let said = text(&report);
    for phone in Phone::ALL {
        for name in of_phone(phone) {
            let line = line(&report, name);
            assert_eq!(line.status, Status::Skip, "{name}\n{said}");
            assert!(line.said.contains(&format!("`frost doctor --{}`", phone.word())), "{said}");
        }
    }
    // A plain build: nothing to fix, so `frost doctor` exits 0 (C# here would want .NET).
    let fixes: Vec<&str> = report
        .checks
        .iter()
        .filter(|checked| checked.line.status == Status::Fix)
        .map(|checked| checked.name)
        .collect();
    let expected: &[&str] = if cfg!(feature = "dotnet") { &["dotnet"] } else { &[] };
    assert_eq!(fixes, expected, "{said}");
    if !cfg!(feature = "dotnet") {
        assert!(said.lines().last().unwrap().starts_with("frost is ready ("), "{said}");
    }
    // Asked for, Android's checks say what to fix, as before; iOS's are still not run.
    let report = examine(env.clone(), None, &[Phone::Android], None, Duration::from_secs(20));
    let said = text(&report);
    for name in ["android-sdk", "adb", "ndk", "java"] {
        assert_eq!(line(&report, name).status, Status::Fix, "{name}\n{said}");
    }
    assert!(report.fixes() >= 4 && said.lines().last().unwrap().contains("things to fix"), "{said}");
    assert!(line(&report, "xcode").said.contains("--ios"), "{said}");
    // One check explained is run, whether its phone is wanted or not.
    let report = examine(env, None, &[], Some("adb"), Duration::from_secs(20));
    assert_eq!(report.checks[0].line.status, Status::Fix, "{report:?}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_game_made_for_a_phone_has_that_phone_looked_at() {
    let root = folder("madefor");
    let mut env = no_android(&root);
    let game = |name: &str, text: &str| {
        let file = root.join(format!("machine/{name}.toml"));
        fs::write(&file, text).unwrap();
        Game::read(&file).unwrap()
    };
    let made_for = |text: &str| {
        let game = game("made", text);
        Phone::ALL.into_iter().filter(|phone| game.made_for(*phone)).collect::<Vec<_>>()
    };
    assert_eq!(made_for("[scene]\n\n[android]\nkeystore = \"../k\"\n"), [Phone::Android]);
    assert_eq!(made_for("[ios]\nlocal_network = \"Find a friend.\"\n"), [Phone::Ios]);
    assert_eq!(made_for("profile = \"phone\" # held upright\n[window]\nwidth = 360\n"), Phone::ALL);
    assert_eq!(made_for("android = { keystore = \"../k\", key = \"k\" }\n"), [Phone::Android]);
    let none: [Phone; 0] = [];
    assert_eq!(made_for("profile = \"web\"\n[web]\ntitle = \"android\"\n"), none);
    assert_eq!(
        made_for("[window]\nprofile = \"phone\"\n# [android]\n"),
        none,
        "a key of a table is not the game's"
    );
    // The game named, else the game in the folder the doctor runs in.
    let named = game("named", "[android]\n");
    assert_eq!(phones(&env, &[], Some(&named)), [Phone::Android]);
    assert_eq!(phones(&env, &[Phone::Ios], Some(&named)), Phone::ALL);
    let here = root.join("machine/here");
    fs::create_dir_all(&here).unwrap();
    fs::write(here.join("game.toml"), "profile = \"phone\"\n").unwrap();
    env.here = here;
    assert_eq!(phones(&env, &[], None), Phone::ALL);
    assert_eq!(phones(&env, &[], Some(&named)), [Phone::Android], "the game named, not the folder's");
    // Its phone's checks are run: with no Android tools, what to fix.
    let wanted = phones(&env, &[], Some(&named));
    let report = examine(Arc::new(env), None, &wanted, None, Duration::from_secs(20));
    assert_eq!(line(&report, "android-sdk").status, Status::Fix, "{}", text(&report));
    assert_eq!(line(&report, "xcode").status, Status::Skip, "{}", text(&report));
    let _ = fs::remove_dir_all(&root);
}
