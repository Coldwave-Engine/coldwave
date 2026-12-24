//! `frost dev --web`: the game in a browser tab that reloads when a file is saved.
//!
//! The command exports the game (`export.rs`) with a page that opens a WebSocket back
//! to this server, serves the folder on 127.0.0.1, and watches the game's files. A saved
//! script is first loaded here, into a copy of the game with no window: if it does not
//! compile the error is printed and nothing is sent, so the tab keeps the code it had.
//! If it does, every open tab is sent the protocol's own message for it:
//!
//! ```json
//! {"jsonrpc":"2.0","method":"script.reload","params":{"name":"demo.luau","source":"..."}}
//! ```
//!
//! A C# script is compiled once more, for the page's .NET (`Session::csharp_for_page`), and
//! the message carries the assembly in base 64 and the stamp the page's engine finds it by
//! (`"assembly"`, `"stamp"`): the page loads it beside the game's scripts and swaps it in as
//! it plays, as a desktop does. The page this command publishes runs every class on .NET,
//! Fusion's too, untrimmed (`export.rs`'s `web` with `dev`); `frost export web` is as it was.
//!
//! Any other saved file of the game (a picture, a model, a sound, a shader, a scene) sends
//! `{"jsonrpc":"2.0","method":"files.changed","params":{"names":["art/hero.png"]}}`: the
//! page fetches each as it is now and hands it to its engine, which takes it in as a
//! served game does (a picture redrawn, what is only drawn or heard swapped in place with
//! the game going on, a scene restarting the game in the tab), with no new page and no new
//! download of the player. A saved project file that restarts the game sends
//! `{"jsonrpc":"2.0","method":"game.reset"}`, on which the page loads itself again. The
//! game's files are served straight from the project's folder, never from a copy; what
//! the export cooked from them (a model's `.vmsh`, an atlas's `.vatl`, a ground's `.vgrd`),
//! which the project's folder does not have, from the export's own `game/`.
//!
//! Time is told the same way. A line on this command's standard input that is the
//! protocol's `game.time` or `game.step` request is checked by the catalogue's own code
//! and then sent to every tab as it stands, so a tab is paused, slowed and stepped with
//! the words a window is:
//!
//! ```json
//! {"jsonrpc":"2.0","id":1,"method":"game.time","params":{"rate":0}}
//! {"jsonrpc":"2.0","id":2,"method":"game.step","params":{"steps":1}}
//! ```
//!
//! Nothing else is taken there (`E0516`): the game runs in the tab, so this command has
//! no world to answer about. A request that is refused is said on standard error.
//!
//! The server is for the one page it serves, on this machine. It listens on 127.0.0.1
//! only. A request must name it as it is reached, `Host: 127.0.0.1:PORT` or
//! `localhost:PORT`: another name that resolves here is how a page elsewhere gets a
//! browser to read a local server for it (DNS rebinding). A request that carries an
//! `Origin` must carry this server's own: any other is some other site's page, which
//! could otherwise open the WebSocket and be sent every script as it is saved. Both are
//! answered 403. The head of a request may be 16 KiB and has five seconds to arrive;
//! only GET is answered and no body is ever read; what a tab sends on the WebSocket is
//! dropped unread. There is no token: a person opens the address in a browser, and what
//! is served is the game's own files, read only.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use frost_platform::Watcher;
use frost_remote::web_socket::{accept_key, text_frame};
use frost_remote::{Changed, Dialect, RemoteError, Server, Session, Trust};
use serde_json::json;

use crate::export;
use crate::face::Face;
use crate::run::RunError;

/// How often the loop takes what its standard input and the watcher (`frost_platform`'s
/// `Watcher`, the one `frost dev` and `frost serve` watch with, on a thread of its own) have.
const LOOK_EVERY: Duration = Duration::from_millis(20);

/// A watch over the session's files, as `frost dev` makes one, and the page's own script.
fn watcher(session: &Session) -> Watcher {
    Watcher::start(session.files().iter().cloned().chain(page_script(session)), |_| {})
}

