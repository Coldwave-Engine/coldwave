//! An activity the system destroys under a running game, on the emulator: the developer
//! option that keeps no activities, and a setting changed that the apk's manifest does
//! not say the app takes itself. The game's loop hears it and ends
//! (`frost_platform/src/android_window.rs`), and the game starts again with the next
//! activity; before, with `winit`'s loop, which does not pass it on, the system waited
//! for the loop for ever and said the app is not responding.

use super::*;

/// The number `android.app.IActivityManager` gives `setAlwaysFinish` on each API it is
/// known for (read from that image's `framework.jar` with `dexdump`,
/// `IActivityManager$Stub.TRANSACTION_setAlwaysFinish`: 43 on API 34, 44 on API 36).
/// The switch has no command: writing the setting alone (`settings put global
/// always_finish_activities 1`) changes nothing until the device starts again, since the
/// activity manager reads it once (tried: the activity stayed). The call sets both.
const SET_ALWAYS_FINISH: [(&str, &str); 2] = [("34", "43"), ("36", "44")];

/// The device's API level.
fn api() -> String {
    adb_says(&["shell", "getprop", "ro.build.version.sdk"]).trim().to_owned()
}

/// The number of the call on this device's API, if it is known.
fn set_always_finish() -> Option<&'static str> {
    let api = api();
    SET_ALWAYS_FINISH.iter().find(|(known, _)| *known == api).map(|(_, number)| *number)
}

/// The developer option "Don't keep activities", on while this lives and put back when
/// it is dropped, which a test that panics does too.
pub(super) struct KeepNone {
    /// What the setting said before.
    was: String,
    /// The call's number on this device, kept so that putting it back asks nothing.
    number: &'static str,
}

impl KeepNone {
    pub(super) fn said() -> String {
        adb_says(&["shell", "settings", "get", "global", "always_finish_activities"]).trim().to_owned()
    }

    /// Switches it on (`"1"`) or off (`"0"`) by the call's number on this device's API.
    pub(super) fn call(on: &str) {
        let number =
            set_always_finish().unwrap_or_else(|| panic!("no number for setAlwaysFinish on API {}", api()));
        adb_says(&["shell", "service", "call", "activity", number, "i32", on]);
    }

    /// Switches it on. `None`, with the reason printed, on a device it cannot be
    /// switched on for: an Android whose call's number is not known, or an `adb` that
    /// is not root.
    fn on() -> Option<Self> {
        let (Some(number), true) = (set_always_finish(), rooted()) else {
            let known: Vec<&str> = SET_ALWAYS_FINISH.iter().map(|(api, _)| *api).collect();
            println!(
                "SKIPPED the activities that are not kept: the device is API {}, and the call that \
                 switches the option on is known for API {} as root",
                api(),
                known.join(" and ")
            );
            return None;
        };
        let keep = Self { was: Self::said(), number };
        Self::call("1");
        // The call writes the setting too: another call would not have.
        assert_eq!(Self::said(), "1", "the option was not switched on");
        Some(keep)
    }
}

impl Drop for KeepNone {
    fn drop(&mut self) {
        // Nothing here may panic: this also runs while a failed test unwinds.
        if self.was != "1" {
            let _ = adb().args(["shell", "service", "call", "activity", self.number, "i32", "0"]).output();
        }
    }
}

