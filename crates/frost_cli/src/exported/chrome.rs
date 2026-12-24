//! Headless Chrome with a page in it, and scripts run in that page: what `frost test
//! --exported web` plays an exported page with.
//!
//! Chrome is started on one address with a profile folder of its own and its DevTools
//! port open (`--remote-debugging-port=0`: it prints the port it took on its standard
//! error), the page is found among its targets and a WebSocket to it carries
//! `Runtime.evaluate`. The client is as small as that needs, with nothing but `std`: the
//! opening handshake, masked text frames out and unmasked ones in. Nothing here retries
//! and nothing waits for ever: a browser that does not answer in [`WAIT`] is an error
//! that says what was waited for. Only the process started here is ended, when the
//! [`Page`] is dropped, and its profile folder is taken away with it. It is asked to close
//! (`Browser.close`) and given [`CLOSING`] to go by itself, and killed only if it has not:
//! a Chrome that closes takes away what it made outside its profile, which on a Mac is a
//! copy of the whole application in the user's temporary folder
//! (`X/com.google.Chrome.code_sign_clone/`), and a killed one leaves it there for good.
//! Nothing ties such a copy to the process that made it (no name, no open file, no
//! argument), so none is ever deleted here: another Chrome's would look the same.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use frost_platform::slashed;
use serde_json::{json, Value};

/// How long one answer of the browser may take: a script that plays some hundreds of
/// steps of a heavy game and reads each world is the longest thing asked.
const WAIT: Duration = Duration::from_secs(120);

/// How long a Chrome asked to close may take before it is killed: one that is well goes in
/// a tenth of a second.
const CLOSING: Duration = Duration::from_secs(3);

/// Where Chrome is: `FROST_CHROME`, where its installer puts it on a Mac or on Windows, or a
/// program on `PATH`.
pub(super) fn find() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("FROST_CHROME").filter(|path| !path.is_empty()) {
        return Some(PathBuf::from(path)).filter(|path| path.is_file());
    }
    let mac = PathBuf::from("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome");
    let windows = ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"].iter().filter_map(std::env::var_os);
    let windows = windows.map(|root| Path::new(&root).join("Google/Chrome/Application/chrome.exe"));
    if let Some(installed) = std::iter::once(mac).chain(windows).find(|file| file.is_file()) {
        return Some(installed);
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let names = ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "chrome"];
    std::env::split_paths(&path)
        .flat_map(|folder| names.map(|name| folder.join(name)))
        .find(|file| file.is_file())
}

/// One page in a headless Chrome of its own.
pub(super) struct Page {
    child: Child,
    profile: PathBuf,
    stream: TcpStream,
    next: u64,
}

