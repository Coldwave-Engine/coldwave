//! `frost_player`: the program a game ships as. It loads one project and plays it in a
//! window, or on a web page's canvas, with the keys the project binds.
//!
//! It is the same game loop `frost dev` runs (`frost_remote::Play`) without the tools around
//! it: no protocol server, no file watch, no PNG encoder. On a desktop the game's files
//! are read from disk:
//!
//! ```text
//! frost_player [GAME.toml] [--hold N] [--no-splash] [--tell-slow] [--timings]
//! frost_player [GAME.toml] --measure [--timings]
//! frost_player [GAME.toml] --picture-at N --out FILE.png
//! frost_player [GAME.toml] (--host [IP:PORT] | --join IP:PORT) [--for SECONDS [--keys] [--sums FILE]]
//! ```
//!
//! A game with a `[net]` table is exported with the `net` feature: `--host` and
//! `--join` play it with other players by rollback (`net.rs`).
//!
//! A game named by a file that ends `.pack` is a sealed pack (`frost_assets::pack`): it is
//! checked whole before anything of it is loaded, and one that is not the pack the export
//! wrote, by a byte, is refused (`E0803`) and nothing of it is played.
//!
//! With no game named, it plays `game/game.pack` in the folder the program itself is in
//! (`game/game.toml` when the export wrote the game's files loose),
//! and the window is titled with the game's `title`, or the program's name when the
//! project gives none. That is how a game exported with
//! `frost export desktop` starts from a double click.
//!
//! On the web the page fetches the files and hands them over before the program starts,
//! and passes the same arguments. A file the page hands over later is a file that
//! changed: a script's code is swapped, anything else restarts the game. That is how
//! `frost dev --web` reloads a running tab.
//!
//! `--hold N` plays the project's recorded input for N steps at once and then stands
//! still, printing the step and the world's checksum, and after it the run's (`run
//! checksum X`: every world from the start to there, what a project's `replay` holds and
//! `frost run` prints). It is how a picture of an exact step is taken on every platform.
//!
//! `--measure` plays the project's recorded input in real time, with no splash, and says
//! every 600 steps and at the recording's end what its frames took on this device: the
//! time from picture to picture, the processor's work, the graphics card's where it is
//! timed, draw calls, graphics memory and the slowest frames with why; then the world's
//! checksum, and it ends (`measure.rs`). How a game is profiled on a phone.
//!
//! `--timings` shows the frame times over the game as `[export] timings` does, in a build
//! with them (a download's players have every part): a phone's build turns them on with no
//! export again. A build without them says so (`E0801`).
//!
//! `--picture-at N --out FILE.png` takes the exported program's own picture and opens no
//! window: it plays the recorded input for N steps, draws that step off-screen at the
//! frame's size, writes it, prints the world's and the run's checksums there (as `--hold`
//! does) and how long the program took to its first frame
//! ("started in 0.21 s"), and ends. The picture is pixel-equal to what `frost run --headless
//! --shot` draws at that step on the same machine: the same pixels, not the same file (frost
//! writes its pictures with a palette). With no graphics adapter it fails with `E0201`.
//!
//! The first picture of the game itself (not the splash, not a held step's) is said when
//! it is presented: `first picture at step 0 after 1.84 s`, from the program's start. A
//! web page takes it as `frost.shown` (`web/index.html`).
//!
//! A slow start can be read from the log, one line a stage (`loading.rs`): each of the
//! game's stages of files as it ends (`loaded 229 pictures in 3.21 s`), the window opened,
//! the splash, and with the first picture the pipelines the graphics device built for it
//! (`212 of 212 pipelines built for it in the 21.30 s since the window opened`). In a
//! page each is built when a frame first draws with it, so the first picture waits for its
//! own alone (`20 of 237 ...`).
//!
//! Playing live, it shows "Made with Coldwave" first, for a second and a half, unless the
//! project says `[window] splash = false` or the program is given `--no-splash` (`frost dev
//! --web` gives it); the game's step 0 comes after it (`frost_remote::SplashClock`). The
//! splash's time and the game's clock run from the first picture shown: a page whose
//! browser is still building what that picture draws with shows none, and the wait is not
//! the game's to play.
//!
//! A game whose scripts save keeps its saves where the system keeps a person's data
//! (`frost_platform::SavePlace::user`), or in the browser's `localStorage` on the web,
//! under the project's `id`: an export writes one into the project file when the author
//! gave none. With `--hold` the game starts from the saves its recording declares, or
//! none, and nothing is read or written: the same picture on every machine.
//!
//! Errors are printed with their codes. This program's own are `E0801` (the command
//! line), `E0802` (a file handed over that the game does not have) and `E0803` (a pack
//! that is not the one exported).
//!
//! On an iPhone (`frost export ios`) the program is the app's executable and its game is in
//! `game/` beside it, in the app, so it starts as a desktop's does; what it prints goes
//! where the system sends an app's output (`xcrun simctl launch --stdout`). On Android
//! (`frost export android`) the same code is a library the system's NativeActivity loads
//! (`lib.rs`): the game's files are the apk's assets, handed over before it starts as a
//! web page hands its files, what it prints goes to the system's log, and the arguments
//! after `game.toml` are the app's system property, `debug.frost.args.` and its id (`frost_platform::arguments`).
//!
//! On Windows a shipped player (any build without debug assertions) is a window program:
//! starting it opens no console window beside the game. What it prints is then seen only
//! when its output is sent somewhere (`game.exe > log.txt 2>&1`). A debug build keeps
//! the console.

