//! What the page does around its game (`docs/web-page.md`, "Around the game";
//! `crates/frost_platform/src/web/controls.js`), a row of its table at a time, in Chrome with
//! its own input (`Input.dispatchMouseEvent`, `Input.dispatchKeyEvent`, `Input.dispatchTouchEvent`)
//! and the focus a window has (`Emulation.setFocusEmulationEnabled`, which a headless page needs
//! to hold the pointer). `fixtures/look` asks for the pointer whenever it plays and prints what
//! it sees on a line when that changes: held, fired, walked, its own menu.
//!
//! A headless browser does not act on Esc itself, so where a row says Esc the page is let go of
//! with `document.exitPointerLock()` from outside its own code, which is all the page can see of
//! an Esc. Chrome's refusal for a second after a real Esc, and the page asking again on the same
//! press as it ends, were proven by hand in a real window.

use super::browser::*;
use super::devtools;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

/// A page of an export opened in headless Chrome and driven through DevTools.
struct Page {
    tools: devtools::DevTools,
    lines: Receiver<String>,
    seen: Vec<String>,
    _browser: Browser,
}

impl Page {
    /// Opens `path` of the folder served at `port`, waits for the game to play and its
    /// first picture, past the splash and the loader, with the window's focus given.
    fn open(port: u16, path: &str, profile: &Path) -> Self {
        let url = format!("http://127.0.0.1:{port}/{path}");
        let mut browser = Browser::open_with(&url, profile.to_owned(), &["--remote-debugging-port=0"]);
        let lines = browser.console();
        let mut seen = Vec::new();
        let devtools_port = devtools::port_in(&wait(
            &lines,
            &mut seen,
            &|line| devtools::port_in(line).is_some(),
            "Chrome's DevTools port",
        ))
        .unwrap();
        wait(&lines, &mut seen, &|line| line.starts_with("frost_player: playing"), "the game starting");
        let mut tools = devtools::DevTools::connect(&devtools::page_socket(devtools_port, &url));
        tools.call("Emulation.setFocusEmulationEnabled", json!({ "enabled": true }));
        tools.call("Page.bringToFront", json!({}));
        Page { tools, lines, seen, _browser: browser }
    }

    /// The game's page: the top page's, or its frame's when it is in one.
    fn game(&self) -> &'static str {
        "(document.querySelector('iframe') ? document.querySelector('iframe').contentWindow : window)"
    }

    fn js(&mut self, expression: &str) -> Value {
        let answer = self.tools.call(
            "Runtime.evaluate",
            json!({ "expression": expression, "awaitPromise": true, "returnByValue": true }),
        );
        answer["result"]["value"].clone()
    }

    /// Waits until the game has drawn its first picture and the loader has gone.
    fn shown(&mut self) {
        let game = self.game();
        self.js(&format!(
            "{game}.frost.shown.then(() => new Promise(done => setTimeout(done, 2500))).then(() => new Promise(done => {{ const through = () => !{game}.document.getElementById('loader'); if (through()) return done(1); const wait = () => through() ? done(1) : setTimeout(wait, 50); wait(); }}))"
        ));
    }

    /// The next line the page prints that `want` takes, within 10 seconds.
    fn line(&mut self, want: &dyn Fn(&str) -> bool, what: &str) -> String {
        wait(&self.lines, &mut self.seen, want, what)
    }

    /// The last line of the game's that came, after waiting `ms` for more.
    fn latest(&mut self, ms: u64) -> String {
        std::thread::sleep(Duration::from_millis(ms));
        while let Ok(line) = self.lines.try_recv() {
            self.seen.push(line);
        }
        self.seen.iter().rev().find(|line| line.starts_with("look ")).cloned().unwrap_or_default()
    }

    /// The canvas's middle (in the top page's coordinates).
    fn middle(&mut self) -> (f64, f64) {
        let game = self.game();
        let at = self.js(&format!(
            "(() => {{ const b = {game}.document.querySelector('canvas').getBoundingClientRect(); const f = document.querySelector('iframe'); const o = f ? f.getBoundingClientRect() : {{ left: 0, top: 0 }}; return [o.left + b.left + b.width / 2, o.top + b.top + b.height / 2]; }})()"
        ));
        (at[0].as_f64().unwrap(), at[1].as_f64().unwrap())
    }

    fn click(&mut self, (x, y): (f64, f64), count: u32) {
        for (kind, buttons) in [("mouseMoved", 0), ("mousePressed", 1), ("mouseReleased", 0)] {
            self.tools.call(
                "Input.dispatchMouseEvent",
                json!({ "type": kind, "x": x, "y": y, "button": "left", "buttons": buttons, "clickCount": count }),
            );
            std::thread::sleep(Duration::from_millis(60));
        }
    }

    fn key(&mut self, kind: &str, key: &str, code: &str, virtual_key: u32) {
        let text = match key {
            "Enter" => Some("\r"),
            " " => Some(" "),
            _ if key.len() == 1 => Some(key),
            _ => None,
        };
        let mut event =
            json!({ "type": kind, "key": key, "code": code, "windowsVirtualKeyCode": virtual_key });
        if let (Some(text), "keyDown") = (text, kind) {
            event["text"] = json!(text);
        } else if kind == "keyDown" {
            event["type"] = json!("rawKeyDown");
        }
        self.tools.call("Input.dispatchKeyEvent", event);
        std::thread::sleep(Duration::from_millis(80));
    }

    fn press(&mut self, key: &str, code: &str, virtual_key: u32) {
        self.key("keyDown", key, code, virtual_key);
        self.key("keyUp", key, code, virtual_key);
    }

    fn held(&mut self) -> bool {
        let game = self.game();
        self.js(&format!("{game}.document.pointerLockElement === {game}.document.querySelector('canvas')"))
            == json!(true)
    }

    fn checksum(&mut self) -> String {
        let game = self.game();
        self.js(&format!("{game}.frost.checksum()")).as_str().unwrap_or_default().to_owned()
    }
}