/// The files of the page's own script (`[web] script`).
fn page_script(session: &Session) -> Vec<PathBuf> {
    let files = session.page_script().unwrap_or_default();
    files.iter().map(|(name, _)| session.folder().join(name)).collect()
}

/// The open tabs: one stream each, written to when a file changes.
type Tabs = Arc<Mutex<Vec<TcpStream>>>;

/// Serves the game at `game` to browsers until `exit_after` has passed, or for good.
pub(crate) fn serve(
    game: &Path,
    port: u16,
    exit_after: Option<Duration>,
    face: Face,
) -> Result<(), RunError> {
    // The copy of the game that saved files are tried on, behind the protocol's checks.
    let mut server = Server::new(Session::load(game)?, Dialect::Protocol, Trust::Write);
    crate::run::warn("frost dev", server.session());
    // Each saved C# script is compiled for the tabs beside its check here.
    #[cfg(feature = "dotnet")]
    server.session().csharp_for_pages();
    // Said once: the page runs Fusion's classes on .NET, so a save needs no export.
    #[cfg(feature = "dotnet")]
    if !server.session().csharp_fusion_marked().is_empty() {
        eprintln!(
            "frost dev: the classes marked [FusionCompile] run on .NET in this page, so a saved script reaches it at once; the parity tests hold the two to one result, and `frost export web` compiles them with Fusion"
        );
    }
    if face.terminal() {
        print!("{}", face.header(&export::game_name(server.session(), game), server.session()));
    }
    let folder = std::env::temp_dir().join(format!("frost-dev-web-{}", std::process::id()));
    let exported = Session::load(game)
        .map_err(RunError::from)
        .and_then(|session| export::web(&session, game, &folder, true, false, export::Engine::default()));
    let served = exported.and_then(|_| {
        let listener = TcpListener::bind(("127.0.0.1", port))
            .map_err(|error| RemoteError::Listen { port, reason: error.to_string() })?;
        let port = listener.local_addr().map_err(|error| RunError::Connection(error.to_string()))?.port();
        // Programs read the address from this line, so away from a terminal it comes first.
        if !face.terminal() {
            println!("serving http://127.0.0.1:{port}/");
            print!("{}", face.header(&export::game_name(server.session(), game), server.session()));
        }
        print!("{}", face.ready("serving", &format!("http://127.0.0.1:{port}/")));

        let tabs: Tabs = Arc::default();
        let project = game.parent().unwrap_or(Path::new("")).to_owned();
        listen(listener, Site { folder: folder.clone(), game: project, port, lan: None }, Some(&tabs));
        // Served: the C# compiler is warmed for the first save (`csharp/warm.rs`).
        #[cfg(feature = "dotnet")]
        frost_script::CsharpHost::warm_compiler();
        watch(&mut server, &tabs, exit_after, face, (game, &folder));
        Ok(())
    });
    // The exported folder is this command's own; the project's files are untouched.
    let _ = fs::remove_dir_all(&folder);
    served
}

/// What a line of standard input makes the tabs do: the line itself, when it is a
/// `game.time` or `game.step` request the catalogue accepts. Otherwise why not.
fn time_order(server: &mut Server, line: &str) -> Result<String, String> {
    let method = serde_json::from_str::<serde_json::Value>(line)
        .ok()
        .and_then(|request| request["method"].as_str().map(str::to_owned));
    let method = method.filter(|method| method == "game.time" || method == "game.step").ok_or(
        "E0516: only game.time and game.step are taken here, each as one line of JSON-RPC. The game runs in the tab; for every other command use `frost dev` without `--web`, or `frost serve`.",
    )?;
    let reply = server.handle(line).unwrap_or_default();
    let reply: serde_json::Value = serde_json::from_str(&reply).unwrap_or_default();
    match reply["error"]["message"].as_str() {
        Some(refused) => Err(refused.to_owned()),
        None => Ok(method),
    }
}