// Only the program file itself can say which kind of Windows program it is, so this is
// here and not in `frost_platform`. Other systems ignore the attribute.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use frost_platform::{slashed, Answer, App, Ask, Devices, Flow, Window, WindowOptions};

/// A line on standard output. One that cannot be written (nobody reads it any more: a
/// program that stopped reading, a closed pipe) is let go: the player does not panic for it.
macro_rules! say {
    ($($line:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout(), $($line)*);
    }};
}

/// The same on standard error.
macro_rules! tell {
    ($($line:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), $($line)*);
    }};
}

#[cfg(feature = "adapt")]
mod adapt;
mod budget;
mod fatal;
mod host;
mod insets;
mod loading;
mod measure;
#[cfg(feature = "net")]
mod net;
use frost_remote::{Play, RemoteError, RunSum, Session, Shape};
use host::answer;

/// What the program calls itself at the start of each line it prints: `frost_player`, or
/// `player` in a build that is to carry none of the engine's names (the `neutral`
/// feature, which `frost export web --player-name` asks for).
#[cfg(not(feature = "neutral"))]
const NAME: &str = "frost_player";
#[cfg(feature = "neutral")]
const NAME: &str = "player";

#[cfg(not(feature = "neutral"))]
const USAGE: &str =
    "Usage: frost_player [GAME.toml] [--hold N] [--no-splash] [--tell-slow] [--timings] [--measure] [--picture-at N --out FILE.png]";
#[cfg(feature = "neutral")]
const USAGE: &str =
    "Usage: player [GAME.toml] [--hold N] [--no-splash] [--tell-slow] [--timings] [--measure] [--picture-at N --out FILE.png]";

/// What the program was asked to play.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Options {
    game: PathBuf,
    /// The window's title.
    title: String,
    /// Play the recorded input for this many steps, then stand still.
    hold: Option<u64>,
    /// Play the recorded input this many steps, write that step's picture here and end: no window.
    picture: Option<(u64, PathBuf)>,
    /// `--no-splash`: the game starts with no "Made with Coldwave" before it.
    no_splash: bool,
    /// `--tell-slow`: "Running slow" over the picture while time is discarded, as `frost dev`
    /// shows it. `frost dev --web` gives it; a game that is played is not.
    tell_slow: bool,
    /// `--measure`: the recorded input played in real time, and what the frames took said.
    measure: bool,
    /// `--timings`: the frame times shown over the game, as `[export] timings` shows them.
    timings: bool,
}

/// Reads the arguments. `program` is where this program's file is, when the system says.
fn parse(args: &[String], program: Option<&Path>) -> Result<Options, String> {
    let wrong = |problem: String| format!("E0801: {problem}\n{USAGE}");
    let (mut game, mut hold, mut at, mut out) = (None, None, None, None);
    let (mut no_splash, mut tell_slow, mut measure, mut timings) = (false, false, false, false);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--hold" => {
                let text =
                    rest.next().ok_or_else(|| wrong("`--hold` needs a number of steps after it.".into()))?;
                hold = Some(text.parse().map_err(|_| {
                    wrong(format!("`--hold {text}` is not a number of steps. Write it like `--hold 150`."))
                })?);
            }
            "--picture-at" => {
                let text = rest
                    .next()
                    .ok_or_else(|| wrong("`--picture-at` needs a number of steps after it.".into()))?;
                at = Some(text.parse::<u64>().map_err(|_| {
                    wrong(format!(
                        "`--picture-at {text}` is not a number of steps. Write it like `--picture-at 150`."
                    ))
                })?);
            }
            "--no-splash" => no_splash = true,
            "--tell-slow" => tell_slow = true,
            // A page measures with frost.frames: the web's player carries none of this.
            "--measure" if frost_platform::WEB => {
                return Err(wrong(
                    "`--measure` is a desktop's and a phone's: a page reads frost.frames.".into(),
                ))
            }
            "--measure" => measure = true,
            // Only a build with the timings can show them: one without carries none of it.
            "--timings" if !cfg!(feature = "timings") => {
                return Err(wrong(
                    "`--timings`: this build has no timings to show. Export it with `frost export --timings`, or with `[export] timings` in the project.".into(),
                ))
            }
            "--timings" => timings = true,
            "--out" => {
                let file = rest.next().ok_or_else(|| wrong("`--out` needs a file after it.".into()))?;
                out = Some(frost_platform::picture_file(file).map_err(wrong)?);
            }
            flag if flag.starts_with("--") => return Err(wrong(format!("`{flag}` is not an option."))),
            path if game.is_none() => game = Some(PathBuf::from(path)),
            extra => return Err(wrong(format!("`{extra}` is a second game. The player plays one."))),
        }
    }
    let name = |path: &Path| path.file_name().map(|name| name.to_string_lossy().into_owned());
    let (game, title) = match (game, program) {
        (Some(game), _) => (game.clone(), name(&game).unwrap_or_default()),
        // The game an export put beside the program, which is named after it: its sealed
        // pack, or its files as written (`[export] files = "loose"`).
        (None, Some(program)) if beside(program).is_some() => (
            beside(program).expect("just found"),
            program.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default(),
        ),
        (None, _) => {
            return Err(wrong(
                "which game? Add the path of a project file or a scene, or put the game beside this program as game/game.toml.".into(),
            ))
        }
    };
    let picture = match (at, out, hold) {
        (Some(_), _, Some(_)) => {
            return Err(wrong("`--picture-at` and `--hold` are two ways to stop: give one.".into()))
        }
        (Some(at), Some(out), None) => Some((at, out)),
        (Some(_), None, None) => {
            return Err(wrong("`--picture-at` needs `--out FILE.png`, the file to write.".into()))
        }
        (None, Some(_), _) => return Err(wrong("`--out` goes with `--picture-at N`.".into())),
        (None, None, _) => None,
    };
    if measure && (hold.is_some() || picture.is_some()) {
        return Err(wrong(
            "`--measure` plays the whole recording: give it without `--hold` or `--picture-at`.".into(),
        ));
    }
    Ok(Options { game, title, hold, picture, no_splash, tell_slow, measure, timings })
}

