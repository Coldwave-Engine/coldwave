//! `licences.txt` with an exported game: the engine's own licence and NOTICE, which a game
//! carries because it ships the player (the Coldwave License, condition 4(b) and (e)), then
//! the libraries built into that player, each with the licence its authors give it, and
//! those licences' texts.
//!
//! The list is the player's own, by the parts it was built with: a game without sound has
//! a player without the sound device's crates, and a list without them. It is taken from
//! where the player is:
//!
//! - a player built here, from a checkout: the crates `cargo tree` names for the features
//!   and the target the player was built with (`normal` edges without procedural macros:
//!   what is linked, not what ran while compiling), the crates a build script compiles in
//!   and the sources kept under `crates/` (`scripts/licences/libraries.txt` names both),
//!   each with the licence files of its package, of a package of the same repository, or
//!   of `scripts/licences/`;
//! - a player that came with a downloaded `frost`: the list `scripts/release` wrote beside
//!   it (`players/KIND/licences.txt`) when it built that player, by the same rule, and the
//!   texts it gathered into the download's `licences/`.
//!
//! What the toolchain compiles in besides the crates is listed too, by the player's target
//! ([`runtimes`]): the Rust standard library in every player, Emscripten's runtime with its
//! C and C++ libraries on the web, the NDK's C++ library on Android. A desktop's and an
//! iPhone's C and C++ libraries are the system's own, not shipped. So is .NET's runtime,
//! compiled into a game's C# ahead of time for a desktop or a phone ([`dotnet`]); on the
//! web it is files beside the player (`dotnet/`), listed with the two texts it is published
//! with (`csharp.rs`'s `ship_web`). A text that many libraries share is written once.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::run::RunError;

/// The file's name, in an export or inside an app.
pub(crate) const FILE: &str = "licences.txt";
/// What is built in besides the crates, and where the texts kept for crates are.
const TABLE: &str = include_str!("../../../../scripts/licences/libraries.txt");
/// The engine's own licence and NOTICE, the file's first two texts.
const OWN: [(&str, &str); 2] =
    [("LICENSE", include_str!("../../../../LICENSE")), ("NOTICE", include_str!("../../../../NOTICE"))];
/// A text kept in `scripts/licences/`, built into `frost` so a download writes it too.
macro_rules! kept {
    ($file:literal) => {
        (
            $file.rsplit('/').next().unwrap_or($file),
            include_str!(concat!("../../../../scripts/licences/", $file)),
        )
    };
}
/// How a licence file's name starts, in capitals: what `scripts/release` takes too.
const NAMED: [&str; 5] = ["LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE"];

/// One library of a player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Library {
    /// Its name, and its version when it is a crate: `adler2 2.0.1`.
    pub(crate) name: String,
    /// What is said of it, a line each: its licence and where it comes from.
    pub(crate) about: Vec<String>,
    /// Its licence files: each one's name and text.
    pub(crate) texts: Vec<(String, String)>,
}

/// The table's lines of one kind, each as its words after the kind.
fn rows(kind: &str) -> impl Iterator<Item = Vec<&'static str>> + '_ {
    TABLE.lines().filter_map(move |line| {
        let mut words = line.split('#').next()?.split_whitespace();
        (words.next()? == kind).then(|| words.collect())
    })
}

/// The licence files in `folder`, in name order: each one's name and text.
fn texts_in(folder: &Path) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let named = NAMED.iter().any(|start| name.to_uppercase().starts_with(start));
            let text = named.then(|| fs::read(entry.path()).ok()).flatten()?;
            Some((name, String::from_utf8_lossy(&text).into_owned()))
        })
        .collect();
    found.sort();
    found
}

/// A crate of a player, as `cargo tree` names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Built {
    pub(super) name: String,
    version: String,
    /// The features it is built with.
    features: Vec<String>,
    licence: String,
    repository: String,
    /// Whether it is one of the engine's own, in the checkout.
    pub(super) own: bool,
    /// The commit of a crate taken from a git repository, as its address ends (`#6cba6f7f`).
    commit: Option<String>,
}

