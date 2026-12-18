//! An interface button pressed on the page by the pointer, as a person presses it: the 3D
//! template's START, in its web export, by a real mouse click and by a real tap from Chrome's
//! DevTools (`Input.dispatchMouseEvent`, `Input.dispatchTouchEvent`), at two pixels a point,
//! so the canvas's size on the page is half its pixels. The game asks for its start sound in
//! the step START is used; the page is watched for that request (what the player tells the
//! page, `player_told`), in both web builds.

use super::browser::*;
use super::devtools;
use std::time::{Duration, Instant};

#[test]
fn a_click_and_a_tap_on_the_3d_template_s_start_start_it_in_both_web_builds() {
    if !web_allowed("a_click_and_a_tap_on_the_3d_template_s_start_start_it_in_both_web_builds") {
        return;
    }
    let folder = scratch("web_buttons");
    let out = folder.join("site");
    let game = fixture("embers").join("game.toml");
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let (port, _reports) = serve(out.clone());
    for backend in ["gl", "gpu"] {
        for way in ["mouse", "touch"] {
            let page = format!("http://127.0.0.1:{port}/");
            let url = format!("{page}?backend={backend}");
            let mut browser = Browser::open_with(
                &url,
                folder.join(format!("chrome-{backend}-{way}")),
                &["--remote-debugging-port=0"],
            );
            let lines = browser.console();
            let mut seen = Vec::new();
            let mut wait = |want: &dyn Fn(&str) -> bool, what: &str| -> String {
                let until = Instant::now() + Duration::from_secs(30);
                while let Some(left) = until.checked_duration_since(Instant::now()) {
                    match lines.recv_timeout(left) {
                        Ok(line) if want(&line) => return line,
                        Ok(line) => seen.push(line),
                        Err(_) => break,
                    }
                }
                panic!("{backend} {way}: {what} never came; the page said:\n{}", seen.join("\n"))
            };
            let devtools_port =
                devtools::port_in(&wait(&|line| devtools::port_in(line).is_some(), "Chrome's DevTools port"))
                    .unwrap();
            wait(&|line| line.starts_with("frost_player: playing"), "the game starting");
            let mut tools = devtools::DevTools::connect(&devtools::page_socket(devtools_port, &page));
            let run = |tools: &mut devtools::DevTools, expression: &str| -> serde_json::Value {
                let answer = tools.call(
                    "Runtime.evaluate",
                    serde_json::json!({ "expression": expression, "awaitPromise": true, "returnByValue": true }),
                );
                answer["result"]["value"].clone()
            };
            // Two pixels a point: the canvas is 900 by 500 on the page and twice that in pixels.
            tools.call(
                "Emulation.setDeviceMetricsOverride",
                serde_json::json!({ "width": 900, "height": 500, "deviceScaleFactor": 2, "mobile": false }),
            );
            // What the player tells the page, kept as it is read; then past the splash, and
            // the loader out of the way.
            run(
                &mut tools,
                "(() => { window.told = []; const call = Module.ccall; Module.ccall = function (name) { const said = call.apply(this, arguments); if (name === 'player_told' && said) window.told.push(said); return said; }; return 1; })()",
            );
            run(
                &mut tools,
                "frost.shown.then(() => new Promise(done => setTimeout(done, 2500))).then(() => new Promise(done => { const through = () => !document.getElementById('loader'); if (through()) return done(1); new MutationObserver((_, o) => { if (through()) { o.disconnect(); done(1); } }).observe(document.body, { childList: true, subtree: true }); }))",
            );
            let sized = run(
                &mut tools,
                "new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => { const c = document.querySelector('canvas'), b = c.getBoundingClientRect(); done(JSON.stringify([b.left, b.top, b.width, b.height, c.width, c.height])); })))",
            );
            let [left, top, width, height, wide, tall]: [f64; 6] =
                serde_json::from_str(sized.as_str().unwrap()).unwrap();
            assert_eq!(
                (wide, tall),
                (width * 2.0, height * 2.0),
                "{backend}: the canvas at two pixels a point"
            );
            assert!(
                !run(&mut tools, "window.told.join('\\n')").as_str().unwrap().contains("sounds/start.wav"),
                "{backend} {way}: started before START was pressed"
            );
            // START: in the middle across, at 450 of the interface's 540 units down.
            let (x, y) = (left + width / 2.0, top + height * 450.0 / 540.0);
            if way == "mouse" {
                for (kind, buttons) in [("mouseMoved", 0), ("mousePressed", 1), ("mouseReleased", 0)] {
                    tools.call(
                        "Input.dispatchMouseEvent",
                        serde_json::json!({ "type": kind, "x": x, "y": y, "button": "left", "buttons": buttons, "clickCount": 1 }),
                    );
                    std::thread::sleep(Duration::from_millis(100));
                }
            } else {
                tools.call(
                    "Input.dispatchTouchEvent",
                    serde_json::json!({ "type": "touchStart", "touchPoints": [{ "x": x, "y": y, "id": 1 }] }),
                );
                std::thread::sleep(Duration::from_millis(100));
                tools.call(
                    "Input.dispatchTouchEvent",
                    serde_json::json!({ "type": "touchEnd", "touchPoints": [] }),
                );
            }
            let until = Instant::now() + Duration::from_secs(5);
            let told = loop {
                let told = run(&mut tools, "window.told.join('\\n')").as_str().unwrap_or_default().to_owned();
                if told.contains("sounds/start.wav") || Instant::now() > until {
                    break told;
                }
                std::thread::sleep(Duration::from_millis(100));
            };
            assert!(
                told.contains("sounds/start.wav"),
                "{backend}: a {way} press on START at {x},{y} did not start the game; the player told:\n{told}"
            );
            println!("{backend}: a {way} press on START started the game");
        }
    }
}