/// Looks at the game's files until time is up, and tells the tabs what changed and what
/// standard input says about time. `site` is the game's project file and the folder the
/// tabs are served from, for what must be exported again.
fn watch(
    server: &mut Server,
    tabs: &Tabs,
    exit_after: Option<Duration>,
    face: Face,
    (game, folder): (&Path, &Path),
) {
    let (said, orders) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            if said.send(line).is_err() {
                break;
            }
        }
    });
    let ends = exit_after.map(|after| Instant::now() + after);
    let mut watch = watcher(server.session());
    while ends.is_none_or(|ends| Instant::now() < ends) {
        std::thread::sleep(LOOK_EVERY);
        for line in orders.try_iter().filter(|line| !line.trim().is_empty()) {
            match time_order(server, &line) {
                Ok(method) => {
                    let sent = send(tabs, line.trim());
                    let tabs = format!("{sent} tab{}", if sent == 1 { "" } else { "s" });
                    print!("{}", face.event("time", &method, &tabs, &format!("{method}: sent to {tabs}")));
                }
                Err(refused) => eprintln!("frost dev: {refused}"),
            }
        }
        let session = server.session();
        for (path, saved, _) in watch.changed() {
            let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            // A tab's .NET runtime has no compiler: a saved C# script that loads here is
            // compiled for it and sent with its assembly, which the tab loads as it plays.
            let sharp = path.extension().is_some_and(|kind| kind == "cs") && export::csharp_beside(session);
            let began = Instant::now();
            // The page's own script runs once a page: the page loads itself again.
            if page_script(session).contains(&path) {
                watch = watcher(session);
                tell(tabs, &json!({"jsonrpc": "2.0", "method": "game.reset"}), &name, began, face);
                continue;
            }
            // The tabs first: the script compiled for their .NET alone and sent, then taken
            // in here, which says why when it does not load (and compiled nothing again).
            let script = session.script_file(&path).map(str::to_owned).filter(|_| sharp);
            if let Some(message) = script.and_then(|script| for_page(session, &script, &path).ok()) {
                tell(tabs, &message, &name, began, face);
                if let Err(error) = session.file_changed(&path, saved) {
                    eprintln!("frost dev: {name} does not load, though the tabs have it.\n  {error}");
                }
                continue;
            }
            let message = match session.file_changed(&path, saved) {
                Ok(Changed::Ignored | Changed::Waiting(_)) => continue,
                Ok(Changed::Reloaded(script)) if sharp => match for_page(session, &script, &path) {
                    Ok(message) => message,
                    Err(error) => {
                        eprintln!(
                            "frost dev: {name} was not sent, so the tabs keep what they have.\n  {error}"
                        );
                        continue;
                    }
                },
                Ok(_) if sharp => {
                    crate::run::warn("frost dev", session);
                    watch = watcher(session);
                    let exported = Session::load(game).map_err(RunError::from);
                    let exported = exported.and_then(|again| {
                        export::web(&again, game, folder, true, false, export::Engine::default())
                    });
                    if let Err(error) = exported {
                        eprintln!("frost dev: {name} was not published again, so the tabs keep what they have.\n  {error}");
                        continue;
                    }
                    json!({"jsonrpc": "2.0", "method": "game.reset"})
                }
                // A saved screen: the page is sent the screens' new form.
                Ok(Changed::Reloaded(script)) if script == frost_remote::SCREENS_SCRIPT => {
                    let form = session.folder().join(frost_remote::SCREENS_MADE.0).join("screens.form");
                    match fs::read_to_string(&form) {
                        Ok(source) => {
                            json!({"jsonrpc": "2.0", "method": "script.reload", "params": {"name": script, "source": source}})
                        }
                        Err(error) => {
                            eprintln!(
                                "frost dev: the screens' form could not be read ({error}); nothing was sent."
                            );
                            continue;
                        }
                    }
                }
                Ok(Changed::Reloaded(script)) => match fs::read_to_string(&path) {
                    Ok(source) => {
                        json!({"jsonrpc": "2.0", "method": "script.reload", "params": {"name": script, "source": source}})
                    }
                    Err(error) => {
                        eprintln!("frost dev: {name} could not be read again ({error}); nothing was sent.");
                        continue;
                    }
                },
                // The project file restarting the game may want another player: the page
                // loads itself again.
                Ok(Changed::Restarted) if path == session.path() => {
                    crate::run::warn("frost dev", session);
                    watch = watcher(session);
                    json!({"jsonrpc": "2.0", "method": "game.reset"})
                }
                // Any other file the tab fetches as it is now and hands its engine, which
                // takes it in as this session just did: a picture redrawn, what is only drawn
                // or heard swapped in place, a scene or font restarting the game in the tab
                // with no new page and no new download of the player.
                Ok(Changed::Restarted | Changed::Redrawn(_) | Changed::Swapped(_)) => {
                    crate::run::warn("frost dev", session);
                    watch = watcher(session);
                    let inside = path.strip_prefix(session.folder()).unwrap_or(&path);
                    let names = [frost_platform::slashed(inside)];
                    json!({"jsonrpc": "2.0", "method": "files.changed", "params": {"names": names}})
                }
                Err(error) => {
                    eprintln!("frost dev: {name} does not load, so the tabs keep what they have.\n  {error}");
                    continue;
                }
            };
            tell(tabs, &message, &name, began, face);
        }
    }
}