/// The game an export put beside the program, in `game/`: its pack when there is one, else
/// its project file.
fn beside(program: &Path) -> Option<PathBuf> {
    let folder = program.with_file_name("game");
    [frost_remote::PACK, "game.toml"].iter().map(|name| folder.join(name)).find(|file| file.is_file())
}

/// Loads the game at `game`: a sealed pack an export wrote (a file named `.pack`), checked
/// whole before anything of it is loaded (`E0803` when it is not the one exported), or a
/// project file or a scene with its files beside it. `read` is a host's reader (a page's
/// fetched files, an apk's assets); without one the disk is read.
fn load(
    game: &Path,
    read: Option<frost_platform::GameReader>,
    place: impl FnOnce(Option<&str>, bool) -> Option<frost_platform::SavePlace>,
) -> Result<Session, String> {
    if game.extension().is_some_and(|ending| ending == "pack") {
        let pack = match read {
            Some(read) => frost_remote::Pack::from_bytes(&slashed(game), read(game)?),
            None => frost_remote::Pack::open(game),
        };
        let pack = pack.map_err(|error| error.to_string())?;
        let project = game.with_file_name("game.toml");
        return Session::from_pack_keeping(&project, (pack, read), place).map_err(|error| error.to_string());
    }
    let session = match read {
        Some(read) => Session::from_reader_keeping(game, read, place),
        None => Session::load_keeping(game, place),
    };
    session.map_err(|error| error.to_string())
}

pub(crate) fn main() -> ExitCode {
    // A shipped player unwinds so that a script's `pcall` catches an engine call's error
    // (`Cargo.toml`, `ship`). A panic of the engine's own still ends the game, on any thread.
    let told = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        told(panic);
        std::process::abort();
    }));
    let args = frost_platform::arguments();
    match start(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            tell!("{NAME}: {message}");
            frost_platform::stopped();
            ExitCode::from(2)
        }
    }
}

/// Loads the game and runs it. On a desktop this returns when the window closes; on the
/// web it returns at once and the page keeps the game running.
fn start(args: &[String]) -> Result<(), String> {
    let started = std::time::Instant::now();
    #[cfg(feature = "net")]
    let (args, asked) = net::take(args)?;
    #[cfg(feature = "net")]
    let args = &args[..];
    let options = parse(args, std::env::current_exe().ok().as_deref())?;
    // A host that hands files over (a web page) is where the game comes from; otherwise
    // the disk is.
    // A game that saves keeps its saves with the person playing, under its id. A held
    // step is a replay: it starts from the saves its recording declares.
    let (title, live) =
        (options.title.clone(), options.hold.is_none() && options.picture.is_none() && !options.measure);
    let place = |id: Option<&str>, saves: bool| {
        let id = id.map_or_else(|| frost_remote::id_from(&title), str::to_owned);
        let place = (saves && live).then(|| frost_platform::SavePlace::user(&id))?;
        if place.is_none() {
            tell!("{NAME}: saves are not kept: this system does not say where a person's data goes (no home folder).");
        }
        place
    };
    #[cfg_attr(not(feature = "net"), allow(unused_mut))]
    let mut session = loading::said(|| load(&options.game, frost_platform::game_reader(), place))?;
    // Where the player keeps the seat its menu is let into, to take it back after a crash.
    #[cfg(feature = "net")]
    {
        let id = session.id().map_or_else(|| frost_remote::id_from(&options.title), str::to_owned);
        session.net_keep_seat(frost_platform::SavePlace::user_file(&id, "net-seat.toml"));
    }
    #[cfg(feature = "net")]
    if asked.any() {
        net::open(&mut session, &asked)?;
        if let Some(seconds) = asked.seconds {
            return net::play_for(&mut session, &asked, seconds);
        }
    }
    // No window: the game's own menu, then the game with the peers it found (a test's).
    #[cfg(feature = "net-test")]
    if let Some(seconds) = asked.seconds.filter(|_| !asked.any()) {
        net::menu(&mut session, &asked)?;
        return net::play_for(&mut session, &asked, seconds);
    }
    if let Some(place) = session.saves_place() {
        say!("{NAME}: saves are kept in {place}");
    }
    if options.timings {
        #[cfg(feature = "timings")]
        session.show_timings();
    }
    let mut play = Play::new(&session).map_err(|error| error.to_string())?;
    if options.tell_slow {
        play.tell_slow();
    }
    let measure = match options.measure {
        true if !session.has_recording() => {
            return Err("E0801: `--measure` plays the game's recorded input, and this game has none: record one with `frost run --record`.".into())
        }
        true => {
            play.replay_recording();
            Some(measure::Measure::new())
        }
        false => None,
    };
    for warning in session.warnings() {
        tell!("{NAME}: warning: {warning}");
    }
    if let Some((at, out)) = &options.picture {
        return picture(session, *at, out, started);
    }
    let (width, height) = session.frame_size();

    // The window is named by the game's title; one that gives none, by its file.
    let title = session.title().map_or(options.title, str::to_owned);
    let window = WindowOptions { title, width, height, fullscreen: false, fps: session.fps() };
    // The splash is a live start's: never a held step's or a picture's, which replay.
    let splash = live && !options.no_splash && session.splash() && cfg!(feature = "render");
    // Nor a game joined to peers, who step with it from its start.
    #[cfg(feature = "net")]
    let splash = splash && !asked.any();
    let player = Player {
        splash: splash.then(|| (None, frost_remote::SplashClock::new())),
        settling: None,
        session,
        play,
        hold: options.hold,
        driven: false,
        live: None,
        held: false,
        run: RunSum::new(),
        safe: None,
        title: window.title.clone(),
        titled: String::new(),
        unseen: (live || measure.is_some()).then_some(started),
        pictured: false,
        opened: None,
        measure,
        fatal: None,
        budget: budget::Budget::new(budget::MOST),
    };
    // Quality that adapts to the card, for a game that asks and plays live.
    #[cfg(feature = "adapt")]
    let player = player.adapting(live);
    frost_platform::run(window, Box::new(player)).map_err(|error| error.to_string())
}