/// The next of `lines` that `want` takes, within 10 seconds; the others are kept in `seen`.
fn wait(lines: &Receiver<String>, seen: &mut Vec<String>, want: &dyn Fn(&str) -> bool, what: &str) -> String {
    let until = Instant::now() + Duration::from_secs(10);
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        match lines.recv_timeout(left) {
            Ok(line) if want(&line) => return line,
            Ok(line) => seen.push(line),
            Err(_) => break,
        }
    }
    panic!("{what} never came; the page said:\n{}", seen.join("\n"))
}

/// The first number after `word ` in a line of `fixtures/look`'s.
fn said(line: &str, word: &str) -> String {
    line.split(' ').skip_while(|part| *part != word).nth(1).unwrap_or_default().to_owned()
}

fn exported(fixture_file: &str, folder: &Path) -> std::path::PathBuf {
    let out = folder.join("site");
    let game = fixture(fixture_file);
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    out
}

#[test]
fn the_page_takes_the_pointer_on_a_press_pauses_on_esc_and_gives_it_back_on_resume() {
    if !web_allowed("the_page_takes_the_pointer_on_a_press_pauses_on_esc_and_gives_it_back_on_resume") {
        return;
    }
    let folder = scratch("web_around");
    let out = exported("look/game.toml", &folder);
    let (port, _reports) = serve(out);
    let mut page = Page::open(port, "?backend=gl", &folder.join("chrome"));
    page.shown();

    // Opened alone, no press has started it: the page asks for one.
    assert_eq!(
        page.js("document.getElementById('over').classList.contains('ask')"),
        json!(true),
        "\"Click to play\""
    );
    // The press takes the pointer, and is not the game's: no shot.
    let middle = page.middle();
    page.click(middle, 1);
    assert!(page.held(), "the press on the game took the pointer");
    let line = page.latest(400);
    assert_eq!((said(&line, "held"), said(&line, "fired")), ("true".into(), "0".into()), "{line}");
    assert_eq!(
        page.js("getComputedStyle(document.getElementById('ctl')).display"),
        json!("none"),
        "no controls while it holds the pointer"
    );
    // Held, a press is the game's.
    page.click(middle, 1);
    let line = page.latest(300);
    assert_eq!(said(&line, "fired"), "1", "a press while held is a shot: {line}");

    // W held; then the pointer let go as Esc lets it go: the page pauses, its panel says why,
    // Resume has the focus, and no step runs.
    page.key("keyDown", "w", "KeyW", 87);
    let walking = said(&page.latest(800), "walked");
    page.js("document.exitPointerLock()");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(page.js("document.getElementById('paused').hidden"), json!(false), "the page's panel");
    assert_eq!(page.js("document.querySelector('#paused p').textContent"), json!("You pressed Esc."));
    assert_eq!(page.js("document.activeElement.id"), json!("resume"), "Resume has the focus");
    let still = page.checksum();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(page.checksum(), still, "no step runs while the page pauses");
    // Enter resumes and takes the pointer back at once; W was let go when it paused.
    page.press("Enter", "Enter", 13);
    std::thread::sleep(Duration::from_millis(300));
    assert!(page.held(), "Enter took the pointer back");
    assert_eq!(page.js("document.getElementById('paused').hidden"), json!(true));
    let walked = said(&page.latest(800), "walked");
    assert_ne!(page.checksum(), still, "the clock runs again");
    assert_eq!(
        walked,
        said(&page.latest(600), "walked"),
        "W was let go at the pause (it walked {walking} before)"
    );
    page.key("keyUp", "w", "KeyW", 87);

    // P, which the game leaves free, pauses; P again takes the pointer and plays.
    page.press("p", "KeyP", 80);
    assert_eq!(page.js("document.getElementById('paused').hidden"), json!(false), "P paused");
    page.press("p", "KeyP", 80);
    std::thread::sleep(Duration::from_millis(300));
    assert!(page.held(), "P again took the pointer back");

    // The window left, after the person has played: keys let go, paused, said so. A headless
    // page keeps its focus whatever is done to it, so it is told what a window that went
    // tells it: no focus, then a blur.
    page.js("document.hasFocus = () => false; window.dispatchEvent(new Event('blur')), 1");
    std::thread::sleep(Duration::from_millis(300));
    let why = page.js("document.querySelector('#paused p').textContent");
    assert_eq!(why, json!("Paused while you were away."), "the panel after the window went");
    page.js("delete document.hasFocus, window.dispatchEvent(new Event('focus')), 1");

    // A page that drives the clock gets no pause, panel or controls.
    page.js("frost.drive(true), 1");
    assert_eq!(page.js("document.getElementById('paused').hidden"), json!(true), "driven: the panel goes");
    assert_eq!(page.js("getComputedStyle(document.getElementById('ctl')).display"), json!("none"));
    page.js("frost.drive(false), 1");
}

