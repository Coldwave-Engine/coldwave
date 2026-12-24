//! Building a player from the checkout, for `frost export`: the `cargo` command, the
//! build folders exports at once build in side by side, and the players kept from
//! earlier builds, each under a key of everything it was built from (`key.rs`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::key::Key;
use super::{mobile, profile, symbols, TARGET};
use crate::players::Kept;
use crate::run::RunError;

/// Why a player is about to be built in a build folder, or `None` when the last build
/// there was of these inputs and nothing will be. `last` is what that build left behind:
/// its key (`of` is this one's) and its features, or nothing. Other features are another
/// key too, and are what is said.
pub(super) fn why_built(last: &str, of: &str, features: &str) -> Option<String> {
    let Some((was, had)) = last.split_once(' ') else {
        return Some("it has not been built here before".to_owned());
    };
    let (had, has): (Vec<&str>, Vec<&str>) = (had.split(',').collect(), features.split(',').collect());
    let more: Vec<&str> = has.iter().filter(|part| !had.contains(part)).copied().collect();
    let less: Vec<&str> = had.iter().filter(|part| !has.contains(part)).copied().collect();
    match (more.is_empty(), less.is_empty()) {
        (true, true) if was == of => None,
        (true, true) => Some("the engine has changed since it was built".to_owned()),
        (false, _) => Some(format!("this game uses what the last one exported did not: {}", more.join(", "))),
        (true, false) => Some(format!("this game does not use what the last one did: {}", less.join(", "))),
    }
}

/// Says what is about to be built and why it may take a minute: `cargo` prints nothing
/// while it works. `stamp` is the file the last build in this build folder left, and `of`
/// the key of the player wanted now.
fn announce(kind: &str, of: &str, features: &str, stamp: &Path) {
    let last = fs::read_to_string(stamp).unwrap_or_default();
    match why_built(&last, of, features) {
        None => eprintln!("the {kind} player ({features}) is built already"),
        Some(why) => eprintln!(
            "building the {kind} player ({features}): {why}. This compiles the engine and can take a minute or more; an export after it reuses what is built."
        ),
    }
}

/// What the WebGL2 player is built with besides: the crate that reads the shaders at level 2.
/// Its page translates every shader on one thread before its first picture: of a large 3D game
/// that came after 2.8 s where it took 3.45 (two runs each in turn, M4 Max, load 15 to 21),
/// for 93 kB of its download with gzip. A native player would be 430 kB larger for a wait
/// nobody has, and a WebGPU page has no such crate. `scripts/release` says the same.
const FAST_SHADERS: &str = "profile.ship.package.naga.opt-level=2";

