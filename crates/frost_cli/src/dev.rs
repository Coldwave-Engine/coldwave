//! `frost dev`: the game in a window, with the keyboard, the protocol and live reload.
//!
//! This file is where the pieces meet: `frost_platform` owns the window and the file watch,
//! `frost_remote` the game, its real-time loop (`Play`, which the shipped player runs too)
//! and the protocol. One frame, on the program's first thread, does in order: keys into
//! input, protocol requests, changed files, the fixed steps that are due, one picture.
//!
//! For measuring a window: `--size WxH` opens it that many points (the screen's units; a
//! Retina screen draws two pixels a point each way), `--fullscreen` covers the screen,
//! `--uncapped` shows each frame as soon as it is drawn instead of waiting for the display,
//! and `--replay` plays the project's recorded input instead of the keyboard, so the
//! window's numbers (`profile.summary`) are of a played game, as `frost bench`'s are. The
//! window it got is printed: its points, its pixels and whether it waits for the display,
//! and when the screen gave less than was asked, that too.

use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use frost_core::{Haptic, PlayerId};
use frost_platform::{slashed, App, Devices, Flow, Watcher, Window, WindowOptions};
use frost_remote::{
    Changed, Dialect, Inbox, Listener, NetMet, Play, Reload, RemoteError, Server, Session, Trust,
};

use crate::export::game_name;
use crate::face::{millis, Face};
use crate::run::{warn, RunError};
use crate::web_dev;

const USAGE: &str = "Usage: frost dev GAME.toml [--web] [--port N] [--exit-after SECONDS] [--host [IP:PORT] | --join IP:PORT|CODE] [--relay ADDRESS --relay-key KEY [--token HEX]] [--size WxH] [--fullscreen] [--uncapped] [--replay] [--player N]";
/// How long one frame may spend answering protocol requests.
const PROTOCOL_BUDGET: Duration = Duration::from_millis(4);

/// What `frost dev` was asked to do.
#[derive(Clone, Debug, PartialEq)]
struct Options {
    game: PathBuf,
    /// The port to serve the protocol on; 0 picks a free one.
    port: u16,
    /// Close the window by itself after this long. For scripts and tests.
    exit_after: Option<Duration>,
    /// Play in a browser tab instead of a window.
    web: bool,
    /// Play with peers as the host, listening here (`--host`; empty when no address
    /// follows), or as a peer of the host or in the room there (`--join`):
    /// docs/multiplayer.md.
    host: Option<String>,
    join: Option<String>,
    /// The relay whose rooms `--host` makes and `--join` names, where it is not the
    /// project's: its address, public key and connect token.
    relay: Option<(String, String, String)>,
    /// How the window is opened and played, for measuring it.
    measure: Measure,
}

/// The window as it is measured: `--size`, `--fullscreen`, `--uncapped`, `--replay`,
/// `--player`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Measure {
    /// The window's size in points, in place of the frame's.
    size: Option<(u32, u32)>,
    fullscreen: bool,
    /// Frames shown as soon as they are drawn: no vsync.
    uncapped: bool,
    /// The recorded input plays, not the keyboard.
    replay: bool,
    /// The player the window shows, in a game with no peers; player 0 when left out.
    player: Option<PlayerId>,
}