/// `--picture-at`: plays the recorded input `at` steps, draws that step off-screen and
/// writes it to `out`, with no window ever opened. Prints how long the program took to
/// its first frame, from its start to the picture drawn.
#[cfg(feature = "render")]
fn picture(mut session: Session, at: u64, out: &Path, started: std::time::Instant) -> Result<(), String> {
    let mut run = RunSum::new();
    run.add(session.checksum());
    for _ in 0..at {
        session.step_recorded().map_err(|error| error.to_string())?;
        run.add(session.checksum());
    }
    let png = session.picture().map_err(|error| error.to_string())?;
    let took = started.elapsed().as_secs_f64();
    std::fs::write(out, png).map_err(|error| format!("cannot write {}: {error}", slashed(out)))?;
    say!("{NAME}: wrote step {} to {}", session.steps(), slashed(out));
    // The world's and the run's checksums there, as a held step says them: a shipped game
    // is held to `frost run` with no window.
    say!("{NAME}: step {} checksum {:016x}", session.steps(), session.checksum());
    say!("{NAME}: run checksum {:016x}", run.get());
    say!("started in {took:.2} s");
    Ok(())
}

/// `--picture-at` in a player built with no renderer, which draws the background only.
#[cfg(not(feature = "render"))]
fn picture(_: Session, _: u64, _: &Path, _: std::time::Instant) -> Result<(), String> {
    Err("E0801: this player was built with no renderer (no `render` feature), so it takes no picture.".into())
}

/// The most steps the host may ask for at once: ten minutes of the game, as `game.step`.
const MOST_STEPS: u32 = 36_000;

struct Player {
    /// "Made with Coldwave", while it shows: since its first picture, and its clock.
    splash: Option<(Option<std::time::Instant>, frost_remote::SplashClock)>,
    /// Since when, and how far, a game under a phone's notch waits for its insets.
    settling: Option<(std::time::Instant, frost_remote::Settling)>,
    session: Session,
    play: Play,
    hold: Option<u64>,
    /// The host page drives the clock: no step runs but those it asks for.
    driven: bool,
    /// The frame and insets the game had live, while a page has it on its recording's.
    live: Option<Shape>,
    /// The held step's picture has been shown and announced.
    held: bool,
    /// Every world of a held run, from the start to the held step.
    run: RunSum,
    /// The window's safe area and size, as last said.
    safe: Option<([u32; 4], (u32, u32))>,
    /// The window's title, and what it says now: with peers, a stall in words.
    #[cfg_attr(not(feature = "net"), allow(dead_code))]
    title: String,
    #[cfg_attr(not(feature = "net"), allow(dead_code))]
    titled: String,
    /// Since when the program runs, until the game's first picture is presented.
    unseen: Option<std::time::Instant>,
    /// Whether a picture, the splash's or the game's, was shown. The game's clock starts
    /// with the first: a browser still building what it draws with shows none for a
    /// while, and that wait is not the game's to play.
    pictured: bool,
    /// Since when the window is open: the first picture says the pipelines built since.
    opened: Option<std::time::Instant>,
    /// `--measure`: what the frames took, said as the recording plays.
    measure: Option<measure::Measure>,
    /// The game's fatal card is shown (`fatal.rs`), and whether every key held when it came
    /// has been let go since.
    fatal: Option<bool>,
    /// The pixels a window draws a 3D scene with (`budget.rs`).
    budget: budget::Budget,
}

impl Player {
    /// Ends a measured frame (`--measure`) and says the lines due; at the recording's end,
    /// the world's checksum after them, and the game ends.
    fn measured(&mut self) -> Flow {
        if frost_platform::WEB {
            return Flow::Continue;
        }
        let Some(measure) = &mut self.measure else { return Flow::Continue };
        match measure.said(&self.session) {
            true => Flow::Exit,
            false => Flow::Continue,
        }
    }