/// Reads what `cargo tree --prefix none --format '{p}\t{f}\t{l}\t{r}'` printed: each crate
/// once, in name order.
fn read_tree(printed: &str) -> Vec<Built> {
    let mut crates = BTreeMap::new();
    for line in printed.lines() {
        // A crate printed before ends in ` (*)`.
        let mut fields = line.trim_end().trim_end_matches(" (*)").split('\t');
        let mut package = fields.next().unwrap_or_default().split_whitespace();
        let (Some(name), Some(version)) = (package.next(), package.next()) else { continue };
        let Some(version) = version.strip_prefix('v') else { continue };
        let mut field = || fields.next().unwrap_or_default().trim().to_owned();
        // The path of a crate of the checkout follows its version, in brackets. So does
        // the address of a crate taken from a git repository, which is not ours.
        let more = package.next().filter(|more| more.starts_with('('));
        let built = Built {
            name: name.to_owned(),
            version: version.to_owned(),
            own: more.is_some_and(|more| !more.contains("://")),
            commit: more.filter(|more| more.contains("://")).and_then(|more| {
                Some(more.trim_end_matches(')').rsplit_once('#')?.1.to_owned())
                    .filter(|commit| !commit.is_empty())
            }),
            features: field().split(',').filter(|feature| !feature.is_empty()).map(str::to_owned).collect(),
            licence: field(),
            repository: field(),
        };
        crates.insert((built.name.clone(), built.version.clone()), built);
    }
    crates.into_values().collect()
}

/// A repository as `host/owner/name`, in small letters: how the table names one.
fn repository(address: &str) -> String {
    let address = address.to_lowercase();
    let address = address.split("://").last().unwrap_or_default();
    let address = address.trim_end_matches('/').trim_end_matches(".git");
    address.split('/').take(3).collect::<Vec<_>>().join("/")
}

/// Runs `cargo tree` in the checkout for a player of these features and this target,
/// along the `edges`, and reads what it names.
pub(super) fn tree(
    root: &Path,
    features: &str,
    target: Option<&str>,
    edges: &str,
) -> Result<Vec<Built>, String> {
    let mut cargo = Command::new("cargo");
    cargo.current_dir(root).args(["tree", "-q", "--locked", "--prefix", "none", "-p", "frost_player"]);
    cargo.args(["--edges", edges, "--format", "{p}\t{f}\t{l}\t{r}"]);
    cargo.args(["--no-default-features", "--features", features]);
    if let Some(target) = target {
        cargo.args(["--target", target]);
    }
    let output = cargo.output().map_err(|error| format!("cargo did not start: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    Ok(read_tree(&String::from_utf8_lossy(&output.stdout)))
}

/// Cargo's home: `CARGO_HOME`, or `.cargo` in the person's.
fn cargo_home() -> Option<PathBuf> {
    std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
        Some(PathBuf::from(home).join(".cargo"))
    })
}

/// The folders in `folder`, none when it cannot be read.
fn folders_in(folder: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
}

/// Where Cargo, its home at `home`, put the source of a crate: unpacked from a registry
/// (`registry/src/*/NAME-VERSION`), or, for a crate taken from a git repository, checked
/// out at its commit (`git/checkouts/*/COMMIT`, in the folder whose `Cargo.toml` is that
/// crate's, at most two folders down). A git crate is never looked for in a registry,
/// where a release of the same name and version may be another source, or none.
fn source_folder(home: &Path, built: &Built) -> Option<PathBuf> {
    let Some(commit) = &built.commit else {
        let folder = format!("{}-{}", built.name, built.version);
        return folders_in(&home.join("registry/src"))
            .map(|registry| registry.join(&folder))
            .find(|f| f.is_dir());
    };
    // Cargo names a checkout by the commit's first letters, as many as git gives.
    let at = |name: &str| name.len() >= 7 && (commit.starts_with(name) || name.starts_with(commit.as_str()));
    let checkouts = folders_in(&home.join("git/checkouts")).flat_map(|repository| folders_in(&repository));
    let mut checked =
        checkouts.filter(|checkout| checkout.file_name().is_some_and(|name| at(&name.to_string_lossy())));
    checked.find_map(|checkout| {
        let below = folders_in(&checkout)
            .flat_map(|folder| std::iter::once(folder.clone()).chain(folders_in(&folder)));
        std::iter::once(checkout.clone()).chain(below).find(|folder| manifest_names(folder, &built.name))
    })
}