fn parse(args: &[String]) -> Result<Options, RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let (mut game, mut port, mut exit_after, mut web) = (None, 0, None, false);
    let (mut host, mut join, mut measure) = (None, None, Measure::default());
    let mut relay: Option<(String, String, String)> = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value =
            |what: &str| rest.next().ok_or_else(|| wrong(format!("`{arg}` needs {what} after it.")));
        match arg.as_str() {
            "--web" => web = true,
            "--fullscreen" => measure.fullscreen = true,
            "--uncapped" => measure.uncapped = true,
            "--replay" => measure.replay = true,
            "--player" => {
                measure.player = Some(crate::run::player(value("a player's number")?).map_err(wrong)?)
            }
            "--size" => {
                let text = value("a width and a height in points, as WxH")?;
                let side = |side: &str| side.parse::<u32>().ok().filter(|side| (1..=16384).contains(side));
                let sides =
                    text.split_once('x').and_then(|(width, height)| Some((side(width)?, side(height)?)));
                measure.size = Some(sides.ok_or_else(|| {
                    wrong(format!(
                        "`--size {text}` is not a window's size. Write the width and the height in points, like `--size 1280x720`."
                    ))
                })?);
            }
            "--join" => join = Some(value("the host's address, IP:PORT, or a relay's room code")?.clone()),
            "--relay" => {
                relay.get_or_insert_with(Default::default).0 =
                    value("the relay's address, wss://HOST or HOST:PORT")?.clone()
            }
            "--relay-key" => {
                relay.get_or_insert_with(Default::default).1 = value("the relay's public key")?.clone()
            }
            "--token" => relay.get_or_insert_with(Default::default).2 = value("the connect token")?.clone(),
            "--host" => {
                // An address may follow; else a room of the relay, or a free port here.
                let next = rest
                    .as_slice()
                    .first()
                    .filter(|next| relay.is_none() && !next.starts_with("--") && next.contains(':'));
                host = Some(next.cloned().unwrap_or_default());
                if next.is_some() {
                    rest.next();
                }
            }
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
                return Err(wrong(format!("`{flag}` is not an option of `frost dev`.")))
            }
            path if game.is_none() => game = Some(PathBuf::from(path)),
            extra => return Err(wrong(format!("`{extra}` is a second game. `frost dev` takes one."))),
        }
    }
    let game = game.ok_or_else(|| wrong("which game? Add the path of a project file or a scene.".into()))?;
    if host.is_some() && join.is_some() {
        return Err(wrong("`--host` and `--join` are two ends of one game: give one.".into()));
    }
    if web && measure != Measure::default() {
        return Err(wrong(
            "`--size`, `--fullscreen`, `--uncapped`, `--replay` and `--player` are a window's; a page takes its size from the address (`?size=WxH`) and measures with frost.frames.".into(),
        ));
    }
    if measure.player.is_some() && (host.is_some() || join.is_some()) {
        return Err(wrong("with peers the window shows the player it plays: leave `--player` out.".into()));
    }
    if relay.as_ref().is_some_and(|(at, key, _)| at.is_empty() || key.is_empty()) {
        return Err(wrong(
            "through a relay, give its address (`--relay ADDRESS`) and its key (`--relay-key`).".into(),
        ));
    }
    Ok(Options { game, port, exit_after, web, host, join, relay, measure })
}

/// `frost dev`: runs until the window is closed.
pub(crate) fn dev(args: &[String]) -> Result<(), RunError> {
    let face = Face::new(Instant::now());
    let options = parse(args)?;
    if options.web {
        return web_dev::serve(&options.game, options.port, options.exit_after, face);
    }
    // A game that saves keeps its saves beside the project while it is worked on.
    let folder = options.game.parent().unwrap_or(Path::new("")).join("saves");
    let place = |_: Option<&str>, saves: bool| saves.then(|| frost_platform::SavePlace::folder(folder));
    let mut session = Session::load_keeping(&options.game, place)?;
    warn("frost dev", &session);
    if let Some(player) = options.measure.player {
        session.show_player(player)?;
    }
    // Played with peers: the host waits in its window for them; a peer joins first.
    if options.host.is_some() || options.join.is_some() {
        let relay =
            options.relay.as_ref().map(|(at, key, token)| (at.as_str(), key.as_str(), token.as_str()));
        let end = (options.join.as_deref(), options.host.as_deref());
        match session.net_meet(end.0, end.1, relay, Duration::from_secs(120))? {
            NetMet::Hosting(at) => {
                println!("hosting at {at}: the others run `frost dev GAME.toml --join {at}`");
            }
            NetMet::Room(player, code) => println!(
                "room {code}: player {} of the relay; the others join it with `--join {code}`",
                player + 1
            ),
            NetMet::Joined(player) => println!("joined as player {}", player + 1),
        }
    }
    let mut play = Play::new(&session)?;
    play.tell_slow();
    if options.measure.replay {
        if !session.has_recording() {
            return Err(RunError::Usage(
                "`--replay` plays the game's recorded input, and this game has none: record one with `frost run --record`, or play it without `--replay`.".into(),
                USAGE,
            ));
        }
        play.replay_recording();
    }
    let (width, height) = options.measure.size.unwrap_or(session.frame_size());
    let listener = Listener::bind(options.port)?;
    let port = listener.port().map_err(|error| RunError::Connection(error.to_string()))?;
    // Programs read the address from this line, so away from a terminal it comes first.
    if !face.terminal() {
        println!("listening on 127.0.0.1:{port} token {}", listener.token());
        // A line of its own, so that the line above stays what its readers split.
        println!("process {}", std::process::id());
    }
    print!("{}", face.header(&game_name(&session, &options.game), &session));
    if let Some(place) = session.saves_place() {
        println!("saves are kept in {place}");
    }

    // The window is named by the game's title, or by its file.
    let file = options.game.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let name = session.title().map_or(file, str::to_owned);
    let window = WindowOptions {
        title: format!("Coldwave: {name}"),
        width,
        height,
        fullscreen: options.measure.fullscreen,
        fps: session.fps(),
    };
    let title = window.title.clone();
    let address = format!("127.0.0.1:{port} token {} process {}", listener.token(), std::process::id());
    let mut game = Dev::new(session, play, listener, face, Box::new(std::io::stdout()));
    game.title = title;
    game.measure = options.measure;
    game.ready = Some(address);
    game.closes = options.exit_after.map(|after| Instant::now() + after);
    let failed = Rc::clone(&game.failed);
    frost_platform::run(window, Box::new(game)).map_err(RunError::Window)?;
    let failed = failed.borrow_mut().take();
    failed.map_or(Ok(()), |error| Err(RunError::Game(error)))
}