impl Page {
    /// Starts `chrome` on `url` with the profile folder `profile`, which is made anew, and
    /// connects to the page.
    pub(super) fn open(chrome: &Path, url: &str, profile: &Path) -> Result<Self, String> {
        let _ = std::fs::remove_dir_all(profile);
        let mut child = Command::new(chrome)
            .args(["--headless=new", "--no-first-run", "--no-default-browser-check", "--disable-extensions"])
            .args(["--window-size=1100,700", "--force-device-scale-factor=1", "--remote-debugging-port=0"])
            .arg(format!("--user-data-dir={}", slashed(profile)))
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("Chrome did not start ({}): {error}", slashed(chrome)))?;
        let errors = child.stderr.take();
        // From here on the process is this value's, ended when it is dropped.
        let mut page = Self { child, profile: profile.to_owned(), stream: unconnected()?, next: 1 };
        let port = port_said(errors.ok_or("Chrome's standard error was not given")?)?;
        page.stream = connect(&socket_of(port, url)?)?;
        Ok(page)
    }

    /// Runs `script`, the body of an async function, in the page once its `frost` object
    /// says the game is ready, and gives what it returned (what `JSON.stringify` takes).
    pub(super) fn run(&mut self, script: &str) -> Result<Value, String> {
        let expression = format!(
            "(async function () {{ await frost.ready; {script} }})().then(JSON.stringify, \
             function (error) {{ return JSON.stringify({{ threw: String(error) }}); }})"
        );
        let answer = self.call(
            "Runtime.evaluate",
            json!({ "expression": expression, "awaitPromise": true, "returnByValue": true }),
        )?;
        let text = answer["result"]["value"].as_str().ok_or_else(|| format!("the page answered {answer}"))?;
        let value: Value =
            serde_json::from_str(text).map_err(|error| format!("the page answered `{text}`: {error}"))?;
        match value.get("threw") {
            Some(threw) => Err(format!("the page's script threw: {}", threw.as_str().unwrap_or_default())),
            None => Ok(value),
        }
    }

    /// Whether the page's script has the `frost` object yet: asked until it has, since a
    /// page that is still loading has none.
    pub(super) fn wait_for_the_page(&mut self) -> Result<(), String> {
        let until = Instant::now() + WAIT;
        while Instant::now() < until {
            let asked = match self.call(
                "Runtime.evaluate",
                json!({ "expression": "typeof frost === 'object' && frost !== null && typeof frost.ready === 'object'", "returnByValue": true }),
            ) {
                Ok(asked) => asked,
                // A page served cross-origin isolated is moved to a process of its own as it
                // loads, and has no context to run a script in for that moment.
                Err(why) if why.contains("execution context") => {
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                }
                Err(why) => return Err(why),
            };
            if asked["result"]["value"] == json!(true) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Err("the exported page never made its `frost` object".to_owned())
    }

    /// Calls a DevTools method and returns its `result`, passing over what the page
    /// sends meanwhile.
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next;
        self.next += 1;
        let message = json!({ "id": id, "method": method, "params": params }).to_string();
        let sent = self.stream.write_all(&text_frame(message.as_bytes(), [0x5e, 0x1d, 0xa7, 0x09]));
        sent.map_err(|error| format!("the browser took no message: {error}"))?;
        loop {
            let frame = read_frame(&mut self.stream)?;
            let answer: Value = serde_json::from_slice(&frame)
                .map_err(|error| format!("the browser sent what is not JSON: {error}"))?;
            if answer["id"] == id {
                return match answer.get("error") {
                    Some(error) => Err(format!("{method} failed: {error}")),
                    None => Ok(answer["result"].clone()),
                };
            }
        }
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        // Asked to close, so that it cleans up after itself; then a close frame with no
        // reason, masked as a client's must be.
        let close = json!({ "id": self.next, "method": "Browser.close" }).to_string();
        let _ = self.stream.write_all(&text_frame(close.as_bytes(), [0; 4]));
        let _ = self.stream.write_all(&[0x88, 0x80, 0, 0, 0, 0]);
        end(&mut self.child, CLOSING);
        let _ = std::fs::remove_dir_all(&self.profile);
    }
}

/// Waits `within` for `child` to end by itself and kills it if it has not. Whether it
/// went by itself.
pub(super) fn end(child: &mut Child, within: Duration) -> bool {
    let until = Instant::now() + within;
    while Instant::now() < until {
        if matches!(child.try_wait(), Ok(Some(_)) | Err(_)) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}

/// A stream that stands in until the page's own is connected: one end of a connection
/// this program makes to itself.
fn unconnected() -> Result<TcpStream, String> {
    let wrong = |error: std::io::Error| format!("no local connection could be made: {error}");
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).map_err(wrong)?;
    TcpStream::connect(listener.local_addr().map_err(wrong)?).map_err(wrong)
}

/// The port in Chrome's line "DevTools listening on ws://127.0.0.1:PORT/devtools/browser/…",
/// or `None` for any other line.
pub(super) fn port_in(line: &str) -> Option<u16> {
    let rest = line.split_once("DevTools listening on ws://")?.1;
    rest.split('/').next()?.rsplit_once(':')?.1.parse().ok()
}

/// Reads Chrome's standard error until it says its DevTools port, on a thread that goes
/// on reading so that the browser never waits to write.
fn port_said(errors: impl Read + Send + 'static) -> Result<u16, String> {
    let (said, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(errors).lines().map_while(Result::ok) {
            if let Some(port) = port_in(&line) {
                let _ = said.send(port);
            }
        }
    });
    heard.recv_timeout(WAIT).map_err(|_| "Chrome never said its DevTools port".to_owned())
}