/// Sends `message` about the file `name`, noticed at `began`, to every tab, and says so.
fn tell(tabs: &Tabs, message: &serde_json::Value, name: &str, began: Instant, face: Face) {
    let sent = send(tabs, &message.to_string());
    let method = message["method"].as_str().unwrap_or_default();
    let tabs = format!("{sent} tab{}", if sent == 1 { "" } else { "s" });
    let verb = if method == "game.reset" { "restart" } else { "reload" };
    // A C# script, compiled for the page: said with its time from the save being noticed.
    let took = match message["params"]["assembly"].is_string() {
        true => format!(
            " ({:.1} ms after it was noticed, compiled for the page)",
            began.elapsed().as_secs_f64() * 1000.0
        ),
        false => String::new(),
    };
    print!("{}", face.event(verb, name, &tabs, &format!("{name}: sent {method} to {tabs}{took}")));
}

/// The message that hands the tabs the C# script `script`, saved at `path`, compiled for
/// their .NET: `script.reload` with the script's `assembly` (base 64) and its `stamp`, which
/// the page loads (`dotnet/Web.cs`'s `Load`) before its engine swaps the script in.
#[cfg(feature = "dotnet")]
fn for_page(session: &Session, script: &str, path: &Path) -> Result<serde_json::Value, String> {
    let source = fs::read_to_string(path).map_err(|error| format!("it could not be read again: {error}"))?;
    let (stamp, assembly) = session.csharp_for_page(script, &source).map_err(|error| error.to_string())?;
    let assembly = frost_remote::base64(&assembly);
    let params = json!({"name": script, "source": source, "stamp": stamp, "assembly": assembly});
    Ok(json!({"jsonrpc": "2.0", "method": "script.reload", "params": params}))
}

#[cfg(not(feature = "dotnet"))]
fn for_page(_: &Session, _: &str, _: &Path) -> Result<serde_json::Value, String> {
    Err("this `frost` compiles no C#".to_owned())
}

/// Sends one message to every open tab and forgets the tabs that have gone. Returns how
/// many received it.
fn send(tabs: &Tabs, message: &str) -> usize {
    let frame = text_frame(message);
    let mut tabs = tabs.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    tabs.retain_mut(|tab| tab.write_all(&frame).and_then(|()| tab.flush()).is_ok());
    tabs.len()
}