/// The game's files watched on a thread of their own ([`Watcher`]), so a save is noticed
/// as it settles and not when a frame comes round to look. A C# script is compiled there
/// the moment it is saved (`CsharpHost::compile_saved`), beside the frame, and the frame
/// that then takes it in finds it compiled.
fn watcher(session: &Session) -> Watcher {
    #[cfg(feature = "dotnet")]
    let scripts: Vec<(PathBuf, String)> = session
        .files()
        .iter()
        .filter_map(|file| {
            let name = session.script_file(file)?;
            frost_script::CsharpHost::is_csharp(name).then(|| (file.clone(), name.to_owned()))
        })
        .collect();
    Watcher::start(session.files().iter().cloned(), move |file| {
        #[cfg(feature = "dotnet")]
        if let Some((_, name)) = scripts.iter().find(|(script, _)| script == file) {
            if let Ok(source) = std::fs::read_to_string(file) {
                frost_script::CsharpHost::compile_saved(name, &source);
            }
        }
        #[cfg(not(feature = "dotnet"))]
        let _ = file;
    })
}

struct Dev {
    server: Server,
    inbox: Inbox,
    watch: Watcher,
    /// The keyboard and the clock: the loop the shipped player runs too.
    play: Play,
    /// The number of the last reload whose outcome was printed.
    reported: u64,
    /// How many haptics of each kind were printed.
    felt: [u64; Haptic::ALL.len()],
    face: Face,
    /// The protocol's address and token, until the first picture is on screen and `ready` is printed.
    ready: Option<String>,
    closes: Option<Instant>,
    /// Why the window closed, when it was an error. Read after the window is gone.
    failed: Rc<RefCell<Option<RemoteError>>>,
    /// Where the lines about the game go: standard output.
    out: Box<dyn Write>,
    /// The window's title, and what it says now: with peers, a stall in words.
    title: String,
    titled: String,
    /// How the window was asked for, to say what it got.
    measure: Measure,
}

impl Dev {
    /// With peers, the window's title says which player this is and, when the game
    /// waits, what for: drawn by the system, outside the world, so nothing moves a
    /// checksum.
    fn title_net(&mut self, window: &Window) {
        let session = self.server.session();
        let Some(report) = session.net_report() else { return };
        let words = session.net_words();
        let mut title = format!("{}: player {} of {}", self.title, report.player + 1, report.players);
        if let Some(words) = words {
            title = format!("{title}: {words}");
        }
        if title != self.titled {
            window.set_title(&title);
            self.titled = title;
        }
    }

    fn new(session: Session, mut play: Play, listener: Listener, face: Face, out: Box<dyn Write>) -> Self {
        let watch = watcher(&session);
        play.stop_when(watch.waiting());
        Self {
            watch,
            server: Server::new(session, Dialect::Protocol, Trust::Trusted),
            inbox: listener.into_inbox(),
            play,
            reported: 0,
            felt: [0; Haptic::ALL.len()],
            face,
            ready: None,
            closes: None,
            failed: Rc::new(RefCell::new(None)),
            out,
            title: String::new(),
            titled: String::new(),
            measure: Measure::default(),
        }
    }

    /// Writes a line about the game and hands it on at once: whoever reads the output
    /// sees an event when it happens, not when a buffer fills or the program ends.
    fn say(&mut self, line: &str) {
        // Nobody listening is no reason to stop the game.
        let _ = self.out.write_all(line.as_bytes()).and_then(|()| self.out.flush());
    }

    /// Everything of a frame but its picture: keys into input, protocol requests,
    /// changed files, and the fixed steps due by when the frame is `shown`.
    fn tick(&mut self, devices: Devices, area: (u32, u32), shown: Instant) {
        // A recording played: the keyboard is no step's input.
        if !self.measure.replay {
            self.play.input(self.server.session(), devices, area);
        }
        {
            let _span = frost_profile::span("protocol");
            self.inbox.answer(&mut self.server, PROTOCOL_BUDGET);
        }
        self.reload_changed();
        let mut failed = self.play.simulate(self.server.session(), shown);
        // A save made ready while the steps ran cut them short (`Play::stop_when`): it is
        // taken in now, and its one step run and shown in this frame.
        if failed.is_none() && self.watch.waiting().load(Ordering::Acquire) && self.reload_changed() {
            failed = self.play.simulate(self.server.session(), shown);
        }
        if let Some(failure) = failed {
            let step = self.server.session().steps();
            let text =
                format!("{failure} (paused at step {step})\nhelp: save a fix and the game carries on.");
            self.server.session().notice(&text, true);
            eprintln!("frost dev: {text}");
        }
    }