/// Waits until a just-booted emulator has done what it does once it is up. The boot
/// property says the system is up; for some seconds more it applies its theme's overlays,
/// and each one (a configuration change of the assets' paths, `Config changes=80000000`
/// in the log, which no manifest can say an app takes) destroys every activity there is
/// and makes it again. A game started in those seconds was ended and started again by
/// the system before it had a window, so its save counted two launches after one
/// (on API 34 the last such change came 2.5 s after the property, and always
/// before this line of the activity manager). `said` words a failure with the
/// emulator's own last lines.
pub(super) fn settled(said: &dyn Fn(&str) -> String) {
    let done = "Finished processing BOOT_COMPLETED";
    let until = Instant::now() + Duration::from_secs(120);
    loop {
        let log = adb().args(["logcat", "-d", "-s", "ActivityManager:I"]).output().unwrap();
        if String::from_utf8_lossy(&log.stdout).contains(done) {
            return;
        }
        let late = format!("the activity manager did not say `{done}` in 120 seconds");
        assert!(Instant::now() < until, "{}", said(&late));
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// Space, tapped twenty times: Tally counts while it is held and saves each new best in
/// the step it is reached, so the save is being written when what follows happens. Only
/// once the run plays ([`playing`]): under the splash the game is not stepped, and a key
/// pressed and let go there is in no step.
fn count() {
    let mut keys = vec!["shell", "input", "keyevent"];
    keys.extend(["KEYCODE_SPACE"; 20]);
    adb_says(&keys);
}

/// Waits for a run's splash to end: `playing` is said once a run, when it does.
fn playing(lines: &Receiver<String>) {
    line_with(lines, "frost_player: playing", 60);
}

/// Tally's profile slot as its file has it: launches and best. Read as root.
fn profile(tally: &Exported) -> (u32, u32) {
    let file = format!("/data/data/{0}/files/.local/share/{0}/saves/profile.toml", tally.id);
    let said = adb_says(&["shell", "cat", &file]);
    let number = |name: &str| {
        let line = said.lines().find_map(|line| line.strip_prefix(&format!("{name} = ")));
        line.and_then(|number| number.trim().parse().ok())
    };
    match (number("launches"), number("best")) {
        (Some(launches), Some(best)) => (launches, best),
        _ => panic!("{file} is not a whole save:\n{said}"),
    }
}

/// What the system and the player said since the app was last started (the log is emptied
/// then): each start of its process and activity, each change of the configuration, each
/// end, for a count of launches that is not the one expected.
fn told(package: &str) -> String {
    let log = adb()
        .args(["logcat", "-d", "-s", "ActivityManager:*", "ActivityTaskManager:*", "frost_player:I"])
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&log.stdout).into_owned();
    let said = |line: &&str| {
        line.contains(package) || line.contains("Config changes") || line.contains("frost_player:")
    };
    log.lines().filter(said).collect::<Vec<_>>().join("\n")
}

/// What the player says once its `main` has returned for a destroyed activity: the
/// session is dropped by then, and its saves written.
const ENDED: &str = "frost_player: the activity was destroyed; the game ended";

/// With no activity kept, a game sent to the background has its activity destroyed at
/// once. The game ends there with its save whole, with no crash and no "not
/// responding", and coming back starts it again from its save, in the process the
/// system kept: six times over, with nothing of a run left behind in it.
fn a_game_whose_activity_is_not_kept_ends_with_its_save_and_starts_again(tally: &Exported) {
    let Some(_none_kept) = KeepNone::on() else { return };
    let mut lines = android_launch(&tally.app, &tally.id, "");
    line_with(&lines, "frost_player: safe area", 60);
    let first = pid_of(&tally.id).expect("the game runs");
    let (mut best, mut held) = (0, Vec::new());
    for launch in 1..=6 {
        let pid = pid_of(&tally.id).expect("the game runs");
        playing(&lines);
        // Counted once the run plays, a second after: counted two seconds after the safe
        // area, as before, a run was under its splash or just past it, and held 121 or 126
        // descriptors at launch 2 as it was one or the other.
        if [2, 4, 6].contains(&launch) {
            std::thread::sleep(Duration::from_secs(1));
            held.push(Holds::of(&tally.id, &pid));
        }
        count();
        adb_says(&["shell", "input", "keyevent", "KEYCODE_HOME"]);
        let away = step_of(&line_with(&lines, "frost_player: away at step", 30));
        line_with(&lines, ENDED, 30);
        no_crash(&tally.id);
        let (launches, reached) = profile(tally);
        assert_eq!(launches, launch, "the save after launch {launch}; the system said:\n{}", told(&tally.id));
        assert!(reached >= 1 && reached >= best, "launch {launch}: the best was {best} and is {reached}");
        best = reached;
        println!(
            "{}: launch {launch} (process {pid}) ended at step {away} with a best of {best}",
            tally.name
        );
        // Back, as a person's tap on its icon: the system makes the activity again.
        lines = android_start(&tally.id, "", false);
        line_with(&lines, "frost_player: saves are kept in ", 60);
        line_with(&lines, "frost_player: safe area", 60);
    }
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(profile(tally), (7, best), "the save after the seventh launch");
    // The system may end a process it keeps for no activity; on an idle emulator it
    // does not, and then what the runs left behind in it can be counted.
    let last = pid_of(&tally.id).expect("the game runs");
    println!(
        "{}: holds at launches 2, 4 and 6: {held:?} (process {first}, then {last}); open since launch 2, at 4: [{}], at 6: [{}]",
        tally.name,
        held[1].more(&held[0]),
        held[2].more(&held[0])
    );
    if last == first {
        let [early, middle, late] = &held[..] else { unreachable!() };
        // Counted from launch 4: what a destroyed activity's window held on the Java side
        // (its input channel's sockets, its looper's eventfds) is let go when the app's
        // Java collector next runs, whenever that is, so at launch 2 a process held from
        // 121 to 127 as it had or had not run, with the same open at 4 and at 6. A
        // run that leaves one descriptor behind grows the count by two from 4 to 6.
        assert!(
            late.descriptors <= middle.descriptors + 1 && late.threads == early.threads,
            "descriptors or threads were left behind: {held:?}; from launch 4 to 6: [{}]; from 2 to 6: [{}]",
            late.more(middle),
            late.more(early)
        );
        // Each run ends its threads, and where the emulator's driver keeps what an ended
        // thread used (`Holds::driver`) its pipes grow by the runs, and memory with them:
        // on the API 36 image Tally held 61, 91 and then 116 MB at launches 2, 4 and 6,
        // and a program of wgpu alone loses some 4 MB with each thread that drew and
        // ended. Memory is held where the driver's pipes stay as they were (the API
        // 34 image holds six throughout); the driver's descriptors never are.
        if late.driver > early.driver {
            println!(
                "{}: memory not held: the emulator's graphics driver kept {} more of its pipes over four runs",
                tally.name,
                late.driver - early.driver
            );
        } else {
            assert!(
                late.kilobytes < middle.kilobytes + 4_000 && late.kilobytes < early.kilobytes + 12_000,
                "memory grew: {held:?}"
            );
        }
    }
    android_stop(&tally.id);
    println!(
        "{}: with no activity kept, the game ended with its save and started again, six times",
        tally.name
    );
}

/// The screen, as soon as it shows more than the app's black starting window, looked at
/// every second for up to `seconds`; the last look when it never does. The API 36 image
/// draws Embers with its software renderer at some 2.5 frames a second: held, its picture
/// was on the screen 8 s later in most runs and not yet 15 s later in one, with either
/// kind of activity.
fn drawn_screen(seconds: u64) -> Vec<u8> {
    let until = Instant::now() + Duration::from_secs(seconds);
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let screen = adb().args(["exec-out", "screencap", "-p"]).output().unwrap().stdout;
        if colours_of(&rgb(&screen).2) > 2 || Instant::now() >= until {
            return screen;
        }
    }
}

