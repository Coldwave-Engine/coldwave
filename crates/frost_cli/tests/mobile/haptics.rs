//! Haptics on a phone's own system: `fixtures/haptics` asks for all six kinds, and its
//! player held at the end of its recording has `frost run`'s world and run there, so every
//! call into the system came back. Android also lists each one among its vibrations; the
//! simulator's errors for the app are printed. Neither has anything to buzz with: what a
//! kind feels like, a hand on a real phone says (the commands are in the fixture's project
//! file).

use super::*;

/// The end of the recording: each kind in its turn, the switch turned off and on again, and
/// a touch, which makes seven.
const END: u32 = 460;
const ASKED: usize = 7;

#[test]
fn the_six_haptics_return_in_the_iphone_simulator() {
    let test = "the_six_haptics_return_in_the_iphone_simulator";
    if !allowed("FROST_IOS_TESTS", test, "Xcode's iPhone simulator") {
        return;
    }
    let haptics = exported("ios", "haptics", Some(END));
    let simulator = Simulator::start();
    held_in_the_simulator(&simulator, &haptics, Look::Flat);
    println!("{}", errors_of(&simulator.udid, haptics.name));
}

#[test]
fn the_six_haptics_return_on_android() {
    let test = "the_six_haptics_return_on_android";
    if !allowed("FROST_ANDROID_TESTS", test, "the Android SDK and NDK and an arm64 emulator") {
        return;
    }
    let _device = android::DEVICE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let haptics = exported("android", "haptics", Some(END));
    let _emulator = android::Emulator::start();
    android::held_on_android(&haptics, Look::Flat);
    let vibrations = android::adb_says(&["shell", "dumpsys", "vibrator_manager"]);
    let ours: Vec<&str> = vibrations.lines().filter(|line| line.contains(&haptics.id)).collect();
    println!("the system's vibrations for {}:\n{}", haptics.id, ours.join("\n"));
    assert!(ours.len() >= ASKED, "{ASKED} were asked for, and Android lists {}", ours.len());
}