    /// What follows the picture, shown or not: the lines about what happened.
    fn tell(&mut self) {
        if let Some(address) = self.ready.take() {
            let line = self.face.ready("protocol", &address);
            self.say(&line);
            let read = self.server.session().scene_reading();
            let parsed = self.face.parsed(read.parsed, read.read + read.parsed, read.whole);
            if !parsed.is_empty() {
                self.say(&parsed);
            }
            // The game is on the screen: the C# compiler is warmed for the first save.
            #[cfg(feature = "dotnet")]
            frost_script::CsharpHost::warm_compiler();
        }
        self.report_reloads();
        self.report_haptics();
        frost_profile::end_frame();
    }

    fn fail(&mut self, error: RemoteError) -> Flow {
        *self.failed.borrow_mut() = Some(error);
        Flow::Exit
    }

    /// Takes in what changed on disk: a script's code is swapped, a picture redrawn,
    /// what is only drawn or heard taken in place, anything else restarts the game from
    /// its files. Whether a script's code was swapped.
    fn reload_changed(&mut self) -> bool {
        let mut took_in = false;
        // What the watch's thread noticed since the last frame.
        let changed = {
            let _span = frost_profile::span("watch");
            self.watch.changed()
        };
        let _span = (!changed.is_empty()).then(|| frost_profile::span("reload"));
        let mut lines = Vec::new();
        let session = self.server.session();
        for (path, saved, noticed) in changed {
            let script = session.script_file(&path).map(str::to_owned);
            match (session.file_noticed(&path, saved, noticed), script) {
                // A script that reloaded is reported once its first frame is on screen.
                (Ok(Changed::Reloaded(_)), _) => {
                    self.play.resume();
                    self.play.took_in();
                    took_in = true;
                    warn("frost dev", session);
                }
                (Ok(Changed::Restarted), _) => {
                    self.play.resume();
                    warn("frost dev", session);
                    self.watch = watcher(session);
                    self.play.stop_when(self.watch.waiting());
                    let plain = format!("restarted from the files: {} changed", shown(&path));
                    lines.push(self.face.event("restart", &shown(&path), "", &plain));
                }
                (Ok(Changed::Redrawn(picture)), _) => {
                    let plain = format!("showing {picture} as it is now");
                    lines.push(self.face.event("reload", &picture, "", &plain));
                }
                // A frame graph saved may name files the game did not have.
                (Ok(Changed::Swapped(file)), _) => {
                    self.watch = watcher(session);
                    self.play.stop_when(self.watch.waiting());
                    let plain = format!("took {file} in, the game going on at step {}", session.steps());
                    lines.push(self.face.event("reload", &file, "", &plain));
                }
                (Ok(Changed::Waiting(script)), _) => {
                    let plain = format!(
                        "{script} is reloaded when the script the debugger stopped has finished its step"
                    );
                    lines.push(self.face.event("reload", &script, "", &plain));
                }
                (Ok(Changed::Ignored), _) => {}
                (Err(error), Some(script)) => {
                    // C#'s compile that refused it, timed as one that took is.
                    let compiled = session.reloads().last().filter(|reload| reload.script == script);
                    let took = compiled.and_then(|reload| reload.compile).map_or(String::new(), |took| {
                        format!(" (refused in {:.1} ms of compiling)", took.as_secs_f64() * 1000.0)
                    });
                    let text = format!(
                        "{script}: {error}\nhelp: save a fix; the game keeps its last working code{took}."
                    );
                    session.notice(&text, true);
                    eprintln!("frost dev: {text}");
                }
                (Err(error), None) => {
                    let text = format!(
                        "{}: {error}\nhelp: save a fix; the game keeps its last working files.",
                        shown(&path)
                    );
                    session.notice(&text, true);
                    eprintln!("frost dev: {text}");
                }
            }
        }
        lines.iter().for_each(|line| self.say(line));
        took_in
    }

    /// Prints each buzz a phone would have made since the last frame: a computer has nothing
    /// to buzz with, and a game's maker should see it fire.
    fn report_haptics(&mut self) {
        let felt = self.server.session().haptics_felt();
        for ((kind, now), printed) in Haptic::ALL.map(Haptic::name).iter().zip(felt).zip(self.felt) {
            for _ in printed..now {
                self.say(&self.face.event("haptic", kind, "", &format!("haptic: {kind}")));
            }
        }
        self.felt = felt;
    }