/// Waits up to a minute for `held` and for the system to give the window focus, in
/// whichever order they come.
fn held_and_shown(lines: &Receiver<String>, held: &str) {
    let shown = "frost_player: the system says focus gained";
    let until = Instant::now() + Duration::from_secs(60);
    let (mut is_held, mut is_shown, mut seen) = (false, false, Vec::new());
    while !(is_held && is_shown) {
        match lines.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(line) => {
                is_held |= line.contains(held);
                is_shown |= line.contains(shown);
                seen.push(line);
            }
            Err(_) => panic!("in a minute, held: {is_held}, shown: {is_shown}; the player printed: {seen:?}"),
        }
    }
}

/// The step the 3D game is played to and held at before it is sent away.
const HELD: u64 = 90;

/// The same for a 3D game, which has what Tally has not: a world with physics, models
/// and sounds, each of which a second run in one process makes again. Three runs, each
/// drawn (the screen is not one colour) and none a crash. The game is the image's (decided
///): Wheels on API 34, whose software renderer takes Embers so
/// long to its first picture that the system calls it not responding; Embers where it
/// plays (API 36), so the heaviest game is held somewhere.
fn a_3d_game_whose_activity_is_not_kept_starts_again(wheels: &Exported, embers: &Exported) {
    let api = api();
    let (game, why) = if api == "34" {
        (wheels, "the API 34 image draws with its software renderer, too slow for Embers")
    } else {
        (embers, "Embers plays on this image")
    };
    let Some(_none_kept) = KeepNone::on() else { return };
    println!("the 3D game whose activity is not kept: {} on API {api}, since {why}", game.name);
    // Played on its recording to step 90 and held there, so it is sent away loaded,
    // drawn and past its first second, at the same step every run, however slowly the
    // emulator draws it: Embers took 6 s to its first picture on an API 34 emulator, and
    // Home pressed while a game loads is a game sent away at step 12; on API 36 it was at
    // step 32 three seconds after its first picture. A held game says `holding at
    // step` in the frame that drew that step, in place of `first picture`.
    let hold = format!("--hold {HELD}");
    let mut lines = android_launch(&game.app, &game.id, &hold);
    line_with(&lines, "frost_player: safe area", 60);
    let first = pid_of(&game.id).expect("the game runs");
    for run in 1..=3 {
        // Held and given focus, in either order (on API 36 focus came 3 s after the held
        // frame), then the pause the screen takes to show it: on API 36 a capture then
        // showed the app's black starting window, and the game 5 s later.
        held_and_shown(&lines, &format!("frost_player: holding at step {HELD} "));
        let screen = drawn_screen(20);
        fs::write(game.folder.join(format!("run-{run}.png")), &screen).unwrap();
        assert!(colours_of(&rgb(&screen).2) > 2, "run {run}: the screen is nearly one colour for 20 s");
        adb_says(&["shell", "input", "keyevent", "KEYCODE_HOME"]);
        let away = step_of(&line_with(&lines, "frost_player: away at step", 30));
        line_with(&lines, ENDED, 30);
        no_crash(&game.id);
        assert_eq!(away, HELD, "run {run} went away at step {away}");
        lines = android_start(&game.id, &hold, false);
        line_with(&lines, "frost_player: safe area", 60);
    }
    let last = pid_of(&game.id).expect("the game runs");
    android_stop(&game.id);
    println!(
        "{}: with no activity kept, three runs were drawn and ended (process {first}, then {last})",
        game.name
    );
}

