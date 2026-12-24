//! The key a player built from a checkout is kept under: one number for everything that
//! player is built from, so that a player whose inputs did not change is not built again,
//! by this checkout or by another worktree of it on the same machine (`players.rs`'s
//! [`Kept`](crate::players::Kept)).
//!
//! WHAT THE KEY HOLDS. The `cargo` command that builds the player, word for word but for
//! the build folder (the profile, the features, the target, and each variable the export
//! sets for it); the compilers (`rustc -vV`, and `emcc --version` for a browser's player
//! or `cc --version` for this system's and an iPhone's); the variables a build reads from
//! whoever runs it ([`INHERITED`]); and the path and bytes of every file the build can
//! read: [`ROOT`]'s four, and of each crate of the checkout that `cargo tree` names for
//! this player's features and target (normal and build edges, procedural macros too) its
//! whole folder but what `engine_source::left_out` names, with what [`OUTSIDE`] says it reads elsewhere.
//!
//! WHY A KEPT PLAYER IS THE ONE A BUILD WOULD MAKE. A build is a function of its command,
//! its tools, its environment and the files it reads. The first three are in the key as
//! far as the lists above go. The files are held to what the build itself says it read,
//! every time one is made ([`Key::covers`]): `cargo` writes each source file `rustc`
//! opened for the player and its crates beside the player (`frost_player.d`), and each
//! path a build script asked to be watched in that script's `output`; a player is kept
//! only when every one of those is a file the key folded, and is otherwise handed over
//! and not kept, with a warning that names the file. So a crate that starts to read a
//! file the key does not hold cannot put a player under a key that the file's next change
//! would leave as it is. And the files are folded again once the build is done
//! ([`Key::holds`]): a player built while a file changed under it is of neither key, and
//! is not kept. A crate outside the player's graph, a test and a document are not read by
//! its build and are not in its key: changing them keeps the player.
//!
//! WHAT IT TAKES ON TRUST. The crates from the registry are what `Cargo.lock` pins. A
//! build script reads nothing outside its crate's folder that it does not ask `cargo` to
//! watch (the C and C++ a script compiles is in its crate's folder, which is folded
//! whole). The system's own SDK and linker are those the compiler's version names, and
//! so is the source of Rust's own library under the compiler's folder (its `sysroot`),
//! which a threaded web player compiles again and whose build scripts watch their files
//! there: those are held by the compiler's version, not folded. A
//! variable not in [`INHERITED`] changes no player. Each file is folded as its length and
//! `frost_assets`' 128-bit fingerprint of its bytes (two files not made to share one do so
//! about once in 2^128; SHA-256 of the engine's source took 0.6 s of every export in a
//! build that is not optimised), and the key is 128 bits of the SHA-256 of that list.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use frost_assets::sha256::{fingerprint, sha256};

/// The files at the checkout's top that every build of a player reads: the workspace
/// (with the `ship` profile), the pinned crates, the pinned compiler and the variables
/// `cargo` sets for a build.
const ROOT: [&str; 4] = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo/config.toml"];

/// What a crate of the engine reads outside its own folder when it is built, from the
/// checkout's top: `frost_remote`'s build script reads the change log for the revisions
/// that took a name. [`Key::covers`] refuses to keep a player built from a file that is
/// neither in its crates' folders nor here.
const OUTSIDE: [(&str, &str); 1] = [("frost_remote", "CHANGES.md")];

/// The variables of whoever runs the export that a build reads: the compiler's flags, the
/// C compilers and theirs (each also with the target's name after it), and the system
/// versions a linker is told. A variable of the profile (`CARGO_PROFILE_SHIP_…`) is in the
/// key too. Which Rust compiler is used (`RUSTC`, `RUSTUP_TOOLCHAIN`) is not a variable
/// here: the compiler they pick is asked its version, which is in the key. And a variable
/// that holds exactly what `.cargo/config.toml` sets it to is not said: `cargo` gives a
/// build that value whether or not the variable is set, and the file is in the key. (A
/// test is run by `cargo`, which sets them for it, and a shell is not: both are to find
/// the one player.)
const INHERITED: [&str; 14] = [
    "RUSTFLAGS",
    "CARGO_ENCODED_RUSTFLAGS",
    "CARGO_BUILD_RUSTFLAGS",
    "CC",
    "CXX",
    "AR",
    "CFLAGS",
    "CXXFLAGS",
    "CXXSTDLIB",
    "EMCC_CFLAGS",
    "LUAU_CXXFLAGS",
    "MACOSX_DEPLOYMENT_TARGET",
    "IPHONEOS_DEPLOYMENT_TARGET",
    "SDKROOT",
];