    /// Prints each reload once its outcome is known: failed, or run by a step.
    fn report_reloads(&mut self) {
        let mut lines = Vec::new();
        let mut notices = Vec::new();
        for reload in self.server.session().reloads() {
            if reload.number <= self.reported {
                continue;
            }
            // A refused reload was reported when it was refused, unless it waited for a
            // script the debugger held stopped: then nobody has been told.
            if let Some(error) = reload.error.as_ref().filter(|_| reload.waited) {
                let text = format!(
                    "{}: {error}\nhelp: save a fix; the game keeps its last working code.",
                    reload.script
                );
                eprintln!("frost dev: {text}");
                notices.push((text, true));
            }
            if reload.error.is_none() {
                // Not run yet. Later reloads wait their turn so the lines stay in order.
                let Some((detail, plain)) = reloaded(reload) else { break };
                notices.push((format!("reloaded {} {detail}", reload.script), false));
                lines.push(self.face.event("reloaded", &reload.script, &detail, &plain));
            }
            self.reported = reload.number;
        }
        for (text, error) in notices {
            self.server.session().notice(&text, error);
        }
        for line in lines {
            self.say(&line);
        }
    }
}

/// What to say of a reload that worked, as a short detail for a person and a whole
/// sentence: `None` until a step has run the new code. Asked after the frame was drawn,
/// so a reload that ran and is not on screen is in a window that shows no frames (hidden,
/// covered, minimised). That is said, and never waited for: the reload is done.
fn reloaded(reload: &Reload) -> Option<(String, String)> {
    let to_step = reload.to_step?;
    let exact = |time: Duration| time.as_secs_f64() * 1000.0;
    let start = format!("reloaded {} at step {}: ", reload.script, reload.step);
    // C#'s compile, said apart and never hidden in the whole.
    let (compiled, compiled_plain) = match reload.compile {
        Some(compile) => (
            format!(" · compiled in {}", millis(compile)),
            format!(", {:.1} ms of it compiling", exact(compile)),
        ),
        None => (String::new(), String::new()),
    };
    let Some(to_screen) = reload.to_screen else {
        let plain = format!(
            "{start}running {:.1} ms from noticing the change{compiled_plain}; the window is showing no frames{}",
            exact(to_step),
            reshaped(reload)
        );
        return Some((
            format!(
                "in {}{compiled} · step {} · {} · window not showing",
                millis(to_step),
                reload.step,
                kept(reload)
            ),
            plain,
        ));
    };
    let from_save = match reload.save_to_screen {
        Some(time) => format!("{:.1} ms from save to screen, ", exact(time)),
        None => String::new(),
    };
    let plain = format!(
        "{start}{from_save}{:.1} ms from noticing the change{compiled_plain}{}",
        exact(to_screen),
        reshaped(reload)
    );
    // A person is told one time: from the save to the screen, and C#'s compile in it.
    Some((
        format!(
            "in {}{compiled} · step {} · {}",
            millis(reload.save_to_screen.unwrap_or(to_screen)),
            reload.step,
            kept(reload)
        ),
        plain,
    ))
}

/// What a reload kept of its script's state, in a few words.
fn kept(reload: &Reload) -> String {
    match reload.state.is_empty() {
        true => "state kept".to_owned(),
        false => format!("state kept but for {}", reload.state.join("; ")),
    }
}

/// The same as a sentence's end: nothing when it kept everything.
fn reshaped(reload: &Reload) -> String {
    match reload.state.is_empty() {
        true => String::new(),
        false => format!("; of its [State]: {}", reload.state.join("; ")),
    }
}

/// What the window is, as `frost dev` says when it opens: its size in points and in
/// pixels, pixels to a point, whether it waits for the display, whether the recording
/// plays, and what the screen did not give of the size asked for.
fn window_line(measure: Measure, pixels: (u32, u32), scale: f32, vsync: bool) -> String {
    let points = |pixels: u32| (f64::from(pixels) / f64::from(scale.max(0.01))).round() as u32;
    let (width, height) = (points(pixels.0), points(pixels.1));
    let mut line = format!(
        "window {width}x{height} points, {}x{} pixels ({} pixels a point), {}",
        pixels.0,
        pixels.1,
        (f64::from(scale) * 100.0).round() / 100.0,
        if vsync { "frames wait for the display" } else { "uncapped: frames shown as soon as drawn" }
    );
    if measure.replay {
        line += ", playing the recorded input";
    }
    if let Some((asked_w, asked_h)) =
        measure.size.filter(|asked| *asked != (width, height) && !measure.fullscreen)
    {
        line += &format!("; {asked_w}x{asked_h} points were asked for and the screen gave less");
    }
    line + "\n"
}