    /// Shows the splash this frame, or ends it: then the game's clock starts, so its step 0
    /// is the first step after it and the time it showed is not owed. Returns the frame's
    /// flow while it shows, `None` once the game plays. A key, a pointer's button, a finger
    /// or a pad's button skips it.
    fn splash(&mut self, window: &Window, devices: &Devices) -> Option<Flow> {
        let (since, clock) = self.splash.as_mut()?;
        let seconds = since.map_or(0.0, |since| since.elapsed().as_secs_f32());
        let Some(now) = clock.now(seconds, fatal::pressed(devices)) else {
            self.end_splash();
            return None;
        };
        self.session.show_splash(Some(now));
        let (width, height) = window.size();
        match self.session.present(width, height) {
            Ok(shown) => {
                // Its time runs from its first picture.
                if let Some((since @ None, _)) = self.splash.as_mut().filter(|_| shown) {
                    *since = Some(std::time::Instant::now());
                    self.pictured = true;
                    say!("{NAME}: showing the splash; the game starts after it");
                }
                Some(Flow::Continue)
            }
            Err(error) => Some(self.fail(&error)),
        }
    }

    /// The splash is gone (its time is up, or a page asked something of the game): the
    /// game's clock starts from now.
    fn end_splash(&mut self) {
        if self.splash.take().is_some() {
            self.session.show_splash(None);
            self.play.start();
            say!("{NAME}: playing {}", slashed(self.session.path()));
        }
    }

    fn fail(&self, error: &RemoteError) -> Flow {
        tell!("{NAME}: {error}");
        Flow::Exit
    }
}

impl App for Player {
    // Under a cap (`[window] fps`, `frame.fps`) the loop comes back when the next picture
    // is due, a step's time at most; with none, the display paces it.
    fn turn(&self) -> Option<std::time::Duration> {
        self.session.turn()
    }

    // Android's Back is the game's when its project binds it (by name, or as an action
    // named `pause`, `menu`, `back` or `cancel` gets it by convention): the loop then
    // hands it over as a key. Unbound it stays the system's, which ends the activity: the
    // game is stopped with its saves finished (`stop`).
    fn takes(&self, key: frost_platform::Key) -> bool {
        key == frost_platform::Key::BACK && self.session.keys().iter().any(|bound| bound.is_of("Back"))
    }

    fn active(&mut self, active: bool) {
        if self.hold.is_none() {
            self.session.set_active(active);
        }
    }

    // A phone short of memory: what can be made again is let go, and the game is told.
    fn low_memory(&mut self) {
        let freed = self.session.low_memory();
        let kb = |bytes: usize| bytes.div_ceil(1024);
        println!(
            "{NAME}: memory is low; let go of {} KB (scripts' garbage {}, glyph pages {}, poses {}, pictures {}); the game is told at its next step (events(\"memory\"))",
            kb(freed.scripts + freed.glyphs + freed.poses + freed.pictures),
            kb(freed.scripts),
            kb(freed.glyphs),
            kb(freed.poses),
            kb(freed.pictures)
        );
    }

    // Cmd-Q ends the process without dropping the session: a save still being written
    // is finished first.
    fn stop(&mut self) {
        self.session.settle_saves();
        // A peer that closes its window says goodbye.
        #[cfg(feature = "net")]
        self.session.net_leave();
    }

    fn start(&mut self, window: &Window) -> Flow {
        let (width, height) = window.size();
        // A game that fills (`[window] fit = "fill"`) takes the shape of the screen's safe
        // part, live, or of the whole screen when it runs under the notch and the home bar
        // (`[window] safe = "under"`), which then says where they are (`frame.safe()`); a
        // held step replays in the frame and with the insets its recording says.
        let insets = window.safe_insets();
        if self.session.fills() && self.hold.is_none() {
            let [left, top, right, bottom] = if self.session.under() { [0; 4] } else { insets };
            let frame =
                self.session.filled(width.saturating_sub(left + right), height.saturating_sub(top + bottom));
            if frame != self.session.frame_size() {
                if let Err(error) = self.session.resize(frame.0, frame.1) {
                    return self.fail(&error);
                }
                println!("{NAME}: the frame fills the screen: {} by {}", frame.0, frame.1);
            }
        }
        // A game under a phone's notch and home bar on a phone waits for the window to say
        // where they are before its first step (`frame`, `Settling`); elsewhere (iOS knows
        // at once, a desktop has none) it takes what it has now.
        if self.session.under() && self.hold.is_none() && frost_platform::PHONE {
            self.settling = Some((std::time::Instant::now(), frost_remote::Settling::default()));
        } else if let Err(error) = self.take_insets((width, height), insets) {
            return self.fail(&error);
        }
        if let Err(error) = self.session.open_window(window.surface(), width.max(1), height.max(1)) {
            return self.fail(&error);
        }
        self.opened = Some(std::time::Instant::now());
        if let Some(reason) = self.session.silent() {
            tell!("{NAME}: no sound: {reason}. The game plays without it.");
        }
        if self.hold.is_some() {
            self.session.still(); // A held step is shown as a still, as a picture read back is.
            self.run.add(self.session.checksum());
        }
        for _ in 0..self.hold.unwrap_or(0) {
            if let Err(error) = self.session.step_recorded() {
                return self.fail(&error);
            }
            self.run.add(self.session.checksum());
        }
        self.play.start();
        if self.splash.is_none() {
            say!("{NAME}: playing {}", slashed(self.session.path()));
        }
        Flow::Continue
    }

