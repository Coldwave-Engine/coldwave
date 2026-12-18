//! What Google Play asks of an apk, read from the apk with Android's own tools, and
//! Android's Back.
//!
//! The first test needs no phone: it exports games and asks the SDK's `aapt2` which
//! Android the apk targets and what its manifest says, the SDK's `zipalign` whether the
//! apk is aligned for 16 KB pages (`zipalign -c -P 16 -v 4`), and the NDK's `llvm-readelf`
//! how each library in it is aligned (`llvm-readelf -lW`: every `LOAD` at `0x4000`). It
//! runs with `FROST_ANDROID_APK_TESTS=1`, which needs the SDK, the NDK and the Rust target
//! and no emulator, and with `FROST_ANDROID_TESTS=1`.
//!
//! The second presses Back on the emulator (`adb shell input keyevent KEYCODE_BACK`): a
//! game that binds the key named `Back` hears it and stays; one that does not is left by
//! the system (its activity finished, or on a system that keeps it, sent to the
//! background), which is said, and starts again. On an Android that reads
//! `android:enableOnBackInvokedCallback` (13 and later) it also shows what the export's
//! manifest is for: the same bound game in an apk that says `true`, which is what the
//! system takes an app targeting Android 16 to say on Android 16 when it says nothing,
//! is not sent the key.

use super::*;

/// The newest folder of `folder` in the SDK that has `holds`.
fn newest(folder: &str, holds: &str) -> PathBuf {
    let number = |path: &PathBuf| {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        name.split(|letter: char| !letter.is_ascii_digit())
            .filter_map(|part| part.parse().ok())
            .collect::<Vec<u32>>()
    };
    let found = fs::read_dir(sdk().unwrap().join(folder)).unwrap().flatten().map(|entry| entry.path());
    found.filter(|path| path.join(holds).exists()).max_by_key(number).unwrap()
}

/// What a tool printed, which must succeed.
fn printed(tool: &Path, args: &[&str]) -> String {
    let ran = Command::new(tool).args(args).output().unwrap();
    let said = String::from_utf8_lossy(&ran.stdout).into_owned();
    assert!(
        ran.status.success(),
        "{} {args:?}: {said}{}",
        tool.display(),
        String::from_utf8_lossy(&ran.stderr)
    );
    said
}

/// The NDK's `llvm-readelf`: `ANDROID_NDK_HOME`'s, else the newest NDK's of the SDK.
fn readelf() -> PathBuf {
    let ndk = std::env::var_os("ANDROID_NDK_HOME").map(PathBuf::from).filter(|ndk| ndk.is_dir());
    let ndk = ndk.unwrap_or_else(|| newest("ndk", "toolchains"));
    let hosts = fs::read_dir(ndk.join("toolchains/llvm/prebuilt")).unwrap().flatten();
    let found = hosts.map(|host| host.path().join("bin/llvm-readelf")).find(|tool| tool.is_file());
    found.expect("the NDK has llvm-readelf")
}

/// Requires of an exported apk what Google Play asks, by the tools' own word, and prints
/// what each said: it targets Android 16 (API 36); it is aligned for 16 KB pages; each of
/// `libraries` has every loaded segment aligned to 16 KB. And what the manifest says of
/// the app: a game, and Back answered on purpose (`back`: the game binds it, so the app
/// is sent the key).
pub(crate) fn play_takes(apk: &Exported, libraries: &[&str], back: bool) {
    let tools = newest("build-tools", "aapt2");
    let file = apk.app.to_string_lossy().into_owned();
    let badging = printed(&tools.join("aapt2"), &["dump", "badging", &file]);
    let target = badging.lines().find(|line| line.starts_with("targetSdkVersion")).unwrap_or("(none)");
    println!("{}: aapt2 dump badging: {target}", apk.name);
    assert_eq!(target, "targetSdkVersion:'36'", "{badging}");
    // The player draws with Vulkan alone, so the apk requires Vulkan 1.1 (0x401000), and Play
    // offers it to no phone without it.
    let vulkan =
        badging.lines().find(|line| line.contains("android.hardware.vulkan.version")).unwrap_or("(none)");
    println!("{}: aapt2 dump badging: {}", apk.name, vulkan.trim());
    assert_eq!(
        vulkan.trim(),
        "uses-feature: name='android.hardware.vulkan.version' version='4198400'",
        "{badging}"
    );

    let manifest =
        printed(&tools.join("aapt2"), &["dump", "xmltree", &file, "--file", "AndroidManifest.xml"]);
    let said = |name: &str| {
        let line = manifest.lines().find(|line| line.contains(&format!(":{name}(")));
        line.unwrap_or_else(|| panic!("the manifest has no {name}:\n{manifest}")).trim().to_owned()
    };
    let (category, invoked) = (said("appCategory"), said("enableOnBackInvokedCallback"));
    println!("{}: aapt2 dump xmltree: {category}\n{}: aapt2 dump xmltree: {invoked}", apk.name, apk.name);
    // `game` is 0 among `appCategory`'s values.
    assert!(category.ends_with("=0"), "{category}");
    assert!(invoked.ends_with(if back { "=false" } else { "=true" }), "{invoked}");

    // The apk stores its libraries uncompressed on 16 KB boundaries, loaded from it in
    // place: zipalign says `(OK)` of each, where it said `(OK - compressed)` of a
    // compressed one whatever its place. The segments' own 16 KB are llvm-readelf's below
    // and the export's, which refuses a library that is not (E0553, E0555).
    let aligned = printed(&tools.join("zipalign"), &["-c", "-P", "16", "-v", "4", &file]);
    for line in aligned.lines().filter(|line| line.contains(".so ") || line.starts_with("Verification")) {
        println!("{}: zipalign -c -P 16 -v 4: {}", apk.name, line.trim());
    }
    assert!(aligned.contains("Verification successful"), "{aligned}");
    for line in aligned.lines().filter(|line| line.contains(".so ")) {
        assert!(line.trim_end().ends_with("(OK)"), "a library stored on 16 KB: {line}");
    }

    for library in libraries {
        let inside = format!("lib/arm64-v8a/{library}");
        let taken = Command::new("unzip").args(["-p", &file, &inside]).output().unwrap();
        assert!(taken.status.success() && !taken.stdout.is_empty(), "the apk has no {inside}");
        assert!(aligned.contains(&inside), "zipalign did not look at {inside}:\n{aligned}");
        let out = apk.folder.join(library);
        fs::write(&out, taken.stdout).unwrap();
        let headers = printed(&readelf(), &["-lW", &out.to_string_lossy()]);
        let loads: Vec<&str> = headers.lines().filter(|line| line.trim_start().starts_with("LOAD")).collect();
        for load in &loads {
            println!("{}: llvm-readelf -lW {library}: {}", apk.name, load.trim());
        }
        assert!(!loads.is_empty(), "{headers}");
        for load in loads {
            assert!(
                load.trim_end().ends_with(" 0x4000"),
                "{library} has a segment not aligned to 16 KB: {load}"
            );
        }
        let _ = fs::remove_file(out);
    }
}

