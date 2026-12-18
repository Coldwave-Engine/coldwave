//! A finger on an interface button and on a stick, given by the platform's own input.

use super::*;

/// `fixtures/tap` played live: `adb shell input tap` on its interface button, which sits
/// under a written finger slot, uses the button (it prints `tapped 1`), and a thumb dragged
/// on the left half moves its stick to the right (`stick X Y` with X past a half). A tap
/// that only moved the focus to the button (r336) prints no `tapped`.
pub(super) fn a_tap_uses_a_button_and_a_thumb_drags_a_stick(tap: &Exported) {
    let package = &tap.id;
    let lines = android_launch(&tap.app, package, "");
    let (safe, _) = settled_safe_area(&lines);
    let at = frame_on_screen(&safe, 16.0 / 9.0);
    let (x, y) = at(0.75, 0.5);
    adb_says(&["shell", "input", "tap", &x, &y]);
    let tapped = line_with(&lines, "tapped ", 30);
    assert!(tapped.contains("tapped 1"), "{tapped}");
    // A second tap, held a little longer, as a person's is.
    adb_says(&["shell", "input", "swipe", &x, &y, &x, &y, "200"]);
    let again = line_with(&lines, "tapped ", 30);
    assert!(again.contains("tapped 2"), "{again}");
    let ((x0, y0), (x1, y1)) = (at(0.25, 0.5), at(0.45, 0.5));
    adb_says(&["shell", "input", "swipe", &x0, &y0, &x1, &y1, "1500"]);
    let pushed = |line: &str| {
        let way = line.split("stick ").nth(1).unwrap().split_whitespace().next().unwrap();
        way.parse::<f64>().unwrap() > 0.5
    };
    let until = Instant::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    let stick = loop {
        let line =
            line_with(&lines, "stick ", until.saturating_duration_since(Instant::now()).as_secs().max(1));
        if pushed(&line) {
            break line;
        }
        seen.push(line);
        assert!(Instant::now() < until, "the stick was not pushed right: {seen:?}");
    };
    android_stop(package);
    println!("tap: {tapped}, {again}; {stick}");
}
