//! `frost play DIR`: a folder `frost export web` wrote, served locally and on the LAN so that a browser
//! plays that export itself, as a static host would serve it. (`frost play GAME.apk` plays
//! an apk on a phone, as `frost export android --play` does: `export/play.rs`; `frost play
//! GAME.app` signs an app and plays it on an iPhone: `export/iphone.rs`.)
//!
//! It is the file server of `frost dev --web` (`web_dev.rs`: the same answers, media types,
//! `no-store` head, and refusals of another name or another site's page) over the
//! export's own files, and nothing more: no game is loaded, no protocol is served, no
//! WebSocket is answered, nothing is reloaded and nothing is written.

use std::net::{Ipv4Addr, TcpListener, UdpSocket};

mod qr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use frost_remote::RemoteError;

use crate::face::Face;
use crate::run::RunError;
use crate::web_dev::{listen, Site};

const USAGE: &str = "Usage: frost play DIR [--port N] [--no-qr] [--exit-after SECONDS]";

/// What a folder `frost export web` wrote has, each a file or a folder.
const EXPORTED: [(&str, bool); 4] = [("index.html", false), ("gpu", true), ("gl", true), ("game", true)];

/// What `frost play` was asked to do.
#[derive(Clone, Debug, PartialEq)]
struct Options {
    folder: PathBuf,
    /// The port to serve on; 0 picks a free one.
    port: u16,
    no_qr: bool,
    /// Stop by itself after this long. For scripts and tests.
    exit_after: Option<Duration>,
}

fn parse(args: &[String]) -> Result<Options, RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let (mut folder, mut port, mut exit_after) = (None, 0, None);
    let mut no_qr = false;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value =
            |what: &str| rest.next().ok_or_else(|| wrong(format!("`{arg}` needs {what} after it.")));
        match arg.as_str() {
            "--no-qr" => no_qr = true,
            "--port" => {
                let text = value("a port number")?;
                port = text.parse().map_err(|_| {
                    wrong(format!(
                        "`--port {text}` is not a port. Write a number from 0 to 65535; 0 picks a free one."
                    ))
                })?;
            }
            "--exit-after" => {
                let text = value("a number of seconds")?;
                let seconds =
                    text.parse::<f64>().ok().filter(|seconds| seconds.is_finite() && *seconds >= 0.0);
                exit_after = Some(Duration::from_secs_f64(seconds.ok_or_else(|| {
                    wrong(format!(
                        "`--exit-after {text}` is not a number of seconds. Write it like `--exit-after 5`."
                    ))
                })?));
            }
            flag if flag.starts_with("--") => {
                return Err(wrong(format!("`{flag}` is not an option of `frost play`.")))
            }
            path if folder.is_none() => folder = Some(PathBuf::from(path)),
            extra => return Err(wrong(format!("`{extra}` is a second folder. `frost play` takes one."))),
        }
    }
    let folder =
        folder.ok_or_else(|| wrong("which folder? Add one that `frost export web` wrote.".into()))?;
    Ok(Options { folder, port, exit_after, no_qr })
}

/// What `folder` lacks of an export, in the order an export has them: empty when it is
/// one. A folder that is not there lacks itself.
fn lacks(folder: &Path) -> Vec<String> {
    if !folder.is_dir() {
        return Vec::new();
    }
    let missing = EXPORTED.iter().filter(|(name, is_folder)| {
        let at = folder.join(name);
        !(if *is_folder { at.is_dir() } else { at.is_file() })
    });
    missing.map(|(name, is_folder)| format!("{name}{}", if *is_folder { "/" } else { "" })).collect()
}

/// `frost play`: serves until `--exit-after` has passed, or until it is stopped.
pub(crate) fn play(args: &[String]) -> Result<(), RunError> {
    // An apk `frost export android` wrote is played on a phone (`export/play.rs`).
    if args.first().is_some_and(|first| first.ends_with(".apk")) {
        crate::export::play_apk(args)?;
        eprintln!("next: frost devices");
        return Ok(());
    }
    // An app `frost export ios --device` wrote is signed and played on an iPhone.
    if args.first().is_some_and(|first| first.trim_end_matches('/').ends_with(".app")) {
        crate::export::play_app(&crate::export::IphoneTools::real(), args)?;
        eprintln!("next: frost devices");
        return Ok(());
    }
    let face = Face::new(Instant::now());
    let options = parse(args)?;
    let folder = &options.folder;
    let missing = lacks(folder);
    if !folder.is_dir() || !missing.is_empty() {
        return Err(RunError::NotExported { folder: folder.clone(), missing });
    }
    let port = options.port;
    let listener = TcpListener::bind(("0.0.0.0", port))
        .map_err(|error| RemoteError::Listen { port, reason: error.to_string() })?;
    let port = listener.local_addr().map_err(|error| RunError::Connection(error.to_string()))?.port();
    let address = format!("http://127.0.0.1:{port}/");
    // Programs read the address from this line, so away from a terminal it comes first.
    if !face.terminal() {
        println!("serving {address}");
    }
    print!("{}", face.ready("serving", &address));
    let lan = lan_address();
    if let Some(ip) = lan {
        let url = format!("http://{ip}:{port}/");
        println!("on your phone: {url}");
        if face.terminal() && !options.no_qr {
            if let Some(code) = qr::terminal(&url) {
                print!("{code}");
            }
        }
    } else {
        println!("on your phone: no LAN address found; connect this computer and phone to the same network.");
    }
    eprintln!("next: open {address}");
    listen(listener, Site { folder: folder.clone(), game: folder.join("game"), port, lan }, None);
    match options.exit_after {
        Some(after) => std::thread::sleep(after),
        None => loop {
            std::thread::park();
        },
    }
    Ok(())
}

/// Ask the routing table for the local address; UDP connect sends no packet.
fn lan_address() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind(("0.0.0.0", 0)).ok()?;
    socket.connect(("192.0.2.1", 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn the_command_line_names_one_folder_and_two_options() {
        assert_eq!(
            parse(&args("out --exit-after 2.5 --port 7000")).unwrap(),
            Options {
                folder: "out".into(),
                port: 7000,
                no_qr: false,
                exit_after: Some(Duration::from_millis(2500))
            }
        );
        for (line, says) in [
            ("", "which folder?"),
            ("out other", "`other` is a second folder"),
            ("out --watch", "`--watch` is not an option of `frost play`"),
            ("out --port", "`--port` needs a port number after it"),
            ("out --port 70000", "`--port 70000` is not a port"),
            ("out --exit-after soon", "`--exit-after soon` is not a number of seconds"),
        ] {
            let error = parse(&args(line)).unwrap_err().to_string();
            assert!(error.starts_with("E0501: ") && error.contains(says), "{line}: {error}");
        }
    }

    #[test]
    fn a_folder_is_an_export_when_it_has_the_page_both_players_and_the_game() {
        let folder = frost_platform::test_folder().join(format!("frost-play-lacks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("game")).unwrap();
        assert_eq!(lacks(&folder), ["index.html", "gpu/", "gl/"]);
        std::fs::write(folder.join("index.html"), "").unwrap();
        std::fs::create_dir_all(folder.join("gpu")).unwrap();
        // A file where a folder belongs is not one.
        std::fs::write(folder.join("gl"), "").unwrap();
        assert_eq!(lacks(&folder), ["gl/"]);
        std::fs::remove_file(folder.join("gl")).unwrap();
        std::fs::create_dir_all(folder.join("gl")).unwrap();
        assert_eq!(lacks(&folder), Vec::<String>::new());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
