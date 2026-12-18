//! A game in C# exported: where it may go, and its scripts compiled ahead of time.

use std::path::Path;

#[cfg(feature = "dotnet")]
use frost_platform::slashed;
use frost_remote::Session;

#[cfg(feature = "dotnet")]
use super::grouped;
use crate::run::RunError;

/// Refuses C# export when this frost cannot compile it. Web additionally requires
/// every Step to pass Fusion (`[FusionCompile]`), checked by `fusion` before a player is built.
pub(super) fn shippable(session: &Session, _web: bool) -> Result<(), RunError> {
    match session.scripts().iter().find(|script| script.ends_with(".cs")) {
        Some(script) if cfg!(not(feature = "dotnet")) => {
            Err(RunError::Game(frost_remote::RemoteError::NoCsharp { script: script.clone(), export: true }))
        }
        _ => Ok(()),
    }
}

/// Compiles a game's C# scripts ahead of time into its exported folder, and says what
/// was read and fetched for that: the libraries' names from the game's folder.
#[cfg(feature = "dotnet")]
pub(super) fn ship(
    session: &Session,
    game: &Path,
    fetch: bool,
    fused: &[String],
) -> Result<Vec<String>, RunError> {
    // The scripts Fusion compiled are in a library of their own, and are left out here.
    let scripts: Vec<&str> = (session.scripts().iter())
        .filter(|script| script.ends_with(".cs") && !fused.contains(script))
        .map(String::as_str)
        .collect();
    if scripts.is_empty() {
        return Ok(Vec::new());
    }
    let began = std::time::Instant::now();
    let shipped = session.ship_csharp(game, fetch, None, fused)?;
    took(began);
    for (name, bytes) in &shipped.files {
        eprintln!(
            "compiled {} ahead of time into {name}: {} bytes, one library with no .NET under it",
            scripts.join(", "),
            grouped(*bytes)
        );
    }
    for warning in &shipped.warnings {
        eprintln!("warning: {warning}");
    }
    let read: Vec<String> =
        shipped.packages.iter().map(|(name, version, _)| format!("{name} {version}")).collect();
    let kept = shipped.packages.first().and_then(|(_, _, at)| at.parent()?.parent()).map(slashed);
    match shipped.fetched {
        true => eprintln!(
            "fetched from nuget.org for that: {}, kept in {}",
            read.join(", "),
            kept.unwrap_or_default()
        ),
        false => eprintln!(
            "read for that, from the .NET SDK on this machine: {}; nothing was fetched",
            read.join(", ")
        ),
    }
    Ok(shipped.files.into_iter().map(|(name, _)| name).collect())
}

#[cfg(not(feature = "dotnet"))]
pub(super) fn ship(_: &Session, _: &Path, _: bool, _: &[String]) -> Result<Vec<String>, RunError> {
    Ok(Vec::new())
}

/// .NET's runtime identifier for a phone's Rust target: what its C# is compiled for.
#[cfg(feature = "dotnet")]
fn phone_rid(triple: &str) -> &'static str {
    match triple {
        "aarch64-apple-ios-sim" => "iossimulator-arm64",
        "aarch64-apple-ios" => "ios-arm64",
        _ => "linux-bionic-arm64",
    }
}

/// Compiles a game's C# scripts ahead of time for the phone `triple` into a shared library
/// put into the app at `app` (an iOS app's folder, or the folder of an apk's libraries), and
/// gives each file written there with its size: none for a game with no C#. `tools` is the
/// NDK's folder of compilers, for Android.
#[cfg(feature = "dotnet")]
pub(super) fn ship_phone(
    session: &Session,
    triple: &str,
    tools: Option<std::path::PathBuf>,
    app: &Path,
    fetch: bool,
) -> Result<Vec<(String, u64)>, RunError> {
    let scripts: Vec<&str> =
        session.scripts().iter().filter(|script| script.ends_with(".cs")).map(String::as_str).collect();
    if scripts.is_empty() {
        return Ok(Vec::new());
    }
    let rid = phone_rid(triple);
    let phone = frost_script::CsharpPhone { rid: rid.to_owned(), tools };
    let began = std::time::Instant::now();
    let shipped = session.ship_csharp(app, fetch, Some(&phone), &[])?;
    took(began);
    if let Some((name, bytes)) = shipped.files.first() {
        eprintln!(
            "compiled {} ahead of time for {rid} into {name}: {} bytes, one library with no .NET under it",
            scripts.join(", "),
            grouped(*bytes)
        );
    }
    for warning in &shipped.warnings {
        eprintln!("warning: {warning}");
    }
    let read: Vec<String> =
        shipped.packages.iter().map(|(name, version, _)| format!("{name} {version}")).collect();
    let kept = shipped.packages.first().and_then(|(_, _, at)| at.parent()?.parent()).map(slashed);
    let how = if shipped.fetched { "with what was fetched from nuget.org" } else { "with nothing fetched" };
    eprintln!("read for that, {how}: {}, kept in {}", read.join(", "), kept.unwrap_or_default());
    Ok(shipped.files)
}

