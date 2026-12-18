//! A finger on `fixtures/fingers`' slots, given by `adb shell input`.

use super::*;

/// The six numbers of a `slots` line of `fixtures/fingers`: each slot's x, y and press.
fn slots(line: &str) -> Vec<f64> {
    let numbers = line.split("slots ").nth(1).unwrap().split('\t').next().unwrap();
    numbers.split_whitespace().map(|number| number.parse().unwrap()).collect()
}

/// The emulator's time a slots line was logged at, when the log said it (Android).
fn logged_at(line: &str) -> Option<f64> {
    line.split("\t@").nth(1).and_then(|time| time.trim().parse().ok())
}

/// `fixtures/fingers` played live: a thumb held on each half of the screen, by `adb shell
/// input`, fills that half's slot with where it is.
pub(super) fn a_finger_reaches_the_finger_slots(fingers: &Exported) {
    let package = &fingers.id;
    let lines = android_launch(&fingers.app, package, "");
    let (safe, printed) = settled_safe_area(&lines);
    let at = frame_on_screen(&safe, 16.0 / 9.0);
    // The first step prints the slots untouched.
    let first = printed.into_iter().find(|line| line.contains("slots "));
    let untouched = slots(&first.unwrap_or_else(|| line_with(&lines, "slots ", 60)));
    assert_eq!(untouched, [0.0; 6]);

    // A thumb held a quarter of the way across the frame, half way down: the first slot,
    // at -0.5 across and 0 up; the second slot untouched.
    let (x, y) = at(0.25, 0.5);
    let given = uptime();
    adb_says(&["shell", "input", "swipe", &x, &y, &x, &y, "1000"]);
    let left = slots_until(&lines, given, |now| now[2] == 1.0);
    assert_eq!(left[2], 1.0, "the left slot is pressed: {left:?}");
    assert!((left[0] + 0.5).abs() < 0.02 && left[1].abs() < 0.02, "the left thumb's place: {left:?}");
    assert_eq!(left[5], 0.0, "the right slot is not pressed: {left:?}");
    // It lifts, and a thumb three quarters across takes the second slot, at 0.5 and 0.
    // A thumb held still may still be seen to move by a fraction of a pixel: the lift is
    // the first line with no press.
    let lifted = slots_until(&lines, given, |now| now[2] == 0.0);
    assert_eq!(lifted[5], 0.0, "{lifted:?}");
    let (x, y) = at(0.75, 0.5);
    let given = uptime();
    adb_says(&["shell", "input", "swipe", &x, &y, &x, &y, "1000"]);
    let right = slots_until(&lines, given, |now| now[5] == 1.0);
    android_stop(package);
    assert_eq!((right[2], right[5]), (0.0, 1.0), "the right slot is pressed: {right:?}");
    assert!((right[3] - 0.5).abs() < 0.02 && right[4].abs() < 0.02, "the right thumb's place: {right:?}");
    println!("left thumb {left:?}, right thumb {right:?}");
}

/// The first `slots` line of `fixtures/fingers` within 30 seconds that is as `wanted`.
fn slots_until(lines: &Receiver<String>, since: f64, wanted: impl Fn(&[f64]) -> bool) -> Vec<f64> {
    // Lines logged before the touch was given are the game before it, whatever they say.
    // There is no time to wait for beyond the safety of two minutes: the slots line a
    // touch makes is waited for, and each seen on the way is said with its time.
    let until = Instant::now() + Duration::from_secs(120);
    let mut seen = Vec::new();
    loop {
        let left = until.saturating_duration_since(Instant::now());
        match lines.recv_timeout(left) {
            Ok(line) if line.contains("slots ") => {
                let (now, at) = (slots(&line), logged_at(&line).unwrap_or(f64::MAX));
                if at >= since && wanted(&now) {
                    println!("touch given at {since:.3} s, its slots logged at {at:.3} s: {now:?}");
                    return now;
                }
                seen.push(format!("{at:.3} s: {now:?}"));
            }
            Ok(_) => {}
            Err(_) => {
                panic!("touch given at {since:.3} s: the slots wanted did not come; on the way: {seen:?}")
            }
        }
    }
}
