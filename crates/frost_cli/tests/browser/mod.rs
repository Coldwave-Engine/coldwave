//! What the browser tests share: whether they run, the fixtures, a scratch folder, `frost`,
//! headless Chrome, and a server that takes a page's reports. `web.rs` and `web_sound.rs`
//! use it.
#![allow(dead_code, unused_imports)]

pub(crate) use std::fs;
pub(crate) use std::io::{BufRead, BufReader, Read, Write};
pub(crate) use std::net::{TcpListener, TcpStream};
pub(crate) use std::path::{Path, PathBuf};
pub(crate) use std::process::{Child, Command, ExitStatus, Stdio};
pub(crate) use std::sync::mpsc::{self, Receiver, Sender};
pub(crate) use std::time::{Duration, Instant};

/// Whether the web tests were asked for. Prints the line a skipped test ends on.
pub(crate) fn web_allowed(test: &str) -> bool {
    let allowed = std::env::var_os("FROST_WEB_TESTS").is_some_and(|value| value == "1");
    if !allowed {
        println!("SKIPPED {test}: it needs the Emscripten SDK and Chrome; set FROST_WEB_TESTS=1 to run it");
    }
    allowed
}

pub(crate) fn fixtures() -> PathBuf {
    fixture("2d")
}

pub(crate) fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name)
}