#[cfg(not(feature = "dotnet"))]
pub(super) fn ship_phone(
    _: &Session,
    _: &str,
    _: Option<std::path::PathBuf>,
    _: &Path,
    _: bool,
) -> Result<Vec<(String, u64)>, RunError> {
    Ok(Vec::new())
}

/// Whether an export takes a game Fusion compiles whole to Fusion's code with nothing asked:
/// the one line that makes Fusion the default. Not yet, by the maintainers' word of 9 Dec
/// 2026: Fusion's library of the open world is larger than .NET's and its speed is not
/// measured yet. Until then such a game ships Fusion's code when it asks, and the web
/// keeps its old rule, a module for a game whose every script is marked `[FusionCompile]`.
#[cfg(feature = "dotnet")]
const BY_DEFAULT: bool = false;

/// Whether this export takes a game Fusion compiles whole to Fusion's code: as asked
/// ([`asked`]), else [`BY_DEFAULT`], or on the `web` a game whose every script is marked.
#[cfg(feature = "dotnet")]
fn takes(session: &Session, web: bool) -> bool {
    asked(session).unwrap_or_else(|| {
        let csharp = session.scripts().iter().filter(|script| script.ends_with(".cs")).count();
        BY_DEFAULT || (web && session.csharp_fusion_marked().len() == csharp)
    })
}

/// Whether the game's C# goes to the web with a .NET runtime beside the player, which runs
/// any C#, in place of a Fusion module: so unless Fusion compiles every script of it whole
/// and the export takes it so ([`takes`]), or `FROST_CSHARP_WEB` says which (`0` Fusion
/// only, `1` the runtime).
#[cfg(feature = "dotnet")]
pub(super) fn beside(session: &Session) -> bool {
    session.csharp_beside_web(takes(session, true))
}

/// Which compiler this export is asked to take the game's C# to: `FROST_FUSION_NATIVE`
/// (`1` or `0`) for one export, over the project's `[csharp] fusion` (`"native"` or
/// `"dotnet"`); `None` when nothing says.
#[cfg(feature = "dotnet")]
fn asked(session: &Session) -> Option<bool> {
    match std::env::var("FROST_FUSION_NATIVE").as_deref() {
        Ok("1") => Some(true),
        Ok("0") => Some(false),
        _ => session.csharp_fusion(),
    }
}

/// How .NET is asked for, as a line says it.
#[cfg(feature = "dotnet")]
fn dotnet_said() -> &'static str {
    match std::env::var("FROST_FUSION_NATIVE").as_deref() {
        Ok("0") => "FROST_FUSION_NATIVE=0 asks for .NET",
        _ => "`[csharp] fusion = \"dotnet\"` in the project asks for .NET",
    }
}

/// Which way each of the game's C# scripts goes, and why, by name in the project's order:
/// Fusion's when it compiles all of the script ([`Session::csharp_fusion_verdicts`]), else
/// .NET's with the first method that did not compile. `None` for a game with no C#.
#[cfg(feature = "dotnet")]
pub(crate) struct Routes {
    pub(crate) scripts: Vec<(String, Option<String>)>,
}

#[cfg(feature = "dotnet")]
impl Routes {
    pub(crate) fn of(session: &Session) -> Option<Self> {
        if !session.scripts().iter().any(|script| script.ends_with(".cs")) {
            return None;
        }
        let scripts = session.csharp_fusion_verdicts().unwrap_or_else(|walk| {
            let why = format!("Fusion's walk could not be run ({})", first_line(&walk.to_string()));
            (session.scripts().iter().filter(|script| script.ends_with(".cs")))
                .map(|script| (script.clone(), Some(why.clone())))
                .collect()
        });
        Some(Self { scripts })
    }