/// Builds one kind of player with its profile ([`profile`]) from the checkout at `root` and
/// returns the folder its files are in. `same` is whether that checkout is the source
/// this `frost` was built from. `target` is the target to build for, or `None` for this
/// system; `kind` names the build in messages and `features` are its Cargo features,
/// the graphics backend first.
///
/// A player of the same inputs that was built before is copied, not built: by this
/// checkout or another on this machine, whatever was exported between (`key.rs` says
/// what the inputs are and why that is sound; `players.rs` keeps them). Else it is built
/// in a build folder of the kind's own (two kinds in one folder would write the same file
/// names and link again on every export), one export at a time in each of [`AT_ONCE`]
/// folders; two exports that want the same player take turns before that, and the second
/// finds the first one's kept.
pub(super) fn build_player(
    features: &str,
    (root, same): (&Path, bool),
    kind: &'static str,
    target: Option<&str>,
) -> Result<PathBuf, RunError> {
    let base = build_folder(root);
    let android = target.is_some_and(|target| target.ends_with("-android"));
    // A phone's player is built with its symbol table, which the export keeps beside the
    // app and strips from it (`symbols.rs`): the variables that do so are in its key.
    let phone = android || target.is_some_and(|target| target.contains("-apple-ios"));
    let files: Vec<String> = match target {
        Some(TARGET) => vec!["frost_player.js".to_owned(), "frost_player.wasm".to_owned()],
        // Android loads the player as a library (`crates/frost_player/src/lib.rs`).
        Some(_) if android => vec![mobile::LIBRARY.to_owned()],
        Some(_) => vec!["frost_player".to_owned()],
        None => vec![format!("frost_player{}", std::env::consts::EXE_SUFFIX)],
    };
    let mut cargo = Command::new("cargo");
    match android {
        true => cargo.current_dir(root).args([
            "rustc",
            "-q",
            "-p",
            "frost_player",
            "--lib",
            "--crate-type",
            "cdylib",
        ]),
        false => cargo.current_dir(root).args(["build", "-q", "-p", "frost_player"]),
    };
    let profile = profile(features);
    cargo.args(["--profile", profile]);
    if android {
        cargo.envs(mobile::ndk_env()?);
    }
    if phone {
        cargo.envs(symbols::ENV);
    }
    if target.is_some_and(|target| target.contains("-apple-ios")) {
        cargo.envs(mobile::ios_env());
    }
    cargo.args(["--no-default-features", "--features", features]);
    let neutral = features.split(',').any(|feature| feature == "neutral");
    let threaded = features.split(',').any(|feature| feature == "threads");
    // The flags a target is given by the export itself (Android's linking): the variable
    // set below takes the place of a target's own, so they go into it.
    let own =
        target.map(|target| format!("CARGO_TARGET_{}_RUSTFLAGS", target.replace('-', "_").to_uppercase()));
    let own = cargo.get_envs().find(|(name, _)| own.as_deref().is_some_and(|own| *name == own));
    let own = own.and_then(|(_, value)| value).map(|value| value.to_string_lossy().into_owned());
    let remap = remapped(root);
    cargo.env("CARGO_ENCODED_RUSTFLAGS", flags(root, own.as_deref(), &remap, neutral, threaded));
    // And the C and C++ the build scripts compile (Luau, Box2D, Jolt, stb, Basis), whose
    // asserts name their files: `cc` adds these variables to every compile, a target's own
    // (`.cargo/config.toml`'s for the web) beside them.
    for name in ["CFLAGS", "CXXFLAGS"] {
        let set = std::env::var(name).unwrap_or_default();
        // A folder with a space cannot be said in them: `cc` splits them at spaces.
        let whole = remap.iter().filter(|(from, _)| !from.contains(char::is_whitespace));
        let maps = whole.map(|(from, to)| format!("-ffile-prefix-map={from}={to}"));
        cargo.env(name, set.split_whitespace().map(str::to_owned).chain(maps).collect::<Vec<_>>().join(" "));
    }
    // A threaded web player (`threads`): Rust's standard library compiled again, with
    // WebAssembly's atomics, which the one rustup gives for the web is not; on the pinned
    // toolchain, which allows it with this variable (the maintainers' word, 11 Dec 2026),
    // for this player alone. `scripts/release` builds its threaded players the same way.
    if threaded {
        let panic = if profile == "ship" { "panic_unwind" } else { "panic_abort" };
        cargo.env("RUSTC_BOOTSTRAP", "1").arg(format!("-Zbuild-std=std,{panic}"));
        // And Luau's C++ with `-pthread` (its objects would refuse the shared memory): the
        // flags `.cargo/config.toml` gives Luau, said again with it, since a variable set
        // here takes the place of the file's (and Luau is built again when they change).
        let config = fs::read_to_string(root.join(".cargo/config.toml")).unwrap_or_default();
        let luau = configured(&config, LUAU_CXXFLAGS).unwrap_or_default();
        cargo.env(LUAU_CXXFLAGS, format!("{luau} -pthread"));
    }
    if let Some(target) = target {
        cargo.args(["--target", target]);
    }
    if target == Some(TARGET) && features.split(',').any(|feature| feature == "wgpu") {
        cargo.args(["--config", FAST_SHADERS]);
    }
    // What each build script read is in what `cargo` prints so (`Key::covers`).
    cargo.args(["--message-format", "json-render-diagnostics"]);
    // Not with `--any-engine` over a checkout of another source: its players are not ours
    // to keep, nor is a kept one this checkout's.
    let key = match same.then(|| Key::of(root, &cargo, features, target)) {
        Some(Ok(key)) => Some(key),
        Some(Err(why)) => {
            eprintln!("frost export: warning: the {kind} player is built and not kept: what it is built from could not be read ({})", why.trim_end());
            None
        }
        None => None,
    };
    let kept = Kept::of(root, &base);
    let _one = key.as_ref().and_then(|key| kept.turn(kind, key.as_str()));
    if let Some(found) = key.as_ref().and_then(|key| kept.find(kind, key.as_str(), &files)) {
        eprintln!("the {kind} player ({features}) is kept from an earlier build: nothing is built");
        return Ok(found);
    }
    // One export at a time builds in each of a kind's folders. Held until this returns; not
    // being able to take a turn only loses that guard.
    let (_turn, folder) = turn(&base, kind);
    let stamp = folder.join("frost-built.txt");
    // What the folder last built is told by its key, or by this `frost`'s source with none.
    let of = key.as_ref().map_or(env!("FROST_SOURCE"), Key::as_str);
    announce(kind, of, features, &stamp);
    cargo.arg("--target-dir").arg(&folder);
    let cargo = cargo
        .output()
        .map_err(|error| RunError::Build { build: kind, output: format!("cargo did not start: {error}") })?;
    if !cargo.status.success() {
        let output = String::from_utf8_lossy(&cargo.stderr).into_owned();
        return Err(RunError::Build { build: kind, output });
    }
    // What was built, for the next export's first line. Not being able to keep it only
    // costs that line its reason.
    let _ = fs::write(&stamp, format!("{of} {features}"));
    let built = target.map_or(folder.clone(), |target| folder.join(target)).join(profile);
    let Some(key) = key else { return Ok(built) };
    // Kept only when the build read nothing its key does not hold: a player under a key
    // that a change to such a file would leave as it is would be found stale one day.
    let depfile = built.join(if android { "libfrost_player.d" } else { "frost_player.d" });
    if let Err(file) = key.covers(&depfile, &String::from_utf8_lossy(&cargo.stdout), &folder) {
        eprintln!("frost export: warning: the {kind} player is not kept, and is built again by the next export: it was built from {file}, which its key does not hold (crates/frost_cli/src/export/key.rs).");
        return Ok(built);
    }
    if !key.holds() {
        eprintln!("frost export: warning: the {kind} player is not kept, and is built again by the next export: a file it is built from changed while it was built.");
        return Ok(built);
    }
    // Not being able to keep it costs the next export of another game a build.
    Ok(kept.keep(kind, key.as_str(), features, &built, &files).unwrap_or(built))
}