#[test]
fn a_game_with_its_own_pause_hears_the_pointer_go_and_takes_it_back_on_its_own_press() {
    if !web_allowed("a_game_with_its_own_pause_hears_the_pointer_go_and_takes_it_back_on_its_own_press") {
        return;
    }
    let folder = scratch("web_around_own");
    let out = exported("look/own.toml", &folder);
    let (port, _reports) = serve(out);
    let mut page = Page::open(port, "?backend=gl", &folder.join("chrome"));
    page.shown();
    assert_eq!(
        page.js("document.getElementById('over').classList.contains('ask')"),
        json!(false),
        "the game asks in its own words"
    );
    assert_eq!(
        page.js("document.querySelector('#ctl [data-do=pause]').hidden"),
        json!(true),
        "no pause in the corner"
    );
    let middle = page.middle();
    page.click(middle, 1);
    assert!(page.held(), "the press took the pointer");
    page.js("document.exitPointerLock()");
    let line = page.line(&|line| line.ends_with("menu true"), "the game's own menu");
    assert_eq!(said(&line, "held"), "false");
    assert_eq!(
        page.js("document.getElementById('paused').hidden"),
        json!(true),
        "the page draws nothing over it"
    );
    // The game's own press: it closes its menu, asks for the pointer, and the page takes it
    // on that press.
    page.click(middle, 1);
    page.line(&|line| line.ends_with("menu false"), "the menu closed");
    std::thread::sleep(Duration::from_millis(300));
    assert!(page.held(), "the game's own press took the pointer back");
}

#[test]
fn in_a_frame_the_game_s_keys_never_scroll_the_page_and_a_sandboxed_frame_says_it_cannot_hold_the_mouse() {
    if !web_allowed(
        "in_a_frame_the_game_s_keys_never_scroll_the_page_and_a_sandboxed_frame_says_it_cannot_hold_the_mouse",
    ) {
        return;
    }
    let folder = scratch("web_around_frame");
    let out = exported("look/game.toml", &folder);
    let host = |sandbox: &str| {
        format!("<!doctype html><body style=\"margin:0\"><iframe src=\"index.html?backend=gl\" {sandbox} allow=\"fullscreen; gamepad; autoplay\" style=\"width:640px;height:360px;border:0\"></iframe><div style=\"height:3000px\"></div></body>")
    };
    std::fs::write(out.join("host.html"), host("")).unwrap();
    std::fs::write(out.join("sandboxed.html"), host("sandbox=\"allow-scripts allow-same-origin\"")).unwrap();
    let (port, _reports) = serve(out);

    let mut page = Page::open(port, "host.html", &folder.join("chrome-host"));
    page.shown();
    let middle = page.middle();
    page.click(middle, 1);
    assert!(page.held(), "the frame's game took the pointer");
    for (key, code, virtual_key) in
        [(" ", "Space", 32), ("ArrowDown", "ArrowDown", 40), ("PageDown", "PageDown", 34)]
    {
        page.press(key, code, virtual_key);
    }
    assert_eq!(page.js("scrollY"), json!(0), "the game's keys scrolled the page around it");

    let mut sandboxed = Page::open(port, "sandboxed.html", &folder.join("chrome-sandboxed"));
    sandboxed.shown();
    let middle = sandboxed.middle();
    sandboxed.click(middle, 1);
    std::thread::sleep(Duration::from_millis(300));
    let words =
        sandboxed.js("document.querySelector('iframe').contentDocument.getElementById('said').textContent");
    assert_eq!(words, json!("This page cannot hold the mouse here"), "the refusal is said");
    assert!(!sandboxed.held());
}

