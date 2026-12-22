//! A game in C# on a phone: its scripts compiled ahead of time by Native AOT into a static
//! library linked into the player, held to `frost run` (which compiles them with the .NET
//! SDK) at the end of the recording, by the world's checksum there and the run's, every
//! world from the start. Built only with the `dotnet` feature; the phone's runtime is a
//! package the export may fetch (`--fetch`) into the test's own cache. `FROST_IOS_TESTS=1`
//! and `FROST_ANDROID_TESTS=1` as for the other phone tests (`../mobile.rs`).
//!
//! And a game Fusion compiles whole, as Fusion's machine code, asked for:
//! `fixtures/csharp/calls`' `fusion.toml` with `FROST_FUSION_NATIVE=1`, its library in the app
//! (`ColdwaveFusion.framework`, `libvenfusion.so`) opened by the player through the door,
//! held to `frost run` by the two checksums alone: it draws a few pixels of shots, which a
//! phone's scaling blends away, so its picture is not judged.

use super::*;

/// Embers in C#, whose `replay` holds its run's checksum at the end of its recording.
const EMBERS: &str = "csharp/embers";
const END: u32 = 2653;

/// One at a time: both compile in the same folder of the cache, and a simulator and an
/// emulator are never up at once.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Embers in C# exported for `target`, held at the end of its recording, its run's
/// checksum the one its `replay` holds.
fn embers(target: &str) -> Exported {
    // What the C# compiler writes, and the package fetched, stay in the build's own folder.
    std::env::set_var("FROST_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache"));
    let embers = exported_with(target, EMBERS, Some(END), &["--fetch"]);
    let replay = fs::read_to_string(fixture(EMBERS).join("game.toml")).unwrap();
    let run = &embers.held.as_ref().unwrap().run;
    assert!(replay.contains(&format!("replay = {{ steps = {END}, checksum = \"{run}\"")), "{run}");
    embers
}

#[test]
fn a_game_in_csharp_plays_to_frost_run_s_checksums_in_the_iphone_simulator() {
    let test = "a_game_in_csharp_plays_to_frost_run_s_checksums_in_the_iphone_simulator";
    if !allowed("FROST_IOS_TESTS", test, "Xcode's iPhone simulator") {
        return;
    }
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let embers = embers("ios");
    let simulator = Simulator::start();
    held_in_the_simulator(&simulator, &embers, Look::Lit);
}

#[test]
fn a_game_in_csharp_plays_to_frost_run_s_checksums_on_android() {
    let test = "a_game_in_csharp_plays_to_frost_run_s_checksums_on_android";
    if !allowed("FROST_ANDROID_TESTS", test, "the Android SDK and NDK and an arm64 emulator") {
        return;
    }
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let embers = embers("android");
    // The scripts' library is held to 16 KB pages as the player is (`store.rs`).
    android::store::play_takes(&embers, &["libfrost_player.so", "libvenscripts.so"], false);
    let _emulator = android::Emulator::start();
    android::held_on_android(&embers, Look::Lit);
}

/// The C# game Fusion has whole, whose `replay` holds its run's checksum at its end.
const CALLS: &str = "csharp/calls";
const CALLS_END: u32 = 180;

/// `fixtures/csharp/calls`' `fusion.toml` exported for `target` as Fusion's machine code,
/// held at the end of its recording. The export must have made Fusion's library and put
/// it in the app: one that went to .NET (a line, and no library) would pass the checksum
/// and prove nothing of Fusion.
fn fusion(target: &str) -> Exported {
    std::env::set_var("FROST_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache"));
    std::env::set_var("FROST_FUSION_NATIVE", "1");
    let calls = exported_project(target, CALLS, "fusion.toml", Some(CALLS_END), &[]);
    std::env::remove_var("FROST_FUSION_NATIVE");
    let project = fs::read_to_string(fixture(CALLS).join("fusion.toml")).unwrap();
    let run = &calls.held.as_ref().unwrap().run;
    assert!(project.contains(&format!("replay = {{ steps = {CALLS_END}, checksum = \"{run}\"")), "{run}");
    fused(target, &calls);
    calls
}

