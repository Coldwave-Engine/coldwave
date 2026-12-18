//! The mouse's wheel and motion on the page, and the capture a game asks for: `fixtures/orbit`
//! replayed from its recording (the wheel's notches, the motion in the frame's pixels and
//! the grant, all recorded) is the same natively and in both web builds; and, playing live,
//! a right-drag and a wheel's turn from Chrome's DevTools (`Input.dispatchMouseEvent`) move
//! its camera as the same motion does natively. The pointer lock itself is the browser's to
//! grant in answer to a person: a headless page may or may not, so what the page granted is
//! printed and not held; the motion is read the same either way.

use super::browser::*;
use super::{devtools, lit_pictures_three_ways};
use std::time::{Duration, Instant};

#[test]
fn an_orbit_camera_by_the_mouse_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "an_orbit_camera_by_the_mouse_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    for step in [55, 80] {
        lit_pictures_three_ways(
            "orbit",
            step,
            (640, 360),
            &["game/orbit.luau", "game/scene.toml", "game/run.toml"],
        );
    }
}

#[test]
fn a_right_drag_and_a_wheel_on_the_page_move_the_camera_as_they_do_natively() {
    if !web_allowed("a_right_drag_and_a_wheel_on_the_page_move_the_camera_as_they_do_natively") {
        return;
    }
    use frost_platform::{Devices, Key, Motion};
    let folder = scratch("web_pointer");
    let out = folder.join("site");
    let game = fixture("orbit").join("game.toml");
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));

    // Natively: the right button held and 40 of the canvas's pixels right (the frame's,
    // at 640 by 360), then let go and the wheel turned a notch away; the lines the fixture
    // prints are what the page must print.
    let session = frost_remote::Session::load(&game).unwrap();
    let mut play = frost_remote::Play::new(&session).unwrap();
    let mut server =
        frost_remote::Server::new(session, frost_remote::Dialect::Protocol, frost_remote::Trust::Write);
    let said = |server: &mut frost_remote::Server| -> String {
        let answer = server
            .handle(r#"{"jsonrpc":"2.0","id":1,"method":"script.state","params":{"name":"orbit.luau"}}"#)
            .unwrap();
        let answer: serde_json::Value = serde_json::from_str(&answer).unwrap();
        answer["result"]["states"]["orbit.luau"]["said"]
            .as_str()
            .unwrap_or_else(|| panic!("{answer}"))
            .to_owned()
    };
    let mut devices = Devices::default();
    let frame = server.session().frame_size();
    let mut native = Vec::new();
    for (held, motion) in [(true, Motion([0.0, 0.0, 40.0, 0.0])), (false, Motion([1.0, 0.0, 0.0, 0.0]))] {
        devices.keys.set(Key::named("MouseRight").unwrap(), held);
        devices.motion = motion;
        play.input(server.session(), devices, frame);
        server.session().step().unwrap();
        native.push(said(&mut server));
    }
    assert_eq!(
        native,
        ["orbit 20.00 20.00 9.00", "orbit 20.00 20.00 8.00"],
        "40 pixels a quarter of a degree each, and a notch nearer"
    );

    let (port, _reports) = serve(out.clone());
    for backend in ["gl", "gpu"] {
        let page = format!("http://127.0.0.1:{port}/");
        let url = format!("{page}?backend={backend}&size=640x360");
        let mut browser = Browser::open_with(
            &url,
            folder.join(format!("chrome-{backend}")),
            &["--remote-debugging-port=0"],
        );
        let lines = browser.console();
        let wait = |want: &dyn Fn(&str) -> bool, what: &str| -> String {
            let until = Instant::now() + Duration::from_secs(30);
            let mut seen = Vec::new();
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
                .expect("the line read was the port's");
        wait(&|line| line.starts_with("frost_player: playing"), "the game starting");
        let mut tools = devtools::DevTools::connect(&devtools::page_socket(devtools_port, &page));
        tools.call(
            "Runtime.evaluate",
            serde_json::json!({
                "expression": "new Promise(done => { const through = () => { const l = document.getElementById('loader'); return !l || l.style.pointerEvents === 'none'; }; if (through()) return done(); new MutationObserver((_, o) => { if (through()) { o.disconnect(); done(); } }).observe(document.body, { attributes: true, childList: true, subtree: true }); })",
                "awaitPromise": true,
            }),
        );
        let boxed = tools.call(
            "Runtime.evaluate",
            serde_json::json!({ "expression": "JSON.stringify(document.querySelector('canvas').getBoundingClientRect())", "returnByValue": true }),
        );
        let canvas: serde_json::Value =
            serde_json::from_str(boxed["result"]["value"].as_str().unwrap()).unwrap();
        let [left, top, width, height] =
            ["left", "top", "width", "height"].map(|side| canvas[side].as_f64().unwrap());
        let (x, y) = (left + width / 2.0, top + height / 2.0);
        let mouse = |tools: &mut devtools::DevTools, kind: &str, x: f64, more: serde_json::Value| {
            let mut event = serde_json::json!({ "type": kind, "x": x, "y": y });
            event.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            tools.call("Input.dispatchMouseEvent", event);
        };
        mouse(&mut tools, "mouseMoved", x, serde_json::json!({}));
        mouse(
            &mut tools,
            "mousePressed",
            x,
            serde_json::json!({ "button": "right", "buttons": 2, "clickCount": 1 }),
        );
        mouse(&mut tools, "mouseMoved", x + 40.0, serde_json::json!({ "button": "right", "buttons": 2 }));
        let dragged = wait(&|line| line == native[0], &format!("the line \"{}\"", native[0]));
        mouse(
            &mut tools,
            "mouseReleased",
            x + 40.0,
            serde_json::json!({ "button": "right", "buttons": 0, "clickCount": 1 }),
        );
        // A notch away from the person: a browser says it as 100 pixels up (`deltaY` -100).
        mouse(&mut tools, "mouseWheel", x + 40.0, serde_json::json!({ "deltaX": 0, "deltaY": -100 }));
        let wheeled = wait(&|line| line == native[1], &format!("the line \"{}\"", native[1]));
        let locked = tools.call(
            "Runtime.evaluate",
            serde_json::json!({ "expression": "String(document.pointerLockElement === document.querySelector('canvas'))", "returnByValue": true }),
        );
        println!(
            "{backend}: {dragged}; {wheeled}; the pointer locked at the end: {}",
            locked["result"]["value"]
        );
    }
}
