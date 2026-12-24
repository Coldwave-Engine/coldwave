//! `frost run --headless`: load a project or a bare scene, run fixed steps with no window,
//! and optionally write frames as PNG files or swap a script's code part way through.

use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use frost_core::{Haptic, PlayerId, SoundRequest};
use frost_platform::{slashed, PlatformError, SavePlace};
use frost_remote::{Dialect, Record, RemoteError, RunSum, Server, Session, Trust};

mod frames;
use frames::{beside, pictured, write_frame};

/// A session record's `sync`, with the checksum, is written every this many steps: once
/// a second of game time.
const RECORD_EVERY: u64 = 60;

const USAGE: &str =
    "Usage: frost run --headless --steps N [--shot [STEP=]FILE.png]... [--frames DIR [--from N] [--to M] [--every K]] [--overlay physics] [--input FILE.toml] [--reload STEP=FILE.luau] [--sounds] [--wav FILE.wav] [--state] [--record FILE.jsonl] [--saves DIR] [--size WxH] [--frame WxH] [--player N] [--safe L,R,T,B[@STEP]]... [--touch] [--splash SECONDS] [--set NAME=VALUE]... [--beside REF.png] [--compare NAME=VALUE] GAME.toml";

/// What `frost run` was asked to do.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Options {
    steps: u64,
    /// Pictures to write, each after the step given; with no step, after the last.
    shots: Vec<(Option<u64>, PathBuf)>,
    frames: Option<PathBuf>,
    /// Whether the physics is drawn over every picture written.
    overlay: bool,
    /// Which steps `frames` writes: the first, the last (left out: the run's last) and
    /// how many steps from one to the next.
    span: (u64, Option<u64>, u64),
    /// A recording to play in place of the project's.
    input: Option<PathBuf>,
    /// The step a script's code is swapped before, and the file that holds the new code.
    reload: Option<(u64, PathBuf)>,
    /// Tuning values to run with in place of the project's: each name, and the number
    /// as it was written.
    set: Vec<(String, String)>,
    /// A reference picture each `--shot` is written beside, made its height: one picture
    /// of the game's frame and what it is drawn to match.
    beside: Option<PathBuf>,
    /// One more tuning value, as `set` has them: the run is played again with it, and each
    /// `--shot` is written as the two frames and where they differ, side by side.
    compare: Option<(String, String)>,
    /// Whether to print each sound the game asks for.
    sounds: bool,
    /// Where to write what the run would sound like, as a WAV file.
    wav: Option<PathBuf>,
    /// Whether to print what the scripts keep in `state` at the end.
    state: bool,
    /// Where to write the session record.
    record: Option<PathBuf>,
    /// The folder the game's saves are read from and written to. Left out: the run
    /// starts from the saves its recording declares and writes none.
    saves: Option<PathBuf>,
    /// The pictures' size in place of the frame's: the game plays as ever, and its pictures
    /// are drawn this size, the frame filling them.
    size: Option<(u32, u32)>,
    /// The frame's size in place of the one the project or its recording gives: another
    /// game, at another shape.
    frame: Option<(u32, u32)>,
    /// The player the pictures are shown to (`For`).
    player: PlayerId,
    /// Whether the touch controls are drawn over every picture, as a phone shows them.
    touch: bool,
    /// The frame's safe insets in place of the recording's: left, right, top and bottom,
    /// in its units (`frame.safe()`), as a phone's notch and home bar give a frame under
    /// them, each with the step a turn gives them at (0: as the game starts).
    safe: Vec<([f32; 4], u64)>,
    /// "Made with Coldwave" over every picture, as a player shows it this many seconds
    /// after it begins: the player's picture, nothing of the game.
    splash: Option<f32>,
    /// The project file, or a bare scene.
    game: PathBuf,
}