pub(crate) fn scratch(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

pub(crate) fn frost() -> Command {
    Command::new(env!("CARGO_BIN_EXE_frost"))
}

/// Where Chrome is.
pub(crate) fn chrome() -> PathBuf {
    if let Some(path) = std::env::var_os("FROST_CHROME") {
        return PathBuf::from(path);
    }
    let mac = PathBuf::from("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome");
    let windows = ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"].iter().filter_map(std::env::var_os);
    let windows = windows.map(|root| Path::new(&root).join("Google/Chrome/Application/chrome.exe"));
    if let Some(installed) = std::iter::once(mac).chain(windows).find(|file| file.is_file()) {
        return installed;
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let names = ["google-chrome", "chromium", "chromium-browser", "chrome"];
    std::env::split_paths(&path)
        .flat_map(|folder| names.map(|name| folder.join(name)))
        .find(|candidate| candidate.is_file())
        .expect("no Chrome was found; set FROST_CHROME to its path")
}

/// How long a Chrome that said it will close may take before it is killed. Only a stop for one
/// that hangs: a quiet machine's goes in a tenth of a second, and at a load of 150 one that
/// was well took twelve.
const HANGING: Duration = Duration::from_secs(30);

/// How long one that did not say so is given, and the time a close may take without a word.
const SOON: Duration = Duration::from_secs(3);

/// How a Chrome went that said it will close and was not killed.
pub(crate) struct Went {
    pub(crate) status: ExitStatus,
    /// Since it was asked.
    pub(crate) after: Duration,
}

/// Headless Chrome on one page, with a profile folder of its own. Closed and cleaned up
/// when dropped; only the process started here is touched. It is asked to close and
/// killed only if it does not ([`Browser::end`]): a Chrome that closes takes away the copy
/// of the whole application it made in the user's temporary folder on a Mac
/// (`X/com.google.Chrome.code_sign_clone/`), and a killed one leaves it there for good.
/// Nothing ties such a copy to the process that made it, so none is deleted here.
pub(crate) struct Browser {
    pub(crate) child: Child,
    pub(crate) profile: PathBuf,
    /// Whether the test asked for DevTools itself, and so reads the line naming its port.
    devtools: bool,
}

impl Browser {
    pub(crate) fn open(url: &str, profile: PathBuf) -> Self {
        Self::open_with(url, profile, &[])
    }

    /// The same, with more of Chrome's switches: `--remote-debugging-port=0` for a test
    /// that drives the page through DevTools (tests/devtools/). Every Chrome has that
    /// port, since it is asked to close through it.
    pub(crate) fn open_with(url: &str, profile: PathBuf, more: &[&str]) -> Self {
        const DEVTOOLS: &str = "--remote-debugging-port=0";
        let child = Command::new(chrome())
            .args(["--headless=new", "--no-first-run", "--no-default-browser-check", "--disable-extensions"])
            .args([
                "--window-size=1100,700",
                "--force-device-scale-factor=1",
                "--enable-logging=stderr",
                "--v=0",
                // A headless page gets no real key press; its audio may run without one.
                "--autoplay-policy=no-user-gesture-required",
            ])
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg(DEVTOOLS)
            .args(more.iter().filter(|switch| **switch != DEVTOOLS))
            .arg(url)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("Chrome starts");
        Self { child, profile, devtools: more.contains(&DEVTOOLS) }
    }

    /// Ends the browser: asks it to close (`Browser.close`, over the DevTools port it
    /// wrote into its profile), waits [`HANGING`] for it to go, or [`SOON`] if it did not
    /// answer, and kills it only if it is still there. The error says what did not happen.
    pub(crate) fn end(&mut self) -> Result<Went, String> {
        if let Ok(Some(status)) = self.child.try_wait() {
            return Err(format!("Chrome was gone before it was asked to close: {status}"));
        }
        let asked = Instant::now();
        let answer = ask_to_close(&self.profile);
        let until = Instant::now() + if answer.is_ok() { HANGING } else { SOON };
        let status = loop {
            match self.child.try_wait() {
                Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(10)),
                Ok(status) => break status,
                Err(error) => return Err(format!("Chrome could not be waited for: {error}")),
            }
        };
        let after = asked.elapsed();
        if status.is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        match (answer, status) {
            (Ok(()), Some(status)) => {
                if after > SOON {
                    println!("Chrome took {after:.1?} to close: {status}");
                }
                Ok(Went { status, after })
            }
            (Ok(()), None) => {
                Err(format!("Chrome said it will close, was still there after {after:.1?} and was killed"))
            }
            (Err(error), Some(status)) => {
                Err(format!("Chrome did not say it will close ({error}) and went: {status}"))
            }
            (Err(error), None) => Err(format!("Chrome did not say it will close ({error}) and was killed")),
        }
    }

    /// The lines the page prints to its console, as they come.
    pub(crate) fn console(&mut self) -> Receiver<String> {
        let (lines, receiver) = mpsc::channel();
        let errors = BufReader::new(self.child.stderr.take().unwrap());
        let devtools = self.devtools;
        std::thread::spawn(move || {
            for line in errors.lines().map_while(Result::ok) {
                // Chrome's line naming its DevTools port is passed on as it is to a test
                // that asked for DevTools, and to no other.
                if line.contains("DevTools listening on ") {
                    if devtools {
                        let _ = lines.send(line);
                    }
                    continue;
                }
                // Chrome writes: [pid:tid:time:INFO:CONSOLE:71] "the text", source: ...
                let Some((_, rest)) = line.split_once(":CONSOLE") else { continue };
                if let Some(text) = rest.split('"').nth(1) {
                    let _ = lines.send(text.to_owned());
                }
            }
        });
        receiver
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.end();
        let _ = fs::remove_dir_all(&self.profile);
    }
}

/// Sends `Browser.close` to the Chrome whose profile folder is `profile` and reads that it
/// will: its `DevToolsActivePort` file names the port and the browser's own socket. An error
/// when it could not be asked (it has not written the file yet, or is gone) or did not answer.
fn ask_to_close(profile: &Path) -> std::io::Result<()> {
    use std::io::Error;
    let named = fs::read_to_string(profile.join("DevToolsActivePort"))?;
    let mut lines = named.lines();
    let port = lines.next().and_then(|port| port.parse::<u16>().ok());
    let (Some(port), Some(path)) = (port, lines.next()) else {
        return Err(Error::other(format!("its port file says {named:?}")));
    };
    let mut stream = TcpStream::connect(("127.0.0.1", port))?;
    stream.set_read_timeout(Some(HANGING))?;
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: Y29sZHdhdmUtZXhwb3J0cw==\r\nSec-WebSocket-Version: 13\r\n\r\n"
    )?;
    // The answer's head a byte at a time, then one text frame, masked as a client's must
    // be (with zeros, which leave the text as it is).
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0u8; 1];
        stream.read_exact(&mut byte)?;
        head.push(byte[0]);
    }
    let close = br#"{"id":1,"method":"Browser.close"}"#;
    let mut frame = vec![0x81, 0x80 | close.len() as u8, 0, 0, 0, 0];
    frame.extend_from_slice(close);
    stream.write_all(&frame)?;
    // What it says to that: one text frame, short enough for its second byte to be its length.
    let mut start = [0u8; 2];
    stream.read_exact(&mut start)?;
    let mut said = vec![0u8; usize::from(start[1] & 0x7f)];
    stream.read_exact(&mut said)?;
    let said = String::from_utf8_lossy(&said);
    if said.starts_with(r#"{"id":1,"result""#) {
        Ok(())
    } else {
        Err(Error::other(format!("it said {said:?}")))
    }
}

/// What a page posted to `/report`.
pub(crate) struct Report {
    pub(crate) backend: String,
    pub(crate) lines: String,
    /// The bytes the page counted as they arrived, out of those the export told it of.
    pub(crate) download: String,
    /// What the page's sound did, a line each; empty for a game with no sounds.
    pub(crate) sounds: String,
    pub(crate) png: Vec<u8>,
}

/// Serves `folder` on a free local port and forwards what pages post to `/report`, with
/// the two headers that isolate a page, as `frost dev --web` and `frost play` send them:
/// a game with 3D physics on threads plays its threaded player here.
pub(crate) fn serve(folder: PathBuf) -> (u16, Receiver<Report>) {
    serve_isolated(folder, true)
}

