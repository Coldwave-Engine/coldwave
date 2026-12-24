//! A page a test drives by its own script: the exported page in headless Chrome with
//! DevTools on, and what a script run in it returns (`frost.replay`, `frost.seek` and the
//! rest; `docs/web-page.md`). For the web tests of every kind of game.
#![allow(dead_code)]

use super::browser::*;
use super::devtools;
use serde_json::{json, Value};

/// A page's browser with DevTools on, once the game on it has started: the console's
/// lines so far are checked for a refusal by the policy at the end ([`Driven::refused`]).
pub(crate) struct Driven {
    _browser: Browser,
    lines: Receiver<String>,
    tools: devtools::DevTools,
    seen: Vec<String>,
    /// The name of the page's object.
    object: String,
}

impl Driven {
    pub(crate) fn open(port: u16, backend: &str, size: &str, profile: PathBuf) -> Self {
        Self::open_named(port, backend, size, profile, "frost", "frost_player")
    }

    /// The same, at a room's link: `room` is the address's fragment, `#CODE`, or nothing.
    pub(crate) fn open_in(port: u16, backend: &str, size: &str, profile: PathBuf, room: &str) -> Self {
        Self::open_named(port, backend, &format!("{size}{room}"), profile, "frost", "frost_player")
    }

    /// The same, for a page whose object is `window.OBJECT` and whose player's lines
    /// start with `SAYS: `.
    pub(crate) fn open_named(
        port: u16,
        backend: &str,
        size: &str,
        profile: PathBuf,
        object: &str,
        says: &str,
    ) -> Self {
        Self::open_at(&format!("http://127.0.0.1:{port}/"), backend, size, profile, object, says)
    }

    /// The same, of the page served at `page`.
    pub(crate) fn open_at(
        page: &str,
        backend: &str,
        size: &str,
        profile: PathBuf,
        object: &str,
        says: &str,
    ) -> Self {
        let url = format!("{page}?backend={backend}&size={size}");
        // A window the whole canvas is in: what is past it is not the page's to show or to press.
        let sides = size.split(['x', '#']).filter_map(|side| side.parse::<u32>().ok()).collect::<Vec<_>>();
        let (wide, tall) = (sides.first().unwrap_or(&0) + 40, sides.get(1).unwrap_or(&0) + 200);
        let window = format!("--window-size={},{}", wide.max(1100), tall.max(700));
        let mut browser = Browser::open_with(&url, profile, &["--remote-debugging-port=0", &window]);
        let lines = browser.console();
        let mut seen = Vec::new();
        let mut wait = |want: &dyn Fn(&str) -> bool, what: &str| -> String {
            let until = Instant::now() + Duration::from_secs(60);
            while let Some(left) = until.checked_duration_since(Instant::now()) {
                match lines.recv_timeout(left) {
                    Ok(line) if want(&line) => return line,
                    Ok(line) => seen.push(line),
                    Err(_) => break,
                }
            }
            panic!("{backend}: {what} never came; the page said:\n{}", seen.join("\n"))
        };
        let tools_port =
            devtools::port_in(&wait(&|line| devtools::port_in(line).is_some(), "Chrome's DevTools port"))
                .expect("the line read was the port's");
        let playing = format!("{says}: playing");
        wait(&|line| line.starts_with(&playing), "the game starting");
        let tools = devtools::DevTools::connect(&devtools::page_socket(tools_port, page));
        Self { _browser: browser, lines, tools, seen, object: object.to_owned() }
    }

    /// Runs `script`, the body of an async function that returns what `JSON.stringify`
    /// takes, in the page, and gives what it returned.
    pub(crate) fn run(&mut self, script: &str) -> Value {
        let object = &self.object;
        let expression = format!(
            "(async function () {{ await {object}.ready; {script} }})().then(JSON.stringify, \
             function (error) {{ return JSON.stringify({{ threw: String(error) }}); }})"
        );
        let answer = self.tools.call(
            "Runtime.evaluate",
            json!({ "expression": expression, "awaitPromise": true, "returnByValue": true }),
        );
        let text = answer["result"]["value"].as_str().unwrap_or_else(|| panic!("{answer}"));
        let value: Value = serde_json::from_str(text).unwrap();
        assert!(value.get("threw").is_none(), "the page's script threw: {value}");
        value
    }

    /// A finger put down and lifted at a place on the page.
    pub(crate) fn tap(&mut self, x: f64, y: f64) {
        for (kind, fingers) in [("touchStart", json!([{ "x": x, "y": y }])), ("touchEnd", json!([]))] {
            self.tools.call("Input.dispatchTouchEvent", json!({ "type": kind, "touchPoints": fingers }));
        }
    }

    /// The mouse pressed and let go at a place on the page.
    pub(crate) fn click(&mut self, x: f64, y: f64) {
        for (kind, buttons) in [("mousePressed", 1), ("mouseReleased", 0)] {
            let event = json!({ "type": kind, "x": x, "y": y, "button": "left", "buttons": buttons, "clickCount": 1 });
            self.tools.call("Input.dispatchMouseEvent", event);
        }
    }

    /// A key of the keyboard put down, or lifted: its name, its place and its number.
    pub(crate) fn key(&mut self, down: bool, (key, code, number): (&str, &str, u32)) {
        let kind = if down { "rawKeyDown" } else { "keyUp" };
        let event = json!({ "type": kind, "key": key, "code": code, "windowsVirtualKeyCode": number });
        self.tools.call("Input.dispatchKeyEvent", event);
    }

    /// How far across and down the page the middle of what it shows in a colour is, 0 at its
    /// left and top and 1 at its right and bottom; `None` when it shows none of it.
    pub(crate) fn middle_of(&mut self, color: u32) -> Option<(f64, f64)> {
        let shot = self.tools.call("Page.captureScreenshot", json!({ "format": "png" }));
        let [_, r, g, b] = color.to_be_bytes();
        let script = format!(
            "var file = await fetch('data:image/png;base64,{}'), image = await createImageBitmap(await file.blob());
             var on = new OffscreenCanvas(image.width, image.height).getContext('2d'), cols = 0, rows = 0, n = 0;
             on.drawImage(image, 0, 0);
             var at = on.getImageData(0, 0, image.width, image.height).data;
             for (var i = 0; i < at.length; i += 4)
                 if (Math.abs(at[i] - {r}) + Math.abs(at[i + 1] - {g}) + Math.abs(at[i + 2] - {b}) < 40)
                     cols += i / 4 % image.width, rows += Math.floor(i / 4 / image.width), n++;
             return n ? [cols / n / image.width, rows / n / image.height] : null;",
            shot["data"].as_str().unwrap_or_else(|| panic!("no picture: {shot}"))
        );
        let at = self.run(&script);
        Some((at[0].as_f64()?, at[1].as_f64()?))
    }

    /// Every line on the console so far, after the game started.
    pub(crate) fn said(&mut self) -> Vec<String> {
        self.seen.extend(self.lines.try_iter());
        self.seen.clone()
    }

    /// What the browser refused under the policy, and every error the page's scripts did
    /// not catch, from the console so far.
    pub(crate) fn refused(&mut self) -> Vec<String> {
        self.seen.extend(self.lines.try_iter());
        let refused = |line: &&String| {
            line.contains("refused by the policy")
                || line.contains("EvalError")
                || line.contains("page error: ")
        };
        self.seen.iter().filter(refused).cloned().collect()
    }
}