/// Whether the `Cargo.toml` in `folder` is the package `name`'s: the first `name` of its
/// `[package]` table.
fn manifest_names(folder: &Path, name: &str) -> bool {
    let Ok(text) = fs::read_to_string(folder.join("Cargo.toml")) else { return false };
    let lines = text.lines().map(str::trim).skip_while(|line| *line != "[package]").skip(1);
    let said = lines.take_while(|line| !line.starts_with('[')).find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "name").then(|| value.trim().trim_matches('"').to_owned())
    });
    said.as_deref() == Some(name)
}

/// The libraries of a player built from the checkout at `root` with `features` for
/// `target` (`None`: this system), in name order, the crates first. A crate with no
/// licence text anywhere is listed all the same, and says so. The error is what `cargo`
/// said when it could not name the crates.
pub(crate) fn built(root: &Path, features: &str, target: Option<&str>) -> Result<Vec<Library>, String> {
    let mut crates = tree(root, features, target, "normal,no-proc-macro")?;
    // What a build script compiles in is a build dependency of the crate that does.
    let compiled: Vec<&str> = rows("compiled").filter_map(|words| words.first().copied()).collect();
    let with_build = tree(root, features, target, "normal,build,no-proc-macro")?;
    crates.extend(with_build.into_iter().filter(|built| compiled.contains(&built.name.as_str())));
    crates.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    let home = cargo_home();
    let package = |built: &Built| source_folder(home.as_deref()?, built);
    let mut libraries = Vec::new();
    for built in crates.iter().filter(|built| !built.own) {
        let from = repository(&built.repository);
        let mut texts = package(built).map(|folder| texts_in(&folder)).unwrap_or_default();
        if texts.is_empty() && !from.is_empty() {
            // Another crate of the same repository that is built in too, the newest first.
            let same =
                crates.iter().rev().filter(|other| !other.own && repository(&other.repository) == from);
            texts = same
                .filter_map(package)
                .map(|folder| texts_in(&folder))
                .find(|texts| !texts.is_empty())
                .unwrap_or_default();
        }
        if texts.is_empty() {
            let kept = rows("kept").find(|words| words.first() == Some(&from.as_str()));
            let kept = kept.and_then(|words| words.get(1).copied());
            texts =
                kept.map(|folder| texts_in(&root.join("scripts/licences").join(folder))).unwrap_or_default();
        }
        let mut about = vec![format!("licence: {}", or(&built.licence, "see its texts"))];
        about.push(format!("source: {}", or(&built.repository, "crates.io")));
        if texts.is_empty() {
            about.push("no licence text was found for it on the machine that exported this game".to_owned());
        }
        libraries.push(Library { name: format!("{} {}", built.name, built.version), about, texts });
    }
    for words in rows("vendored") {
        let [folder, of, feature, name @ ..] = words.as_slice() else { continue };
        let has = crates.iter().any(|built| {
            built.own
                && built.name == *of
                && (*feature == "-" || built.features.iter().any(|had| had == feature))
        });
        let texts = texts_in(&root.join("crates").join(of).join(folder));
        if has && !texts.is_empty() {
            libraries.push(Library { name: name.join(" "), about: Vec::new(), texts });
        }
    }
    Ok(libraries)
}

/// A library whose texts are kept in `scripts/licences/`.
fn library<const N: usize>(name: &str, about: [&str; N], texts: &[(&str, &str)]) -> Library {
    Library {
        name: name.to_owned(),
        about: about.map(str::to_owned).to_vec(),
        texts: texts.iter().map(|(file, text)| ((*file).to_owned(), (*text).to_owned())).collect(),
    }
}