/// The build folder of the checkout at `root`.
fn build_folder(root: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from)
}

/// The variable whose flags `luau0-src` builds Luau with.
const LUAU_CXXFLAGS: &str = "LUAU_CXXFLAGS";

/// What `.cargo/config.toml`, whose text is `config`, sets the variable `name` to in its
/// `[env]` table: a line `NAME = "VALUE"`.
fn configured(config: &str, name: &str) -> Option<String> {
    let table = config.split("\n[").find_map(|table| table.strip_prefix("env]"))?;
    table.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        let value = value.trim().strip_prefix('"')?.strip_suffix('"')?;
        (key.trim() == name).then(|| value.to_owned())
    })
}

/// The folders of this machine a player's paths start with, each with the short name it
/// is written with in the player: the home folder (`home`), cargo's (`cargo`: the crates
/// from the registry, `cargo/registry/src/index.crates.io-…/toml-1.2.2/src/de.rs`) and the
/// source of Rust's own library (`rust/library/std/src/thread/local.rs`, where a generic
/// of the standard library compiled into the player names it). Without them a player
/// holds the name of whoever built it, thousands of times, in the file names of panics
/// and of C's asserts, and every export publishes it. The engine's own crates are built
/// from paths below the checkout (`crates/frost_remote/src/game.rs`) and need none. From
/// the widest to the narrowest: rustc takes the last that fits, a C compiler the longest.
/// No folder of the checkout is among them, so a player built in one worktree is the
/// player another builds (`key.rs`).
fn remapped(root: &Path) -> Vec<(String, &'static str)> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
    let cargo =
        std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| Some(home.clone()?.join(".cargo")));
    let rust = super::key::sysroot(root).map(|sysroot| sysroot.join("lib/rustlib/src/rust"));
    [(home, "home"), (cargo, "cargo"), (rust, "rust")]
        .into_iter()
        .filter_map(|(folder, to)| Some((folder?.to_string_lossy().into_owned(), to)))
        .filter(|(folder, _)| !folder.is_empty() && folder != "/")
        .collect()
}