    /// Whether Fusion compiles every script whole.
    pub(crate) fn whole(&self) -> bool {
        self.scripts.iter().all(|(_, why)| why.is_none())
    }

    /// Each script's way in a line of its own, as a desktop or phone export with nothing more
    /// said takes it (`frost check` prints them): `main.cs: Fusion's: Fusion compiles all of
    /// it`, `main.cs: whole: ... could ship Fusion's code ...`, or `judge.cs: .NET's: Fusion
    /// does not compile all of it: 3 of 5 methods compile; ...`.
    pub(crate) fn lines(&self, session: &Session) -> Vec<String> {
        self.ways(session).into_iter().map(|(script, _, said)| format!("{script}: {said}")).collect()
    }

    /// The same as data, for a tool (`frost check --json`'s `routes`): each script, its way
    /// (`"fusion"`, `"whole"` for one that could ship Fusion's code, or `"dotnet"`), whether
    /// Fusion compiles all of it, why not, and the line's words.
    pub(crate) fn json(&self, session: &Session) -> serde_json::Value {
        let ways = self.ways(session).into_iter().zip(&self.scripts);
        serde_json::Value::Array(
            ways.map(|((script, way, said), (_, why))| {
                serde_json::json!({"script": script, "way": way, "whole": why.is_none(), "why": why, "said": said})
            })
            .collect(),
        )
    }

    /// Each script, its way and the words that say it and why.
    fn ways(&self, session: &Session) -> Vec<(String, &'static str, String)> {
        let (whole, asked) = (self.whole(), asked(session));
        self.scripts
            .iter()
            .map(|(script, why)| {
                let (way, said) = match (why, whole, asked) {
                    (None, true, Some(false)) => {
                        ("dotnet", format!(".NET's: Fusion compiles all of it, and {}", dotnet_said()))
                    }
                    (None, true, _) if takes(session, false) => ("fusion", "Fusion's: Fusion compiles all of it".to_owned()),
                    (None, true, _) => ("whole", "whole: Fusion compiles all of it, so it could ship Fusion's code (`[csharp] fusion = \"native\"`); .NET's by default until Fusion's speed is measured".to_owned()),
                    (None, false, _) => {
                        ("dotnet", ".NET's: Fusion compiles all of it, and not all of the game's other C#".to_owned())
                    }
                    (Some(why), ..) => ("dotnet", format!(".NET's: Fusion does not compile all of it: {why}")),
                };
                (script.clone(), way, said)
            })
            .collect()
    }

    /// The scripts that are not whole, with why, in one line.
    fn not_whole(&self) -> String {
        let not: Vec<String> = self
            .scripts
            .iter()
            .filter_map(|(script, why)| Some(format!("{script}: {}", why.as_ref()?)))
            .collect();
        not.join("; ")
    }
}

/// Whether this web export's page runs a Fusion module that needs the player to answer
/// C#'s calls: one that asks the engine (`World.Find`, `Sound.Play`, `Maths.Sin` and
/// their kin), or one beside .NET in a mixed game. Found by [`fusion`], which compiles
/// it; the player is then the one with both (`csweb,fusion`).
static CALLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether this web export's player answers a Fusion module's calls of the engine.
pub(super) fn called() -> bool {
    CALLED.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(not(feature = "dotnet"))]
pub(super) fn beside(_: &Session) -> bool {
    false
}

/// The folder of .NET's packages for a browser that came with this `frost`, beside it.
#[cfg(feature = "dotnet")]
const WEB_PACKAGES: &str = "csharp-web";