#[test]
fn m_mutes_and_the_site_remembers_and_a_keys_only_game_takes_a_double_click_for_fullscreen() {
    if !web_allowed("m_mutes_and_the_site_remembers_and_a_keys_only_game_takes_a_double_click_for_fullscreen")
    {
        return;
    }
    let folder = scratch("web_around_pong");
    let out = exported("pong/game.toml", &folder);
    let (port, _reports) = serve(out);
    let mut page = Page::open(port, "?backend=gl", &folder.join("chrome"));
    page.shown();
    // Pong's loader shows its title, so its corner has three dots: drawn by their stroke, as
    // the other controls are, and where they were when the controls open.
    let dots = "(() => { const p = document.querySelector('#mark path'), s = getComputedStyle(p), b = p.getBoundingClientRect(), m = document.getElementById('mark').getBoundingClientRect(); return [s.stroke, s.strokeWidth, b.top >= m.top && b.bottom <= m.bottom] })()";
    let closed = page.js(dots);
    assert!(closed[0] != json!("none") && closed[1] != json!("0px") && closed[2] == json!(true), "{closed}");
    page.js("document.getElementById('ctl').classList.add('open'), 1");
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(page.js(dots), closed, "the dots stay in their button when the controls open");
    page.js("document.getElementById('ctl').classList.remove('open'), 1");
    page.press("m", "KeyM", 77);
    assert_eq!(page.js("frost.audio.muted"), json!(true), "M muted the page's sound");
    assert_eq!(page.js("localStorage.getItem('frost.muted')"), json!("1"), "and the site remembers it");
    page.js("location.reload(), 1");
    page.line(&|line| line.starts_with("frost_player: playing"), "the game playing again");
    page.shown();
    assert_eq!(page.js("frost.audio.muted"), json!(true), "still muted after a reload");
    let middle = page.middle();
    page.click(middle, 2);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(page.js("!!document.fullscreenElement"), json!(true), "a double-click: fullscreen");
    page.press("f", "KeyF", 70);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(page.js("!!document.fullscreenElement"), json!(false), "F: back from fullscreen");
}