/// Holds that the export put Fusion's library in the app: one that went to .NET (a line,
/// and no library) would pass the checksum and prove nothing of Fusion.
fn fused(target: &str, app: &Exported) {
    let library = match target {
        "ios" => app.app.join("Frameworks/ColdwaveFusion.framework/ColdwaveFusion").is_file(),
        _ => {
            let listed = Command::new("unzip").arg("-l").arg(&app.app).output().unwrap();
            String::from_utf8_lossy(&listed.stdout).contains("lib/arm64-v8a/libvenfusion.so")
        }
    };
    assert!(library, "{}: Fusion's library is not in the app", app.app.display());
}

/// The game `FROST_CSHARP_GAME` names (a port kept outside the engine, which Fusion
/// compiles whole), exported for `target` as Fusion's machine code (asked for), and held
/// at `FROST_CSHARP_STEPS`, or its `replay`'s step, to `frost run`'s checksums, the run's
/// being its `replay`'s. `None` when no game is named.
fn outside(target: &str) -> Option<Exported> {
    let game = std::env::var("FROST_CSHARP_GAME").ok()?;
    std::env::set_var("FROST_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache"));
    let project = fs::read_to_string(&game).unwrap();
    let replay = project.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("replay = { steps = ")?;
        let (steps, rest) = rest.split_once(',')?;
        Some((steps.trim().parse::<u32>().ok()?, rest.split('"').nth(1)?.to_owned()))
    });
    let step = std::env::var("FROST_CSHARP_STEPS").ok().and_then(|steps| steps.parse().ok());
    let step = step.or(replay.as_ref().map(|(steps, _)| *steps)).expect("FROST_CSHARP_STEPS, or a `replay`");
    let (folder, name) = Path::new(&game).parent().zip(Path::new(&game).file_name()).unwrap();
    let folder: &'static str = Box::leak(folder.to_string_lossy().into_owned().into_boxed_str());
    std::env::set_var("FROST_FUSION_NATIVE", "1");
    let app = exported_project(target, folder, &name.to_string_lossy(), Some(step), &[]);
    std::env::remove_var("FROST_FUSION_NATIVE");
    if let Some((held, checksum)) = replay.filter(|(held, _)| *held == step) {
        assert_eq!(
            app.held.as_ref().unwrap().run,
            checksum,
            "{game} at step {held}: the run is its replay's"
        );
    }
    fused(target, &app);
    Some(app)
}

#[test]
fn an_outside_game_fusion_compiles_whole_plays_to_frost_run_s_checksums_in_the_iphone_simulator() {
    let test = "an_outside_game_fusion_compiles_whole_plays_to_frost_run_s_checksums_in_the_iphone_simulator";
    if !allowed("FROST_IOS_TESTS", test, "Xcode's iPhone simulator") {
        return;
    }
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(game) = outside("ios") else {
        return println!("SKIPPED {test}: FROST_CSHARP_GAME names no game");
    };
    let simulator = Simulator::start();
    held_checksums_in_the_simulator(&simulator, &game);
}

#[test]
fn an_outside_game_fusion_compiles_whole_plays_to_frost_run_s_checksums_on_android() {
    let test = "an_outside_game_fusion_compiles_whole_plays_to_frost_run_s_checksums_on_android";
    if !allowed("FROST_ANDROID_TESTS", test, "the Android SDK and NDK and an arm64 emulator") {
        return;
    }
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(game) = outside("android") else {
        return println!("SKIPPED {test}: FROST_CSHARP_GAME names no game");
    };
    android::store::play_takes(&game, &["libfrost_player.so", "libvenfusion.so"], false);
    let _emulator = android::Emulator::start();
    android::held_checksums_on_android(&game);
}

#[test]
fn a_game_fusion_compiled_plays_to_frost_run_s_checksums_in_the_iphone_simulator() {
    let test = "a_game_fusion_compiled_plays_to_frost_run_s_checksums_in_the_iphone_simulator";
    if !allowed("FROST_IOS_TESTS", test, "Xcode's iPhone simulator") {
        return;
    }
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let calls = fusion("ios");
    let simulator = Simulator::start();
    held_checksums_in_the_simulator(&simulator, &calls);
}

#[test]
fn a_game_fusion_compiled_plays_to_frost_run_s_checksums_on_android() {
    let test = "a_game_fusion_compiled_plays_to_frost_run_s_checksums_on_android";
    if !allowed("FROST_ANDROID_TESTS", test, "the Android SDK and NDK and an arm64 emulator") {
        return;
    }
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let calls = fusion("android");
    android::store::play_takes(&calls, &["libfrost_player.so", "libvenfusion.so"], false);
    let _emulator = android::Emulator::start();
    android::held_checksums_on_android(&calls);
}