/// A setting the manifest does not name (here the text's size, in an apk put together
/// without the manifest's list): the system destroys the activity and makes another at
/// once, in the same process. The game ends with its save and starts again by itself
/// in that process, from its save, with no crash and no "not responding", and a finger
/// or a key still reaches it.
fn a_setting_the_manifest_does_not_name_starts_the_game_again(tally: &Exported, unnamed: &Path) {
    if !rooted() {
        println!("SKIPPED the setting the manifest does not name: the save is read as root");
        return;
    }
    let lines = android_launch(unnamed, &tally.id, "");
    line_with(&lines, "frost_player: safe area", 60);
    let pid = pid_of(&tally.id).expect("the game runs");
    playing(&lines);
    count();
    std::thread::sleep(Duration::from_secs(1));
    let (_, before) = profile(tally);
    let _scale = FontScale::set("1.3");
    line_with(&lines, "frost_player: away at step", 30);
    line_with(&lines, ENDED, 30);
    // The game again, with nothing asked of the system but the setting.
    line_with(&lines, "frost_player: saves are kept in ", 60);
    line_with(&lines, "frost_player: safe area", 60);
    assert_eq!(pid_of(&tally.id), Some(pid), "the game's process");
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(profile(tally), (2, before), "the save after the setting changed");
    // It plays: Space counts past the best the run before reached, which is saved.
    playing(&lines);
    for _ in 0..6 {
        count();
    }
    std::thread::sleep(Duration::from_secs(1));
    let (launches, best) = profile(tally);
    assert!(launches == 2 && best > before, "the best was {before} and is {best} after {launches} launches");
    android_stop(&tally.id);
    println!(
        "{}: a setting the manifest does not name ended the game with its save (best {before}) and it started again by itself (best {best})",
        tally.name
    );
}

#[test]
fn a_destroyed_activity_ends_the_game_with_its_save_and_it_starts_again_on_android() {
    let test = "a_destroyed_activity_ends_the_game_with_its_save_and_it_starts_again_on_android";
    if !allowed("FROST_ANDROID_TESTS", test, "the Android SDK and NDK and an arm64 emulator") {
        return;
    }
    let _device = DEVICE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let tally = exported("android", "saves", None);
    let attribute = " android:configChanges=\"";
    let unnamed = relinked(&tally, "unnamed", &|manifest| {
        let (before, list) = manifest.split_once(attribute).expect("the manifest names what the app takes");
        let (_, after) = list.split_once('"').unwrap();
        format!("{before}{after}")
    });
    let wheels = exported("android", "wheels", None);
    let embers = exported("android", "embers", None);
    let _emulator = Emulator::start();
    a_game_whose_activity_is_not_kept_ends_with_its_save_and_starts_again(&tally);
    a_3d_game_whose_activity_is_not_kept_starts_again(&wheels, &embers);
    a_setting_the_manifest_does_not_name_starts_the_game_again(&tally, &unnamed);
}