#[test]
fn an_exported_apk_targets_android_16_and_its_libraries_are_aligned_to_16_kb() {
    let test = "an_exported_apk_targets_android_16_and_its_libraries_are_aligned_to_16_kb";
    let apks = std::env::var_os("FROST_ANDROID_APK_TESTS").is_some_and(|value| value == "1");
    if !apks
        && !allowed(
            "FROST_ANDROID_TESTS",
            test,
            "the Android SDK and NDK (FROST_ANDROID_APK_TESTS=1 runs it with no emulator)",
        )
    {
        return;
    }
    let _device = DEVICE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    // A 2D game, a 3D game with physics (the largest player), and one that binds Back.
    for (name, back) in [("2d", false), ("wheels", false), ("back", true)] {
        let apk = exported("android", name, None);
        play_takes(&apk, &["libfrost_player.so"], back);
        println!("{name}: the apk is {} bytes", fs::metadata(&apk.app).unwrap().len());
    }
}

/// The lines the player prints in the next `seconds`.
fn said_in(lines: &Receiver<String>, seconds: u64) -> Vec<String> {
    let until = Instant::now() + Duration::from_secs(seconds);
    let mut said = Vec::new();
    while let Ok(line) = lines.recv_timeout(until.saturating_duration_since(Instant::now())) {
        said.push(line);
    }
    said
}

fn press_back() {
    adb_says(&["shell", "input", "keyevent", "KEYCODE_BACK"]);
}

/// A game that binds Back (`fixtures/back`: its `pause` action), in the apk as exported:
/// each press of Back reaches the game as its action (`back N paused`, `back N
/// playing`), and the game stays where it is: the same process, never away.
fn a_bound_back_reaches_the_game(game: &Exported) {
    let lines = android_launch(&game.app, &game.id, "");
    // After the splash: a key pressed while it shows is not the game's.
    line_with(&lines, "first picture", 60);
    let pid = pid_of(&game.id).expect("the game runs");
    press_back();
    let first = line_with(&lines, "back 1 ", 30);
    assert!(first.contains("back 1 paused"), "{first}");
    std::thread::sleep(Duration::from_secs(1));
    press_back();
    let second = line_with(&lines, "back 2 ", 30);
    assert!(second.contains("back 2 playing"), "{second}");
    let after = said_in(&lines, 3);
    let left = after.iter().find(|line| line.contains("away at step") || line.contains("the system says"));
    assert_eq!(left, None, "the game was sent away by a Back it binds");
    assert_eq!(pid_of(&game.id).as_deref(), Some(&pid[..]), "{}: the game's process", game.id);
    android_stop(&game.id);
    println!(
        "{}: Back pressed twice reached the game as its `pause` and it stayed (process {pid})",
        game.name
    );
}