#[test]
fn a_touch_screen_is_never_asked_for_the_pointer_and_keeps_its_controls_where_a_thumb_finds_them() {
    if !web_allowed(
        "a_touch_screen_is_never_asked_for_the_pointer_and_keeps_its_controls_where_a_thumb_finds_them",
    ) {
        return;
    }
    let folder = scratch("web_around_touch");
    let out = exported("look/game.toml", &folder);
    let (port, _reports) = serve(out);
    let mut page = Page::open(port, "?backend=gl", &folder.join("chrome"));
    page.tools.call(
        "Emulation.setDeviceMetricsOverride",
        json!({ "width": 844, "height": 390, "deviceScaleFactor": 3, "mobile": true }),
    );
    page.tools.call("Emulation.setTouchEmulationEnabled", json!({ "enabled": true, "maxTouchPoints": 5 }));
    page.js("location.reload(), 1");
    page.line(&|line| line.starts_with("frost_player: playing"), "the game playing again");
    page.shown();
    let (x, y) = page.middle();
    for kind in ["touchStart", "touchEnd"] {
        let points = if kind == "touchEnd" { json!([]) } else { json!([{ "x": x, "y": y, "id": 1 }]) };
        page.tools.call("Input.dispatchTouchEvent", json!({ "type": kind, "touchPoints": points }));
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(!page.held(), "a touch never asks for the pointer");
    assert_eq!(page.js("document.getElementById('over').classList.contains('touch')"), json!(true));
    let size = page.js("document.getElementById('mark').getBoundingClientRect().width");
    assert!(size.as_f64().unwrap() >= 44.0, "the mark is thumb-sized: {size}");
    // The look's loader is the engine's, so its corner has the engine's mark: filled, with no
    // stroke, and its two arcs apart when the controls open.
    let mark = "(() => { const p = [...document.querySelectorAll('#mark g path')], s = getComputedStyle(p[0]), at = q => q.getBoundingClientRect().top; return [p.length, s.fill, s.stroke, at(p[1]) - at(p[0])] })()";
    let closed = page.js(mark);
    assert!(closed[0] == json!(3) && closed[1] != json!("none") && closed[2] == json!("none"), "{closed}");
    page.js("document.getElementById('ctl').classList.add('open'), 1");
    std::thread::sleep(Duration::from_millis(600));
    let open = page.js(mark);
    assert!(open[3].as_f64().unwrap() > closed[3].as_f64().unwrap() + 1.5, "the mark opens: {closed} {open}");
    page.js("document.getElementById('ctl').classList.remove('open'), 1");
    let faded = page.js("parseFloat(getComputedStyle(document.getElementById('ctl')).opacity)");
    assert!(faded.as_f64().unwrap() > 0.4, "the controls stay where a thumb finds them: {faded}");
    // The game looks with the mouse's motion: the right half is a look surface, and a finger
    // dragged across it turns the game as the mouse does.
    let canvas = page.js("(() => { const b = document.querySelector('canvas').getBoundingClientRect(); return [b.left, b.top, b.width, b.height]; })()");
    let [left, top, width, height] = [0, 1, 2, 3].map(|at| canvas[at].as_f64().unwrap());
    let (x, y) = (left + width * 0.7, top + height * 0.8);
    let before = said(&page.latest(300), "look");
    page.tools.call(
        "Input.dispatchTouchEvent",
        json!({ "type": "touchStart", "touchPoints": [{ "x": x, "y": y, "id": 2 }] }),
    );
    for step in 1..=10 {
        let at = json!([{ "x": x + 8.0 * step as f64, "y": y, "id": 2 }]);
        page.tools.call("Input.dispatchTouchEvent", json!({ "type": "touchMove", "touchPoints": at }));
        std::thread::sleep(Duration::from_millis(30));
    }
    page.tools.call("Input.dispatchTouchEvent", json!({ "type": "touchEnd", "touchPoints": [] }));
    let after = said(&page.latest(400), "look");
    let turned = after.parse::<i64>().unwrap_or(0) - before.parse::<i64>().unwrap_or(0);
    assert!(turned > 20, "a finger dragged on the look surface turned the game: {before} to {after}");
    assert!(!page.held(), "and asked for no pointer");
}

/// A page of `out` in a frame of `width` by `height` (a site's embed), its host opened in a
/// phone (`Emulation.setDeviceMetricsOverride`, `mobile`) with touch, at `screen` wide and
/// `tall` high, the game shown.
fn phone_frame(out: &Path, folder: &Path, (screen, tall): (u32, u32), (width, height): (u32, u32)) -> Page {
    std::fs::write(
        out.join("phone.html"),
        format!("<!doctype html><meta name=\"viewport\" content=\"width=device-width\"><body style=\"margin:0\"><iframe src=\"index.html?backend=gl\" allow=\"fullscreen; gamepad; autoplay\" style=\"display:block;width:{width}px;height:{height}px;border:0;margin:120px auto\"></iframe></body>"),
    )
    .unwrap();
    let (port, _reports) = serve(out.to_owned());
    let mut page = Page::open(port, "phone.html", &folder.join(format!("chrome-{screen}-{width}")));
    page.tools.call(
        "Emulation.setDeviceMetricsOverride",
        json!({ "width": screen, "height": tall, "deviceScaleFactor": 3, "mobile": true }),
    );
    page.tools.call("Emulation.setTouchEmulationEnabled", json!({ "enabled": true, "maxTouchPoints": 5 }));
    page.js("location.reload(), 1");
    page.line(&|line| line.starts_with("frost_player: playing"), "the game playing again");
    page.shown();
    page
}

impl Page {
    /// A finger's tap at `(x, y)` of the top page: a touch's start and end, as a phone sends.
    fn tap(&mut self, (x, y): (f64, f64)) {
        let at = json!([{ "x": x, "y": y, "id": 1, "radiusX": 8, "radiusY": 8, "force": 1 }]);
        self.tools.call("Input.dispatchTouchEvent", json!({ "type": "touchStart", "touchPoints": at }));
        std::thread::sleep(Duration::from_millis(60));
        self.tools.call("Input.dispatchTouchEvent", json!({ "type": "touchEnd", "touchPoints": [] }));
        std::thread::sleep(Duration::from_millis(300));
    }

    /// The middle of the game's element `selector`, in the top page's coordinates.
    fn spot(&mut self, selector: &str) -> (f64, f64) {
        let game = self.game();
        let at = self.js(&format!(
            "(() => {{ const b = {game}.document.querySelector('{selector}').getBoundingClientRect(); const f = document.querySelector('iframe'); const o = f ? f.getBoundingClientRect() : {{ left: 0, top: 0 }}; return [o.left + b.left + b.width / 2, o.top + b.top + b.height / 2]; }})()"
        ));
        (at[0].as_f64().unwrap(), at[1].as_f64().unwrap())
    }

    /// Whether the corner's controls are open (the class, and the buttons shown).
    fn controls(&mut self) -> (bool, bool) {
        let game = self.game();
        let open = self.js(&format!(
            "(() => {{ const c = {game}.document.getElementById('ctl'); return [c.classList.contains('open'), {game}.getComputedStyle(c.querySelector('span')).display !== 'none'] }})()"
        ));
        (open[0] == json!(true), open[1] == json!(true))
    }
}

#[test]
fn in_a_phone_s_short_frame_the_open_controls_are_one_row_inside_it_off_the_middle() {
    if !web_allowed("in_a_phone_s_short_frame_the_open_controls_are_one_row_inside_it_off_the_middle") {
        return;
    }
    let folder = scratch("web_around_short");
    let out = exported("pong/game.toml", &folder);
    // A site's embed at 16:9 on phones 360, 390 and 430 wide, and the same phones on their
    // side, where the frame is tall enough for the column.
    for (screen, frame) in [
        ((360, 780), (316, 178)),
        ((390, 844), (346, 195)),
        ((430, 932), (386, 217)),
        ((844, 390), (560, 315)),
        ((932, 430), (640, 360)),
    ] {
        let mut page = phone_frame(&out, &folder, screen, frame);
        let (width, height) = (frame.0 as f64, frame.1 as f64);
        page.js(
            "document.querySelector('iframe').contentDocument.getElementById('ctl').classList.add('open'), 1",
        );
        std::thread::sleep(Duration::from_millis(400));
        let boxes = page.js("(() => { const d = document.querySelector('iframe').contentDocument, b = e => { const r = e.getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom]; }; return [b(d.getElementById('ctl')), [...d.querySelectorAll('#ctl button')].filter(e => e.offsetParent).map(b)]; })()");
        let number = |value: &Value, at: usize| value[at].as_f64().unwrap();
        let ctl = &boxes[0];
        let (left, top, right, bottom) = (number(ctl, 0), number(ctl, 1), number(ctl, 2), number(ctl, 3));
        let what = format!("phone {screen:?}, frame {frame:?}: controls at {ctl}");
        assert!(
            left >= 0.0 && top >= 0.0 && right <= width && bottom <= height,
            "clipped by the frame: {what}"
        );
        let buttons = boxes[1].as_array().unwrap();
        assert!(buttons.len() >= 4, "the mark and the controls: {what}");
        for button in buttons {
            let (w, h) = (number(button, 2) - number(button, 0), number(button, 3) - number(button, 1));
            assert!(w >= 44.0 && h >= 44.0, "a control under 44 points ({w} by {h}): {what}");
        }
        if height <= 300.0 {
            let tops: Vec<f64> = buttons.iter().map(|button| number(button, 1)).collect();
            assert!(tops.iter().all(|at| (at - tops[0]).abs() < 1.0), "one row: {tops:?}, {what}");
            assert!(bottom <= height * 0.36, "the row keeps to the top edge, off the middle: {what}");
        } else {
            assert!(left >= width * 0.8, "the column keeps to the right edge: {what}");
        }
    }
}

#[test]
fn a_tap_on_the_mark_opens_the_controls_and_they_stay_until_the_mark_the_game_or_a_control() {
    if !web_allowed("a_tap_on_the_mark_opens_the_controls_and_they_stay_until_the_mark_the_game_or_a_control")
    {
        return;
    }
    let folder = scratch("web_around_tap");
    let out = exported("pong/game.toml", &folder);
    let mut page = phone_frame(&out, &folder, (390, 844), (346, 195));
    assert_eq!(page.controls(), (false, false), "closed at first");

    // A tap on the mark opens them, and they stay: past the two seconds the corner waits, and
    // with the focus back on the game.
    let mark = page.spot("#mark");
    page.tap(mark);
    assert_eq!(page.controls(), (true, true), "a tap on the mark opened them");
    let game = page.game();
    assert_eq!(
        page.js(&format!("{game}.document.getElementById('mark').getAttribute('aria-expanded')")),
        json!("true")
    );
    std::thread::sleep(Duration::from_millis(2500));
    page.js(&format!("{game}.document.querySelector('canvas').focus(), 1"));
    assert_eq!(page.controls(), (true, true), "still open after a wait and with the focus on the game");
    // Sound leaves them open, to be pressed back.
    let sound = page.spot("#ctl [data-do=sound]");
    page.tap(sound);
    assert_eq!(page.js(&format!("{game}.frost.audio.muted")), json!(true), "the sound went off");
    assert_eq!(page.controls(), (true, true), "sound leaves them open");
    page.tap(sound);
    // The mark again closes them.
    page.tap(mark);
    assert_eq!(page.controls(), (false, false), "the mark again closed them");
    // A tap on the game closes them.
    page.tap(mark);
    assert_eq!(page.controls(), (true, true));
    let (x, y) = page.middle();
    page.tap((x, y + 40.0));
    assert_eq!(page.controls(), (false, false), "a tap on the game closed them");
    // Restart and pause fold them away; pause shows its panel.
    page.tap(mark);
    let restart = page.spot("#ctl [data-do=restart]");
    page.tap(restart);
    assert_eq!(page.controls(), (false, false), "restart folded them away");
    page.tap(mark);
    let pause = page.spot("#ctl [data-do=pause]");
    page.tap(pause);
    assert_eq!(page.controls(), (false, false), "pause folded them away");
    assert_eq!(page.js(&format!("{game}.document.getElementById('paused').hidden")), json!(false), "paused");
}

#[test]
fn in_a_site_s_embed_esc_pauses_as_in_any_page_and_only_the_site_s_stop_ends_the_game() {
    if !web_allowed("in_a_site_s_embed_esc_pauses_as_in_any_page_and_only_the_site_s_stop_ends_the_game") {
        return;
    }
    let folder = scratch("web_around_embed");
    let out = exported("pong/game.toml", &folder);
    // The site's own player of a figure (docs/site/play.js) with the markup scripts/site makes
    // for it, its Play pressed as the page opens.
    let play = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/site/play.js");
    std::fs::copy(play, out.join("play.js")).unwrap();
    std::fs::write(
        out.join("embed.html"),
        "<!doctype html><body style=\"margin:0\"><style>.play-frame{display:block;width:640px;height:360px;border:0}</style>\
         <figure class=\"play\" data-name=\"Pong\" data-game=\"index.html?backend=gl\" data-gpu=\"1 MB\" data-gl=\"1 MB\"><div class=\"play-box\">\
         <button type=\"button\" class=\"play-go\"><span class=\"play-word\">Play <span class=\"play-size\"></span></span></button><i class=\"play-line\"></i></div>\
         <figcaption><span class=\"play-keys\" hidden>Esc pauses</span><button type=\"button\" class=\"play-stop\" hidden>Stop</button></figcaption></figure>\
         <script src=\"play.js\"></script><script>document.querySelector('.play-go').click()</script></body>",
    )
    .unwrap();
    let (port, _reports) = serve(out);
    let mut page = Page::open(port, "embed.html", &folder.join("chrome"));
    page.shown();
    let playing = "(() => { const f = document.querySelector('iframe'); return [!!f, document.querySelector('figure').classList.contains('playing'), f ? f.contentDocument.getElementById('paused').hidden : null] })()";
    let until = Instant::now() + Duration::from_secs(10);
    while page.js(playing)[1] != json!(true) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(page.js(playing), json!([true, true, true]), "the game plays in its frame");

    // Esc pauses, as in the game's own page; the frame stays.
    page.press("Escape", "Escape", 27);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(page.js(playing), json!([true, true, false]), "Esc paused the game and left its frame");
    let still = page.checksum();
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(page.checksum(), still, "no step runs while it is paused");
    // Esc on the panel resumes, as everywhere.
    page.press("Escape", "Escape", 27);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(page.js(playing), json!([true, true, true]), "Esc again resumed it");
    // The site's Stop ends it and gives the focus back to Play.
    page.js("document.querySelector('.play-stop').click(), 1");
    assert_eq!(
        page.js("[!!document.querySelector('iframe'), document.activeElement.className]"),
        json!([false, "play-go"])
    );
}

#[test]
fn the_site_s_games_with_a_display_along_the_top_have_their_controls_along_the_bottom() {
    if !web_allowed("the_site_s_games_with_a_display_along_the_top_have_their_controls_along_the_bottom") {
        return;
    }
    // Keepfall's stones and score, the shooter's score and best, Flint's score, wave and clock
    // are along the top; their project files ask for the bar (`[web] controls`).
    let keepfall = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/examples/keepfall/game.toml");
    for (name, game) in [
        ("keepfall", keepfall),
        ("shooter", fixture("shooter/game.toml")),
        ("flint", fixture("flint/game.toml")),
    ] {
        let folder = scratch(&format!("web_around_bar_{name}"));
        let out = folder.join("site");
        let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
        assert!(export.status.success(), "{name}: {}", String::from_utf8_lossy(&export.stderr));
        let (port, _reports) = serve(out);
        let mut page = Page::open(port, "?backend=gl", &folder.join("chrome"));
        page.shown();
        let at = page.js("(() => { const c = document.getElementById('ctl'), b = c.getBoundingClientRect(), f = document.querySelector('canvas').getBoundingClientRect(); return [c.className, (b.top - f.top) / f.height, (b.bottom - f.top) / f.height] })()");
        assert_eq!(at[0], json!("bar"), "{name}: the bar");
        let (top, bottom) = (at[1].as_f64().unwrap(), at[2].as_f64().unwrap());
        assert!(
            top > 0.8 && bottom <= 1.0,
            "{name}: the controls keep to the bottom, inside the frame: {at}"
        );
    }
}

#[test]
fn on_a_touch_screen_the_bar_keeps_to_the_bottom_edge_of_a_short_frame() {
    if !web_allowed("on_a_touch_screen_the_bar_keeps_to_the_bottom_edge_of_a_short_frame") {
        return;
    }
    // The shooter asks for the bar. On a touch screen the corner's place (top and right) once
    // applied to the bar too, which kept its bottom: it spanned the frame's height, its buttons
    // across the middle of the game.
    let folder = scratch("web_around_bar_touch");
    let out = exported("shooter/game.toml", &folder);
    for (screen, frame) in [((390, 844), (346, 195)), ((844, 390), (560, 315))] {
        let mut page = phone_frame(&out, &folder, screen, frame);
        let at = page.js("(() => { const d = document.querySelector('iframe').contentDocument, c = d.getElementById('ctl'), r = c.getBoundingClientRect(); return [c.className, r.left, r.top, r.right, r.bottom] })()");
        let number = |n: usize| at[n].as_f64().unwrap();
        let (width, height) = (frame.0 as f64, frame.1 as f64);
        assert_eq!(at[0], json!("bar"), "{at}");
        assert!(
            number(1) >= 0.0 && number(3) <= width && number(4) <= height - 9.0,
            "inside the frame: {at}"
        );
        assert!(number(4) - number(2) <= 60.0, "one row of thumb-sized buttons: {at}");
        assert!(number(2) >= height * 0.64, "it keeps to the bottom edge, off the middle: {at}");
    }
}

#[test]
fn a_game_with_others_is_never_paused_by_a_window_left_and_the_page_says_to_click_when_it_has_no_focus() {
    if !web_allowed(
        "a_game_with_others_is_never_paused_by_a_window_left_and_the_page_says_to_click_when_it_has_no_focus",
    ) {
        return;
    }
    // Each game in a page around it, whose button takes the focus as another window would.
    let framed = |game: &Path, folder: &Path| {
        let out = folder.join("site");
        let export = frost().args(["export", "web"]).arg(game).arg("--out").arg(&out).output().unwrap();
        assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
        std::fs::write(
            out.join("host.html"),
            "<!doctype html><body style=\"margin:0\"><iframe src=\"index.html?backend=gl\" style=\"width:640px;height:360px;border:0\"></iframe><button>Elsewhere</button></body>",
        )
        .unwrap();
        let (port, _reports) = serve(out);
        let mut page = Page::open(port, "host.html", &folder.join("chrome"));
        page.shown();
        page
    };
    // What the page says: "Click to play", and its pause's panel.
    let says = "(() => { const page = document.querySelector('iframe').contentDocument; return [getComputedStyle(page.getElementById('ask')).display !== 'none', !page.getElementById('paused').hidden]; })()";
    let left = "document.querySelector('iframe').contentDocument.exitPointerLock(), document.querySelector('button').focus(), 1";
    let back = "document.querySelector('iframe').contentWindow.focus(), 1";
    let settle = || std::thread::sleep(Duration::from_millis(300));

    // A game of keys, which never asks for the pointer: the words are the focus's alone.
    let mut page = framed(&fixture("duel/link.toml"), &scratch("web_around_net_keys"));
    assert_eq!(page.js(says), json!([true, false]), "opened behind: it says to click");
    page.click((12.0, 12.0), 1);
    settle();
    assert_eq!(page.js(says), json!([false, false]), "a click on the game and it plays");
    page.js(left);
    settle();
    assert_eq!(page.js(says), json!([true, false]), "left: the words, and no pause");
    page.js(back);
    settle();
    assert_eq!(page.js(says), json!([false, false]), "back: nothing over the game");
    drop(page);

    // A game that looks by the mouse: the pointer goes with the window.
    let folder = scratch("web_around_net_look");
    let look = std::fs::read_to_string(fixture("look/game.toml")).unwrap();
    let look = look.replace("\n[input]\n", "\n[net]\n\n[input]\nplayers = 2\n");
    std::fs::write(folder.join("game.toml"), look).unwrap();
    for file in ["scene.toml", "look.luau"] {
        std::fs::copy(fixture("look").join(file), folder.join(file)).unwrap();
    }
    let mut page = framed(&folder.join("game.toml"), &folder);
    let middle = page.middle();
    page.click(middle, 1);
    assert!(page.held(), "the click took the pointer");
    page.key("keyDown", "w", "KeyW", 87);
    settle();
    page.js(left);
    settle();
    assert_eq!(page.js(says), json!([true, false]), "left while it held the pointer: no pause");
    let walked = said(&page.latest(300), "walked");
    let stood = page.checksum();
    settle();
    assert_ne!(page.checksum(), stood, "the game goes on while the person is away");
    assert_eq!(said(&page.latest(300), "walked"), walked, "with W let go");
    page.key("keyUp", "w", "KeyW", 87);
    page.js(back);
    page.key("keyDown", "w", "KeyW", 87);
    settle();
    assert_ne!(said(&page.latest(300), "walked"), walked, "back: the first key is the game's");
    page.key("keyUp", "w", "KeyW", 87);
    page.click(middle, 1);
    assert!(page.held(), "a click takes the pointer back");
}