/// Why a `frost` command that runs or serves a game stopped.
#[derive(Debug)]
pub(crate) enum RunError {
    /// The arguments do not make a command. Carries the problem and the usage line.
    Usage(String, &'static str),
    /// The game did not load, or failed while it ran.
    Game(RemoteError),
    /// `frost run`'s game failed in a step: the error, then a line that starts with where
    /// in a file it failed as `FILE:LINE:COLUMN` (for a terminal or an editor to open)
    /// and says the step. The error is boxed, as in `Refused`: kept in place it makes every
    /// result of a command 128 bytes or more where a path is larger (Windows).
    Stepped { error: Box<RemoteError>, said: String },
    /// `frost serve` or `frost mcp` was given a game that does not load. Carries what a
    /// check of it finds, as one line of JSON.
    Refused { error: Box<RemoteError>, report: String },
    /// A picture could not be written.
    Write { path: PathBuf, reason: String },
    /// The connection to a client broke.
    Connection(String),
    /// `frost mcp --join` could not join the session at an address: why.
    Join(String, String),
    /// The session `frost mcp --join` joined ended: its address.
    Ended(String),
    /// `frost test --says` cannot hold a game to what was said: the game, and why.
    Says(String, String),
    /// The window could not be opened, or its event loop stopped.
    Window(PlatformError),
    /// A web export was asked for and the Emscripten SDK is not on `PATH`.
    NoEmscripten,
    /// A web export was asked for and the engine's source is not where it was built.
    NoSource { root: Option<PathBuf> },
    /// A phone player needs a checkout today.
    NoPhonePlayer { target: &'static str },
    /// A file of the game lies outside the project file's folder, so it has no place in
    /// an exported folder.
    Outside { file: PathBuf, folder: PathBuf },
    /// A desktop export needs the name `game.toml` for the project file, and another
    /// file of the game has it.
    NameTaken { file: PathBuf },
    /// The checkout players are built from is not the source this `frost` was built from.
    Skew { root: PathBuf, built: &'static str, now: String },
    /// The players that came with this `frost` were built from another source than it.
    ShippedSkew { folder: PathBuf, frost: &'static str, players: String },
    /// A player that came with this `frost` lacks the parts `missing` that the game uses,
    /// or is not listed at all (`missing` empty).
    ShippedLacks { folder: PathBuf, kind: &'static str, missing: Vec<String> },
    /// The game shows KTX2 pictures and the players that read them, a download of their
    /// own, are not here: not asked for (`why` is None), or the fetch failed.
    /// `from` is where they are fetched from, when the release or the person named a place.
    Ktx2Players { archive: String, from: Option<String>, why: Option<String> },
    /// An Android export lacks GameActivity's Java parts: not fetched yet and not asked
    /// to (`why` None), or the fetch or their making failed.
    GameActivity { why: Option<String> },
    /// `frost new` was given a folder that is there already.
    Exists { folder: PathBuf },
    /// `frost new` was given a template that is not one. Carries the ones there are, each
    /// with what it is.
    NoTemplate { name: String, known: Vec<(String, String)> },
    /// `frost new` found no templates: none in the folder it reads them from, or, for a
    /// downloaded `frost`, no `templates` folder beside it. Carries where they belong.
    NoTemplates { folder: PathBuf },
    /// A player did not build.
    Build { build: &'static str, output: String },
    /// `frost export ios` found no Xcode with the SDK it needs: which SDK, and what `xcrun` said.
    NoXcode { sdk: &'static str, said: String },
    /// `frost export android` lacks a part of the Android SDK: what, and where it looked.
    NoAndroidSdk { missing: String },
    /// A library `frost export android` built is not linked for 16 KB memory pages: which,
    /// and the alignment its segments have, or why it could not be read.
    Pages { library: String, found: Result<u64, String> },
    /// A library in the apk `frost export android` wrote is not where a phone loads it in
    /// place from: which, and why.
    Unstored { library: String, why: String },
    /// A program of a phone's SDK failed while an app was put together: which, and what it said.
    Packing { tool: String, said: String },
    /// A store package cannot be signed with the person's release key: why, with the fix.
    Signing(String),
    /// A game could not be played on a phone (`frost devices`, `--play`): what happened,
    /// with the fix, as a sentence.
    Device(String),
    /// The project's `[export] icon` (or `[ios] icon`) cannot be an app's icon: the file,
    /// and why.
    Icon { path: PathBuf, reason: String },
    /// `frost play` was given what is not a folder `frost export web` wrote. Carries what
    /// the folder lacks of one; nothing when there is no folder.
    NotExported { folder: PathBuf, missing: Vec<String> },
    /// `frost cook` has no folder to keep its cache in: no `--cache`, no `FROST_CACHE` and no
    /// home folder.
    NoCache,
    /// `frost cook` was given a file its importer cannot make anything of.
    Cook { path: PathBuf, reason: String },
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Usage(problem, usage) => write!(f, "E0501: {problem}\n{usage}"),
            RunError::Game(error) => write!(f, "{error}"),
            RunError::Stepped { error, said } => write!(f, "{error}\n{said}"),
            RunError::Refused { error, report } => write!(f, "{error}\n{report}"),
            RunError::Write { path, reason } => write!(
                f,
                "E0503: cannot write {} ({reason}). Check that its folder exists and can be written to.",
                slashed(path)
            ),
            RunError::Window(error) => write!(f, "{error}"),
            RunError::NoEmscripten => write!(
                f,
                "E0509: the Emscripten SDK is not on PATH (no `emcc`). The web player is built with it. Install the SDK (https://emscripten.org/docs/getting_started/downloads.html), run `source emsdk_env.sh` in this shell, and run `rustup target add wasm32-unknown-emscripten`."
            ),
            RunError::NoPhonePlayer { target } => {
                let name = if *target == "ios" { "iOS" } else { "Android" };
                write!(f, "E0510: this download has no {name} player, and phone players are built from a checkout without one (docs/export.md#{target}).\nhelp: take a download made with phone players, or in a Coldwave checkout run `cargo run -p frost_cli -- export {target} /path/to/game.toml --out out/{target}`.")
            },
            RunError::NoSource { root } => {
                // A `frost` that was given away names no folder it could build in.
                let source = match root {
                    Some(root) => format!("the engine's source is not at {}, where it was built", slashed(root)),
                    None => "it was built to be downloaded, with no source to go back to".to_owned(),
                };
                write!(
                    f,
                    "E0510: there are no players to export with. This `frost` has no `players` folder beside it, and {source}, to build one from. Download `frost` with its `players` folder, or run `frost` from a checkout of Coldwave with `cargo run -p frost_cli`."
                )
            }
            RunError::Outside { file, folder } => write!(
                f,
                "E0511: {} is outside the project's folder ({}), so it has no place in the exported folder. Move it into the project's folder and name it from there.",
                slashed(file),
                if folder.as_os_str().is_empty() { ".".into() } else { slashed(folder) }
            ),
            RunError::NameTaken { file } => write!(
                f,
                "E0513: {} has the name the exported project file is given, `game.toml`, and it is not the project file. Rename it, or name the project file `game.toml`.",
                slashed(file)
            ),
            RunError::NoXcode { sdk, said } => write!(
                f,
                "E0500: `frost export ios` needs Xcode with the {sdk} SDK, and `xcrun --sdk {sdk} --show-sdk-path` found none ({}). Install Xcode and its iOS platform (Xcode > Settings > Components), and run `sudo xcode-select -s /Applications/Xcode.app` if another developer folder is chosen.",
                said.trim()
            ),
            RunError::NoAndroidSdk { missing } => write!(
                f,
                "E0535: `frost export android` needs the Android SDK, and {missing}. It reads the SDK from ANDROID_HOME (or ANDROID_SDK_ROOT, or ~/Library/Android/sdk, ~/Android/Sdk), the NDK from ANDROID_NDK_HOME or the newest folder in the SDK's `ndk`, and needs `build-tools`, a platform in `platforms` and Java's `keytool`. Android Studio's SDK Manager installs them, or on the command line `sdkmanager \"build-tools;36.0.0\" \"platforms;android-36\" \"ndk;28.2.13676358\"` (the SDK's cmdline-tools)."
            ),
            RunError::Device(said) => write!(f, "E0536: {said}"),
            RunError::Pages { library, found } => {
                let has = match found {
                    Ok(align) => format!("its segments are aligned to {align} bytes"),
                    Err(why) => format!("its alignment could not be read ({why})"),
                };
                write!(
                    f,
                    "E0553: `{library}` is not linked for 16 KB memory pages: {has}, and an Android phone with 16 KB pages does not load a library aligned to less than 16384; Google Play refuses the apk. No apk was written. The player is linked with `-Wl,-z,max-page-size=16384`, so a linker that ignored it is the cause: say which NDK this is (`frost doctor --why ndk`) when you report it, or point ANDROID_NDK_HOME at NDK r27 or later."
                )
            }
            RunError::Signing(why) => write!(f, "E0580: the release key cannot sign: {why}. Nothing was written."),
            RunError::Unstored { library, why } => write!(
                f,
                "E0555: `{library}` cannot be loaded from the apk in place: {why}. The export adds libraries uncompressed and aligns them with the SDK's `zipalign -P 16`, then signs with its `apksigner`, so one of those tools moved them: say which build-tools this is when you report it. No apk was written."
            ),
            RunError::Packing { tool, said } => write!(
                f,
                "E0529: {tool} failed while the app was put together. What it said:\n{}",
                said.trim_end()
            ),
            RunError::Icon { path, reason } if slashed(path).ends_with(".icon") => write!(
                f,
                "E0534: {} cannot be the iPhone's icon ([ios] icon): {reason}. Give the folder Icon Composer saves, with its icon.json and Assets inside.",
                slashed(path)
            ),
            RunError::Icon { path, reason } => write!(
                f,
                "E0534: {} cannot be the app's icon ([export] icon): {reason}. Give a square PNG file, 1,024 pixels a side for a store.",
                slashed(path)
            ),
            RunError::Ktx2Players { archive, from, why } => {
                let plain = "Or export the game with its plain pictures: `use = \"plain\"` under `[pictures]` in the project file.";
                let named = "set FROST_KTX2_PLAYERS_FROM to a folder or an address that holds it and export again with `--fetch`";
                match (why, from) {
                    (None, Some(from)) => write!(
                        f,
                        "E0554: this game shows KTX2 pictures, and the players that read them are a download of their own, {archive}, which is not here. Export again with `--fetch` to get it once from {from} into frost's cache, where every later export finds it; or unpack it beside `frost`. {plain} Nothing was fetched."
                    ),
                    (None, None) => write!(
                        f,
                        "E0554: this game shows KTX2 pictures, and the players that read them are a download of their own, {archive}, which is not here, and this build names no place to fetch it from. Unpack it beside `frost`; or {named}, which keeps it in frost's cache for every later export. {plain} Nothing was fetched."
                    ),
                    (Some(why), from) => write!(
                        f,
                        "E0554: the players that read KTX2 pictures ({archive}) were not fetched{}: {why}. Get the file and unpack it beside `frost`; or {named}. {plain}",
                        from.as_ref().map(|from| format!(" from {from}")).unwrap_or_default()
                    ),
                }
            }
            RunError::GameActivity { why: None } => write!(
                f,
                "E0556: an Android game is played by GameActivity, whose Java parts (androidx's games-activity, AppCompat and what they need, 42 libraries) are fetched once from Google's Maven repository and Maven Central into frost's cache, and they are not there yet. Export again with `--fetch`: every later export finds them there. Nothing was fetched."
            ),
            RunError::GameActivity { why: Some(why) } => write!(
                f,
                "E0556: GameActivity's Java parts, which an Android game is played by, were not made: {why}. Nothing was kept of them; export again with `--fetch` once the cause is gone."
            ),
            RunError::Build { build, output } => write!(
                f,
                "E0512: the {build} player did not build. What the build said:\n{}\nIf it names a missing target, run `rustup target add wasm32-unknown-emscripten`. If it names `libudev`, the game binds a gamepad and Linux reads those through libudev: install its headers (`libudev-dev` on Debian and Ubuntu).",
                output.trim_end()
            ),
            RunError::Skew { root, built, now } => {
                write!(
                    f,
                    "E0517: this `frost` was built from the engine at commit {built}, and the checkout it builds players from ({}) is now at commit {now}",
                    slashed(root)
                )?;
                // The same name twice: the files were edited on, or back, since.
                let (edited, back) = match now == built {
                    true => (", with other changes in its files", String::new()),
                    false => ("", format!(", or put the checkout back at {built}")),
                };
                write!(
                    f,
                    "{edited}. A player built from it would not be the engine this `frost` runs and tests games with: the same input can come to another checksum. Build `frost` again from that checkout (`cargo build -p frost_cli`, or run it as `cargo run -p frost_cli --`){back}. `--any-engine` exports all the same."
                )
            }
            RunError::ShippedSkew { folder, frost, players } => write!(
                f,
                "E0517: the players in {} were built from the engine's source {players}, and this `frost` from {frost}. A player copied from there would not be the engine this `frost` runs and tests games with: the same input can come to another checksum. Use the `frost` and the `players` folder of one download together. `--any-engine` exports all the same.",
                slashed(folder)
            ),
            RunError::ShippedLacks { folder, kind, missing } if missing.is_empty() => write!(
                f,
                "E0518: there is no {kind} player in {}: its source.txt has no line for one. Download `frost` again with its whole `players` folder. (From a checkout of Coldwave's source, `frost export --slim` builds a player instead.)",
                slashed(folder)
            ),
            RunError::ShippedLacks { folder, kind, missing } => {
                let mut words: Vec<&str> = missing.iter().map(|part| crate::players::plainly(part)).collect();
                words.dedup();
                let uses = match words.split_last() {
                    Some((last, [])) => (*last).to_owned(),
                    Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
                    None => String::new(),
                };
                let it = if words.len() == 1 { "it" } else { "them" };
                write!(
                    f,
                    "E0518: this game uses {uses}, and the {kind} player that came with frost does not have {it}: it was built without {} (in {}). Download `frost` again with its whole `players` folder. (From a checkout of Coldwave's source, `frost export --slim` builds a player with what the game uses instead.){}",
                    missing.join(", "),
                    slashed(folder),
                    // A game can do without its KTX2 pictures where it has plain ones too.
                    if missing.iter().any(|part| part == "basis") {
                        " Or export it with its plain pictures: `use = \"plain\"` under `[pictures]` in the project file."
                    } else {
                        ""
                    }
                )
            }
            RunError::Exists { folder } => write!(
                f,
                "E0514: {} is there already, and `frost new` does not write into a folder that exists. Give a name that is free, or move that folder away.",
                slashed(folder)
            ),
            RunError::NoTemplates { folder } => write!(
                f,
                "E0519: no templates were found in {}, where this `frost` reads them, beside itself with `players/`: a `frost` copied out of its download's folder finds neither, so run the one in that folder, link to it (`ln -s /path/to/download/frost ~/bin/frost`, which `frost` follows) or put that folder on your PATH (`export PATH=\"/path/to/download:$PATH\"`); without the download, take it again with its `templates` folder, or run a `frost` built from a checkout of Coldwave (`cargo run -p frost_cli --`), which reads the checkout's `fixtures`.",
                slashed(folder)
            ),
            RunError::NoTemplate { name, known } => {
                let meant = frost_core::meant::did_you_mean(name, known.iter().map(|(template, _)| template.as_str()));
                write!(f, "E0515: there is no template `{name}`.{meant} Give one of these after `--template`:")?;
                known.iter().try_for_each(|(template, about)| write!(f, "\n  {template:<12}{about}"))
            }
            RunError::Cook { path, reason } => {
                write!(f, "{}: {} cannot be cooked: {reason}.", frost_assets::refusal_code(reason), slashed(path))
            }
            RunError::NoCache => write!(
                f,
                "E0525: there is no folder to keep the cache in: this system gives no home folder. Name one with `--cache DIR`, or set FROST_CACHE."
            ),
            RunError::NotExported { folder, missing } => {
                let named = slashed(folder);
                let export = format!("`frost export web GAME.toml --out {named}`");
                match missing.as_slice() {
                    [] if folder.extension().is_some_and(|extension| extension == "toml") => write!(
                        f,
                        "E0520: {named} is a project file, not a folder `frost export web` wrote; play the game itself in a browser with `frost dev {named} --web`, or export it with `frost export web {named} --out DIR` and play that with `frost play DIR`."
                    ),
                    [] => write!(f, "E0520: there is no folder {named}; export a game into it first with {export}."),
                    [one] => write!(
                        f,
                        "E0520: {named} is not a folder `frost export web` wrote: it has no {one}; export a game into it with {export}, or name the folder an export is in."
                    ),
                    [some @ .., last] => write!(
                        f,
                        "E0520: {named} is not a folder `frost export web` wrote: it has no {} and no {last}; export a game into it with {export}, or name the folder an export is in.",
                        some.join(", no ")
                    ),
                }
            }
            RunError::Join(address, reason) => write!(
                f,
                "E0521: cannot join the session at {address}: {reason}. A session to join is one an editor started with `frost serve --port 0 --stdio GAME.toml` or a `frost dev GAME.toml`: it prints `listening on 127.0.0.1:PORT token TOKEN`, and the token file holds that token."
            ),
            RunError::Says(game, why) => write!(
                f,
                "E0523: `frost test --says` cannot hold {game} to what the change said: {why}. It plays the game on disk beside the same game at a commit (`--against REV`, HEAD when left out), so it needs the game's folder in a repository, changed against that commit, and a `replay` to play. With no repository, the protocol's `change.test` (MCP `change_test`) holds the change to a folder instead: `before: {{folder: PATH}}` with the game as it was, or `copy: NAME` for changes made in a `copy.make` copy.\nhelp: git init && git add -A && git commit -m base (in the game folder, before making the change)."
            ),
            RunError::Ended(address) => write!(
                f,
                "E0522: the game this agent joined has ended: the session at {address} closed. Nothing more can be done to it from here; join the session that plays the game now."
            ),
            RunError::Connection(reason) => write!(
                f,
                "E0508: the connection to the client broke ({reason}). Start the client again; the game's files were not touched."
            ),
        }
    }
}

/// Where in a file a step failed, as `FILE:LINE:COLUMN` (the file by its path as the
/// command line named the game's folder), when the error says.
fn failed_at(game: &Path, error: &RemoteError) -> Option<String> {
    let folder = game.parent().unwrap_or(Path::new(""));
    let file = frost_platform::slashed(&folder.join(error.file_in(folder)?));
    let line = error.line()?;
    let column = match error {
        RemoteError::Script(script) => script.column(),
        _ => None,
    };
    Some(column.map_or_else(|| format!("{file}:{line}"), |column| format!("{file}:{line}:{column}")))
}

impl From<RemoteError> for RunError {
    fn from(error: RemoteError) -> Self {
        RunError::Game(error)
    }
}

/// Reads the arguments that follow `frost run`.
pub(crate) fn parse(args: &[String]) -> Result<Options, RunError> {
    let usage = |problem: String| RunError::Usage(problem, USAGE);
    let (mut headless, mut sounds, mut state, mut steps, mut frames, mut reload, mut game) =
        (false, false, false, None, None, None, None);
    let (mut record, mut wav, mut input, mut shots, mut saves) = (None, None, None, Vec::new(), None);
    let (mut from, mut to, mut every) = (None, None, None);
    let (mut overlay, mut set, mut size, mut frame, mut touch) = (false, Vec::new(), None, None, false);
    let (mut beside, mut compare) = (None, None);
    let (mut safe, mut splash, mut shown) = (Vec::new(), None, PlayerId(0));
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value =
            |what: &str| rest.next().ok_or_else(|| usage(format!("`{arg}` needs {what} after it.")));
        match arg.as_str() {
            "--headless" => headless = true,
            "--sounds" => sounds = true,
            "--state" => state = true,
            "--touch" => touch = true,
            "--player" => shown = player(value("a player's number")?).map_err(usage)?,
            "--splash" => {
                let text = value("a number of seconds")?;
                let seconds =
                    text.parse::<f32>().ok().filter(|seconds| seconds.is_finite() && *seconds >= 0.0);
                splash = Some(seconds.ok_or_else(|| {
                    usage(format!(
                        "`--splash {text}` is not a number of seconds. Write how far into the splash to draw it, like `--splash 0.6`."
                    ))
                })?);
            }
            "--safe" => {
                let text = value("four insets, as L,R,T,B")?;
                // `@STEP`: a phone turned as the run reaches that step, not as it starts.
                let (insets, at) = text.split_once('@').map_or((text.as_str(), Some(0)), |(insets, at)| {
                    (insets, at.parse::<u64>().ok().filter(|step| *step > 0))
                });
                let insets: Vec<f32> =
                    insets.split(',').filter_map(|inset| inset.trim().parse().ok()).collect();
                let insets = <[f32; 4]>::try_from(insets)
                    .ok()
                    .filter(|insets| insets.iter().all(|inset| inset.is_finite() && *inset >= 0.0));
                safe.push(insets.zip(at).ok_or_else(|| {
                    usage(format!(
                        "`--safe {text}` is not four insets. Write how far in the frame's safe part begins from its left, right, top and bottom, in its units, each 0 or more, like `--safe 62,62,0,21`, and `@STEP` after them for a phone turned at that step, like `--safe 0,80,0,21@300`."
                    ))
                })?);
            }
            "--steps" => {
                let text = value("a number of steps")?;
                steps = Some(text.parse::<u64>().map_err(|_| {
                    usage(format!(
                        "`--steps {text}` is not a whole number of steps. Write it like `--steps 360`."
                    ))
                })?);
            }
            "--shot" => {
                let text = value("a PNG file name")?;
                // `STEP=FILE` is the frame after that step; a bare file the last frame.
                let at =
                    text.split_once('=').and_then(|(step, file)| Some((step.parse::<u64>().ok()?, file)));
                shots.push(match at {
                    Some((step, file)) if !file.is_empty() => (Some(step), PathBuf::from(file)),
                    _ => (None, PathBuf::from(text)),
                });
            }
            "--input" => input = Some(PathBuf::from(value("a recording file name")?)),
            "--from" | "--to" | "--every" => {
                let text = value("a number of steps")?;
                let number = text.parse::<u64>().ok().filter(|number| *number > 0).ok_or_else(|| {
                    usage(format!("`{arg} {text}` is not a whole number from 1. Write it like `{arg} 60`."))
                })?;
                *match arg.as_str() {
                    "--from" => &mut from,
                    "--to" => &mut to,
                    _ => &mut every,
                } = Some(number);
            }
            "--overlay" => match value("the name of an overlay")?.as_str() {
                "physics" => overlay = true,
                other => {
                    return Err(usage(format!(
                        "`--overlay {other}` is not an overlay. The one overlay is `physics`: the colliders, joints and contacts drawn over each picture."
                    )));
                }
            },
            "--set" | "--compare" => {
                let text = value("a tuning value, as NAME=VALUE")?;
                let named = tuning_value(text).ok_or_else(|| usage(not_tuning(arg, text)))?;
                match arg.as_str() {
                    "--set" => set.push(named),
                    _ => compare = Some(named),
                }
            }
            "--beside" => beside = Some(PathBuf::from(value("a reference picture, a PNG file")?)),
            "--size" | "--frame" => {
                let text = value("a width and a height, as WxH")?;
                let side = |side: &str| side.parse::<u32>().ok().filter(|side| (1..=4096).contains(side));
                let sides =
                    text.split_once('x').and_then(|(width, height)| Some((side(width)?, side(height)?)));
                let what = if arg == "--size" { "picture's" } else { "frame's" };
                let sides = sides.ok_or_else(|| {
                    usage(format!(
                        "`{arg} {text}` is not a {what} size. Write the width and the height, each from 1 to 4096, like `{arg} 640x360`."
                    ))
                })?;
                *(if arg == "--size" { &mut size } else { &mut frame }) = Some(sides);
            }
            "--wav" => wav = Some(PathBuf::from(value("a WAV file name")?)),
            "--record" => record = Some(PathBuf::from(value("a file name for the record")?)),
            "--frames" => frames = Some(PathBuf::from(value("a folder name")?)),
            "--saves" => saves = Some(PathBuf::from(value("a folder name")?)),
            "--reload" => {
                let text = value("a step and a script file, as STEP=FILE.luau")?;
                let parsed = text.split_once('=').and_then(|(step, file)| {
                    let step = step.parse::<u64>().ok().filter(|step| *step > 0)?;
                    (!file.is_empty()).then(|| (step, PathBuf::from(file)))
                });
                reload = Some(parsed.ok_or_else(|| {
                    usage(format!(
                        "`--reload {text}` is not a step from 1 and a script file. Write it like `--reload 150=demo.luau`."
                    ))
                })?);
            }
            flag if flag.starts_with("--") => {
                return Err(usage(format!("`{flag}` is not an option of `frost run`.")));
            }
            path if game.is_none() => game = Some(PathBuf::from(path)),
            extra => return Err(usage(format!("`{extra}` is a second game. `frost run` takes one."))),
        }
    }
    if !headless {
        return Err(usage("`frost run` cannot open a window yet. Add `--headless`.".into()));
    }
    let steps = steps.ok_or_else(|| usage("how many steps? Add `--steps N`.".into()))?;
    let game = game.ok_or_else(|| usage("which game? Add the path of a project file or a scene.".into()))?;
    if frames.is_none() && (from.is_some() || to.is_some() || every.is_some()) {
        let problem =
            "`--from`, `--to` and `--every` choose which frames `--frames DIR` writes. Add `--frames DIR`.";
        return Err(usage(problem.into()));
    }
    if let Some((step, file)) =
        shots.iter().find_map(|(step, file)| Some((step.filter(|step| *step > steps)?, file)))
    {
        return Err(usage(format!(
            "`--shot {step}={}` is after the last step, {steps}. Give a step from 0 to {steps}, or more `--steps`.",
            slashed(file)
        )));
    }
    if (beside.is_some() || compare.is_some()) && shots.is_empty() {
        let problem = "`--beside` and `--compare` say how the pictures `--shot` asks for are written. Add `--shot FILE.png`.";
        return Err(usage(problem.into()));
    }
    if compare.is_some() && (frames.is_some() || record.is_some()) {
        let problem = "`--compare` plays the run twice and writes its shots side by side: write `--frames` or `--record` with a plain run.";
        return Err(usage(problem.into()));
    }
    if overlay && frames.is_none() && shots.is_empty() {
        let problem = "`--overlay physics` draws over the pictures a run writes. Add `--shot FILE.png` or `--frames DIR`.";
        return Err(usage(problem.into()));
    }
    let span = (from.unwrap_or(1), to, every.unwrap_or(1));
    Ok(Options {
        steps,
        shots,
        frames,
        overlay,
        span,
        input,
        reload,
        set,
        beside,
        compare,
        sounds,
        wav,
        state,
        record,
        saves,
        size,
        frame,
        player: shown,
        touch,
        safe,
        splash,
        game,
    })
}

/// `--player N`: the player a game is shown to, or what to say of a number that is none.
pub(crate) fn player(text: &str) -> Result<PlayerId, String> {
    let number = text.parse().map(PlayerId);
    number.map_err(|_| {
        format!("`--player {text}` is not a player's number. They count from 0, like `--player 1`.")
    })
}

/// The file name of one frame inside the `--frames` folder. Zero-padded so the files sort
/// in step order and a video encoder can read them as `frame_%05d.png`.
pub(crate) fn frame_name(step: u64) -> String {
    format!("frame_{step:05}.png")
}

/// Prints what is probably a mistake in a game that loaded, on standard error: one line
/// per warning, each with its code.
pub(crate) fn warn(program: &str, game: &Session) {
    for warning in game.warnings() {
        eprintln!("{program}: warning: {warning}");
    }
}

/// Prints what went wrong with the game's saves since it was last asked, on standard
/// error: a save that was left unread, a write that failed.
pub(crate) fn save_problems(program: &str, game: &mut Session) {
    for problem in game.save_problems() {
        eprintln!("{program}: {problem}");
    }
}

/// W0456: a recording played in another frame than the one it was made in (`--frame`). A
/// recording holds the pointer as a share of the frame, and the frame is what the game sees:
/// interface nodes anchored to its edges, a 3D camera's sides, a 2D game's world, a script's
/// `frame.size()`. In another frame it is another game, and the run's checksums are not
/// the recording's. `None` when nothing is replayed or the frame is the same.
fn other_frame(frame: Option<(u32, u32)>, recorded_at: (u32, u32), replayed: bool) -> Option<String> {
    let (width, height) = frame.filter(|frame| *frame != recorded_at && replayed)?;
    let (made_w, made_h) = recorded_at;
    Some(format!(
        "W0456 the recording was made in a {made_w} x {made_h} frame, and `--frame {width}x{height}` plays it in another: the game sees its frame (interface anchored to its edges, the camera's sides, frame.size()), so this run's checksums are not the recording's. For bigger or other-shaped pictures of the same run, use `--size {width}x{height}` instead, which keeps the frame; leave `--frame` out to replay the run as it was made."
    ))
}

/// A tuning value as `--set` takes it: `NAME=VALUE`, a name under `[tuning]` (written
/// `tuning.NAME` too) and a number. None when it is not one.
pub(crate) fn tuning_value(text: &str) -> Option<(String, String)> {
    let (name, number) = text.split_once('=')?;
    let name = name.strip_prefix("tuning.").unwrap_or(name);
    (!name.is_empty() && number.parse::<f64>().is_ok()).then(|| (name.to_owned(), number.to_owned()))
}

/// What `flag` says of a `text` that is not a tuning value.
pub(crate) fn not_tuning(flag: &str, text: &str) -> String {
    format!(
        "`{flag} {text}` is not a tuning value and a number. Write it like `{flag} jump=280`: a name under `[tuning]` in the project file (`frost check --tuning` lists them)."
    )
}

/// Runs the game on its recorded input and prints the step count and two checksums:
/// the last world's, and the whole run's (every world from before the first step on),
/// which is the one a project's `replay` holds. With `--compare`, twice.
pub(crate) fn run(options: &Options) -> Result<(), RunError> {
    match &options.compare {
        Some(flip) => compare(options, flip),
        None => run_once(options).map(drop),
    }
}

/// `--compare NAME=VALUE`: the run played twice on the same input, as it is set and with
/// that one tuning value set too, and each `--shot` written as the two frames and where
/// they differ (`frost_remote::difference`), side by side; and whether the run checksum
/// moved. Tuning is in no checksum: what moves it is a value of the world the switch
/// changed, which every component's field is, a light's colour as much as a speed.
fn compare(options: &Options, flip: &(String, String)) -> Result<(), RunError> {
    let folder = std::env::temp_dir().join(format!("frost-compare-{}", std::process::id()));
    let failed = |path: &Path, error: std::io::Error| RunError::Write {
        path: path.to_owned(),
        reason: error.to_string(),
    };
    fs::create_dir_all(&folder).map_err(|error| failed(&folder, error))?;
    let taken = |side: usize, at: usize| folder.join(format!("{side}-{at}.png"));
    let mut sums = Vec::new();
    for side in 0..2 {
        let mut once = Options { compare: None, ..options.clone() };
        if side == 1 {
            once.set.retain(|(name, _)| *name != flip.0);
            once.set.push(flip.clone());
        }
        once.shots.iter_mut().enumerate().for_each(|(at, (_, file))| *file = taken(side, at));
        println!("{}", if side == 0 { "as set:".to_owned() } else { format!("with {}={}:", flip.0, flip.1) });
        sums.push(run_once(&once)?);
    }
    for (at, (_, file)) in options.shots.iter().enumerate() {
        let read = |side| fs::read(taken(side, at)).map_err(|error| failed(&taken(side, at), error));
        let (was, is) = (read(0)?, read(1)?);
        let compared = frost_remote::compare(file, &was, &is)?;
        let apart =
            frost_remote::side_by_side(file, &[&was, &is, &frost_remote::difference(file, &was, &is)?])?;
        let said = |png: &[u8]| frost_remote::text_of(png, frost_remote::SET).unwrap_or_default();
        let png =
            frost_remote::with_text(apart, frost_remote::SET, &format!("{} | {}", said(&was), said(&is)));
        fs::write(file, png).map_err(|error| failed(file, error))?;
        let share = 100.0 * compared.differing as f64 / compared.pixels().max(1) as f64;
        println!("compare: {}: {share:.2}% of the frame differs", slashed(file));
    }
    let _ = fs::remove_dir_all(&folder);
    let flipped = format!("{}={}", flip.0, flip.1);
    match sums[0] == sums[1] {
        true => println!(
            "compare: {flipped} leaves the run checksum as it was ({:016x}): the world is the same, step for step",
            sums[0]
        ),
        false => println!(
            "compare: {flipped} moves the run checksum ({:016x}, then {:016x}): it changes a value of the world, and a recording of the run says so in its `tuning`",
            sums[0], sums[1]
        ),
    }
    Ok(())
}

/// One run of the game, as `run` says; its run checksum.
fn run_once(options: &Options) -> Result<u64, RunError> {
    let place = |_: Option<&str>, _| options.saves.clone().map(SavePlace::folder);
    // Loaded with the values in place: a script that reads one as it loads reads the one
    // set, and the top of each script runs once.
    let tuned: Vec<(String, f64)> =
        options.set.iter().map(|(name, value)| (name.clone(), value.parse().unwrap_or(f64::NAN))).collect();
    let mut game = Session::load_keeping_tuned(&options.game, place, &tuned)?;
    game.show_player(options.player)?;
    let recorded_at = game.frame_size();
    if let Some((width, height)) = options.frame {
        game.resize(width, height)?;
    }
    // The insets are input, as the frame is: the game sees them (`frame.safe()`, the
    // interface's anchors), and the run writes them at the head of its recording.
    for (safe, _) in options.safe.iter().filter(|(_, step)| *step == 0) {
        game.set_safe(*safe)?;
    }
    // Pictures of another size draw the same game: its frame fills them.
    game.draw_at(options.size);
    warn("frost run", &game);
    if let Some(told) =
        other_frame(options.frame, recorded_at, options.input.is_some() || game.has_recording())
    {
        eprintln!("frost run: warning: {told}");
    }
    let told = game.warnings();
    if let Some(file) = &options.input {
        let text = fs::read_to_string(file)
            .map_err(|error| RemoteError::Read { path: file.clone(), reason: error.to_string() })?;
        game.play_recording(file, &text)?;
    }
    // The new code is read before the first step, so a wrong path costs no time.
    let reload = match &options.reload {
        Some((step, file)) => {
            let script = game.script_named_like(file).map(str::to_owned).ok_or_else(|| {
                RunError::Usage(
                    format!(
                        "`--reload` names {}, but the game has no script with that file name. Its scripts: {}.",
                        slashed(file),
                        match game.scripts() {
                            [] => "none".to_owned(),
                            scripts => scripts.join(", "),
                        }
                    ),
                    USAGE,
                )
            })?;
            let source = fs::read_to_string(file)
                .map_err(|error| RemoteError::Read { path: file.clone(), reason: error.to_string() })?;
            Some((*step, script, source))
        }
        None => None,
    };
    if let Some(folder) = &options.frames {
        fs::create_dir_all(folder)
            .map_err(|error| RunError::Write { path: folder.clone(), reason: error.to_string() })?;
    }

    if options.sounds {
        print_sounds(&game);
    }
    if options.wav.is_some() {
        game.tape_sound();
    }
    // The record is written line by line, so a run that fails leaves all it got to.
    let mut record = match &options.record {
        Some(file) => {
            let failed =
                |error: std::io::Error| RunError::Write { path: file.clone(), reason: error.to_string() };
            let mut out = fs::File::create(file).map_err(failed)?;
            let (record, lines) = Record::begin(&game, RECORD_EVERY);
            out.write_all(lines.as_bytes()).map_err(failed)?;
            Some((record, out, file))
        }
        None => None,
    };
    // A picture is drawn only when one is asked for, so a run that just needs the
    // checksum works on a machine with no graphics adapter.
    let (from, to, every) = options.span;
    // With no graphics adapter (E0201) the run goes on with no pictures, and says why after
    // its numbers: they need none, and are what was asked for beside the pictures.
    let mut blind: Option<RunError> = None;
    let shots_at = |game: &mut Session, last: bool| {
        let now = game.steps();
        let due = options.shots.iter().filter(|(step, _)| step.map_or(last, |step| step == now));
        due.map(|(_, file)| file).try_for_each(|file| {
            write_frame(game, file, options.overlay, options.touch, options.size)?;
            options.beside.as_deref().map_or(Ok(()), |reference| beside(game, file, reference))
        })
    };
    // After its length the splash is gone: nothing of it is drawn.
    if let Some(seconds) = options.splash {
        game.show_splash(frost_remote::SplashClock::new().now(seconds, false));
    }
    pictured(shots_at(&mut game, false), &mut blind)?;
    let mut sum = RunSum::new();
    sum.add(game.checksum());
    while game.steps() < options.steps {
        let next = game.steps() + 1;
        for (safe, _) in options.safe.iter().filter(|(_, step)| *step == next) {
            game.turn_safe_at(next, *safe)?;
        }
        if let Some((step, script, source)) = &reload {
            if game.steps() + 1 == *step {
                game.reload(script, source)?;
                println!("reloaded: {script} before step {step}");
            }
        }
        let stepped = game.step_recorded();
        if let Some((record, out, file)) = &mut record {
            let mut lines = record.step(&game);
            if let Err(error) = &stepped {
                lines += &record.end(&game, Some(&error.to_string()));
            }
            out.write_all(lines.as_bytes())
                .map_err(|error| RunError::Write { path: file.to_path_buf(), reason: error.to_string() })?;
        }
        if let Err(error) = stepped {
            let (step, game_file) = (game.steps(), slashed(&options.game));
            let place =
                failed_at(&options.game, &error).map_or_else(String::new, |place| format!("{place}: "));
            let said = format!(
                "{place}step {step} failed here. `frost run --headless --steps {} --state {game_file}` shows the game just before it.",
                step.saturating_sub(1)
            );
            return Err(RunError::Stepped { error: Box::new(error), said });
        }
        sum.add(game.checksum());
        if options.sounds {
            print_sounds(&game);
        }
        let now = game.steps();
        if let Some(folder) = options.frames.as_ref().filter(|_| blind.is_none()) {
            if now >= from && to.is_none_or(|to| now <= to) && (now - from).is_multiple_of(every) {
                let path = folder.join(frame_name(now));
                // Every step's frame is drawn after the last one's, as a window draws them.
                game.frames_follow(every == 1 && now > from);
                pictured(
                    write_frame(&mut game, &path, options.overlay, options.touch, options.size),
                    &mut blind,
                )?;
                game.frames_follow(false);
            }
        }
        if blind.is_none() {
            pictured(shots_at(&mut game, false), &mut blind)?;
        }
    }
    if blind.is_none() {
        pictured(shots_at(&mut game, true), &mut blind)?;
    }
    if let Some((record, mut out, file)) = record {
        out.write_all(record.end(&game, None).as_bytes())
            .map_err(|error| RunError::Write { path: file.clone(), reason: error.to_string() })?;
    }

    if let (Some(file), Some(sound)) = (&options.wav, game.taped_sound()) {
        fs::write(file, sound)
            .map_err(|error| RunError::Write { path: file.clone(), reason: error.to_string() })?;
    }

    if let Some(peak) = game.taped_peak() {
        println!("peak: {peak:.3}");
    }
    if let Some(warning) = game.taped_too_loud() {
        eprintln!("frost run: warning: {warning}");
    }
    for script in game.ahead() {
        eprintln!("frost run: {script} ran compiled ahead of time, from the game's csharp/ folder");
    }
    for script in game.fused() {
        eprintln!("frost run: {script} ran as Fusion's machine code, from the game's csharp/ folder");
    }
    println!("steps: {}", game.steps());
    println!("world checksum: {:016x}", game.checksum());
    println!("run checksum: {:016x}", sum.get());
    // In 3D, the matrix the last picture drew its meshes with: what a page held at this
    // step prints too, so the two can be held equal. Only a test that compares them asks
    // for it (`FROST_VIEW_PROJECTION=1`): sixteen numbers are no use to a person.
    if let Some(line) =
        game.view_projection_line().filter(|_| std::env::var_os("FROST_VIEW_PROJECTION").is_some())
    {
        println!("{line}");
    }
    if let Some(haptics) = haptics(&game) {
        println!("haptics: {haptics}");
    }
    if let Some(place) = game.saves_place() {
        game.settle_saves();
        println!("saves: {place}");
    }
    save_problems("frost run", &mut game);
    // What only running the game could find: a joint that lost an end, say.
    for warning in game.warnings().iter().filter(|warning| !told.contains(warning)) {
        eprintln!("frost run: warning: {warning}");
    }
    if options.state {
        // The protocol's own `script.state`, so the two cannot differ.
        let mut server = Server::new(game, Dialect::Protocol, Trust::Read);
        let reply = server.handle(r#"{"jsonrpc":"2.0","id":1,"method":"script.state"}"#).unwrap_or_default();
        let reply: serde_json::Value = serde_json::from_str(&reply).unwrap_or_default();
        println!("state: {}", reply["result"]["states"]);
    }
    match blind {
        Some(error) => Err(error),
        None => Ok(sum.get()),
    }
}

/// How many haptics the game asked for, all and of each kind it used, `14 (light 9, medium
/// 4, success 1)`; None for a game that asked for none.
fn haptics(game: &Session) -> Option<String> {
    let made = game.haptics_made();
    let kinds: Vec<String> = Haptic::ALL
        .iter()
        .zip(made)
        .filter(|(_, times)| *times > 0)
        .map(|(kind, times)| format!("{} {times}", kind.name()))
        .collect();
    (!kinds.is_empty()).then(|| format!("{} ({})", made.iter().sum::<u64>(), kinds.join(", ")))
}

/// Prints what the game asked to be heard in the step it has just run (or while it
/// loaded, before the first), a line each: the step, then the request as the web page
/// lists the sounds it started, so the two can be compared.
fn print_sounds(game: &Session) {
    let now = game.steps();
    for (step, request) in game.sound_requests().iter().filter(|(step, _)| *step == now) {
        let whose = request.player().map(|player| format!(" for player {}", player.0)).unwrap_or_default();
        let request = match request {
            // Where it is heard from is said only for a sound that is not in the middle.
            SoundRequest::Play { name, volume, pitch, pan, .. } if *pan != 0.0 => {
                format!("play {name} {volume} {pitch} {pan}")
            }
            SoundRequest::Play { name, volume, pitch, .. } => format!("play {name} {volume} {pitch}"),
            SoundRequest::Loop { id, name, state } if state.times > 0 => {
                format!(
                    "loop {id} {name} {} {} {} times {}",
                    state.volume, state.pitch, state.pan, state.times
                )
            }
            SoundRequest::Loop { id, name, state } => {
                format!("loop {id} {name} {} {} {}", state.volume, state.pitch, state.pan)
            }
            SoundRequest::SetLoop { id, volume, pitch, pan, cutoff } => {
                let cutoff = cutoff.map(|hz| format!(" cutoff {hz}")).unwrap_or_default();
                format!("setloop {id} {volume:?} {pitch:?} {pan:?}{cutoff}")
            }
            SoundRequest::StopLoop(id) => format!("stoploop {id}"),
            SoundRequest::StopLoops => "stoploops".to_owned(),
            SoundRequest::Crossfade { name, volume, seconds } => {
                format!("crossfade {name} {volume} {seconds}")
            }
            SoundRequest::Music { name, volume } => format!("music {name} {volume} 1"),
            SoundRequest::StopMusic { seconds } => format!("stop {seconds}"),
            SoundRequest::Volume(volume) => format!("volume {volume}"),
            SoundRequest::EffectsVolume(volume) => format!("effects {volume}"),
            SoundRequest::Mono(on) => format!("mono {on}"),
            SoundRequest::Haptic(kind, _) => format!("haptic {}", kind.name()),
            SoundRequest::PauseMusic => "pause".to_owned(),
            SoundRequest::ResumeMusic => "resume".to_owned(),
            SoundRequest::MusicVolume { volume, seconds } => format!("fade {volume} {seconds}"),
        };
        println!("sound: step {step} {request}{whose}");
    }
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