/// The same game in an apk whose manifest says `enableOnBackInvokedCallback="true"`, on
/// an Android that reads it (13 and later): the system answers Back itself and the game
/// is sent away, on every API level. This is what an app targeting Android 16 gets on
/// Android 16 when its manifest says nothing, and why the export writes `false` for a game
/// that binds Back.
///
/// Whether the game also hears the key is not held (decided 6 Dec): on API 36 a Back
/// injected by `adb shell input keyevent` sometimes reaches the activity's input queue as
/// well (3 of 5 presses on coldwave36, the game sent away all 5 times), which a person's
/// swipe does not do, and `adb` cannot inject a real back swipe over an immersive window,
/// so a release wants one pass by hand on a phone. What is held is what a player sees: the
/// game goes away, and the game hears one press once at most. Whether one press is both
/// the game's `pause` and a finish of the activity is not held (decided 7 Dec): on
/// API 36 adb's injected key is, 5 of 5, and a person's swipe is not delivered twice so;
/// the pairing the export ships (Back bound, `enableOnBackInvokedCallback="false"`) is held
/// to the game staying and acting once, above.
fn a_bound_back_is_not_sent_where_the_system_answers_it(game: &Exported, predictive: &Path, android: u32) {
    let lines = android_launch(predictive, &game.id, "");
    line_with(&lines, "first picture", 60);
    press_back();
    let after = said_in(&lines, 8);
    let away = after.iter().any(|line| line.contains("away at step"));
    assert!(away, "Android {android}: the system answers Back, but the game was not sent away: {after:?}");
    let heard = after.iter().any(|line| line.contains("back 1 "));
    let twice = after.iter().any(|line| line.contains("back 2 "));
    assert!(!twice, "Android {android}: one press of Back was acted on twice: {after:?}");
    android_stop(&game.id);
    println!(
        "{}: Android (API {android}), manifest says the system answers Back: the game was sent away{}",
        game.name,
        if heard { " (adb's key reached the game too, as on API 36; not acted on twice)" } else { "" }
    );
}

/// A game that binds no Back (`fixtures/2d`), as exported: Back is the system's, which
/// leaves the game. Which way is said: its activity finished (seen on Android 14), and
/// started again the game begins again; or sent to the background, and started again it
/// is back at the step it left at, in the same process.
fn an_unbound_back_is_the_system_s(game: &Exported, android: u32) {
    let lines = android_launch(&game.app, &game.id, "");
    line_with(&lines, "first picture", 60);
    let pid = pid_of(&game.id).expect("the game runs");
    press_back();
    let away = step_of(&line_with(&lines, "frost_player: away at step", 30));
    let after = said_in(&lines, 5);
    let destroyed = after.iter().any(|line| line.contains("the system says destroy"));
    let activity = format!("{}/com.google.androidgamesdk.GameActivity", game.id);
    adb_says(&["shell", "am", "start", "-n", &activity]);
    match destroyed {
        true => {
            line_with(&lines, "frost_player: safe area", 60);
            println!("{}: Android (API {android}): Back, unbound, finished the activity at step {away}; started again, the game began again", game.name);
        }
        false => {
            let back = step_of(&line_with(&lines, "frost_player: back at step", 30));
            assert_eq!(back, away, "nothing is stepped while away");
            assert_eq!(pid_of(&game.id).as_deref(), Some(&pid[..]), "{}: the game's process", game.id);
            println!("{}: Android (API {android}): Back, unbound, sent the game to the background at step {away} (not finished); started again it went on from there (process {pid})", game.name);
        }
    }
    android_stop(&game.id);
}

#[test]
fn back_is_the_game_s_when_it_binds_it_and_the_system_s_when_not_on_android() {
    let test = "back_is_the_game_s_when_it_binds_it_and_the_system_s_when_not_on_android";
    if !allowed("FROST_ANDROID_TESTS", test, "the Android SDK and NDK and an arm64 emulator") {
        return;
    }
    let _device = DEVICE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let bound = exported("android", "back", None);
    play_takes(&bound, &["libfrost_player.so"], true);
    // Made from the parts the export just left, before the next export takes the folder.
    let predictive = relinked(&bound, "predictive", &|manifest| {
        let says =
            manifest.replace("enableOnBackInvokedCallback=\"false\"", "enableOnBackInvokedCallback=\"true\"");
        assert_ne!(says, manifest, "the manifest of a game that binds Back does not opt out");
        says
    });
    let unbound = exported("android", "2d", None);
    // Pause keys of the game's own and no Back: Back is added to them, so the apk
    // opts out of the system's answer as for a game that binds Back.
    let rebound = exported_project("android", "back", "rebound.toml", None, &[]);
    play_takes(&rebound, &["libfrost_player.so"], true);
    let _emulator = Emulator::start();
    let android: u32 = adb_says(&["shell", "getprop", "ro.build.version.sdk"]).trim().parse().unwrap();
    a_bound_back_reaches_the_game(&bound);
    a_bound_back_reaches_the_game(&rebound);
    match android >= 33 {
        true => a_bound_back_is_not_sent_where_the_system_answers_it(&bound, &predictive, android),
        false => println!(
            "Android (API {android}) is before 13, which does not read enableOnBackInvokedCallback: not run"
        ),
    }
    an_unbound_back_is_the_system_s(&unbound, android);
}