/// One player's key, with the files it folded.
pub(super) struct Key {
    text: String,
    root: PathBuf,
    files: BTreeSet<PathBuf>,
    /// What it was folded from besides the files: the crates, and what the build says.
    crates: Vec<String>,
    said: Vec<String>,
    /// The compiler's own folder, whose files its version in `said` holds.
    sysroot: Option<PathBuf>,
}

/// A path as the file system names it, so that two spellings of one file are one.
fn real(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}

/// Every file under `folder` but what `engine_source` leaves out (a test, which no build
/// of a player reads; what a build or a tool makes beside the source).
fn walk(folder: &Path, files: &mut BTreeSet<PathBuf>) -> Option<()> {
    for entry in std::fs::read_dir(folder).ok()?.flatten() {
        let path = entry.path();
        let is_folder = path.is_dir();
        match is_folder {
            _ if crate::engine_source::left_out(&entry.file_name(), is_folder) => {}
            true => walk(&path, files)?,
            false => {
                files.insert(path);
            }
        }
    }
    Some(())
}

/// The Rust compiler a build in the checkout uses: `RUSTC`, or `rustc` (rustup's, which
/// takes the version `rust-toolchain.toml` pins).
fn rustc() -> String {
    std::env::var("RUSTC").ok().filter(|set| !set.is_empty()).unwrap_or_else(|| "rustc".to_owned())
}

/// The compiler's own folder as it says it (its `sysroot`), for a build in the checkout
/// at `root`, or nothing when it cannot be asked.
pub(super) fn sysroot(root: &Path) -> Option<PathBuf> {
    let said = Command::new(rustc()).current_dir(root).args(["--print", "sysroot"]).output();
    let said = said.ok().filter(|out| out.status.success())?;
    Some(PathBuf::from(String::from_utf8_lossy(&said.stdout).trim()))
}

/// What a program prints when asked its version, or nothing when it is not there to ask.
/// On Windows Emscripten's `emcc` is a `.bat` file, which is started by its whole name.
fn version(root: &Path, program: &str, flag: &str) -> String {
    let ask = |program: &str| Command::new(program).current_dir(root).arg(flag).output();
    let said = ask(program).or_else(|_| ask(&format!("{program}.bat")));
    said.map(|output| String::from_utf8_lossy(&output.stdout).into_owned()).unwrap_or_default()
}