    // What the game asks of the display now (`[window] fps`, or `frame.fps` since): a phone
    // is told it as it changes.
    fn fps(&self) -> Option<u16> {
        Some(self.session.displayed().fps).filter(|fps| *fps > 0)
    }

    // A phone's app sent to the background: nothing is drawn, the sound is held.
    fn away(&mut self) {
        println!("{NAME}: away at step {}", self.session.steps());
        self.session.away();
    }

    // Back: the surface is made again at the next frame, the sound goes on, and the clock
    // starts from now, so the time away is not played.
    // Android's window after a time away is a new one.
    fn moved(&mut self, window: &Window) {
        self.session.moved(window.surface());
    }

    fn back(&mut self) {
        self.session.back();
        self.play.start();
        println!("{NAME}: back at step {}", self.session.steps());
    }

    fn asked(&mut self, window: &Window, devices: Devices, ask: Ask) -> Answer {
        // A page that asks something of the game sees the game, not the splash; one that
        // resets it or seeks, not the fatal card.
        self.end_splash();
        if matches!(ask, Ask::Reset | Ask::Seek(_)) {
            self.fatal = None;
        }
        // A page that asks sees the step itself, not a picture between two.
        self.session.draw_between(1.0);
        let driven = self.driven;
        let state = (&mut self.driven, &mut self.live);
        let answer = answer(&mut self.session, &mut self.play, state, (devices, window.size()), ask);
        if self.driven != driven {
            let who = if self.driven { "the page drives the clock" } else { "the game's own clock runs" };
            say!("{NAME}: {who} from step {}", self.session.steps());
        }
        answer
    }

    // What a page reads as `frost.frames` and `frost.timings`: a line for the time since it
    // last asked (`t NS`), one for each span (`s COUNT NS LONGEST_NS NAME`) and one for
    // each counter (`c VALUE NAME`). Taken, not kept: asking is what makes the list.
    fn timings(&mut self) -> String {
        use std::fmt::Write;
        let taken = frost_profile::take();
        let mut lines = format!("t {}\n", taken.total_ns);
        for span in &taken.spans {
            let _ = writeln!(lines, "s {} {} {} {}", span.count, span.total_ns, span.max_ns, span.name);
        }
        for counter in &taken.counters {
            let _ = writeln!(lines, "c {} {}", counter.value, counter.name);
        }
        lines
    }

