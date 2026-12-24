//! `frost export`: a game as the files that are handed to players.
//!
//! `frost export desktop` writes a folder for the system this command runs on:
//!
//! ```text
//! DIR/NAME                  the player, named after the game: the project's `title`,
//!                           or its folder (`NAME.exe` on Windows; `game-player` for a
//!                           game called `game`, which is the folder below)
//! DIR/game/game.toml        the project file, under this one name
//! DIR/game/...              the scene, the scripts and the pictures, as written
//! DIR/licences.txt          the licences of the libraries in the player (`licences.rs`)
//! ```
//!
//! Started with no arguments, by a double click or from a shell, the player plays the
//! `game/game.toml` beside itself. There is no installer and nothing is signed.
//!
//! `frost export web` writes the folder a static web host serves:
//!
//! ```text
//! DIR/index.html            the page: sizes the canvas, fetches the game, picks a build,
//!                           and shows the loader the project's `[web]` table asks for
//! DIR/gpu/frost_player.{js,wasm}  the player for browsers with WebGPU
//! DIR/gl/frost_player.{js,wasm}  the player for the rest: WebGL2
//! DIR/game/...              the project file, the scene, the scripts and the pictures,
//!                           as written; each model as the model cooked from it, NAME.vmsh
//! DIR/licences.txt          the licences of the libraries in the two players; the page
//!                           does not fetch it
//! ```
//!
//! A recording that the project keeps in a file of its own (`recording = "run.toml"`) is
//! not exported: a player plays live input and never reads it. `--recording` exports it
//! too, for a player that is started with `--hold N` (a page opened with `?hold=N`) to
//! replay the recorded game, as the parity tests do.
//!
//! A browser downloads the page, the game's files and one of the two builds. The
//! players are built here, by `cargo` (and the Emscripten SDK for the web), from the
//! engine's source: with the script host only when the game has scripts, and always with
//! the `ship` profile, which is what keeps a shipped game inside the size budgets. Each
//! kind of player is built in folders of its own under `target/players/`, the two of a
//! web export at the same time, and a built player is kept under a key of everything it
//! was built from (`key.rs`), so an export whose player has the same inputs builds and
//! links nothing, whatever was exported between. Exports at once take turns at building
//! each kind (`target/players/KIND.lock`), and do the rest side by side.
//!
//! A `frost` that was downloaded has players beside it (`players.rs`), with every part in
//! them (each kind twice: with 2D physics, and with 3D physics for a 3D game that has
//! it; and each of those again with the reader of KTX2 pictures, for a game that shows
//! one): those are copied and nothing is built, unless `--slim` asks for a player with
//! only what the game uses. A `frost` built by `cargo` has none and works from a checkout
//! of the engine: the one it was built in. Either way the player must be of the source
//! `frost` was built from, or it would be another engine than the one `frost run` and `frost
//! test` are, and the same input could come to another checksum with nothing to say why.
//! `frost` knows its own source by one number (`engine_source.rs`), reads the players' own
//! or takes the checkout's again before it builds, and refuses when they differ
//! (`E0517`); `--any-engine` exports all the same and warns.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use frost_platform::{slashed, Around, Loader, WebPage};
use frost_remote::Session;

use crate::players::Shipped;
use crate::run::RunError;

mod appstore;
mod backup;
mod build;
mod bundle;
mod csharp;
mod features;
mod files;
mod game_activity;
mod icon;
mod iphone;
mod jpeg;
mod key;
mod licences;
pub(crate) mod mobile;
mod packed;
mod pages;
mod play;
mod sizes;
mod still;
mod store;
mod symbols;
mod unused;

use build::build_player;
#[cfg(test)]
use build::why_built;
pub(crate) use csharp::declined;
#[cfg(feature = "dotnet")]
pub(crate) use csharp::Routes;
use csharp::{ship, shippable};
use features::features;
pub(crate) use files::game_files;
pub(crate) use files::Packing;
use files::{copy_game, copy_web, first_lines, Fetched};
pub(crate) use files::{project_named, shipped_files};
pub(crate) use iphone::{
    app as play_app, iphones, report as iphones_report, rows as iphone_rows, Tools as IphoneTools,
};
pub(crate) use mobile::{java_in, java_version, newest, on_path as program_on_path, scenes_adopted};
pub(crate) use mobile::{sdk_folder, sdk_folder_in, ANDROID_API, ANDROID_TARGET_API};
pub(crate) use play::apk as play_apk;
use sizes::gzipped;
pub(crate) use sizes::{grouped, gzip, measure, report};
pub(crate) use store::store;

const USAGE: &str =
    "Usage: frost export web|desktop|ios|android GAME.toml --out DIR [--recording] [--slim] [--any-engine] [--fetch] [--device] [--play] [--player-name NAME] [--compressed] [--files pack|loose] [--verbose]\n       frost export android GAME.toml --out DIR --play [--device NAME|SERIAL] [--reinstall]";
const TARGET: &str = "wasm32-unknown-emscripten";
/// The name a desktop player looks for its project file under, in `game/` beside it.
const PROJECT: &str = "game.toml";
/// The Cargo profile a shipped player of `features` is built with: `ship`, or for one with
/// no Luau (no `script`) `ship-abort`, the same with panics aborting (`Cargo.toml`).
fn profile(features: &str) -> &'static str {
    match features.split(',').any(|feature| feature == "script") {
        true => "ship",
        false => "ship-abort",
    }
}
/// One of the two player builds.
struct Build {
    /// The folder it is exported to.
    folder: &'static str,
    /// The `frost_player` feature that picks its graphics backend.
    feature: &'static str,
    /// What kind of browser loads it.
    browser: &'static str,
    /// The same build with none of the engine's names in it (`--player-name`): the
    /// folder it is built in, and its features.
    neutral: (&'static str, &'static str),
}