impl Key {
    /// The key of the player the command `cargo` builds from the checkout at `root`, with
    /// `features` for `target` (`None`: this system). `cargo` is the whole command but for
    /// its build folder. The error says what could not be read.
    pub(super) fn of(
        root: &Path,
        cargo: &Command,
        features: &str,
        target: Option<&str>,
    ) -> Result<Self, String> {
        let graph = super::licences::tree(root, features, target, "normal,build")?;
        // The engine's own crates among them: those in the checkout's `crates` (a
        // procedural macro from the registry is printed with a bracket after it too).
        let own =
            |built: &super::licences::Built| built.own && root.join("crates").join(&built.name).is_dir();
        let crates: Vec<String> = graph.into_iter().filter(own).map(|built| built.name).collect();
        let mut said = vec![format!("rustc {}", version(root, &rustc(), "-vV"))];
        let sysroot = sysroot(root).map(|sysroot| real(&sysroot));
        let config = std::fs::read_to_string(root.join(ROOT[3])).unwrap_or_default();
        said.push(match target {
            Some(super::TARGET) => format!("emcc {}", version(root, "emcc", "--version")),
            Some(target) if target.ends_with("-android") => String::new(),
            _ => format!("cc {}", version(root, "cc", "--version")),
        });
        let words = |word: &std::ffi::OsStr| word.to_string_lossy().into_owned();
        said.push(format!("command {}", cargo.get_args().map(words).collect::<Vec<_>>().join("\u{1f}")));
        for (name, value) in cargo.get_envs() {
            said.push(format!("sets {}={:?}", words(name), value.map(words)));
        }
        let suffixes = target.map(|target| [format!("_{target}"), format!("_{}", target.replace('-', "_"))]);
        for name in INHERITED {
            let named = suffixes.iter().flatten().map(|suffix| format!("{name}{suffix}"));
            for name in std::iter::once(name.to_owned()).chain(named) {
                let Some(value) = std::env::var_os(&name) else { continue };
                if !set_by(&config, &name, &value.to_string_lossy()) {
                    said.push(format!("has {name}={}", value.to_string_lossy()));
                }
            }
        }
        let mut profile: Vec<String> = std::env::vars_os()
            .filter(|(name, _)| name.to_string_lossy().starts_with("CARGO_PROFILE_SHIP_"))
            .map(|(name, value)| format!("has {}={}", name.to_string_lossy(), value.to_string_lossy()))
            .collect();
        profile.sort();
        said.extend(profile);
        Ok(Self { sysroot, ..Self::fold(root, &crates, &said)? })
    }

    /// The key of a build that says `said` (its command, tools and variables) over the
    /// crates `crates` of the checkout at `root`: every file is folded by its path from
    /// `root` and its bytes, in path order.
    fn fold(root: &Path, crates: &[String], said: &[String]) -> Result<Self, String> {
        let root = real(root);
        let mut files = BTreeSet::new();
        for name in ROOT {
            files.insert(root.join(name));
        }
        for name in crates {
            let folder = root.join("crates").join(name);
            walk(&folder, &mut files)
                .ok_or_else(|| format!("{} could not be read", folder.to_string_lossy()))?;
            for (_, path) in OUTSIDE.iter().filter(|(reader, _)| reader == name) {
                files.insert(root.join(path));
            }
        }
        let mut text = said.join("\n");
        for file in &files {
            let bytes =
                std::fs::read(file).map_err(|error| format!("{}: {error}", file.to_string_lossy()))?;
            let name = file.strip_prefix(&root).unwrap_or(file).to_string_lossy().replace('\\', "/");
            let (one, two, length) = fingerprint(&bytes);
            text.push_str(&format!("\n{name} {length} {one:016x}{two:016x}"));
        }
        let sum = sha256(text.as_bytes());
        let text = sum.trim_start_matches("sha256:")[..32].to_owned();
        Ok(Self { text, root, files, crates: crates.to_vec(), said: said.to_vec(), sysroot: None })
    }

    /// Whether the same inputs, folded now, are still this key: asked when a build is
    /// done, since a file that changed while it ran went into a player of no one key.
    pub(super) fn holds(&self) -> bool {
        Self::fold(&self.root, &self.crates, &self.said).is_ok_and(|now| now.text == self.text)
    }

    /// The key: 32 hex digits.
    pub(super) fn as_str(&self) -> &str {
        &self.text
    }

    /// Whether every file the build just made in `folder` says it read is one this key
    /// folded: the sources `rustc` opened (`depfile`, which `cargo` writes beside the
    /// player) and what each build script of the checkout's crates asked to be watched
    /// (`messages` is what `cargo build --message-format json` printed). The error is the
    /// first that is not, or why the build's own account could not be read; what the
    /// build made in its own folder is its own, and what is in the compiler's folder is
    /// the compiler's, which its version in the key holds.
    pub(super) fn covers(&self, depfile: &Path, messages: &str, folder: &Path) -> Result<(), String> {
        let folder = real(folder);
        let mut read = sources(depfile)?;
        read.extend(watched(messages)?);
        for path in read {
            let path = real(&path);
            if path.starts_with(&folder) || self.sysroot.as_ref().is_some_and(|own| path.starts_with(own)) {
                continue;
            }
            let mut under = BTreeSet::new();
            let held = match path.is_dir() {
                // A folder is watched with all that is in it, tests too.
                true => {
                    all(&path, &mut under).is_some() && under.iter().all(|file| self.files.contains(file))
                }
                false => self.files.contains(&path),
            };
            if !held || !path.starts_with(&self.root) {
                return Err(frost_platform::slashed(&path));
            }
        }
        Ok(())
    }
}

