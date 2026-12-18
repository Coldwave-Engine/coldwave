//! What the browser tests share: whether they run, the fixtures, a scratch folder, `frost`,
//! headless Chrome, and a server that takes a page's reports. `web.rs` and `web_sound.rs`
//! use it.
#![allow(dead_code, unused_imports)]

pub(crate) use std::fs;
pub(crate) use std::io::{BufRead, BufReader, Read, Write};
pub(crate) use std::net::{TcpListener, TcpStream};
pub(crate) use std::path::{Path, PathBuf};
pub(crate) use std::process::{Child, Command, Stdio};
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
    let mac = Path::new("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome");
    if mac.is_file() {
        return mac.to_owned();
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let names = ["google-chrome", "chromium", "chromium-browser", "chrome"];
    std::env::split_paths(&path)
        .flat_map(|folder| names.map(|name| folder.join(name)))
        .find(|candidate| candidate.is_file())
        .expect("no Chrome was found; set FROST_CHROME to its path")
}

/// Headless Chrome on one page, with a profile folder of its own. Killed and cleaned up
/// when dropped; only the process started here is touched.
pub(crate) struct Browser {
    pub(crate) child: Child,
    pub(crate) profile: PathBuf,
}

impl Browser {
    pub(crate) fn open(url: &str, profile: PathBuf) -> Self {
        Self::open_with(url, profile, &[])
    }

    /// The same, with more of Chrome's switches: `--remote-debugging-port=0` for a test
    /// that drives the page through DevTools (tests/devtools/).
    pub(crate) fn open_with(url: &str, profile: PathBuf, more: &[&str]) -> Self {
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
            .args(more)
            .arg(url)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("Chrome starts");
        Self { child, profile }
    }

    /// The lines the page prints to its console, as they come.
    pub(crate) fn console(&mut self) -> Receiver<String> {
        let (lines, receiver) = mpsc::channel();
        let errors = BufReader::new(self.child.stderr.take().unwrap());
        std::thread::spawn(move || {
            for line in errors.lines().map_while(Result::ok) {
                // With DevTools on, Chrome's line naming its port is passed on as it is.
                if line.contains("DevTools listening on ") {
                    let _ = lines.send(line);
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
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.profile);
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
        let file = folder.join(if path.is_empty() { "index.html" } else { path });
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