const BUILDS: [Build; 2] = [
    Build {
        folder: "gpu",
        feature: "webgpu",
        browser: "a browser with WebGPU",
        neutral: ("gpu-neutral", "webgpu,neutral"),
    },
    Build {
        folder: "gl",
        feature: "wgpu",
        browser: "a browser without it (WebGL2)",
        neutral: ("gl-neutral", "wgpu,neutral"),
    },
];

/// The threaded twins of [`BUILDS`], for a game with 3D physics on threads (`[physics]
/// threads`): built with WebAssembly's atomics (the `threads` feature; `build.rs`), so
/// its physics runs on the page's worker threads. A cross-origin isolated page loads one,
/// any other page the plain build, to the same checksums (`docs/web-page.md`, "Threads").
const THREADED: [Build; 2] = [
    Build {
        folder: "gpu-threads",
        feature: "webgpu,threads",
        browser: "a cross-origin isolated browser with WebGPU",
        neutral: ("gpu-threads-neutral", "webgpu,threads,neutral"),
    },
    Build {
        folder: "gl-threads",
        feature: "wgpu,threads",
        browser: "a cross-origin isolated browser without it (WebGL2)",
        neutral: ("gl-threads-neutral", "wgpu,threads,neutral"),
    },
];

/// The build exported to `folder`: one of [`BUILDS`] or [`THREADED`].
fn build_of(folder: &str) -> &'static Build {
    BUILDS.iter().chain(&THREADED).find(|build| build.folder == folder).expect("a folder of a build")
}

/// What one kind of browser downloads to play the exported game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Download {
    /// `gpu` or `gl`.
    pub(crate) build: &'static str,
    /// The files, as paths inside the exported folder, with their size and their size
    /// compressed with gzip at its best level.
    pub(crate) files: Vec<(String, u64, u64)>,
    /// The files the page fetches while the game plays (docs/design/web-loading.md), the
    /// same way: no part of what it waits for, all of what it sends.
    pub(crate) later: Vec<(String, u64, u64)>,
}

impl Download {
    /// Total bytes, uncompressed and compressed.
    pub(crate) fn total(&self) -> (u64, u64) {
        self.files.iter().fold((0, 0), |(raw, gzip), (_, a, b)| (raw + a, gzip + b))
    }
}