    fn frame(&mut self, window: &Window, devices: Devices) -> Flow {
        let began = std::time::Instant::now();
        #[cfg(feature = "net")]
        if let Some(title) = net::title(&self.session, &self.title).filter(|title| *title != self.titled) {
            window.set_title(&title);
            self.titled = title;
        }
        self.take_changes();
        // A phone's safe area, said once and again when it changes (the phone turned).
        let safe = (window.safe_insets(), window.size());
        if self.safe != Some(safe) {
            self.safe = Some(safe);
            println!("{NAME}: safe area {:?} in {} by {}", safe.0, safe.1 .0, safe.1 .1);
            self.session.set_safe_area(safe.0);
        }
        // Waiting for a phone's insets: no step and no picture until the window says what
        // covers it or the deadline passes; the game's sound held while they may come late.
        if let Some((since, settling)) = &mut self.settling {
            let elapsed = since.elapsed().as_millis() as u64;
            let wanted = self.session.insets_in_frame(safe.1, safe.0);
            let heard = safe.0 != [0; 4];
            let differs = wanted != self.session.frame_safe();
            let now = settling.now(elapsed, heard, differs);
            let (held, settled) = (settling.sound_held(), settling.settled());
            match now {
                frost_remote::Settle::Wait => return Flow::Continue,
                frost_remote::Settle::Start | frost_remote::Settle::Again => {
                    if let Err(error) = self.take_insets(safe.1, safe.0) {
                        return self.fail(&error);
                    }
                    if now == frost_remote::Settle::Again {
                        println!("{NAME}: the insets came after the game started; it starts again with them");
                    }
                    self.play.start();
                }
                frost_remote::Settle::Play => {}
            }
            self.session.hold_sound(held);
            if settled {
                self.settling = None;
            }
        }
        self.turned(safe.1, safe.0);
        if let Some(flow) = self.splash(window, &devices) {
            return flow;
        }
        if self.hold.is_none() {
            self.take_time();
        }
        // A page that drives the clock gives the input with each step it asks for. Live, the
        // game steps from its first picture.
        if self.hold.is_none() && !self.driven && self.pictured {
            self.on_card(&devices);
            self.play.input(&mut self.session, devices, window.size());
            if let Some(failure) = self.play.simulate(&mut self.session, window.shown_at()) {
                self.failed(&failure);
            }
        }
        // The pointer captured while the game asks (`input.capture`); a held game, or one
        // stopped by a failed script, lets it go.
        let wanted = self.hold.is_none() && !self.play.paused() && self.play.capture_wanted(&self.session);
        window.capture(wanted);
        for problem in self.session.save_problems() {
            tell!("{NAME}: {problem}");
        }
        // Shown or not, as the game's nodes say: an empty list hides them all.
        self.session.show_controls(&self.play.controls(&self.session), window.scale());
        self.session.set_window_scale(window.scale());
        self.session.set_scene_pixels(self.budget.pixels());
        let (width, height) = window.size();
        // The frame's own work, before the picture: a card that is behind holds up the
        // hand-over of a picture in WebGL2, which is not the processor's work.
        let work = began.elapsed();
        match self.session.present(width, height) {
            Ok(shown) => {
                if shown && !self.pictured {
                    self.pictured = true;
                    self.play.start();
                }
                if shown {
                    #[cfg_attr(feature = "adapt", allow(unused_variables))]
                    let (pixels, fps) = (u64::from(width) * u64::from(height), self.session.displayed().fps);
                    // The pace of the tier drawn: an adapted tier may cap the pictures.
                    #[cfg(feature = "adapt")]
                    let fps = self.session.drawn_as().fps;
                    let steady = self.hold.is_none() && !self.driven;
                    if self.budget.shown(std::time::Instant::now(), work, pixels, fps, steady) {
                        say!("{NAME}: the 3D scene is drawn with at most {} pixels", self.budget.pixels());
                    }
                    #[cfg(feature = "adapt")]
                    self.adapted();
                }
                if let Some(since) = self.unseen.filter(|_| shown) {
                    self.unseen = None;
                    say!(
                        "{NAME}: first picture at step {} after {:.2} s",
                        self.session.steps(),
                        since.elapsed().as_secs_f64()
                    );
                    // What the graphics device built for it: on a phone, most of a slow start.
                    if let (Some((built, asked)), Some(opened)) =
                        (self.session.pipelines_ready(), self.opened)
                    {
                        let seconds = opened.elapsed().as_secs_f64();
                        say!("{NAME}: {built} of {asked} pipelines built for it in the {seconds:.2} s since the window opened");
                    }
                }
                if shown && self.hold.is_some() && !self.held {
                    self.held = true;
                    // In 3D, the matrix the held picture's meshes were drawn with, before
                    // the line a page reports on.
                    if let Some(line) = self.session.view_projection_line() {
                        say!("{NAME}: {line}");
                    }
                    // Printed in the frame that drew the picture: a page that wants the
                    // picture reads its canvas when it sees this line.
                    say!(
                        "{NAME}: holding at step {} checksum {:016x}",
                        self.session.steps(),
                        self.session.checksum()
                    );
                    say!("{NAME}: run checksum {:016x}", self.run.get());
                }
                self.measured()
            }
            Err(error) => self.fail(&error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn the_command_line_names_one_game_and_optionally_a_step_to_hold_at() {
        let named = |hold| {
            Ok(Options {
                game: "game.toml".into(),
                title: "game.toml".into(),
                hold,
                picture: None,
                no_splash: false,
                tell_slow: false,
                measure: false,
                timings: false,
            })
        };
        assert_eq!(parse(&args("game.toml"), None), named(None));
        assert_eq!(parse(&args("--hold 150 game.toml"), None), named(Some(150)));
        assert!(parse(&args("game.toml --no-splash"), None).unwrap().no_splash);
        // A build with the timings (the default) is asked for them at its start.
        assert!(parse(&args("game.toml --measure --timings"), None).unwrap().timings);
        let pictured = parse(&args("game.toml --picture-at 90 --out step.png"), None).unwrap();
        assert_eq!(pictured.picture, Some((90, PathBuf::from("step.png"))));
        let cases = [
            ("", "which game?"),
            ("a.toml b.toml", "`b.toml` is a second game"),
            ("a.toml --hold", "`--hold` needs a number of steps after it"),
            ("a.toml --hold soon", "`--hold soon` is not a number of steps"),
            ("a.toml --port 1", "`--port` is not an option"),
            ("a.toml --picture-at 5", "`--picture-at` needs `--out FILE.png`"),
            ("a.toml --picture-at soon --out a.png", "`--picture-at soon` is not a number of steps"),
            ("a.toml --out a.png", "`--out` goes with `--picture-at N`"),
            ("a.toml --hold 3 --picture-at 5 --out a.png", "two ways to stop"),
        ];
        for (line, says) in cases {
            let message = parse(&args(line), None).unwrap_err();
            assert!(message.starts_with("E0801: ") && message.contains(says), "{line}: {message}");
            assert!(message.ends_with(USAGE), "{message}");
        }
    }

    /// What a page asks comes to what a plain replay of the recording comes to: the
    /// arcade fixture's recorded game, at steps 300 and 600.
    #[test]
    fn a_page_s_asks_step_replay_restart_and_seek_the_game_as_a_plain_replay_goes() {
        let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/arena/game.toml");
        let mut plain = Session::load(&game).unwrap();
        let mut at = |step: u64| {
            while plain.steps() < step {
                plain.step_recorded().unwrap();
            }
            plain.checksum()
        };
        let (start, early, late) = (at(0), at(300), at(600));
        assert_ne!(early, late);

        let mut session = Session::load(&game).unwrap();
        let mut play = Play::new(&session).unwrap();
        let (mut driven, mut live) = (false, None);
        let mut ask = |ask| {
            answer(&mut session, &mut play, (&mut driven, &mut live), (Devices::default(), (480, 270)), ask)
        };
        assert_eq!(ask(Ask::Sum), Ok((0, start)));
        assert_eq!(ask(Ask::Drive(true)), Ok((0, start)));
        assert_eq!(ask(Ask::Replay(600)), Ok((600, late)), "600 recorded steps at once");
        assert_eq!(ask(Ask::Sum), Ok((600, late)), "asking moves nothing");
        assert_eq!(ask(Ask::Reset), Ok((0, start)));
        // One at a time is the same run.
        for _ in 0..299 {
            ask(Ask::Replay(1)).unwrap();
        }
        assert_eq!(ask(Ask::Replay(1)), Ok((300, early)));
        assert_eq!(ask(Ask::Replay(300)), Ok((600, late)));
        assert_eq!(ask(Ask::Seek(300)), Ok((300, early)), "backwards");
        assert_eq!(ask(Ask::Replay(300)), Ok((600, late)));
        assert_eq!(ask(Ask::Seek(600)), Ok((600, late)), "standing still");
        assert_eq!(ask(Ask::Seek(0)), Ok((0, start)));
        assert_eq!(ask(Ask::Seek(600)), Ok((600, late)), "forwards");

        // Steps on the live input, with nothing held, are another game than the recorded
        // one; a seek stands on the recording again.
        assert_eq!(ask(Ask::Reset), Ok((0, start)));
        let (step, idle) = ask(Ask::Step(300)).unwrap();
        assert_eq!(step, 300);
        assert_ne!(idle, early, "the recording presses keys");
        let mut live = Session::load(&game).unwrap();
        (0..300).for_each(|_| live.step().unwrap());
        assert_eq!(idle, live.checksum(), "300 steps with nothing held, as the session runs them");
        assert_eq!(ask(Ask::Seek(300)), Ok((300, early)));

        let refused = ask(Ask::Step(MOST_STEPS + 1)).unwrap_err();
        assert!(refused.contains("more than the 36000 a page may ask for at once"), "{refused}");
        assert_eq!(ask(Ask::Sum), Ok((300, early)), "a refused ask moves nothing");
        assert_eq!(ask(Ask::Drive(false)), Ok((300, early)));
        assert!(!driven);
    }

    /// A game that fills its screen is another game in another frame (its interface is
    /// anchored to the frame's edges, its script reads `frame.size()`), and its recording
    /// was made in the project's: a seek and a replay from step 0 play it there, to the
    /// world a plain replay comes to, and a reset gives the screen's frame back.
    #[test]
    fn a_recording_asked_of_a_game_that_fills_its_screen_plays_in_the_frame_it_was_made_in() {
        let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/fill/game.toml");
        let mut plain = Session::load(&game).unwrap();
        let start = plain.checksum();
        for _ in 0..120 {
            plain.step_recorded().unwrap();
        }
        let (written, end) = (plain.frame_size(), plain.checksum());

        let mut session = Session::load(&game).unwrap();
        // As the player does on a tall page, 390 by 844.
        let filled = session.filled(390, 844);
        assert_ne!(filled, written);
        session.resize(filled.0, filled.1).unwrap();
        let mut play = Play::new(&session).unwrap();
        let (mut driven, mut live) = (true, None);
        let mut ask = |session: &mut Session, ask| {
            answer(session, &mut play, (&mut driven, &mut live), (Devices::default(), (390, 844)), ask)
        };
        assert_eq!(ask(&mut session, Ask::Seek(0)), Ok((0, start)));
        assert_eq!(session.frame_size(), written);
        assert_eq!(ask(&mut session, Ask::Replay(120)), Ok((120, end)));
        assert_eq!(ask(&mut session, Ask::Seek(60)).map(|(step, _)| step), Ok(60));
        assert_eq!(ask(&mut session, Ask::Replay(60)), Ok((120, end)), "after a seek back");
        // A reset is the live game again, in the screen's shape; live steps stay in it.
        ask(&mut session, Ask::Reset).unwrap();
        assert_eq!(session.frame_size(), filled);
        ask(&mut session, Ask::Step(3)).unwrap();
        assert_eq!(session.frame_size(), filled);
        // Recorded steps asked at step 0 are the recording's run too.
        ask(&mut session, Ask::Reset).unwrap();
        assert_eq!(ask(&mut session, Ask::Replay(120)), Ok((120, end)));
        assert_eq!(session.frame_size(), written);
        ask(&mut session, Ask::Reset).unwrap();
        assert_eq!(session.frame_size(), filled);
    }

    #[test]
    fn with_no_game_named_the_game_beside_the_program_is_played_under_the_program_s_name() {
        let folder =
            frost_platform::test_folder().join(format!("frost-player-beside-{}", std::process::id()));
        let program = folder.join("Night Signal.exe");
        let alone = parse(&[], Some(&program)).unwrap_err();
        assert!(alone.contains("or put the game beside this program as game/game.toml"), "{alone}");

        std::fs::create_dir_all(folder.join("game")).unwrap();
        std::fs::write(folder.join("game/game.toml"), "").unwrap();
        let found = parse(&args("--hold 3"), Some(&program));
        std::fs::remove_dir_all(&folder).unwrap();
        let game = folder.join("game").join("game.toml");
        let held = Options {
            game,
            title: "Night Signal".into(),
            hold: Some(3),
            picture: None,
            no_splash: false,
            tell_slow: false,
            measure: false,
            timings: false,
        };
        assert_eq!(found, Ok(held));
        // A game that is named wins over the one beside the program.
        assert_eq!(parse(&args("other.toml"), Some(&program)).unwrap().game, PathBuf::from("other.toml"));
    }
}