/// What the toolchain compiles into a player for `target` (`None`: this system) besides
/// the crates: the Rust standard library always; on the web Emscripten's runtime, its C
/// library (musl) and LLVM's C++ library; on Android the NDK's C++ library, which the
/// player links statically (`CXXSTDLIB_aarch64_linux_android=c++_static`). The texts
/// are the projects' own: Rust's at 1.99.1, Emscripten's at 7.0.1, LLVM's libc++ and
/// libc++abi as Emscripten carries them (the NDK's libc++ is LLVM's under the same).
pub(crate) fn runtimes(target: Option<&str>) -> Vec<Library> {
    let target = target.unwrap_or_default();
    let mut libraries = vec![library(
        "The Rust standard library",
        ["licence: Apache-2.0 OR MIT", "source: https://github.com/rust-lang/rust"],
        &[kept!("rust-std/NOTICE"), kept!("rust-std/LICENSE-APACHE"), kept!("rust-std/LICENSE-MIT")],
    )];
    let cxx = || {
        library(
            "libc++ and libc++abi (LLVM)",
            ["licence: Apache-2.0 WITH LLVM-exception", "source: https://github.com/llvm/llvm-project"],
            &[kept!("libcxx/LICENSE.TXT"), kept!("libcxx/LICENSE-LIBCXXABI.TXT")],
        )
    };
    if target.contains("emscripten") {
        libraries.push(library(
            "Emscripten's runtime",
            ["licence: MIT OR NCSA", "source: https://github.com/emscripten-core/emscripten"],
            &[kept!("emscripten/LICENSE")],
        ));
        libraries.push(library(
            "musl, Emscripten's C library",
            ["licence: MIT", "source: https://musl.libc.org"],
            &[kept!("emscripten/LICENSE-MUSL")],
        ));
        libraries.push(cxx());
    } else if target.contains("android") {
        libraries.push(cxx());
    }
    libraries
}

/// .NET's runtime, compiled with a game's C# ahead of time into its library for a desktop
/// or a phone (Native AOT): its licence, and the notices of what it is built from, as the
/// compiler's package publishes them (`Microsoft.DotNet.ILCompiler` 11.0.0).
pub(crate) fn dotnet() -> Library {
    library(
        ".NET's runtime",
        ["licence: MIT", "source: https://github.com/dotnet/runtime"],
        &[kept!("dotnet/LICENSE.TXT"), kept!("dotnet/THIRD-PARTY-NOTICES.TXT")],
    )
}

/// musl's maths, which a game's C# that asks a sine, an exponential or a power is compiled
/// with, in its own library (`frost_script`'s `dotnet/lib/Musl.cs`: musl's routines in C#,
/// under .NET ahead of time and as Fusion's machine code alike), with musl's licence.
pub(crate) fn musl() -> Library {
    library(
        "musl's maths",
        [
            "licence: MIT",
            "source: https://musl.libc.org",
            "not in the player: in the library of this game's own code, whose sines, exponentials and powers are musl's routines, written in C#",
        ],
        &[("LICENSE", include_str!("../../../frost_script/musl/LICENSE"))],
    )
}

/// `text`, or `other` when it is empty.
fn or<'a>(text: &'a str, other: &'a str) -> &'a str {
    if text.is_empty() {
        other
    } else {
        text
    }
}

/// The libraries of a player that came with a downloaded `frost`, in the folder `player`
/// (`players/KIND`): the list beside it, each name a folder of the download's `licences/`.
/// `None` when the player came with no list.
pub(crate) fn shipped(player: &Path) -> Option<Vec<Library>> {
    let listed = fs::read_to_string(player.join(FILE)).ok()?;
    // Beside `frost`; players fetched into the cache have theirs there too.
    let texts = Some(player.parent()?.parent()?.join("licences")).filter(|texts| texts.is_dir());
    let texts = texts.or_else(|| crate::players::beside("licences"))?;
    let mut libraries = Vec::new();
    for folder in listed.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let mut texts = texts_in(&texts.join(folder));
        // What the release wrote of it: its name, then its licence and its source.
        let said = texts.iter().position(|(name, _)| name == "licence.txt").map(|at| texts.remove(at).1);
        let mut said = said.as_deref().unwrap_or(folder).lines().map(str::to_owned);
        let name = said.next().unwrap_or_else(|| folder.to_owned());
        let about =
            said.filter(|line| line.starts_with("licence: ") || line.starts_with("source: ")).collect();
        libraries.push(Library { name, about, texts });
    }
    Some(libraries)
}