/// Answers every connection to `listener` on threads of its own, for good. Without
/// `tabs` there is no WebSocket: `/dev` is a file like any other, and no folder has it.
pub(crate) fn listen(listener: TcpListener, site: Site, tabs: Option<&Tabs>) {
    let tabs = tabs.map(Arc::clone);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (site, tabs) = (site.clone(), tabs.clone());
            std::thread::spawn(move || answer(stream, &site, tabs.as_ref()));
        }
    });
}

/// The most a request's head may be, and how long it has to arrive.
const HEAD_MAX: u64 = 16 << 10;
const HEAD_WAIT: Duration = Duration::from_secs(5);

/// Where the served files are, and the port they are served on.
#[derive(Clone)]
pub(crate) struct Site {
    /// The exported folder: the page and the players.
    pub(crate) folder: PathBuf,
    /// Where `game/` is served from: the project's folder, the game's files as they are
    /// now, or the export's own `game/`.
    pub(crate) game: PathBuf,
    /// The port, which a request's `Host` and `Origin` must name.
    pub(crate) port: u16,
    /// A static play server may also answer by its own LAN address.
    pub(crate) lan: Option<std::net::Ipv4Addr>,
}

impl Site {
    /// Why a request with these headers is not answered, if it is not: it was not sent
    /// to this server by name, or it comes from another site's page.
    fn refuses(&self, host: Option<&str>, origin: Option<&str>) -> Option<&'static str> {
        let ours = |name: &str| {
            ["127.0.0.1", "localhost"].iter().any(|at| name == format!("{at}:{}", self.port))
                || self.lan.is_some_and(|ip| name == format!("{ip}:{}", self.port))
        };
        if !host.is_some_and(ours) {
            return Some("This server answers only by its own address, with its port.");
        }
        match origin {
            Some(origin) if !origin.strip_prefix("http://").is_some_and(ours) => {
                Some("This server answers only its own page.")
            }
            _ => None,
        }
    }
}

/// Answers one connection: a file, or the WebSocket at `/dev` when there are tabs.
fn answer(stream: TcpStream, site: &Site, tabs: Option<&Tabs>) {
    let Ok(read_half) = stream.try_clone() else { return };
    let _ = stream.set_read_timeout(Some(HEAD_WAIT));
    let mut lines = BufReader::new(read_half.take(HEAD_MAX)).lines().map_while(Result::ok);
    let Some(request) = lines.next() else { return };
    let mut headers: Vec<String> = Vec::new();
    let whole = lines.by_ref().any(|line| {
        let last = line.is_empty();
        if !last {
            headers.push(line);
        }
        last
    });
    let _ = stream.set_read_timeout(None);
    let header = |name: &str| {
        headers.iter().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name).then(|| value.trim().to_owned())
        })
    };
    let mut parts = request.split(' ');
    let (method, target) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    let path = target.split('?').next().unwrap_or_default();

    let mut stream = stream;
    if !whole {
        let _ = respond(
            &mut stream,
            "431 Request Header Fields Too Large",
            "text/plain",
            b"The request's head is too long, or too slow.",
        );
        return;
    }
    if let Some(why) = site.refuses(header("Host").as_deref(), header("Origin").as_deref()) {
        let _ = respond(&mut stream, "403 Forbidden", "text/plain", why.as_bytes());
        return;
    }
    if let Some(tabs) = tabs.filter(|_| path == "/dev") {
        let Some(key) = header("Sec-WebSocket-Key") else {
            let _ = respond(&mut stream, "400 Bad Request", "text/plain", b"/dev is a WebSocket.");
            return;
        };
        let reply = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
            accept_key(&key)
        );
        let Ok(mut reading) = stream.try_clone() else { return };
        if stream.write_all(reply.as_bytes()).is_ok() {
            tabs.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(stream);
            // The tab sends nothing this server acts on. Reading until it closes is how
            // the server learns the tab is gone; shutting the socket then makes the next
            // write to it fail, which drops it from the list.
            let _ = std::io::copy(&mut reading, &mut std::io::sink());
            let _ = reading.shutdown(std::net::Shutdown::Both);
        }
        return;
    }
    let _ = match (method, file_for(site, path)) {
        ("GET", Some(file)) => match fs::read(&file) {
            Ok(bytes) => respond(&mut stream, "200 OK", content_type(&file), &bytes),
            Err(_) => respond(&mut stream, "404 Not Found", "text/plain", b"No such file."),
        },
        ("GET", None) => respond(&mut stream, "404 Not Found", "text/plain", b"No such file."),
        _ => respond(&mut stream, "405 Method Not Allowed", "text/plain", b"Only GET."),
    };
}