/// Whether `.cargo/config.toml`, whose text is `config`, sets the variable `name` to
/// `value` for every build: a line of its `[env]` table that is `NAME = "VALUE"`.
fn set_by(config: &str, name: &str, value: &str) -> bool {
    let table = config.split("\n[").find_map(|table| table.strip_prefix("env]")).unwrap_or_default();
    let wanted = format!("\"{value}\"");
    table
        .lines()
        .any(|line| line.split_once('=').is_some_and(|(key, set)| key.trim() == name && set.trim() == wanted))
}

/// Every file under `folder`, whatever its folders are named.
fn all(folder: &Path, files: &mut BTreeSet<PathBuf>) -> Option<()> {
    for entry in std::fs::read_dir(folder).ok()?.flatten() {
        match entry.path() {
            path if path.is_dir() => all(&path, files)?,
            path => {
                files.insert(path);
            }
        }
    }
    Some(())
}

/// The files a dep-info file of `cargo`'s names after its first colon: one line, a space
/// between two paths and `\ ` for a space inside one.
fn sources(depfile: &Path) -> Result<Vec<PathBuf>, String> {
    let text = std::fs::read_to_string(depfile)
        .map_err(|error| format!("{} ({error})", frost_platform::slashed(depfile)))?;
    let mut files = Vec::new();
    for line in text.lines() {
        let Some((_, listed)) = line.split_once(": ") else { continue };
        let mut path = String::new();
        let mut letters = listed.chars().peekable();
        while let Some(letter) = letters.next() {
            match letter {
                '\\' if letters.peek() == Some(&' ') => {
                    path.push(' ');
                    letters.next();
                }
                ' ' => files.extend((!path.is_empty()).then(|| PathBuf::from(std::mem::take(&mut path)))),
                other => path.push(other),
            }
        }
        files.extend((!path.is_empty()).then(|| PathBuf::from(path)));
    }
    match files.is_empty() {
        true => Err(format!("{} names no file", frost_platform::slashed(depfile))),
        false => Ok(files),
    }
}

/// The paths the build scripts of the checkout's own crates asked `cargo` to watch, read
/// from what each printed when it ran (`output`, beside the folder `cargo` says it wrote
/// into). A script that asks for none is watched with its whole crate, which is said as
/// its crate's folder.
fn watched(messages: &str) -> Result<Vec<PathBuf>, String> {
    let mut paths = Vec::new();
    for line in messages.lines().filter(|line| line.contains("\"build-script-executed\"")) {
        let message: serde_json::Value = serde_json::from_str(line).map_err(|error| error.to_string())?;
        let Some(package) = message["package_id"].as_str().and_then(|id| id.strip_prefix("path+file://"))
        else {
            continue;
        };
        let package = package.split('#').next().unwrap_or_default();
        // On Windows `cargo` writes `/C:/work`: the first slash is the address's.
        let package = if cfg!(windows) { package.trim_start_matches('/') } else { package };
        let package = PathBuf::from(package);
        let out = PathBuf::from(message["out_dir"].as_str().unwrap_or_default());
        let output = out.parent().map(|run| run.join("output")).unwrap_or_default();
        let printed = std::fs::read_to_string(&output)
            .map_err(|error| format!("{} ({error})", frost_platform::slashed(&output)))?;
        let asked: Vec<&str> = printed
            .lines()
            .filter_map(|line| {
                line.strip_prefix("cargo:")?.trim_start_matches(':').strip_prefix("rerun-if-changed=")
            })
            .collect();
        match asked.is_empty() {
            true => paths.push(package.clone()),
            false => paths.extend(asked.into_iter().map(|path| package.join(path))),
        }
    }
    Ok(paths)
}

#[cfg(test)]
#[path = "key_tests.rs"]
mod tests;