/// The compiler's flags for a player: those the person set in `RUSTFLAGS`, then the
/// target's own the export sets (`own`), then this machine's folders written short
/// (`remap`, [`remapped`]); and for a player that is to carry none of the engine's names
/// (`neutral`), or that is threaded (`threaded`), what that asks.
///
/// Neutral: where a panic says it happened is a path in the source,
/// `crates/frost_remote/src/game.rs`, and each crate's folder is written there as
/// `engine/remote` and the like. Threaded: WebAssembly's atomics and bulk memory, which a
/// memory shared between threads needs of every part of the program (Emscripten's
/// threads; `frost_platform`'s and `frost_physics`'s build scripts take `-pthread` from
/// this).
fn flags(root: &Path, own: Option<&str>, remap: &[(String, &str)], neutral: bool, threaded: bool) -> String {
    let set = std::env::var("RUSTFLAGS").unwrap_or_default();
    let mut flags: Vec<String> =
        set.split_whitespace().chain(own.unwrap_or_default().split_whitespace()).map(str::to_owned).collect();
    flags.extend(remap.iter().map(|(from, to)| format!("--remap-path-prefix={from}={to}")));
    if threaded {
        flags.push("-Ctarget-feature=+atomics,+bulk-memory".to_owned());
    }
    if !neutral {
        return flags.join("\u{1f}");
    }
    let mut crates: Vec<String> = fs::read_dir(root.join("crates"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    crates.sort();
    for name in &crates {
        if let Some(part) = name.strip_prefix("frost_") {
            flags.push(format!("--remap-path-prefix=crates/{name}=engine/{part}"));
        }
    }
    flags.join("\u{1f}")
}

/// How many players of one kind are built at once, each in a build folder of its own: as
/// many as the gate exports at once (`.config/nextest.toml`). A player is linked whole on
/// one thread (`fat` LTO, one codegen unit), and a gate's fourteen of a browser's had
/// taken turns at one folder, half a minute to a minute each, with cores to spare.
const AT_ONCE: usize = 3;

/// Waits for a turn to build the `kind` of player under the build folder `base`, and gives
/// the build folder it is the turn of: `players/KIND`, or else `players/KIND.1` and on, the
/// first of the [`AT_ONCE`] whose lock (`players/KIND.lock`, `KIND.1.lock`) no export holds,
/// or the first when every one is held. The lock is let go when the file is dropped; `None`
/// when it cannot be taken.
fn turn(base: &Path, kind: &str) -> (Option<fs::File>, PathBuf) {
    let folder = base.join("players");
    let name = |slot: usize| if slot == 0 { kind.to_owned() } else { format!("{kind}.{slot}") };
    if fs::create_dir_all(&folder).is_err() {
        return (None, folder.join(kind));
    }
    let lock = |slot: usize| fs::File::create(folder.join(format!("{}.lock", name(slot)))).ok();
    for slot in 0..AT_ONCE {
        if let Some(file) = lock(slot).filter(|file| file.try_lock().is_ok()) {
            return (Some(file), folder.join(name(slot)));
        }
    }
    (lock(0).filter(|file| file.lock().is_ok()), folder.join(kind))
}