/// Publishes the game's C# scripts and the .NET runtime that runs them beside the web
/// player, and says what a browser downloads for them and what was read to make it.
/// `fetch` lets .NET's packages for a browser, and its tools that compile ahead of time, be
/// fetched when the machine has them not. `dev` is `frost dev --web`, whose page is published
/// again at every save and so interprets unless `FROST_CSHARP_AOT=1` says otherwise. Gives the
/// runtime as a library of the export, for its `licences.txt`: its licence and the notices
/// of what it is made with, as they were published into `dotnet/`.
#[cfg(feature = "dotnet")]
pub(super) fn ship_web(
    session: &Session,
    out: &Path,
    (fetch, dev): (bool, bool),
    fused: &[String],
) -> Result<Option<super::licences::Library>, RunError> {
    let (ahead, simd) = session.csharp_web();
    let ahead = if dev { Some(false) } else { ahead };
    let web =
        frost_script::CsharpWeb { packages: crate::players::beside(WEB_PACKAGES), fetch, ahead, simd, dev };
    let shipped = session.ship_csharp_web(out, &web, fused)?;
    let (mut raw, mut zipped) = (0, 0);
    for (name, bytes) in &shipped.files {
        let gzip = std::fs::read(out.join(name)).map_or(0, |bytes| super::gzip(&bytes));
        eprintln!("  {name}: {} bytes, {} with gzip", grouped(*bytes), grouped(gzip));
        raw += bytes;
        zipped += gzip;
    }
    let how = match (shipped.ahead, shipped.linked) {
        (true, _) => "compiled ahead of time (FROST_CSHARP_AOT=0, or `[csharp] web = \"interpreted\"` in the project, keeps the interpreter)",
        (false, true) => "interpreted, by a runtime linked for this game",
        (false, false) => "interpreted, by the runtime as .NET publishes it",
    };
    eprintln!(
        "C# beside the web player: {} files, {} bytes, {} with gzip, counted in what each browser downloads below; {how}",
        shipped.files.len(),
        grouped(raw),
        grouped(zipped)
    );
    for warning in &shipped.warnings {
        eprintln!("warning: {warning}");
    }
    let read: Vec<String> =
        shipped.packages.iter().map(|(name, version, _)| format!("{name} {version}")).collect();
    // What was fetched on the way is said after (.NET's tools that compile ahead of time).
    let nothing = match shipped.said.iter().any(|said| said.starts_with("fetched ")) {
        true => "",
        false => "; nothing was fetched",
    };
    match shipped.fetched {
        true => eprintln!("fetched from nuget.org for that, and kept in frost's cache: {}", read.join(", ")),
        false => eprintln!("read for that, from this machine: {}{nothing}", read.join(", ")),
    }
    for said in &shipped.said {
        eprintln!("{said}");
    }
    // The version, when the restore read the runtime as a package (compiled ahead of time
    // it is a pack of .NET's tools).
    let version = shipped.packages.iter().find(|(name, ..)| name.ends_with(".runtime.mono.browser-wasm"));
    let version = version.map_or(String::new(), |(_, version, _)| format!(" {version}"));
    let texts = ["LICENSE.TXT", "THIRD-PARTY-NOTICES.TXT"]
        .into_iter()
        .filter_map(|name| {
            Some((name.to_owned(), std::fs::read_to_string(out.join("dotnet").join(name)).ok()?))
        })
        .collect();
    Ok(Some(super::licences::Library {
        name: format!(".NET runtime for a browser{version} (Microsoft.NETCore.App.Runtime.Mono.browser-wasm)"),
        about: vec![
            "licence: MIT".to_owned(),
            "source: https://github.com/dotnet/dotnet".to_owned(),
            "not compiled into the player: the files in dotnet/ beside it, which run this game's scripts in C#"
                .to_owned(),
        ],
        texts,
    }))
}

#[cfg(not(feature = "dotnet"))]
pub(super) fn ship_web(
    _: &Session,
    _: &Path,
    _: (bool, bool),
    _: &[String],
) -> Result<Option<super::licences::Library>, RunError> {
    Ok(None)
}