/// The file on disk a request path names, when the path stays inside what is served.
fn file_for(site: &Site, path: &str) -> Option<PathBuf> {
    // A name as the page asks for it: each part escaped (`level%232.png`, `a%20b.png`).
    let path = unescaped(path.strip_prefix('/')?)?;
    let path = path.as_str();
    let path = if path.is_empty() { "index.html" } else { path };
    // Only plain names: no `..`, no empty part, nothing that could leave the folders.
    if path.split('/').any(|part| part.is_empty() || part.starts_with('.') || part.contains('\\')) {
        return None;
    }
    Some(match path.strip_prefix("game/") {
        Some(name) => {
            // The game's file as it is now; what the export cooked from one (a model's
            // `.vmsh`, an atlas's `.vatl`, a ground's `.vgrd`) is only in its own `game/`.
            let (live, cooked) = (site.game.join(name), site.folder.join("game").join(name));
            if live.is_file() || !cooked.is_file() {
                live
            } else {
                cooked
            }
        }
        None => site.folder.join(path),
    })
}

/// A request path with each `%XX` written as its byte; None when one is not two hex digits
/// or the bytes are not UTF-8.
fn unescaped(path: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.bytes();
    while let Some(byte) = rest.next() {
        bytes.push(match byte {
            b'%' => u8::from_str_radix(std::str::from_utf8(&[rest.next()?, rest.next()?]).ok()?, 16).ok()?,
            byte => byte,
        });
    }
    String::from_utf8(bytes).ok()
}

/// The media type a browser needs for a file: it will not compile WebAssembly, take a
/// stylesheet or draw an SVG picture served as anything else.
fn content_type(file: &Path) -> &'static str {
    match file.extension().and_then(|extension| extension.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "text/javascript",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("wasm") => "application/wasm",
        Some("webmanifest") => "application/manifest+json",
        _ => "text/plain; charset=utf-8",
    }
}

/// What makes a page served here cross-origin isolated, so that it may share memory between
/// threads: a game with 3D physics on threads then plays on the threaded player, as it
/// would on a host that sends these (`docs/web-page.md`, "Threads"). Everything a page
/// fetches is from here, so nothing is refused for it.
const ISOLATED: &str =
    "Cross-Origin-Opener-Policy: same-origin\r\nCross-Origin-Embedder-Policy: require-corp\r\n";