/// `frost export`: reads the arguments and exports.
pub(crate) fn export(args: &[String]) -> Result<(), RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let (mut game, mut out, mut recorded, mut engine) = (None, None, false, Engine::default());
    let (mut device, mut play) = (false, false);
    let mut playing = play::Playing::default();
    let mut rest = args.iter();
    let target = match rest.next().map(String::as_str) {
        Some(target @ ("web" | "desktop" | "ios" | "android")) => target,
        Some(other) => {
            return Err(wrong(format!(
            "`{other}` is not something to export to. The targets are `web`, `desktop`, `ios` and `android`."
        )))
        }
        None => {
            return Err(wrong(
                "export to what? The targets are `web`, `desktop`, `ios` and `android`.".into(),
            ))
        }
    };
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--out" => {
                let folder = rest.next().ok_or_else(|| wrong("`--out` needs a folder after it.".into()))?;
                out = Some(PathBuf::from(folder));
            }
            "--recording" => recorded = true,
            "--verbose" => sizes::VERBOSE.store(true, std::sync::atomic::Ordering::Relaxed),
            "--any-engine" => engine.any = true,
            "--slim" => engine.slim = true,
            "--fetch" => engine.fetch = true,
            "--device" if target == "ios" => device = true,
            "--device" if target == "android" => {
                let named = rest.next().ok_or_else(|| {
                    wrong(
                        "`--device` needs a device's name or serial after it (`frost devices` lists them)."
                            .into(),
                    )
                })?;
                playing.device = Some(named.clone());
            }
            "--reinstall" if target == "android" => playing.reinstall = true,
            "--sign" | "--profile" if target == "ios" => {
                let named = rest.next().ok_or_else(|| wrong(format!("`{arg}` needs a name after it.")))?;
                match arg.as_str() {
                    "--sign" => playing.sign = Some(named.clone()),
                    _ => playing.profile = Some(PathBuf::from(named)),
                }
            }
            "--play" if target == "ios" || target == "android" => play = true,
            "--" if target == "ios" => {
                playing.args = rest.by_ref().cloned().collect();
            }
            "--compressed" if target == "web" => engine.compressed = true,
            "--timings" => engine.timings = true,
            "--files" => {
                let said = rest.next().map(String::as_str).unwrap_or_default();
                engine.files = Some(Packing::said(said).ok_or_else(|| {
                    wrong(format!("`--files {said}` is not a way to write the game's files: write `--files pack` (one sealed file, game.pack, the default) or `--files loose` (each file as it is)."))
                })?);
            }
            "--player-name" if target == "web" => {
                let name =
                    rest.next().ok_or_else(|| wrong("`--player-name` needs a name after it.".into()))?;
                engine.named = Some(player_name(name).map_err(wrong)?);
            }
            flag if flag.starts_with("--") => {
                return Err(wrong(format!("`{flag}` is not an option of `frost export`.")))
            }
            path if game.is_none() => game = Some(PathBuf::from(path)),
            extra => return Err(wrong(format!("`{extra}` is a second game. `frost export` takes one."))),
        }
    }
    let game = game.ok_or_else(|| wrong("which game? Add the path of a project file or a scene.".into()))?;
    let out = out.ok_or_else(|| wrong("where to? Add `--out DIR`.".into()))?;
    if !play && (playing.device.is_some() || playing.reinstall) {
        return Err(wrong("`--device NAME` and `--reinstall` say how to play: add `--play`.".into()));
    }
    if !(play && device) && (playing.sign.is_some() || playing.profile.is_some() || !playing.args.is_empty())
    {
        return Err(wrong(
            "`--sign`, `--profile` and `-- ARGS` are for playing on an iPhone: add `--device --play`.".into(),
        ));
    }

    // Loaded once: the export, and after it what the game costs (its OnScene run once);
    // with C#, from the record of its last export's load when nothing changed.
    let said: Vec<String> = args.iter().filter(|arg| Some(arg.as_str()) != out.to_str()).cloned().collect();
    let (mut session, kept) = loaded(&game, &said)?;
    timed(&mut session, engine.timings);
    if target == "desktop" || target == "ios" || target == "android" {
        let mut apk = None;
        let files = match target {
            "ios" => mobile::ios(&session, &game, &out, recorded, engine, device, play.then_some(&playing))?,
            "android" => {
                let (files, written, package) =
                    mobile::android(&session, &game, &out, recorded, engine, false)?;
                apk = Some((written, package));
                files
            }
            _ => desktop(&session, &game, &out, recorded, engine)?,
        };
        kept.keep(&mut session);
        let ((size, listed), (named, to)) = (sizes::folder(&files), (slashed(&game), slashed(&out)));
        match sizes::verbose() {
            false => println!("exported {named} to {to}: a folder of {size}"),
            true => print!(
                "exported {named} to {to}\n{listed}\n{}",
                crate::costs::exported(&session, &game, target)?
            ),
        }
        // Played after what was written is said: a game's lines may follow until Ctrl-C.
        if let (true, Some((apk, package))) = (play, apk) {
            play::android(&apk, &package, &playing)?;
        }
        return Ok(());
    }
    let downloads = web(&session, &game, &out, false, recorded, engine)?;
    kept.keep(&mut session);
    let said = match sizes::verbose() {
        false => sizes::briefly(&downloads),
        true => format!("\n{}", report(&downloads).trim_end()),
    };
    println!("exported {} to {}{said}", slashed(&game), slashed(&out));
    let packed = if engine.compressed { packed::write(&out, &downloads)? } else { String::new() };
    if sizes::verbose() {
        print!("{packed}{}", crate::costs::exported(&session, &game, target)?);
    }
    Ok(())
}

/// Why a file could not be written.
fn written(path: &Path) -> impl FnOnce(std::io::Error) -> RunError {
    let path = path.to_owned();
    move |error| RunError::Write { path, reason: error.to_string() }
}

/// The id a shipped game's saves are kept under, for a game whose scripts save: the
/// project's `id`, or one made from the game's name. The second is `true` when the
/// project file does not say it and the exported one has to.
fn save_id(session: &Session, game: &Path) -> Option<(String, bool)> {
    let made = || (frost_remote::id_from(&folder_name(game)), true);
    session.uses_saves().then(|| session.id().map_or_else(made, |id| (id.to_owned(), false)))
}

/// Whether `frost dev --web`'s page runs the game's C# in .NET's runtime, published beside
/// the player: any game in C# under a `frost` that compiles it, whatever the export would
/// take it to, so that a saved script reaches the tab as .NET's (`web`'s `dev`).
pub(crate) fn csharp_beside(session: &Session) -> bool {
    cfg!(feature = "dotnet") && session.scripts().iter().any(|script| script.ends_with(".cs"))
}

/// A build that shows its frame times (`--timings`, or the project's `[export] timings`):
/// its project is shipped naming this engine there (`files::TIMED`), and the export says so
/// in one line, so that such a build is not sent to a store unawares.
fn timed(session: &mut Session, asked: bool) {
    if asked {
        session.show_timings();
    }
    if session.timings() {
        let commit = crate::COMMIT.get(..8).unwrap_or(crate::COMMIT);
        let dirty = if crate::COMMIT.ends_with('+') { "+" } else { "" };
        let _ = files::TIMED.set(format!("{} {commit}{dirty}", crate::changes::engine()));
        eprintln!("frost export: this build shows its frame times over the game (`--timings` or `[export] timings`): a build to measure with, not one to ship.");
    }
}

/// Which engine an export may be made with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Engine {
    /// Export even with players, or a checkout, of another source than this `frost`.
    pub(crate) any: bool,
    /// Build a player with only what the game uses, though players came with `frost`.
    pub(crate) slim: bool,
    /// Let the packages a game in C# needs to be compiled for where it goes (Native AOT's
    /// for a desktop, .NET's runtime for a browser) be fetched from nuget.org, and the
    /// players that read KTX2 pictures from where a download says they are.
    pub(crate) fetch: bool,
    /// For the web: the name the player's files and the page's object have in place of
    /// the engine's own (`--player-name`), in a player built with none of its names.
    pub(crate) named: Option<&'static str>,
    /// How the game's files are written (`--files`), over what the project's `[export]
    /// files` says.
    pub(crate) files: Option<Packing>,
    /// `--timings`: the build shows its frame times over the game, as `[export] timings` says.
    pub(crate) timings: bool,
    /// `--compressed`: each file is packed beside itself, so no pack is gzipped inside.
    pub(crate) compressed: bool,
}