/// Walk and emit before building players, so a refusal costs no player build.
#[cfg(feature = "dotnet")]
pub(super) fn fusion(session: &Session) -> Result<Option<frost_script::fusion::Game>, RunError> {
    if !session.scripts().iter().any(|s| s.ends_with(".cs")) {
        return Ok(None);
    }
    // A game Fusion compiles whole: its module is the page's, with no .NET.
    if !beside(session) {
        let game = session.fusion()?;
        CALLED.store(game.engine, std::sync::atomic::Ordering::Relaxed);
        return Ok(Some(game));
    }
    // .NET's: why, unless the export was told which (`FROST_CSHARP_WEB`).
    if let (Some(routes), Err(_)) = (Routes::of(session), std::env::var("FROST_CSHARP_WEB")) {
        match routes.whole() {
            true if asked(session) == Some(false) => eprintln!(
                "Fusion compiles all of this game's C#, and .NET runs it in the page: {}",
                dotnet_said()
            ),
            true => eprintln!("Fusion compiles all of this game's C#, so it could be Fusion's module (`[csharp] fusion = \"native\"`); .NET runs it in the page, the default until Fusion's speed is measured"),
            false => eprintln!(
                ".NET runs this game's C# in the page: Fusion does not compile all of it ({})",
                routes.not_whole()
            ),
        }
    }
    // A mixed game is .NET's whole in the page, as it always was, unless its author asks
    // for both (`FROST_CSHARP_WEB=mixed`): the marked scripts as Fusion's module beside
    // .NET for the others. Asked for and not possible (Fusion refuses something of a marked
    // script), it is .NET's whole with one line: a game is never stopped by Fusion.
    let marked = session.csharp_fusion_marked();
    if marked.is_empty() || std::env::var("FROST_CSHARP_WEB").as_deref() != Ok("mixed") {
        return Ok(None);
    }
    match session.fusion_mixed() {
        Ok(game) => {
            CALLED.store(true, std::sync::atomic::Ordering::Relaxed);
            Ok(Some(game))
        }
        Err(refused) => {
            eprintln!(
                "Fusion has {} of this game's C# scripts ({}), and .NET runs them all in the page this time: Fusion does not compile it yet ({})",
                marked.len(),
                marked.join(", "),
                first_line(&refused.to_string())
            );
            Ok(None)
        }
    }
}

/// The scripts this web export's Fusion module has, which .NET's runtime beside the
/// player then leaves out: none when the page has no module.
#[cfg(feature = "dotnet")]
pub(super) fn fused_web(session: &Session, fusion: Option<&frost_script::fusion::Game>) -> Vec<String> {
    match (fusion.is_some(), beside(session)) {
        (false, _) => Vec::new(),
        (true, false) => session.scripts().iter().filter(|script| script.ends_with(".cs")).cloned().collect(),
        (true, true) => session.csharp_fusion_marked(),
    }
}

#[cfg(not(feature = "dotnet"))]
pub(super) fn fused_web(_: &Session, _: Option<&frost_script::fusion::Game>) -> Vec<String> {
    Vec::new()
}

#[cfg(not(feature = "dotnet"))]
pub(super) fn fusion(_: &Session) -> Result<Option<frost_script::fusion::Game>, RunError> {
    Ok(None)
}

/// What a web export ships in place of each source Fusion compiled: its description, by
/// the script's name (`fused` names them, in the order of the module's descriptions).
pub(super) fn described_web(
    fusion: Option<&frost_script::fusion::Game>,
    fused: &[String],
) -> Vec<(String, String)> {
    let descriptions = fusion.map(|fusion| fusion.descriptions.as_slice()).unwrap_or_default();
    fused.iter().cloned().zip(descriptions.iter().cloned()).collect()
}

/// Writes the module beside the game's files, which have each source Fusion compiled
/// described in its place already ([`described_web`]).
pub(super) fn write_fusion(
    session: &Session,
    out: &Path,
    listed: &mut Vec<String>,
    fusion: Option<frost_script::fusion::Game>,
    fused: &[String],
) -> Result<(), RunError> {
    if let Some(fusion) = fusion {
        let module = out.join("game/compiled.wasm");
        std::fs::write(&module, &fusion.bytes).map_err(super::written(&module))?;
        listed.push("compiled.wasm".to_owned());
        let others: Vec<&str> = (session.scripts().iter())
            .filter(|script| script.ends_with(".cs") && !fused.contains(script))
            .map(String::as_str)
            .collect();
        let rest = match others.is_empty() {
            true => "no .NET in the web player".to_owned(),
            false => format!(
                "{} of {}; {} runs in .NET beside it",
                if fused.len() == 1 { "the module" } else { "one module" },
                fused.join(", "),
                others.join(", ")
            ),
        };
        eprintln!("Fusion: {} bytes, {} widened loops; {rest}", fusion.bytes.len(), fusion.widened);
    }
    Ok(())
}