fn respond(stream: &mut TcpStream, status: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{ISOLATED}Connection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lan_play_accepts_only_its_own_address_and_origin() {
        let mut site = Site { folder: "/out".into(), game: "/out/game".into(), port: 4321, lan: None };
        assert!(site.refuses(Some("192.168.1.2:4321"), None).is_some());
        site.lan = Some(std::net::Ipv4Addr::new(192, 168, 1, 2));
        assert!(site.refuses(Some("192.168.1.2:4321"), Some("http://192.168.1.2:4321")).is_none());
        for host in ["192.168.1.3:4321", "192.168.1.2:80", "example.com:4321"] {
            assert!(site.refuses(Some(host), None).is_some());
        }
        assert!(site.refuses(Some("192.168.1.2:4321"), Some("http://example.com:4321")).is_some());
    }

    #[test]
    fn request_paths_cannot_leave_the_two_served_folders() {
        let site = Site { folder: "/out".into(), game: "/project".into(), port: 1, lan: None };
        assert_eq!(file_for(&site, "/"), Some("/out/index.html".into()));
        assert_eq!(file_for(&site, "/gpu/frost_player.wasm"), Some("/out/gpu/frost_player.wasm".into()));
        assert_eq!(
            file_for(&site, "/game/levels/one.toml"),
            Some("/project/levels/one.toml".into()),
            "the live file"
        );
        // A name the page escaped is the file it names (`art/level#2.png`); an escape is no
        // way out either.
        assert_eq!(file_for(&site, "/game/art/level%232%20b.png"), Some("/project/art/level#2 b.png".into()));
        for outside in [
            "/../secret",
            "/game/../../etc/passwd",
            "/game//x",
            "/.git/config",
            "/a\\..\\b",
            "no-slash",
            "/game/%2E%2E/%2E%2E/etc/passwd",
            "/game/a%zz",
        ] {
            assert_eq!(file_for(&site, outside), None, "{outside}");
        }
    }

    #[test]
    fn a_file_the_export_cooked_is_served_from_the_export_and_every_other_from_the_project() {
        let root = frost_platform::test_folder().join(format!("frost_web_dev_cooked_{}", std::process::id()));
        let (out, project) = (root.join("out"), root.join("project"));
        fs::create_dir_all(out.join("game/art")).unwrap();
        fs::create_dir_all(project.join("art")).unwrap();
        for (file, text) in [
            (project.join("art/ground.toml"), "live"),
            (out.join("game/art/ground.toml"), "copied"),
            (out.join("game/art/ground.toml.vgrd"), "cooked"),
        ] {
            fs::write(file, text).unwrap();
        }
        let site = Site { folder: out.clone(), game: project.clone(), port: 1, lan: None };
        assert_eq!(file_for(&site, "/game/art/ground.toml"), Some(project.join("art/ground.toml")));
        assert_eq!(
            file_for(&site, "/game/art/ground.toml.vgrd"),
            Some(out.join("game/art/ground.toml.vgrd"))
        );
        assert_eq!(file_for(&site, "/game/art/none.png"), Some(project.join("art/none.png")));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn web_assembly_is_served_as_web_assembly() {
        assert_eq!(content_type(Path::new("gl/frost_player.wasm")), "application/wasm");
        assert_eq!(content_type(Path::new("index.html")), "text/html; charset=utf-8");
        assert_eq!(content_type(Path::new("frost_player.js")), "text/javascript");
        assert_eq!(content_type(Path::new("letter.css")), "text/css; charset=utf-8");
        assert_eq!(content_type(Path::new("letter.mjs")), "text/javascript");
        assert_eq!(content_type(Path::new("art/mark.svg")), "image/svg+xml");
        assert_eq!(content_type(Path::new("game/demo.luau")), "text/plain; charset=utf-8");
    }

    /// Sends one request to a server of `folder` and returns the status line and the
    /// whole answer. `head` is everything after the request line; `{port}` in it is the
    /// server's port.
    fn asked(port: u16, request: &str, head: &str) -> (String, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let head = head.replace("{port}", &port.to_string());
        let _ = stream.write_all(format!("{request}\r\n{head}\r\n").as_bytes());
        let mut answer = Vec::new();
        let _ = stream.read_to_end(&mut answer);
        let answer = String::from_utf8_lossy(&answer).into_owned();
        (answer.lines().next().unwrap_or_default().to_owned(), answer)
    }

    #[test]
    fn the_server_answers_its_own_page_on_this_machine_and_nobody_else() {
        let folder = frost_platform::test_folder().join(format!("frost-web-dev-test-{}", std::process::id()));
        fs::create_dir_all(folder.join("game")).unwrap();
        fs::write(folder.join("index.html"), "<p>the page</p>").unwrap();
        fs::write(folder.join("game/a.luau"), "-- the script").unwrap();
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let tabs: Tabs = Arc::default();
        listen(
            listener,
            Site { folder: folder.clone(), game: folder.join("game"), port, lan: None },
            Some(&tabs),
        );

        // As a browser asks for the page, and as the page asks for its own files.
        for (host, origin) in [
            ("127.0.0.1:{port}", ""),
            ("localhost:{port}", ""),
            ("127.0.0.1:{port}", "Origin: http://127.0.0.1:{port}\r\n"),
            ("localhost:{port}", "Origin: http://localhost:{port}\r\n"),
        ] {
            let (status, answer) = asked(port, "GET / HTTP/1.1", &format!("Host: {host}\r\n{origin}"));
            assert_eq!(status, "HTTP/1.1 200 OK", "{host} {origin}");
            assert!(answer.ends_with("<p>the page</p>") && !answer.to_lowercase().contains("access-control"));
        }
        let (status, answer) = asked(port, "GET /game/a.luau HTTP/1.1", "Host: localhost:{port}\r\n");
        assert!(status.ends_with("200 OK") && answer.ends_with("-- the script"));

        // Another site's page, a name that only resolves here, another port, no name.
        let key =
            "Upgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n";
        let refused = [
            ("GET / HTTP/1.1", "Host: 127.0.0.1:{port}\r\nOrigin: https://example.com\r\n".to_owned()),
            (
                "GET /game/a.luau HTTP/1.1",
                "Host: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:1\r\n".to_owned(),
            ),
            ("GET / HTTP/1.1", "Host: 127.0.0.1:{port}\r\nOrigin: null\r\n".to_owned()),
            ("GET / HTTP/1.1", "Host: rebound.example.com:{port}\r\n".to_owned()),
            ("GET / HTTP/1.1", "Host: 127.0.0.1\r\n".to_owned()),
            ("GET / HTTP/1.1", "Host: 127.0.0.1:1\r\n".to_owned()),
            ("GET / HTTP/1.0", String::new()),
            (
                "GET /dev HTTP/1.1",
                format!("Host: 127.0.0.1:{{port}}\r\nOrigin: https://example.com\r\n{key}"),
            ),
            (
                "GET /dev HTTP/1.1",
                format!("Host: rebound.example.com:{{port}}\r\nOrigin: http://127.0.0.1:{{port}}\r\n{key}"),
            ),
        ];
        for (request, head) in &refused {
            let (status, answer) = asked(port, request, head);
            assert_eq!(status, "HTTP/1.1 403 Forbidden", "{request} {head}");
            assert!(!answer.contains("the page") && !answer.contains("the script"));
        }
        assert_eq!(tabs.lock().unwrap().len(), 0, "no other site's page became a tab");

        // The page's own WebSocket is taken, and is sent what is saved.
        let mut tab = TcpStream::connect(("127.0.0.1", port)).unwrap();
        tab.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let hello = format!(
            "GET /dev HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\n{key}\r\n"
        );
        tab.write_all(hello.as_bytes()).unwrap();
        let mut taken = [0; 12];
        tab.read_exact(&mut taken).unwrap();
        assert_eq!(&taken, b"HTTP/1.1 101");
        let waited = Instant::now();
        while tabs.lock().unwrap().is_empty() && waited.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(send(&tabs, "saved"), 1);

        // A head that never ends is cut off at 16 KiB; anything but GET is refused, and
        // its body is not read.
        let (status, _) = asked(
            port,
            "GET / HTTP/1.1",
            &format!("Host: 127.0.0.1:{{port}}\r\nX-Long: {}\r\n", "a".repeat(20_000)),
        );
        assert_eq!(status, "HTTP/1.1 431 Request Header Fields Too Large");
        let (status, _) =
            asked(port, "POST / HTTP/1.1", "Host: 127.0.0.1:{port}\r\nContent-Length: 999999999\r\n");
        assert_eq!(status, "HTTP/1.1 405 Method Not Allowed");
        let _ = fs::remove_dir_all(&folder);
    }
}