/// The WebSocket address of the page whose address starts with `url`, from the browser's
/// list of targets (`GET /json/list`).
fn socket_of(port: u16, url: &str) -> Result<String, String> {
    let wrong = |what: &str| format!("Chrome's DevTools port {what}");
    let mut stream = TcpStream::connect(("127.0.0.1", port)).map_err(|_| wrong("took no connection"))?;
    let _ = stream.set_read_timeout(Some(WAIT));
    write!(stream, "GET /json/list HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n")
        .map_err(|_| wrong("took no request"))?;
    // The answer's head, then as many bytes as it says: Chrome keeps the connection open.
    let mut reader = BufReader::new(stream);
    let mut length = None;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).map_err(|_| wrong("did not answer /json/list"))?;
        if line == "\r\n" || line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse::<usize>().ok();
            }
        }
    }
    let mut bytes = vec![0u8; length.ok_or_else(|| wrong("answered /json/list with no length"))?];
    reader.read_exact(&mut bytes).map_err(|_| wrong("cut its list of pages short"))?;
    let targets: Value =
        serde_json::from_slice(&bytes).map_err(|_| wrong("listed its pages as what is not JSON"))?;
    let page = targets.as_array().into_iter().flatten().find(|target| {
        target["type"] == "page" && target["url"].as_str().is_some_and(|at| at.starts_with(url))
    });
    let socket = page.and_then(|page| page["webSocketDebuggerUrl"].as_str());
    socket.map(str::to_owned).ok_or_else(|| format!("Chrome has no page at {url}"))
}

/// Opens the WebSocket at `ws` (`ws://127.0.0.1:PORT/devtools/page/ID`).
fn connect(ws: &str) -> Result<TcpStream, String> {
    let wrong = |error: std::io::Error| format!("the page's DevTools socket {ws}: {error}");
    let rest = ws.strip_prefix("ws://").ok_or_else(|| format!("not a ws:// address: {ws}"))?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let mut stream = TcpStream::connect(host).map_err(wrong)?;
    stream.set_read_timeout(Some(WAIT)).map_err(wrong)?;
    // The key is any 16 bytes in base64; the browser's accept line is not checked beyond
    // its status.
    write!(
        stream,
        "GET /{path} HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: Y29sZHdhdmUtZXhwb3J0cw==\r\nSec-WebSocket-Version: 13\r\n\r\n"
    )
    .map_err(wrong)?;
    // Read a byte at a time: nothing of the first frame may be taken with the head.
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0u8; 1];
        stream.read_exact(&mut byte).map_err(wrong)?;
        head.push(byte[0]);
    }
    match head.starts_with(b"HTTP/1.1 101") {
        true => Ok(stream),
        false => Err(format!(
            "the page refused the WebSocket: {}",
            String::from_utf8_lossy(&head).lines().next().unwrap_or("")
        )),
    }
}

/// A client's text frame: final, masked with `mask`, its length in the shortest form.
pub(super) fn text_frame(payload: &[u8], mask: [u8; 4]) -> Vec<u8> {
    let mut frame = vec![0x81];
    match payload.len() {
        n @ 0..=125 => frame.push(0x80 | n as u8),
        n @ 126..=0xffff => {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    frame.extend_from_slice(&mask);
    frame.extend(payload.iter().enumerate().map(|(at, byte)| byte ^ mask[at % 4]));
    frame
}

/// The text of the next message from the browser: its frames put together. A close, a
/// binary frame or a masked one is an error that says which.
pub(super) fn read_frame(from: &mut impl Read) -> Result<Vec<u8>, String> {
    let cut = |_| "the browser did not answer in time, or closed the connection".to_owned();
    let mut message = Vec::new();
    loop {
        let mut head = [0u8; 2];
        from.read_exact(&mut head).map_err(cut)?;
        let (fin, opcode, masked) = (head[0] & 0x80 != 0, head[0] & 0x0f, head[1] & 0x80 != 0);
        if opcode == 0x8 {
            return Err("the browser closed the connection".to_owned());
        }
        if masked || !(opcode == 0x1 || opcode == 0x0) {
            return Err(format!(
                "the browser sent a frame this client does not read: opcode {opcode}, masked {masked}"
            ));
        }
        let length = match head[1] & 0x7f {
            126 => {
                let mut n = [0u8; 2];
                from.read_exact(&mut n).map_err(cut)?;
                u64::from(u16::from_be_bytes(n))
            }
            127 => {
                let mut n = [0u8; 8];
                from.read_exact(&mut n).map_err(cut)?;
                u64::from_be_bytes(n)
            }
            n => u64::from(n),
        };
        let length = usize::try_from(length).ok().filter(|length| *length <= 256 << 20);
        let start = message.len();
        message.resize(start + length.ok_or("the browser sent a frame too large to read")?, 0);
        from.read_exact(&mut message[start..]).map_err(cut)?;
        if fin {
            return Ok(message);
        }
    }
}