/// What a game's C# is exported for, when it is not the web.
#[cfg_attr(not(feature = "dotnet"), allow(dead_code))]
pub(super) enum For {
    /// The system this command runs on.
    Desktop,
    /// An iPhone, or with `true` its simulator.
    Ios(bool),
    /// Arm64 Android, with the NDK's folder of compilers.
    Android(std::path::PathBuf),
}

/// Whether this export's C# is Fusion's, compiled to machine code: decided once an export
/// by [`fuse`], before its player is found, and read by the player's list of parts.
static FUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether [`fuse`] made this export's C# into machine code.
pub(super) fn fused() -> bool {
    FUSED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Why [`fuse`] left this export's C# to .NET where Fusion was to have it, and the seconds
/// .NET's compile then took: said again as the export's last line (`next.rs`), so that the
/// route taken is not lost among the lines before it.
static DECLINED: std::sync::Mutex<Option<(String, f64)>> = std::sync::Mutex::new(None);

/// What .NET's compile took, counted to a route Fusion declined.
#[cfg(feature = "dotnet")]
fn took(began: std::time::Instant) {
    if let Some((_, seconds)) = DECLINED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_mut() {
        *seconds += began.elapsed().as_secs_f64();
    }
}

/// The export's last word on its route when Fusion declined its C#: which way it went
/// instead, why, and what that cost. Nothing when Fusion made it, or .NET was asked for.
pub(crate) fn declined() -> Option<String> {
    let (why, seconds) = DECLINED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take()?;
    let cost = match seconds < 0.05 {
        true => "its library kept from an export before".to_owned(),
        false => format!("which took {seconds:.1} s of this export"),
    };
    Some(format!(
        "Fusion did not compile this game's C# ({why}); .NET compiled it ahead of time instead, {cost}"
    ))
}

/// Whether [`fuse`] made only some of this export's C# into machine code, the scripts
/// marked for it: the others are .NET's, and the player opens both libraries.
static MIXED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether this export is a mixed game: Fusion's machine code beside .NET's.
pub(super) fn mixed() -> bool {
    MIXED.load(std::sync::atomic::Ordering::Relaxed)
}

/// A game's C# as Fusion compiled it for a desktop or a phone: the module made into the
/// library the player opens (docs/fusion-native.md), and what the player is given in place
/// of each script.
pub(super) struct Fused {
    #[cfg(feature = "dotnet")]
    game: frost_script::fusion::Game,
    #[cfg(feature = "dotnet")]
    built: frost_script::fusion_machine::Built,
    /// Where the library waits until the export has a place for it.
    staged: std::path::PathBuf,
    /// The scripts Fusion compiled, in the project's order: all of the game's C#, or in a
    /// mixed game those marked for it.
    pub(super) marked: Vec<String>,
}

/// Compiles the game's C# with Fusion into machine code for `target`: by default for a
/// game Fusion compiles whole ([`Routes`]), unless .NET is asked for ([`asked`]); and for
/// a mixed game asked for (`FROST_FUSION_NATIVE=1`, or `[csharp] fusion = "native"`), its
/// scripts marked `[FusionCompile]`, the others staying .NET's beside them (a desktop
/// only: a phone's mixed game is .NET's whole, and the export says so). `None` for any
/// other game, whose C# .NET compiles as it always did, with one line that says why. Not
/// possible here (no wasm2c, no C compiler), it is `None` with one line that says why:
/// .NET is the way that always works, and a game is never stopped by Fusion. Everything
/// that can fail is done here, before a player is chosen.
#[cfg(feature = "dotnet")]
pub(super) fn fuse(session: &Session, target: For) -> Option<Fused> {
    use frost_script::fusion_machine::{Machine, Target};
    let declined = |why: Option<String>| {
        *DECLINED.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = why.map(|why| (why, 0.0));
    };
    declined(None);
    let routes = Routes::of(session)?;
    let whole = routes.whole();
    let marked = session.csharp_fusion_marked();
    let asked = asked(session);
    let has = match whole {
        true => "Fusion compiles all of this game's C#, and .NET compiles it".to_owned(),
        false => format!(
            "Fusion has {} of this game's {} C# scripts ({}), and .NET compiles them all",
            marked.len(),
            routes.scripts.len(),
            marked.join(", ")
        ),
    };
    let dotnet = |why: &str| {
        eprintln!("{has} this time: {why}");
        declined(Some(why.to_owned()));
        None
    };
    match (whole, asked) {
        (true, Some(false)) => {
            eprintln!("{has} this time: {}", dotnet_said());
            return None;
        }
        (true, None) if !takes(session, false) => {
            eprintln!("Fusion compiles all of this game's C#, so it could ship Fusion's code (`[csharp] fusion = \"native\"`, or FROST_FUSION_NATIVE=1); .NET compiles it, the default until Fusion's speed is measured");
            return None;
        }
        (true, _) => {}
        // A mixed game asked for: its marked scripts are Fusion's.
        (false, Some(true)) if !marked.is_empty() => {}
        (false, _) => {
            eprintln!(
                ".NET compiles this game's C#: Fusion does not compile all of it ({})",
                routes.not_whole()
            );
            declined(Some(format!("it does not compile all of it: {}", routes.not_whole())));
            return None;
        }
    }
    let target = match target {
        For::Desktop if std::env::consts::FAMILY != "unix" => {
            return dotnet(
                "Fusion's machine code is not made on this system yet (macOS, Linux, iOS and Android are)",
            );
        }
        For::Desktop => Target::Desktop,
        _ if !whole => {
            return dotnet(
                "a game with scripts of both kinds goes to a phone with .NET (a desktop has both)",
            );
        }
        For::Ios(simulator) => Target::Ios { simulator },
        For::Android(tools) => Target::Android { tools, api: super::ANDROID_API },
    };
    let machine = match Machine::find(target, crate::players::beside("fusion")) {
        Ok(machine) => machine,
        Err(why) => return dotnet(&why),
    };
    let (game, marked) = match whole {
        true => {
            (session.fusion_native(true), routes.scripts.iter().map(|(script, _)| script.clone()).collect())
        }
        false => (session.fusion_native(false), marked),
    };
    let game = match game {
        Ok(game) => game,
        Err(refused) => {
            return dotnet(&format!("Fusion does not compile it yet ({})", first_line(&refused.to_string())))
        }
    };
    let staged = frost_platform::beside(&std::env::temp_dir().join("frost-fusion-native"));
    let _ = std::fs::remove_dir_all(&staged);
    match machine.build(&game.bytes, Some(&game.owners), &staged) {
        Ok(built) => {
            FUSED.store(true, std::sync::atomic::Ordering::Relaxed);
            MIXED.store(!whole, std::sync::atomic::Ordering::Relaxed);
            Some(Fused { game, built, staged, marked })
        }
        Err(why) => dotnet(&why),
    }
}

#[cfg(feature = "dotnet")]
fn first_line(text: &str) -> &str {
    text.lines().find(|line| !line.trim().is_empty()).unwrap_or(text).trim()
}

#[cfg(not(feature = "dotnet"))]
pub(super) fn fuse(_: &Session, _: For) -> Option<Fused> {
    None
}

impl Fused {
    /// Puts the library where the target's player opens it, under `into` (the game's
    /// folder for a desktop, the app for iOS, the folder of the apk's libraries for
    /// Android), says in one line what Fusion took, and gives each file written there with
    /// its size.
    #[cfg(feature = "dotnet")]
    pub(super) fn place(&self, session: &Session, into: &Path) -> Result<Vec<(String, u64)>, RunError> {
        for (name, _) in &self.built.files {
            let (from, to) = (self.staged.join(name), into.join(name));
            let parent = to.parent().unwrap_or(into);
            std::fs::create_dir_all(parent).map_err(super::written(parent))?;
            std::fs::copy(&from, &to).map_err(super::written(&to))?;
        }
        let _ = std::fs::remove_dir_all(&self.staged);
        let others: Vec<&str> = (session.scripts().iter())
            .filter(|script| script.ends_with(".cs") && !self.marked.contains(script))
            .map(String::as_str)
            .collect();
        let rest = match others.is_empty() {
            true => "no .NET is in this game".to_owned(),
            false => format!("{} stays .NET's, compiled ahead of time beside it", others.join(", ")),
        };
        let (library, bytes) = &self.built.files[0];
        eprintln!(
            "Fusion compiled {} to machine code in {library}: {} bytes, from a module of {} bytes with {} widened loops; {rest} (`[csharp] fusion = \"dotnet\"` exports it with .NET). The C it was made from is kept in {}",
            self.marked.join(", "),
            grouped(*bytes),
            grouped(self.game.bytes.len() as u64),
            self.game.widened,
            slashed(&self.built.kept)
        );
        Ok(self.built.files.clone())
    }

    /// What the player reads in place of each C# script, by the script's name: which
    /// script of the library it is, what it is lent and what it keeps. The export ships it
    /// in place of the script's C#, loose or sealed in the game's pack (`copy_game`).
    #[cfg(feature = "dotnet")]
    pub(super) fn described(&self) -> Vec<(String, String)> {
        self.marked.iter().cloned().zip(self.game.descriptions.iter().cloned()).collect()
    }

    /// What is compiled into the game's library that is not the game's own, for its
    /// `licences.txt`: wasm2c's text in the C it writes, simde's header, .NET's seeded
    /// `Random` when the game's C# makes one, its sort when it sorts and musl's maths when it
    /// asks a sine.
    #[cfg(feature = "dotnet")]
    pub(super) fn libraries(&self) -> Vec<super::licences::Library> {
        use frost_script::fusion_machine::{SIMDE_LICENCE, WASM2C, WASM2C_LICENCE};
        let library = |name: String, about: [&str; 3], text: &str| super::licences::Library {
            name,
            about: about.map(str::to_owned).to_vec(),
            texts: vec![("LICENSE".to_owned(), text.to_owned())],
        };
        let mut libraries = vec![
            library(
                format!("wasm2c {WASM2C} (WABT)"),
                [
                    "licence: Apache-2.0",
                    "source: https://github.com/WebAssembly/wabt",
                    "not in the player: in the library of this game's own code, which Fusion compiled from its C#; the C that code was compiled from was written by wasm2c and begins with wasm2c's own text",
                ],
                WASM2C_LICENCE,
            ),
            library(
                "simde 0.8.2".to_owned(),
                [
                    "licence: MIT",
                    "source: https://github.com/simd-everywhere/simde",
                    "not in the player: in the library of this game's own code, whose loops over four rows at a time are compiled with simde's header",
                ],
                SIMDE_LICENCE,
            ),
        ];
        if self.game.random {
            libraries.push(library(
                ".NET's seeded Random".to_owned(),
                [
                    "licence: MIT",
                    "source: https://github.com/dotnet/runtime",
                    "not in the player: in the library of this game's own code, whose `new Random(seed)` Fusion compiled after .NET's own algorithm",
                ],
                frost_script::fusion::RANDOM_LICENCE,
            ));
        }
        if self.game.sorts {
            libraries.push(library(
                ".NET's sort".to_owned(),
                [
                    "licence: MIT",
                    "source: https://github.com/dotnet/runtime",
                    "not in the player: in the library of this game's own code, whose `Sort` of a list or an array Fusion compiled after .NET's own algorithm",
                ],
                frost_script::fusion::RANDOM_LICENCE,
            ));
        }
        if self.game.maths {
            libraries.push(super::licences::musl());
        }
        libraries
    }

    #[cfg(not(feature = "dotnet"))]
    pub(super) fn place(&self, _: &Session, _: &Path) -> Result<Vec<(String, u64)>, RunError> {
        let _ = &self.staged;
        Ok(Vec::new())
    }

    #[cfg(not(feature = "dotnet"))]
    pub(super) fn described(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    #[cfg(not(feature = "dotnet"))]
    pub(super) fn libraries(&self) -> Vec<super::licences::Library> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_route_fusion_declined_is_said_once_with_why_and_what_dotnet_took() {
        assert_eq!(super::declined(), None);
        *super::DECLINED.lock().unwrap() = Some(("wasm2c is not on this machine".to_owned(), 41.25));
        assert_eq!(
            super::declined().unwrap(),
            "Fusion did not compile this game's C# (wasm2c is not on this machine); .NET compiled it ahead of time instead, which took 41.2 s of this export"
        );
        // Said once: the export's last line, not the next one's.
        assert_eq!(super::declined(), None);
        // And what .NET kept from before took nothing to say in seconds.
        *super::DECLINED.lock().unwrap() = Some(("why".to_owned(), 0.01));
        assert!(super::declined().unwrap().ends_with("instead, its library kept from an export before"));
    }
}
