//! Haptics on a page: `fixtures/haptics`, whose recording asks for each kind in its turn
//! and for LIGHT once more. What the browser is asked is kept in place of a buzz: Chrome
//! takes `navigator.vibrate` on every machine, and only a phone has something to shake.

use super::browser::*;
use super::page::Driven;
use serde_json::json;

#[test]
fn a_page_vibrates_for_each_haptic_once_it_was_touched_and_for_none_before_in_both_web_builds() {
    let test = "a_page_vibrates_for_each_haptic_once_it_was_touched_and_for_none_before_in_both_web_builds";
    if !web_allowed(test) {
        return;
    }
    let folder = scratch("web_haptics");
    let out = folder.join("site");
    let game = fixture("haptics").join("game.toml");
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let (port, _reports) = serve(out.clone());
    // The recorded game, played at once with `navigator.vibrate` as `vibrate` says, and what
    // that was asked on the way. A call of what is not there would throw.
    let play = |vibrate: &str| {
        format!(
            "const asked = []; navigator.vibrate = {vibrate}; frost.drive(true); frost.reset(); \
             frost.replay(460); return asked;"
        )
    };
    let (kept, none) = (play("(pattern) => asked.push(pattern)"), play("undefined"));
    for backend in ["gl", "gpu"] {
        let mut page = Driven::open(port, backend, "180x320", folder.join(format!("chrome-{backend}")));
        assert_eq!(page.run(&kept), json!([]), "{backend}: before a touch");
        page.tap(90.0, 2.0);
        let each = json!([10, 20, 40, [15, 60, 25], [30, 80, 30], [40, 50, 40, 50, 40], 10]);
        assert_eq!(page.run(&kept), each, "{backend}: after one");
        assert_eq!(page.run(&none), json!([]), "{backend}: a browser with no `vibrate`");
    }
}