/// The file's text for an export's players: each player's name in the export (empty for
/// an export with one player) and its libraries.
pub(crate) fn text(players: &[(&'static str, Vec<Library>)]) -> String {
    let mut libraries: BTreeMap<&str, (&Library, Vec<&str>)> = BTreeMap::new();
    for (player, list) in players {
        for library in list {
            libraries.entry(&library.name).or_insert((library, Vec::new())).1.push(player);
        }
    }
    let mut out = String::from("The licences of this game's player\n\n");
    out += "This game is made with Coldwave, and the program that plays it is Coldwave's player,\n\
            licensed under the Coldwave License, Version 1.0: text 1, with Coldwave's NOTICE,\n\
            text 2. The licence lets anyone make, sell and share a game made with Coldwave.\n\n";
    out += "The player is also built from the libraries listed here. Each is listed with the\n\
            licence its authors give it and where it comes from. The texts of those licences\n\
            follow the list, each written once and numbered; a library names its texts by those\n\
            numbers.\n\n";
    out += "The list has what the compilers build in too: the Rust standard library, and the\n\
            C and C++ libraries where the player carries them (on the web and on Android); on\n\
            a desktop and an iPhone those are the system's own.\n";
    if players.len() > 1 {
        let names: Vec<&str> = players.iter().map(|(name, _)| *name).collect();
        out += &format!(
            "\nThis export has {} players ({}), and a browser takes one of them. A library that\n\
             is not in all of them names the ones it is in.\n",
            players.len(),
            names.join(", ")
        );
    }
    out += &format!("\n{} libraries\n", libraries.len());
    // Each different text once, numbered in the order the list first names it.
    let mut numbered: Vec<&str> = OWN.iter().map(|(_, text)| text.trim()).collect();
    for (library, inside) in libraries.values() {
        out += &format!("\n{}\n", library.name);
        for line in &library.about {
            out += &format!("  {line}\n");
        }
        if inside.len() < players.len() {
            out += &format!("  in: {} only\n", inside.join(", "));
        }
        let mut named = Vec::new();
        for (file, text) in &library.texts {
            let text = text.trim();
            let found = numbered.iter().position(|had| same(had, text));
            let number = found.unwrap_or_else(|| {
                numbered.push(text);
                numbered.len() - 1
            });
            named.push(format!("{} ({file})", number + 1));
        }
        if !named.is_empty() {
            out += &format!("  texts: {}\n", named.join(", "));
        }
    }
    for (at, text) in numbered.iter().enumerate() {
        out += &format!("\n\n======== text {} ========\n\n", at + 1);
        for line in text.lines() {
            out += line.trim_end();
            out.push('\n');
        }
    }
    out
}

/// Writes the file into `folder` for an export's players (see [`text`]), and gives its
/// name and how many libraries it lists. `csharp` is whether the game's C# is shipped with
/// .NET's runtime compiled in ahead of time (a desktop or a phone), which adds [`dotnet`].
/// A player with no list (`None`) leaves the export without the file: half a list would
/// read as the whole of it.
pub(crate) fn write(
    folder: &Path,
    players: &[(&'static str, Option<Vec<Library>>)],
    csharp: bool,
) -> Result<Option<(String, usize)>, RunError> {
    let mut listed = Vec::new();
    for (name, libraries) in players {
        let Some(libraries) = libraries else { return Ok(None) };
        for library in libraries.iter().filter(|library| library.texts.is_empty()) {
            eprintln!(
                "frost export: warning: no licence text was found for {}, which is in the player; {FILE} names it without one",
                library.name
            );
        }
        let mut libraries = libraries.clone();
        if csharp {
            libraries.push(dotnet());
            libraries.push(musl());
        }
        listed.push((*name, libraries));
    }
    let mut names: Vec<&str> =
        listed.iter().flat_map(|(_, list)| list).map(|library| library.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    let file = folder.join(FILE);
    fs::create_dir_all(folder)
        .and_then(|()| fs::write(&file, text(&listed)))
        .map_err(|error| RunError::Write { path: file, reason: error.to_string() })?;
    Ok(Some((FILE.to_owned(), names.len())))
}

/// Whether two texts are the same but for how their lines end.
fn same(a: &str, b: &str) -> bool {
    a == b || a.lines().map(str::trim_end).eq(b.lines().map(str::trim_end))
}

#[cfg(test)]
#[path = "licences_tests.rs"]
mod tests;
