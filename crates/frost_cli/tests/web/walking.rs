//! Flint, the first-person template, walked on its web page as a person walks it: Chrome's
//! own key and mouse events (`Input.dispatchMouseEvent`, `Input.dispatchKeyEvent`, through
//! the browser's input, not the game's protocol), the page given the focus a window has
//! (`Emulation.setFocusEmulationEnabled`, which a headless page needs to take the pointer).
//! A click on START starts the round and the page holds the pointer; W held, then the up
//! arrow held, each walk the player, which the game says by its footsteps (`sounds/step.wav`,
//! asked once every 1.4 metres on the ground: what the player tells the page, `player_told`).
//! The keys are the keys' places (`KeyboardEvent.code`), so a layout that prints another
//! letter there walks the same; a key event with only a character and no place walks nothing.

use super::browser::*;
use super::devtools;
use std::time::{Duration, Instant};

#[test]
fn the_first_person_template_walks_by_the_keys_on_its_page_with_the_pointer_held() {
    if !web_allowed("the_first_person_template_walks_by_the_keys_on_its_page_with_the_pointer_held") {
        return;
    }
    let folder = scratch("web_walking");
    let out = folder.join("site");
    let game = fixture("flint").join("game.toml");
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let (port, _reports) = serve(out.clone());
    for backend in ["gl", "gpu"] {
        let page = format!("http://127.0.0.1:{port}/");
        let url = format!("{page}?backend={backend}");
        let mut browser = Browser::open_with(
            &url,
            folder.join(format!("chrome-{backend}")),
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
            panic!("{backend}: {what} never came; the page said:\n{}", seen.join("\n"))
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
        tools.call("Emulation.setFocusEmulationEnabled", serde_json::json!({ "enabled": true }));
        tools.call("Page.bringToFront", serde_json::json!({}));
        run(
            &mut tools,
            "(() => { window.told = []; const call = Module.ccall; Module.ccall = function (name) { const said = call.apply(this, arguments); if (name === 'player_told' && said) window.told.push(said); return said; }; return 1; })()",
        );
        // Past the splash, and the loader out of the way.
        run(
            &mut tools,
            "frost.shown.then(() => new Promise(done => setTimeout(done, 2500))).then(() => new Promise(done => { const through = () => !document.getElementById('loader'); if (through()) return done(1); new MutationObserver((_, o) => { if (through()) { o.disconnect(); done(1); } }).observe(document.body, { childList: true, subtree: true }); }))",
        );
        let told = |tools: &mut devtools::DevTools| {
            run(tools, "window.told.join('\\n')").as_str().unwrap_or_default().to_owned()
        };
        let until_told = |tools: &mut devtools::DevTools, what: &str, seconds: u64| -> String {
            let until = Instant::now() + Duration::from_secs(seconds);
            loop {
                let now = told(tools);
                if now.contains(what) || Instant::now() > until {
                    return now;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        };
        // START: in the middle across, 0.572 of the way down the canvas (yard.toml's panel).
        let sized = run(
            &mut tools,
            "(() => { const b = document.querySelector('canvas').getBoundingClientRect(); return JSON.stringify([b.left, b.top, b.width, b.height]); })()",
        );
        let [left, top, width, height]: [f64; 4] = serde_json::from_str(sized.as_str().unwrap()).unwrap();
        let (x, y) = (left + width / 2.0, top + height * 0.572);
        for (kind, buttons) in [("mouseMoved", 0), ("mousePressed", 1), ("mouseReleased", 0)] {
            tools.call(
                "Input.dispatchMouseEvent",
                serde_json::json!({ "type": kind, "x": x, "y": y, "button": "left", "buttons": buttons, "clickCount": 1 }),
            );
            std::thread::sleep(Duration::from_millis(80));
        }
        let started = until_told(&mut tools, "sounds/start.wav", 5);
        assert!(
            started.contains("sounds/start.wav"),
            "{backend}: a click on START did not start it:\n{started}"
        );
        let held = run(&mut tools, "document.pointerLockElement === document.querySelector('canvas')");
        assert_eq!(held, serde_json::json!(true), "{backend}: the click on START did not hold the pointer");
        // Each key held for two seconds (two or three footsteps at walking speed), then let go.
        let mut steps = told(&mut tools).matches("sounds/step.wav").count();
        for (key, code, virtual_key) in [("w", "KeyW", 87), ("ArrowUp", "ArrowUp", 38)] {
            tools.call(
                "Input.dispatchKeyEvent",
                serde_json::json!({ "type": "keyDown", "key": key, "code": code, "windowsVirtualKeyCode": virtual_key }),
            );
            std::thread::sleep(Duration::from_secs(2));
            tools.call(
                "Input.dispatchKeyEvent",
                serde_json::json!({ "type": "keyUp", "key": key, "code": code, "windowsVirtualKeyCode": virtual_key }),
            );
            std::thread::sleep(Duration::from_millis(300));
            let now = told(&mut tools).matches("sounds/step.wav").count();
            assert!(now > steps, "{backend}: {code} held for two seconds walked no footstep");
            println!("{backend}: {code} held two seconds: {} footsteps", now - steps);
            steps = now;
        }
    }
}