/// The same, isolated or not: a page that is not plays the plain player, as on a host
/// that sends no headers.
pub(crate) fn serve_isolated(folder: PathBuf, isolated: bool) -> (u16, Receiver<Report>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (reports, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (folder, reports) = (folder.clone(), reports.clone());
            std::thread::spawn(move || answer(stream, &folder, &reports, isolated));
        }
    });
    (port, receiver)
}

pub(crate) fn answer(mut stream: TcpStream, folder: &Path, reports: &Sender<Report>, isolated: bool) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut request = String::new();
    reader.read_line(&mut request).unwrap();
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.to_ascii_lowercase(), value.trim().to_owned()));
        }
    }
    let header = |name: &str| headers.iter().find(|(known, _)| known == name).map(|(_, value)| value.clone());
    let mut parts = request.split(' ');
    let (method, target) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    let path = target.split('?').next().unwrap_or_default().trim_start_matches('/');

    let (status, kind, body) = if method == "POST" && path == "report" {
        let mut png = vec![0; header("content-length").and_then(|length| length.parse().ok()).unwrap_or(0)];
        reader.read_exact(&mut png).unwrap();
        let lines = percent_decoded(&header("x-frost-lines").unwrap_or_default());
        let (backend, download) =
            (header("x-frost-backend").unwrap_or_default(), header("x-frost-download").unwrap_or_default());
        let sounds = percent_decoded(&header("x-frost-sounds").unwrap_or_default());
        let _ = reports.send(Report { backend, lines, download, sounds, png });
        ("204 No Content", "text/plain", Vec::new())
    } else {
        // A name as the page asks for it, each part escaped, as a static host takes it.
        let path = percent_decoded(path);
        let file = folder.join(if path.is_empty() { "index.html" } else { &path });
        let kind = match file.extension().and_then(|extension| extension.to_str()) {
            Some("html") => "text/html",
            Some("js") => "text/javascript",
            Some("wasm") => "application/wasm",
            _ => "text/plain",
        };
        match fs::read(&file) {
            Ok(bytes) if !path.contains("..") => ("200 OK", kind, bytes),
            _ => ("404 Not Found", "text/plain", Vec::new()),
        }
    };
    let isolation = match isolated {
        true => "Cross-Origin-Opener-Policy: same-origin\r\nCross-Origin-Embedder-Policy: require-corp\r\n",
        false => "",
    };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{isolation}Connection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(&body));
}

pub(crate) fn percent_decoded(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes().iter();
    while let Some(&byte) = rest.next() {
        if byte == b'%' {
            let hex = [*rest.next().unwrap(), *rest.next().unwrap()];
            bytes.push(u8::from_str_radix(std::str::from_utf8(&hex).unwrap(), 16).unwrap());
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).unwrap()
}

/// A PNG as width, height and RGB bytes, whatever its own channels are.
pub(crate) fn rgb(png: &[u8]) -> (u32, u32, Vec<u8>) {
    // `frost` writes a frame of few colours with a palette: read it out as colour.
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    pixels.truncate(info.buffer_size());
    let (channels, grey) = match info.color_type {
        png::ColorType::Rgb => (3, false),
        png::ColorType::Rgba => (4, false),
        png::ColorType::Grayscale => (1, true),
        png::ColorType::GrayscaleAlpha => (2, true),
        other => panic!("a picture with {other:?} channels"),
    };
    let rgb = pixels
        .chunks_exact(channels)
        .flat_map(|pixel| if grey { [pixel[0]; 3] } else { [pixel[0], pixel[1], pixel[2]] })
        .collect();
    (info.width, info.height, rgb)
}

/// The game's files the page of `frost export web` into `out` fetches while the game plays:
/// those the pack's `later.toml` names (docs/design/web-loading.md), in `later.1.pack` on,
/// which the page's loader does not count.
pub(crate) fn later_files(out: &Path) -> Vec<String> {
    let pack = frost_remote::Pack::open(&out.join("game/game.pack")).unwrap();
    let later =
        pack.read(frost_remote::LATER).map(|text| String::from_utf8(text).unwrap()).unwrap_or_default();
    let names = later.lines().filter_map(|line| line.strip_prefix("name = \"")?.strip_suffix('"'));
    names.map(str::to_owned).collect()
}

/// Whether `frost export web` into `out` wrote the game's file `name` (from `game/`):
/// sealed in `game/game.pack`, or in a pack of its [`later_files`].
pub(crate) fn exported(out: &Path, name: &str) -> bool {
    let packs = (1..).map(|at| out.join(format!("game/later.{at}.pack"))).take_while(|pack| pack.is_file());
    packs
        .chain([out.join("game/game.pack")])
        .any(|pack| frost_remote::Pack::open(&pack).unwrap().read(name).is_ok())
}