/// A path as a person names it: the file name.
fn shown(path: &Path) -> String {
    path.file_name().map_or_else(|| slashed(path), |name| name.to_string_lossy().into_owned())
}

impl App for Dev {
    fn turn(&self) -> Option<std::time::Duration> {
        self.server.session_ref().turn()
    }

    fn active(&mut self, active: bool) {
        self.server.session().set_active(active);
    }

    // Cmd-Q ends the process without dropping the session: a save still being written
    // is finished first.
    fn stop(&mut self) {
        self.server.session().settle_saves();
        // A peer that closes its window says goodbye.
        self.server.session().net_leave();
    }

    fn start(&mut self, window: &Window) -> Flow {
        let (width, height) = window.size();
        self.play.start();
        match self.server.session().open_window(window.surface(), width.max(1), height.max(1)) {
            Ok(()) => {
                if let Some(reason) = self.server.session().silent() {
                    eprintln!("frost dev: no sound: {reason}. The game plays without it.");
                }
                let session = self.server.session();
                session.set_window_scale(window.scale());
                let uncapped = self.measure.uncapped && session.set_vsync(false);
                if self.measure.uncapped && !uncapped {
                    eprintln!("frost dev: this window cannot be shown without vsync here; its frames wait for the display.");
                }
                // The project file may have asked for no vsync too (`[window] vsync = false`).
                let waits = !uncapped && session.vsync() != Some(false);
                let line = window_line(self.measure, (width, height), window.scale(), waits);
                self.say(&line);
                Flow::Continue
            }
            Err(error) => self.fail(error),
        }
    }

