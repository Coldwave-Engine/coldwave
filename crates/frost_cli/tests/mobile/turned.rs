//! A phone turned over under a running game: the cutout is at the other end, and the
//! game is told its new insets and goes on.

use super::*;

/// The emulator's screen with a cutout, until dropped: "Simulate a display with a
/// cutout" of Android's developer options, the tall one, which is at a short edge.
struct Cutout;

const TALL: &str = "com.android.internal.display.cutout.emulation.tall";

impl Cutout {
    fn tall() -> Self {
        adb_says(&["shell", "cmd", "overlay", "enable", TALL]);
        Self
    }
}

impl Drop for Cutout {
    fn drop(&mut self) {
        let _ = adb().args(["shell", "cmd", "overlay", "disable", TALL]).output();
    }
}

/// The four numbers after `after` in a line the player or the game printed.
fn four(line: &str, after: &str) -> [f64; 4] {
    let rest = line.split(after).nth(1).unwrap_or_else(|| panic!("no `{after}` in {line}"));
    let numbers: Vec<f64> = rest
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter_map(|number| number.parse().ok())
        .take(4)
        .collect();
    numbers.try_into().unwrap_or_else(|_| panic!("no four numbers after `{after}` in {line}"))
}

/// `fixtures/bleed`, a game on its side under the screen's edges, played live on a screen
/// with a cutout at one end: turned over (the emulator's own turn, twice a quarter), the
/// window's insets are at the other end, the game is told at a step (its script prints
/// `reshaped` with what `frame.safe()` answers then) and is not started again; turned
/// back, the same the other way. Only an emulator is turned by a command.
pub(super) fn a_phone_turned_over_tells_the_game_its_new_insets(bleed: &Exported) {
    if !SERIAL.get().is_some_and(|serial| serial.starts_with("emulator-")) {
        println!("SKIPPED the turn: only an emulator is turned over by a command (`adb emu rotate`)");
        return;
    }
    let _cutout = Cutout::tall();
    let lines = android_launch(&bleed.app, &bleed.id, "");
    let (safe, printed) = settled_safe_area(&lines);
    let [left, _, right, _] = four(&safe, "safe area");
    assert!((left > 0.0) != (right > 0.0), "the cutout is at one end of a screen on its side: {safe}");
    let under = "the frame runs under the screen's edges";
    let said = printed.into_iter().rfind(|line| line.contains(under));
    let said = said.unwrap_or_else(|| line_with(&lines, under, 30));
    let started = four(&said, "covered");
    let turn_over = || {
        for _ in 0..2 {
            adb_says(&["emu", "rotate"]);
            std::thread::sleep(Duration::from_secs(2));
        }
    };
    turn_over();
    // The script's own line, with what `frame.safe()` answers in the step that hears it:
    // left and right changed places, and no line says the game started again.
    let turned = four(&line_with(&lines, "reshaped ", 60), "reshaped");
    assert_eq!(turned, [started[1], started[0], started[2], started[3]], "the cutout at the other end");
    turn_over();
    let back = four(&line_with(&lines, "reshaped ", 60), "reshaped");
    assert_eq!(back, started, "and back where it was");
    let pid = pid_of(&bleed.id);
    assert!(pid.is_some(), "the game plays on");
    android_stop(&bleed.id);
    no_crash(&bleed.id);
    println!("turned: {started:?} at the start, {turned:?} turned over, {back:?} turned back");
}