/// The engine's own name for a web player's files.
const PLAYER: &str = "frost_player";

/// A name given with `--player-name`, when it can name a file and a page's object: a
/// small letter, then small letters, digits and `_`, at most 32 in all.
fn player_name(said: &str) -> Result<&'static str, String> {
    let fits = |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '_';
    let named = said.starts_with(|first: char| first.is_ascii_lowercase()) && said.chars().all(fits);
    if !named || said.len() > 32 {
        return Err(format!(
            "`--player-name {said}` cannot name the player: write a small letter, then small letters, digits or `_`, at most 32, like `--player-name player`."
        ));
    }
    // One name for the life of the command.
    Ok(Box::leak(said.to_owned().into_boxed_str()))
}

/// The players that came with this `frost`, when an export is to copy them: there are
/// some (`beside`), `--slim` did not ask for a build, and they are of the source `ours`
/// that `frost` is, or `--any-engine` takes them all the same.
fn shipped(beside: Option<Shipped>, ours: &'static str, engine: Engine) -> Result<Option<Shipped>, RunError> {
    let Some(shipped) = beside.filter(|_| !engine.slim) else { return Ok(None) };
    if !shipped.of(ours) {
        let skew = shipped.skew(ours);
        if !engine.any {
            return Err(skew);
        }
        eprintln!("frost export: warning: {skew}");
    }
    Ok(Some(shipped.fetching(engine.fetch)))
}

/// Where an export's players come from.
enum Players {
    /// The folder that came with this `frost`: copied, nothing is built.
    Shipped(Shipped),
    /// The checkout this `frost` was built in: built with what the game uses.
    /// With whether it is the source this `frost` was built from (`--any-engine` takes
    /// one that is not).
    Checkout(PathBuf, bool),
}

impl Players {
    /// Decides it. `web` is whether the players are for browsers, which a build needs
    /// the Emscripten SDK for.
    fn find(engine: Engine, web: bool) -> Result<Self, RunError> {
        if let Some(shipped) = shipped(Shipped::beside(), env!("FROST_SOURCE"), engine)? {
            return Ok(Self::Shipped(shipped));
        }
        let (root, same) = checkout(engine.any)?;
        if web && !on_path("emcc") {
            return Err(RunError::NoEmscripten);
        }
        Ok(Self::Checkout(root, same))
    }

    /// Where a phone's player comes from: the players that came with this `frost` when
    /// they hold one for `kind` (`ios-sim`, `ios`, `android`; a download made with phone
    /// players), else the checkout this `frost` was built in.
    fn phone(engine: Engine, target: &'static str, kind: &str) -> Result<Self, RunError> {
        let came = shipped(Shipped::beside(), env!("FROST_SOURCE"), engine)?;
        if let Some(shipped) = came.filter(|shipped| {
            shipped
                .kinds()
                .any(|(name, _)| name.strip_prefix(kind).is_some_and(|rest| rest.is_empty() || rest == "3d"))
        }) {
            return Ok(Self::Shipped(shipped));
        }
        let (root, same) = checkout(engine.any).map_err(|error| match error {
            RunError::NoSource { .. } => RunError::NoPhonePlayer { target },
            other => other,
        })?;
        Ok(Self::Checkout(root, same))
    }

    /// Where an export for a phone puts what it makes on the way: the build folder's
    /// `players`, where a checkout builds every kind of player.
    fn workspace(&self) -> PathBuf {
        match self {
            Self::Checkout(root, _) => std::env::var_os("CARGO_TARGET_DIR")
                .map_or_else(|| root.join("target"), PathBuf::from)
                .join("players"),
            // A download keeps what an export makes for a phone (the apk's parts, the debug
            // key, which must stay the same for an installed copy to be replaced) in frost's cache.
            Self::Shipped(_) => {
                let env = |name: &str| {
                    std::env::var_os(name).map(PathBuf::from).filter(|folder| folder.as_os_str() != "off")
                };
                frost_assets::Cache::folder_for(std::env::consts::OS, env)
                    .unwrap_or_else(std::env::temp_dir)
                    .join("phone")
            }
        }
    }

    /// The folder the files of one kind of player are in, built first when they are
    /// built here. The arguments are [`build_player`]'s.
    fn player(
        &self,
        session: &Session,
        kind: &'static str,
        backend: &str,
        target: Option<&str>,
    ) -> Result<PathBuf, RunError> {
        match self {
            Self::Shipped(shipped) => {
                let wanted = features(session, backend, target == Some(TARGET));
                let folder = shipped.kind(kind, &wanted)?;
                // The kind's players for 3D physics, for a game in C# with .NET's runtime
                // beside it, for KTX2 pictures and with fewer parts are in folders of other
                // names; which one was taken, and why, is said.
                let made_for = Shipped::made_for(&folder);
                let place = folder.parent().map_or_else(|| shipped.place(), frost_platform::slashed);
                let name = folder.file_name().unwrap_or_default().to_string_lossy();
                let parts = Shipped::parts(&folder).unwrap_or_default();
                sizes::tell(format!(
                    "using the {kind} player{made_for} that came with frost, in {place}: nothing is built ({name}, with {parts}: the fewest parts of those that have what the game uses, {wanted})"
                ));
                Ok(folder)
            }
            Self::Checkout(root, same) => {
                let features = features(session, backend, target == Some(TARGET));
                build_player(&features, (root, *same), kind, target)
            }
        }
    }