    fn frame(&mut self, window: &Window, devices: Devices) -> Flow {
        if self.closes.is_some_and(|closes| Instant::now() >= closes) {
            return Flow::Exit;
        }
        let (width, height) = window.size();
        // What a missed refresh is measured against: the screen the window is on now,
        // asked once a second, as a window may be moved to another.
        if frost_profile::frame_number() % 60 == 1 {
            frost_profile::display_period(window.refresh_ns());
            self.server.session().set_window_scale(window.scale());
        }
        self.tick(devices, (width, height), window.shown_at());
        // The pointer captured while the game asks (`input.capture`); a game stopped by a
        // failed script gives it back, so the person can reach the editor.
        window.capture(!self.play.paused() && self.play.capture_wanted(self.server.session()));
        if let Err(error) = self.server.session().present(width, height) {
            return self.fail(error);
        }
        self.tell();
        crate::run::save_problems("frost dev", self.server.session());
        self.title_net(window);
        Flow::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reload_is_reported_once_a_step_ran_it_whether_or_not_a_frame_was_shown() {
        // No window at all: the same as a window that shows no frames.
        let files =
            [("game.toml", "scene = \"s.toml\"\nscripts = [\"r.luau\"]\n"), ("s.toml", ""), ("r.luau", "")];
        let files = files.map(|(name, text)| (name.to_owned(), text.to_owned()));
        let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
        session.reload("r.luau", "function step(dt) end").unwrap();
        assert_eq!(reloaded(&session.reloads()[0]), None, "no step has run the new code");

        session.step().unwrap();
        assert_eq!(session.present(960, 540), Ok(false), "nothing was shown");
        let (detail, plain) = reloaded(&session.reloads()[0]).expect("the step ran: the reload is done");
        assert!(detail.ends_with(" · state kept · window not showing"), "{detail}");
        assert!(plain.starts_with("reloaded r.luau at step 0: running "), "{plain}");
        assert!(plain.ends_with(" ms from noticing the change; the window is showing no frames"), "{plain}");
    }

    /// Collects what `frost dev` would print.
    #[derive(Clone, Default)]
    struct Printed(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

    impl Write for Printed {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// `frost dev` on a copy of the 2D fixture, with no window: what it prints, and the
    /// script's file. Frames are run by hand with [`frames`].
    fn dev_of_a_copy(name: &str) -> (Dev, Printed, PathBuf) {
        let folder =
            frost_platform::test_folder().join(format!("frost_dev_unit_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d");
        for file in ["game.toml", "demo.toml", "demo.luau"] {
            std::fs::copy(fixture.join(file), folder.join(file)).unwrap();
        }
        let session = Session::load(&folder.join("game.toml")).unwrap();
        let play = Play::new(&session).unwrap();
        let printed = Printed::default();
        let face = Face::new(Instant::now());
        let mut dev = Dev::new(session, play, Listener::bind(0).unwrap(), face, Box::new(printed.clone()));
        // Each frame below looks at the files once, as the watch's thread would between them.
        dev.watch = Watcher::by_hand(dev.server.session().files().iter().cloned());
        dev.play.start();
        (dev, printed, folder.join("demo.luau"))
    }

    /// Runs frames without their pictures, a sixtieth of a second apart, so each looks at
    /// the files once and has a step to run.
    fn frames(dev: &mut Dev, count: usize) {
        for _ in 0..count {
            std::thread::sleep(Duration::from_millis(17));
            dev.tick(Devices::default(), (960, 540), Instant::now());
            dev.tell();
        }
    }

    #[test]
    fn a_save_caught_half_written_is_one_reload_of_the_whole_file_and_every_reload_is_printed() {
        let (mut dev, printed, script) = dev_of_a_copy("saves");
        let pinned = "function step(dt) set(each(\"Player\")[1], \"Transform\", \"x\", 777) end";
        frames(&mut dev, 2);

        // A save as most programs make it: the file is emptied, and then written. A
        // frame that falls between the two must not load a script of no lines.
        std::fs::write(&script, "").unwrap();
        frames(&mut dev, 1);
        assert!(dev.server.session().reloads().is_empty(), "emptied a moment ago: not a save yet");
        std::fs::write(&script, pinned).unwrap();
        frames(&mut dev, 3);
        let reloads: Vec<_> = dev
            .server
            .session()
            .reloads()
            .iter()
            .map(|reload| (reload.number, reload.error.is_none()))
            .collect();
        assert_eq!(reloads, [(1, true)], "one reload, of the file as it was saved");
        assert!(dev.server.session().warnings().is_empty(), "and it has its step function");

        // A save that does not compile, then one that does: a failure holds no line back.
        std::fs::write(&script, "function step(dt)\n  oops(\n").unwrap();
        frames(&mut dev, 3);
        std::fs::write(&script, format!("{pinned}\n")).unwrap();
        frames(&mut dev, 3);
        let outcomes: Vec<_> =
            dev.server.session().reloads().iter().map(|reload| reload.error.is_none()).collect();
        assert_eq!(outcomes, [true, false, true]);
        let text = String::from_utf8(printed.0.lock().unwrap().clone()).unwrap();
        let lines: Vec<_> = text.lines().filter(|line| line.contains("demo.luau")).collect();
        assert_eq!(lines.len(), 2, "each reload that worked is printed, in the frame its step ran: {text}");
        std::fs::remove_dir_all(script.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_save_by_rename_and_one_by_delete_and_create_are_each_one_reload() {
        let (mut dev, printed, script) = dev_of_a_copy("renames");
        let pinned =
            |x: u32| format!("function step(dt) set(each(\"Player\")[1], \"Transform\", \"x\", {x}) end\n");
        let player_x = |dev: &mut Dev| {
            let reply = dev.server.handle(r#"{"jsonrpc":"2.0","id":1,"method":"world.get","params":{"entity":"player","component":"Transform"}}"#);
            let reply: serde_json::Value = serde_json::from_str(&reply.unwrap()).unwrap();
            reply["result"]["components"]["Transform"]["x"].as_f64().unwrap()
        };
        frames(&mut dev, 2);

        // An editor's save: a new file written beside the script and renamed over it.
        // The script is then another file under the same name, here with an older time.
        let beside = script.with_file_name(".demo.luau.swp");
        std::fs::write(&beside, pinned(111)).unwrap();
        let earlier = std::time::SystemTime::now() - Duration::from_secs(3600);
        std::fs::File::options().write(true).open(&beside).unwrap().set_modified(earlier).unwrap();
        frames(&mut dev, 2);
        std::fs::rename(&beside, &script).unwrap();
        frames(&mut dev, 4);
        assert_eq!(dev.server.session().reloads().len(), 1, "one reload for the rename");
        assert_eq!(player_x(&mut dev), 111.0);

        // Deleted and created again, with frames while it is gone and while it is empty.
        std::fs::remove_file(&script).unwrap();
        frames(&mut dev, 2);
        std::fs::write(&script, "").unwrap();
        frames(&mut dev, 1);
        std::fs::write(&script, pinned(222)).unwrap();
        frames(&mut dev, 4);
        let outcomes: Vec<_> =
            dev.server.session().reloads().iter().map(|reload| reload.error.is_none()).collect();
        assert_eq!(outcomes, [true, true], "one more, and no failed load of a missing or empty file");
        assert_eq!(player_x(&mut dev), 222.0);
        let text = String::from_utf8(printed.0.lock().unwrap().clone()).unwrap();
        assert_eq!(text.lines().filter(|line| line.contains("demo.luau")).count(), 2, "{text}");
        std::fs::remove_dir_all(script.parent().unwrap()).unwrap();
    }

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn the_command_line_names_a_game_and_optionally_a_port_and_a_lifetime() {
        let plain = Options {
            game: "game.toml".into(),
            port: 0,
            exit_after: None,
            web: false,
            host: None,
            join: None,
            relay: None,
            measure: Measure::default(),
        };
        assert_eq!(parse(&args("game.toml")).unwrap(), plain);
        let full = parse(&args("--exit-after 2.5 game.toml --web --port 7000")).unwrap();
        assert_eq!(
            full,
            Options {
                game: "game.toml".into(),
                port: 7000,
                exit_after: Some(Duration::from_millis(2500)),
                web: true,
                host: None,
                join: None,
                relay: None,
                measure: Measure::default(),
            }
        );
        let measured = parse(&args("game.toml --size 1280x720 --fullscreen --uncapped --replay")).unwrap();
        let all = Measure {
            size: Some((1280, 720)),
            fullscreen: true,
            uncapped: true,
            replay: true,
            ..Measure::default()
        };
        assert_eq!(measured.measure, all);
        let second = parse(&args("game.toml --player 1")).unwrap();
        assert_eq!(second.measure.player, Some(PlayerId(1)));
        let hosted = parse(&args("game.toml --host")).unwrap();
        assert_eq!(hosted.host.as_deref(), Some(""), "a room of the relay, or a free port");
        let there = parse(&args("--host 127.0.0.1:7100 game.toml")).unwrap();
        assert_eq!((there.host.as_deref(), there.game), (Some("127.0.0.1:7100"), "game.toml".into()));
        let joined = parse(&args("game.toml --join 127.0.0.1:7100")).unwrap();
        assert_eq!(joined.join.as_deref(), Some("127.0.0.1:7100"));
        assert!(parse(&args("game.toml --host --join 127.0.0.1:1")).is_err(), "one end of a game");

        let cases = [
            ("", "which game?"),
            ("a.toml b.toml", "`b.toml` is a second game"),
            ("a.toml --port", "`--port` needs a port number after it"),
            ("a.toml --port 70000", "`--port 70000` is not a port"),
            ("a.toml --exit-after soon", "`--exit-after soon` is not a number of seconds"),
            ("a.toml --exit-after -1", "`--exit-after -1` is not a number of seconds"),
            ("a.toml --windowed", "`--windowed` is not an option of `frost dev`"),
            ("a.toml --size big", "`--size big` is not a window's size"),
            ("a.toml --size 0x10", "`--size 0x10` is not a window's size"),
            ("a.toml --web --uncapped", "are a window's"),
            ("a.toml --player blue", "`--player blue` is not a player's number"),
            ("a.toml --host --player 1", "the window shows the player it plays"),
        ];
        for (line, says) in cases {
            let message = parse(&args(line)).unwrap_err().to_string();
            assert!(message.starts_with("E0501: ") && message.contains(says), "{line}: {message}");
            assert!(message.ends_with(USAGE), "{message}");
        }
    }

    /// What a person reads as the window opens: a 960x540 window on a Retina screen
    /// draws 1920x1080 pixels, and a size the screen cut down is said.
    #[test]
    fn the_window_says_its_points_its_pixels_and_what_it_waits_for() {
        let plain = window_line(Measure::default(), (1920, 1080), 2.0, true);
        assert_eq!(
            plain,
            "window 960x540 points, 1920x1080 pixels (2 pixels a point), frames wait for the display\n"
        );
        let asked = Measure { size: Some((780, 1688)), uncapped: true, replay: true, ..Measure::default() };
        assert_eq!(
            window_line(asked, (1560, 2398), 2.0, false),
            "window 780x1199 points, 1560x2398 pixels (2 pixels a point), uncapped: frames shown as soon as drawn, playing the recorded input; 780x1688 points were asked for and the screen gave less\n"
        );
    }

    /// `--replay`: the window's steps are the recording's, held keys or not, so its
    /// numbers are of the game `frost bench` plays.
    #[test]
    fn a_window_on_the_recording_plays_the_recorded_steps() {
        let (mut dev, _, script) = dev_of_a_copy("replay");
        dev.measure.replay = true;
        dev.play.replay_recording();
        let mut held = Devices::default();
        held.keys.set(frost_platform::Key::named("A").unwrap(), true);
        for _ in 0..6 {
            std::thread::sleep(Duration::from_millis(17));
            dev.tick(held, (960, 540), Instant::now());
        }
        let session = dev.server.session();
        let steps = session.steps();
        assert!(steps >= 3, "real time made steps due: {steps}");
        let mut direct = Session::load(&script.with_file_name("game.toml")).unwrap();
        for _ in 0..steps {
            direct.step_recorded().unwrap();
        }
        assert_eq!(session.checksum(), direct.checksum(), "the recording's {steps} steps");
        let _ = std::fs::remove_dir_all(script.parent().unwrap());
    }
}
