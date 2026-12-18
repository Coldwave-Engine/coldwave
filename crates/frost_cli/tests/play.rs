//! `frost play DIR` as a real process: a folder `frost export web` wrote, served for a
//! browser. The folder here is made by hand with the export's shape, so no player is
//! built and no browser is needed.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn frost() -> Command {
    Command::new(env!("CARGO_BIN_EXE_frost"))
}

/// A folder with what `frost export web` writes: the page, both players and the game.
fn exported(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("play").join(name);
    let _ = fs::remove_dir_all(&folder);
    for part in ["gpu", "gl", "game"] {
        fs::create_dir_all(folder.join(part)).unwrap();
    }
    fs::write(folder.join("index.html"), "<p>the page</p>").unwrap();
    for part in ["gpu", "gl"] {
        fs::write(folder.join(part).join("frost_player.js"), "// the player").unwrap();
        fs::write(folder.join(part).join("frost_player.wasm"), b"\0asm").unwrap();
    }
    fs::write(folder.join("game/game.toml"), "scene = \"scene.toml\"\n").unwrap();
    folder
}

/// Starts `frost play` and reads the address it prints first.
fn start(folder: &Path, seconds: &str) -> (Child, u16) {
    let mut child = frost()
        .args(["play", folder.to_str().unwrap(), "--exit-after", seconds])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut first = String::new();
    BufReader::new(child.stdout.as_mut().unwrap()).read_line(&mut first).unwrap();
    let port = first
        .strip_prefix("serving http://127.0.0.1:")
        .and_then(|rest| rest.trim_end().strip_suffix('/'))
        .and_then(|port| port.parse().ok())
        .unwrap_or_else(|| panic!("the first line is the address: {first:?}"));
    (child, port)
}

/// The status line, the `Content-Type` and the body of one GET.
fn get(port: u16, path: &str) -> (String, String, Vec<u8>) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    write!(stream, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").unwrap();
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).unwrap();
    let split = answer.windows(4).position(|four| four == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&answer[..split]).into_owned();
    let kind = head.lines().find_map(|line| line.strip_prefix("Content-Type: ")).unwrap_or_default();
    assert!(head.contains("\r\nCache-Control: no-store\r\n"), "{head}");
    (head.lines().next().unwrap_or_default().to_owned(), kind.to_owned(), answer[split + 4..].to_vec())
}

/// Waits for the process to end on its own, for at most `limit`.
fn ends_within(child: &mut Child, limit: Duration) -> bool {
    let waited = Instant::now();
    while waited.elapsed() < limit {
        if child.try_wait().unwrap().is_some() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    false
}

#[test]
fn an_export_is_served_as_a_static_host_serves_it_and_stops_when_asked() {
    let folder = exported("served");
    let started = Instant::now();
    let (mut child, port) = start(&folder, "3");
    let (status, kind, body) = get(port, "/");
    assert_eq!(
        (status.as_str(), kind.as_str(), body.as_slice()),
        ("HTTP/1.1 200 OK", "text/html; charset=utf-8", &b"<p>the page</p>"[..])
    );
    let (status, kind, body) = get(port, "/gl/frost_player.wasm");
    assert_eq!(
        (status.as_str(), kind.as_str(), body.as_slice()),
        ("HTTP/1.1 200 OK", "application/wasm", &b"\0asm"[..])
    );
    let (_, kind, _) = get(port, "/gpu/frost_player.js");
    assert_eq!(kind, "text/javascript");
    let (status, kind, body) = get(port, "/game/game.toml");
    assert_eq!((status.as_str(), kind.as_str()), ("HTTP/1.1 200 OK", "text/plain; charset=utf-8"));
    assert_eq!(body, b"scene = \"scene.toml\"\n", "the export's own copy of the game");
    // Nothing but the folder: no WebSocket for reloads, nothing outside it.
    assert_eq!(get(port, "/dev").0, "HTTP/1.1 404 Not Found");
    assert_eq!(get(port, "/../play/served/index.html").0, "HTTP/1.1 404 Not Found");

    assert!(ends_within(&mut child, Duration::from_secs(20)), "--exit-after ends it");
    assert!(started.elapsed() >= Duration::from_secs(3));
    let status = child.wait().unwrap();
    assert!(status.success(), "{status}");
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err(), "and nothing serves there any more");
    let entries = |folder: &Path| fs::read_dir(folder).unwrap().count();
    assert_eq!(entries(&folder), 4, "nothing was written into the folder");
}

#[test]
fn what_is_not_an_export_is_refused_in_one_sentence() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("play");
    let half = exported("half");
    fs::remove_dir_all(half.join("gpu")).unwrap();
    fs::remove_file(half.join("index.html")).unwrap();
    let project = root.join("game.toml");
    fs::write(&project, "scene = \"scene.toml\"\n").unwrap();
    for (folder, says) in [
        (half.clone(), "half is not a folder `frost export web` wrote: it has no index.html and no gpu/; export a game into it with `frost export web GAME.toml --out "),
        (root.join("nowhere"), "E0520: there is no folder "),
        (project.clone(), "game.toml is a project file, not a folder `frost export web` wrote; play the game itself in a browser with `frost dev "),
    ] {
        let output = frost().args(["play", folder.to_str().unwrap(), "--exit-after", "0"]).output().unwrap();
        let said = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{said}");
        assert!(said.starts_with("frost play: E0520: ") && said.contains(says), "{said}");
        assert_eq!(said.trim_end().lines().count(), 1, "{said}");
        assert!(output.stdout.is_empty(), "nothing is served");
    }
}