    /// [`Self::player`] for each `(kind, backend)` of `wanted`, in that order: the two
    /// players of a web export. Built here, they are built at the same time, each kind in
    /// its own build folder (`build.rs`): the second no longer waits for the first.
    fn players(
        &self,
        session: &Session,
        wanted: &[(&'static str, &str)],
        target: Option<&str>,
    ) -> Result<Vec<PathBuf>, RunError> {
        let Self::Checkout(root, same) = self else {
            return wanted
                .iter()
                .map(|(kind, backend)| self.player(session, kind, backend, target))
                .collect();
        };
        let features: Vec<String> =
            wanted.iter().map(|(_, backend)| features(session, backend, target == Some(TARGET))).collect();
        std::thread::scope(|scope| {
            let builds: Vec<_> = wanted
                .iter()
                .zip(&features)
                .map(|((kind, _), features)| {
                    scope.spawn(move || build_player(features, (root, *same), kind, target))
                })
                .collect();
            let built = builds.into_iter().zip(wanted).map(|(build, (kind, _))| {
                let stopped =
                    |_| RunError::Build { build: kind, output: "the build stopped with a panic".into() };
                build.join().map_err(stopped)?
            });
            built.collect()
        })
    }

    /// The libraries in the player [`Self::player`] gives for the same arguments, for the
    /// game's `licences.txt`: named by `cargo` for a player built here, read from the
    /// list beside a player that came with `frost`, and what the toolchain compiled in
    /// for its target (`licences::runtimes`). `None`, after saying so, for players that
    /// came with no list.
    fn libraries(
        &self,
        session: &Session,
        kind: &'static str,
        backend: &str,
        target: Option<&str>,
    ) -> Result<Option<Vec<licences::Library>>, RunError> {
        let features = features(session, backend, target == Some(TARGET));
        let found = match self {
            Self::Shipped(shipped) => {
                let found = licences::shipped(&shipped.kind(kind, &features)?);
                if found.is_none() {
                    eprintln!(
                        "frost export: warning: the {kind} player in {} came with no list of its libraries, so no {} is written with this game",
                        shipped.place(),
                        licences::FILE
                    );
                }
                Ok(found)
            }
            Self::Checkout(root, _) => licences::built(root, &features, target)
                .map(Some)
                .map_err(|output| RunError::Build { build: kind, output }),
        }?;
        Ok(found.map(|mut libraries| {
            libraries.extend(licences::runtimes(target));
            libraries
        }))
    }
}

/// Whether the game's C# is compiled ahead of time beside a player for a desktop or a phone.
fn sharp(session: &Session) -> bool {
    session.scripts().iter().any(|script| script.ends_with(".cs"))
}

/// The checkout players are built from: where this `frost` was built. It must hold the
/// source this `frost` was built from, or the player is another engine than the one that
/// ran and tested the game here; with `any` that is said and not refused.
fn checkout(any: bool) -> Result<(PathBuf, bool), RunError> {
    let root = crate::players::checkout().ok_or(RunError::NoSource { root: None })?;
    if !root.join("crates/frost_player/Cargo.toml").is_file() {
        return Err(RunError::NoSource { root: Some(root) });
    }
    let source = crate::engine_source::engine_source(&root).map(|sum| format!("{sum:016x}"));
    if source.as_deref() == Some(env!("FROST_SOURCE")) {
        return Ok((root, true));
    }
    let git = |args: &[&str]| {
        let output = Command::new("git").current_dir(&root).args(args).output().ok()?;
        output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    let dirty = git(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|said| !said.is_empty());
    let now = git(&["rev-parse", "--short=12", "HEAD"])
        .map_or_else(|| "unknown".to_owned(), |commit| commit + if dirty { "+" } else { "" });
    let named = root.canonicalize().unwrap_or_else(|_| root.clone());
    let skew = RunError::Skew { root: named, built: crate::COMMIT, now };
    if !any {
        return Err(skew);
    }
    eprintln!("frost export: warning: {skew}");
    Ok((root, false))
}

/// Exports the game at `game` into `out` for the system this command runs on, and
/// returns each file written, as its path inside `out`, with its size. With `recorded`,
/// a recording the project keeps in a file of its own goes along.
pub(crate) fn desktop(
    session: &Session,
    game: &Path,
    out: &Path,
    recorded: bool,
    engine: Engine,
) -> Result<Vec<(String, u64)>, RunError> {
    desktop_with(session, game, out, recorded, engine, true)
}

/// The game's own part of [`desktop`] alone, in `out/game`: its files as an export writes
/// them, the project file as `game.toml`, and its C# compiled ahead of time (or made
/// into machine code by Fusion) as a player is given it. No player is built or copied
/// and no credits or licences are written: what `frost test --exported` plays, which
/// starts no player.
pub(crate) fn desktop_game(game: &Path, out: &Path, recorded: bool, engine: Engine) -> Result<(), RunError> {
    let said = [format!("desktop game {recorded} {engine:?}")];
    let (mut session, kept) = loaded(game, &said)?;
    desktop_with(&session, game, out, recorded, engine, false)?;
    kept.keep(&mut session);
    Ok(())
}

/// The game at `game` loaded for an export with the arguments `said` (`--out`'s folder
/// left out): a game in C# from the record of its last export's load when nothing it is
/// made from changed, which is said ([`Session::load_exported`]).
#[cfg(feature = "dotnet")]
fn loaded(game: &Path, said: &[String]) -> Result<(Session, frost_remote::KeptLoad), RunError> {
    let (session, kept) = Session::load_exported(game, said)?;
    if kept.recalled {
        eprintln!(
            "frost export: {} is unchanged since its last export, so its C# was not loaded again (to load it again, remove the folder frost-csharp/loads of the cache)",
            slashed(game)
        );
    }
    Ok((session, kept))
}

/// [`Session::load`], in a `frost` with no C# of its own to keep a load of.
#[cfg(not(feature = "dotnet"))]
fn loaded(game: &Path, _: &[String]) -> Result<(Session, Unkept), RunError> {
    Ok((Session::load(game)?, Unkept))
}

/// What a `frost` with no C# keeps of a load: nothing.
#[cfg(not(feature = "dotnet"))]
struct Unkept;

#[cfg(not(feature = "dotnet"))]
impl Unkept {
    fn keep(&self, _: &mut Session) {}
}

fn desktop_with(
    session: &Session,
    game: &Path,
    out: &Path,
    recorded: bool,
    engine: Engine,
    player: bool,
) -> Result<Vec<(String, u64)>, RunError> {
    shippable(session, false)?;
    let names = project_named(session, game, recorded)?;
    // A game whose C# Fusion has whole: made into machine code now, before a player is
    // chosen, so that what cannot be made leaves the export to .NET.
    let fused = csharp::fuse(session, csharp::For::Desktop);
    // The player is found or built before anything is written: a refused export writes nothing.
    let found = match player {
        true => {
            let players = Players::find(engine, false)?;
            let built = players.player(session, "desktop", "wgpu", None)?;
            Some((players, built))
        }
        false => None,
    };
    fs::create_dir_all(out).map_err(written(out))?;
    let (mut program, mut credited, mut licensed) = (None, Vec::new(), None);
    let id = save_id(session, game);
    let files = Packing::of(engine.files, session);
    // In place of each script Fusion compiled, what the player reads of it.
    let described = fused.as_ref().map(csharp::Fused::described).unwrap_or_default();
    let over = files::over_whole(session, game, &names, described)?;
    let files = (files, over.as_slice());
    let profile = ("desktop", session.pictures_chosen());
    let shipped;
    if let Some((players, built)) = found {
        let name = format!(
            "{}{}",
            program_name(&file_name(&game_name(session, game))),
            std::env::consts::EXE_SUFFIX
        );
        let from = built.join(format!("frost_player{}", std::env::consts::EXE_SUFFIX));
        fs::copy(from, out.join(&name)).map_err(written(&out.join(&name)))?;
        program = Some(name);
        shipped = copy_game(&names, &out.join("game"), recorded, &first_lines(session, &id), profile, files)?;
        credited = crate::credits::write(session, &game_name(session, game), out)?;
        let mut libraries = players.libraries(session, "desktop", "wgpu", None)?;
        if let (Some(libraries), Some(fused)) = (&mut libraries, &fused) {
            libraries.extend(fused.libraries());
        }
        let dotnet = sharp(session) && (fused.is_none() || csharp::mixed());
        licensed = licences::write(out, &[("", libraries)], dotnet)?;
    } else {
        shipped = copy_game(&names, &out.join("game"), recorded, &first_lines(session, &id), profile, files)?;
    }
    let ahead = match &fused {
        Some(fused) => {
            let placed = fused.place(session, &out.join("game"))?;
            // In a mixed game, what Fusion did not take is .NET's, ahead of time beside it.
            let rest = ship(session, &out.join("game"), engine.fetch, &fused.marked)?;
            placed.into_iter().map(|(name, _)| name).chain(rest).collect()
        }
        None => ship(session, &out.join("game"), engine.fetch, &[])?,
    };

    let mut files = Vec::new();
    for path in program
        .into_iter()
        .chain(shipped.iter().map(|name| format!("game/{name}")))
        .chain(ahead.into_iter().map(|name| format!("game/{name}")))
        .chain(credited)
        .chain(licensed.map(|(name, _)| name))
    {
        let bytes = fs::metadata(out.join(&path)).map_err(written(&out.join(&path)))?.len();
        files.push((path, bytes));
    }
    Ok(files)
}

/// Exports the game at `game` into `out`. With `dev`, the page also listens to the
/// server it came from for saved files (`frost dev --web`). With `recorded`, a recording
/// the project keeps in a file of its own goes along.
pub(crate) fn web(
    session: &Session,
    game: &Path,
    out: &Path,
    dev: bool,
    recorded: bool,
    engine: Engine,
) -> Result<Vec<Download>, RunError> {
    shippable(session, true)?;
    let own = session.loading_page()?;
    // `frost dev --web` runs every class on .NET, Fusion's too, so that a save reaches the
    // tab with no export: the parity tests hold the two to one result (`web_dev.rs` says so).
    let develop = dev && csharp_beside(session);
    let beside = develop || csharp::beside(session);
    // Fusion's module: the whole of a game it has whole, the marked scripts of a mixed one.
    let fusion = if develop { None } else { csharp::fusion(session)? };
    let fused = csharp::fused_web(session, fusion.as_ref());
    // A class marked with the old name of `[FusionCompile]` is compiled, and said (W0314).
    for warning in session.warnings().iter().filter(|warning| warning.starts_with("W0314 ")) {
        eprintln!("frost export: warning: {warning}");
    }
    let script = session.page_script()?;
    // What `frost dev --web` serves is the game's files as they are, which it sends again
    // as each is saved: never a pack. A pack names the project file `game.toml`, as a
    // player looks for it.
    let files = if dev { Packing::Loose } else { Packing::of(engine.files, session) };
    let names = match files {
        Packing::Pack => project_named(session, game, recorded)?,
        Packing::Loose => {
            let mut names = game_files(session, game, recorded)?;
            crate::models::cooked_names(&mut names);
            names
        }
    };
    // A picture the web cooks smaller is said, never found later in a shot.
    for (_, warning) in frost_remote::grounds_over_the_cap(session.folder(), session.files()) {
        eprintln!("frost export: warning: {warning}");
    }
    for warning in session.not_in_webgl2() {
        eprintln!("frost export: warning: {warning}");
    }
    for (_, warning) in frost_remote::over_the_web_cap(session.folder(), session.files()) {
        eprintln!("frost export: warning: {warning}");
    }
    // A player with none of the engine's names is a build of its own: none came with `frost`.
    let players = Players::find(Engine { slim: engine.slim || engine.named.is_some(), ..engine }, true)?;
    // A game with 3D physics on threads also has the threaded twins.
    let threaded = session.uses_3d_physics() && session.physics_threads() > 0;
    let builds: Vec<&Build> = BUILDS.iter().chain(THREADED.iter().filter(|_| threaded)).collect();
    let kinds: Vec<_> = builds
        .iter()
        .map(|build| if engine.named.is_some() { build.neutral } else { (build.folder, build.feature) })
        .collect();
    let built = players.players(session, &kinds, Some(TARGET))?;
    for (build, built) in builds.iter().zip(built) {
        let to = out.join(build.folder);
        fs::create_dir_all(&to).map_err(written(&to))?;
        let name = engine.named.unwrap_or(PLAYER);
        let (script, program) = (to.join(format!("{name}.js")), to.join(format!("{name}.wasm")));
        // Written without what no browser reads (`unused.rs`).
        let module = built.join("frost_player.wasm");
        let module = fs::read(&module).map_err(written(&module))?;
        let module = unused::left_out(module);
        fs::write(&program, &module).map_err(written(&program))?;
        // The page takes this one from a host that does not compress the other.
        let twin = to.join(format!("{name}.wasm.gz"));
        if !dev {
            fs::write(&twin, gzipped(&module)).map_err(written(&twin))?;
        }
        match engine.named {
            None => fs::copy(built.join("frost_player.js"), &script).map(|_| ()),
            // The script names the file it was built beside; the page fetches the
            // program itself, under the name it has here.
            Some(name) => fs::read_to_string(built.join("frost_player.js"))
                .and_then(|text| fs::write(&script, text.replace(PLAYER, name))),
        }
        .map_err(written(&script))?;
    }
    let id = save_id(session, game);
    let over = files::over(session, game, &names, csharp::described_web(fusion.as_ref(), &fused))?;
    // A page starts on what the first scene needs and fetches the rest while it plays;
    // what `frost dev --web` serves is fetched whole, as it is.
    let (to, lines) = (out.join("game"), first_lines(session, &id));
    let Fetched { first: mut listed, later, cut } = match dev {
        true => {
            let profile = ("web", session.pictures_chosen());
            let first = copy_game(&names, &to, recorded, &lines, profile, (files, &over))?;
            Fetched { first, ..Fetched::default() }
        }
        false => copy_web(session, &names, &to, (recorded, &lines), (files, &over), !engine.compressed)?,
    };
    crate::credits::write(session, &game_name(session, game), out)?;
    // .NET's runtime for a game in C#, published beside the players: a library this export
    // carries as it is, and so one of the list's, with the texts it came with.
    let runtime = if beside { csharp::ship_web(session, out, (engine.fetch, dev), &fused)? } else { None };
    // What `frost dev --web` serves is played here and handed to nobody.
    if !dev {
        let mut inside = Vec::new();
        for build in &builds {
            let (kind, feature) =
                if engine.named.is_some() { build.neutral } else { (build.folder, build.feature) };
            let mut libraries = players.libraries(session, kind, feature, Some(TARGET))?;
            libraries.iter_mut().for_each(|list| list.extend(runtime.clone()));
            inside.push((build.folder, libraries));
        }
        // Beside the page, which does not fetch it: no part of what a browser downloads.
        if let Some((name, libraries)) = licences::write(out, &inside, false)? {
            let bytes = fs::read(out.join(&name)).map_err(written(&out.join(&name)))?;
            sizes::tell(format!(
                "{name}: the licences of the {libraries} libraries in the two players, {} bytes ({} with gzip), beside the page, which does not load it",
                grouped(bytes.len() as u64),
                grouped(gzip(&bytes))
            ));
        }
    }
    csharp::write_fusion(session, out, &mut listed, fusion, &fused)?;
    let web = session.web();
    let (tab, on_loader) = page_names(session, game);
    // The page tells its loader how much is to come, so the rest is measured first.
    let after = files::on_disk(later.iter().map(|(name, _)| name), &cut);
    let mut downloads = measure(out, false, (&files::on_disk(listed.iter(), &cut), &after))?;
    let sizes = sizes::of_builds(&downloads, dev);
    let write = if beside { frost_platform::web_page_csharp } else { frost_platform::web_page };
    // The keys the game binds, as a browser names them: the page leaves those to the game.
    let named = |name: &String| frost_platform::Key::named(name).ok().map(frost_platform::Key::code);
    let keys = session.keys().iter();
    let bound: Vec<String> =
        keys.flat_map(|key| key.negative.iter().chain([&key.positive])).filter_map(named).collect();
    let around = Around {
        pause: web.pause,
        controls: web.controls,
        bound: &bound,
        netted: session.netted(),
        relayed: session.relayed(),
        talks: session.talks(),
        landscape: session.orientation(),
    };
    // The engine's loader shows the still, and so does a game's own that says `still`.
    let shows = web.loader != frost_remote::WebLoader::None;
    let still = shows && !dev && own.as_ref().is_none_or(|own| own.contains("still"));
    let still = still::write(game, out, still)?;
    let shown = WebPage {
        title: &tab,
        project: &listed[0],
        files: &listed,
        later: &later,
        cut: &cut,
        sounds: session.sounds(),
        saves: id.as_ref().map(|(id, _)| id.as_str()),
        name: engine.named,
        asks: csharp::called(),
        script: script.first().map(|(name, _)| name.as_str()),
        dev,
        frame: session.frame_size(),
        fill: session.fills(),
        under: session.covers(),
        background: web.background,
        loader: shows.then_some(Loader {
            title: on_loader.as_deref(),
            accent: web.accent,
            own: own.as_deref(),
            still,
        }),
        sizes: [sizes[0], sizes[1]],
        threaded: (sizes.len() == 4).then(|| [sizes[2], sizes[3]]),
        around,
    };
    fs::write(out.join("index.html"), write(&shown)).map_err(written(&out.join("index.html")))?;
    if !dev {
        let manifest = out.join("manifest.webmanifest");
        fs::write(&manifest, frost_platform::web_manifest(&shown)).map_err(written(&manifest))?;
    }

    // The page's own script, which its loader waits for no more than for the page itself.
    for (name, text) in script.iter().filter(|_| !dev) {
        let file = to.join(name);
        let folder = file.parent().unwrap_or(&to);
        fs::create_dir_all(folder).and_then(|()| fs::write(&file, text)).map_err(written(&file))?;
    }
    let script =
        script.iter().map(|(name, text)| (format!("game/{name}"), text.len() as u64, gzip(text.as_bytes())));
    let page: Vec<_> = sizes::page_files(out)?.into_iter().chain(script).collect();
    downloads.iter_mut().for_each(|download| drop(download.files.splice(..0, page.iter().cloned())));
    Ok(downloads)
}

/// What a web export's page calls the game: the name of the browser tab, and the name
/// that stands on the loader in place of the engine's mark, if any. Both are `[web]`'s
/// `title`, or else the project's own; a tab with neither is named by the folder, never
/// by the engine.
fn page_names(session: &Session, game: &Path) -> (String, Option<String>) {
    let own = session.web().title.clone();
    let on_loader = own.clone().or_else(|| session.title().map(str::to_owned));
    (own.unwrap_or_else(|| game_name(session, game)), on_loader)
}

/// What a game is called: its project's `title`, or else the folder its project file
/// is in, or the file's own name when the folder has none.
pub(crate) fn game_name(session: &Session, game: &Path) -> String {
    if let Some(title) = session.title().filter(|title| !title.trim().is_empty()) {
        return title.to_owned();
    }
    folder_name(game)
}

/// The folder a project file is in, or the file's own name when the folder has none.
/// A game with no `id` keeps its saves under this, whatever its title becomes.
fn folder_name(game: &Path) -> String {
    let folder = game.canonicalize().ok().and_then(|path| Some(path.parent()?.file_name()?.to_owned()));
    let name = folder.as_deref().or(game.file_stem()).unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// A game's name as a file can be named on every system: without the letters a path
/// or a shell reads as its own, and without a dot or a space at either end.
fn file_name(name: &str) -> String {
    let kept = |letter: char| !letter.is_control() && !"/\\:*?\"<>|".contains(letter);
    let name: String = name.chars().map(|letter| if kept(letter) { letter } else { '-' }).collect();
    let name = name.trim_matches(|letter: char| letter == '.' || letter.is_whitespace());
    if name.is_empty() {
        "game".to_owned()
    } else {
        name.to_owned()
    }
}

/// The player's own file, named after the game (a [`file_name`]), but never `game` in any
/// case: that is the exported game's folder beside it (and inside an iPhone app), on
/// systems that take `Game` and `game` for one name. The app's name and id stay the game's.
fn program_name(name: &str) -> String {
    match name.eq_ignore_ascii_case("game") {
        true => format!("{name}-player"),
        false => name.to_owned(),
    }
}

/// Whether a program is in one of the folders of `PATH`.
fn on_path(program: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else { return false };
    // On Windows the SDK's programs are `.bat` files.
    std::env::split_paths(&path)
        .any(|folder| ["", ".bat"].iter().any(|end| folder.join(format!("{program}{end}")).is_file()))
}

#[cfg(test)]
mod tests;
