//! What each kind of browser downloads from a folder `frost export web` wrote, and the
//! lines that say it.

use std::fs;
use std::io::Write;
use std::path::Path;

use flate2::write::GzEncoder;
use flate2::Compression;
use frost_platform::Sizes;

use super::still::NAME as STILL;
use super::{build_of, written, Download, BUILDS, THREADED};
use crate::run::RunError;

/// What each kind of browser downloads from an exported folder, the two plain builds and
/// then the two threaded ones when the folder has them: the page (with `page`),
/// one build of the player, for a game in C# .NET's runtime and the scripts beside it
/// (`dotnet/_framework/`), and the game's files the page fetches, named from `game/`: `first`,
/// and `later`, apart, while the game plays. Whatever else lies in the folder, as an export
/// made there before left it, is no part of it. With no `first`, everything under `game/`.
pub(crate) fn measure(
    out: &Path,
    page: bool,
    (first, later): (&[String], &[String]),
) -> Result<Vec<Download>, RunError> {
    let unread = |path: &Path| {
        let path = path.to_owned();
        move |error: std::io::Error| {
            RunError::Game(frost_remote::RemoteError::Read { path, reason: error.to_string() })
        }
    };
    let mut game = Vec::new();
    let mut folders = vec!["game".to_owned()];
    while let Some(folder) = folders.pop() {
        let entries = fs::read_dir(out.join(&folder)).map_err(unread(&out.join(&folder)))?;
        for entry in entries.flatten() {
            let path = format!("{folder}/{}", entry.file_name().to_string_lossy());
            // Source notes and terms go along with `[export] credits = "full"`; the page
            // fetches only the files the game loads, so they are no part of a download.
            let noted = path.ends_with(".from.toml") || path.ends_with(".terms.txt");
            // Nor is a file written again packed beside itself (`--compressed`).
            let packed = super::packed::ENDINGS
                .iter()
                .any(|ending| path.strip_suffix(ending).is_some_and(|plain| out.join(plain).is_file()));
            let noted = noted || packed;
            match entry.path().is_dir() {
                true => folders.push(path),
                false if noted => {}
                false if first.is_empty() || first.iter().chain(later).any(|name| path[5..] == **name) => {
                    game.push(path)
                }
                false => {}
            }
        }
    }
    game.sort();
    // .NET's files, when the game has them: every one is fetched before the first step.
    let framework = out.join("dotnet/_framework");
    let mut dotnet: Vec<String> = (fs::read_dir(&framework).into_iter().flatten().flatten())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.ends_with(".br") && !name.ends_with(".gz"))
        .map(|name| format!("dotnet/_framework/{name}"))
        .collect();
    dotnet.sort();

    let page = if page { page_files(out)? } else { Vec::new() };
    let mut downloads = Vec::new();
    let threaded = THREADED.iter().filter(|build| out.join(build.folder).is_dir());
    for build in BUILDS.iter().chain(threaded) {
        // The player's two files, whatever the export named them.
        let folder = out.join(build.folder);
        let entries = fs::read_dir(&folder).map_err(unread(&folder))?.flatten();
        let mut player: Vec<String> = entries
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".js") || name.ends_with(".wasm"))
            .map(|name| format!("{}/{name}", build.folder))
            .collect();
        player.sort();
        let (mut files, mut fetched) = (Vec::new(), Vec::new());
        files.extend(page.iter().cloned());
        for path in player.into_iter().chain(dotnet.iter().cloned()).chain(game.iter().cloned()) {
            let bytes = fs::read(out.join(&path)).map_err(unread(&out.join(&path)))?;
            let waits =
                path.strip_prefix("game/").is_some_and(|name| later.iter().any(|later| later == name));
            let into = if waits { &mut fetched } else { &mut files };
            // A pack is gzipped already, and no smaller twice.
            let raw = bytes.len() as u64;
            into.push((path, raw, gzip(&bytes).min(raw)));
        }
        downloads.push(Download { build: build.folder, files, later: fetched });
    }
    Ok(downloads)
}

/// The page and the still it shows while the rest comes, as [`Download::files`] has them.
pub(super) fn page_files(out: &Path) -> Result<Vec<(String, u64, u64)>, RunError> {
    let mut files = Vec::new();
    for name in ["index.html", STILL] {
        let file = out.join(name);
        if name == STILL && !file.is_file() {
            continue;
        }
        let bytes = fs::read(&file).map_err(written(&file))?;
        files.push((name.to_owned(), bytes.len() as u64, gzip(&bytes).min(bytes.len() as u64)));
    }
    Ok(files)
}

/// Where a game in C# has .NET's runtime and its scripts, which the page's loader does not
/// count: .NET fetches them itself.
const DOTNET: &str = "dotnet/";

/// What each build's loader counts of `downloads`, with the player's file gzipped beside it but
/// for `dev`.
pub(super) fn of_builds(downloads: &[Download], dev: bool) -> Vec<Sizes> {
    let of = |download: &Download| {
        let mut sizes = Sizes::default();
        for (path, raw, gzip) in download.files.iter().filter(|(path, ..)| !path.starts_with(DOTNET)) {
            if path.ends_with(".wasm") && !path.starts_with("game/") {
                sizes.program += raw;
                sizes.gzipped += if dev { 0 } else { *gzip };
            } else {
                sizes.rest += raw;
            }
        }
        sizes
    };
    downloads.iter().map(of).collect()
}

/// `bytes` compressed with gzip at its best level.
pub(super) fn gzipped(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    let done = encoder.write_all(bytes).and_then(|()| encoder.finish());
    done.expect("compressing into memory cannot fail")
}

/// The size of `bytes` compressed with gzip at its best level, as a web host would.
pub(crate) fn gzip(bytes: &[u8]) -> u64 {
    gzipped(bytes).len() as u64
}

/// Whether the export says everything it did (`--verbose`): which player it took and
/// why, every file with its size, the licences and what the game's files cost. Without
/// it, one line says what was made, where and how large, and `frost dev --web`, which
/// exports to serve, says nothing of it.
pub(crate) static VERBOSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Says `line` on standard error when the export was asked to say everything ([`VERBOSE`]).
pub(crate) fn tell(line: String) {
    if verbose() {
        eprintln!("{line}");
    }
}

/// A size as a person reads it: `1.5 MB`, `640 KB`.
pub(crate) fn size(bytes: u64) -> String {
    match bytes {
        0..1_000_000 => format!("{} KB", bytes.div_ceil(1_000)),
        _ => format!("{:.1} MB", bytes as f64 / 1_000_000.0),
    }
}

/// Whether the export was asked to say everything ([`VERBOSE`]).
pub(crate) fn verbose() -> bool {
    VERBOSE.load(std::sync::atomic::Ordering::Relaxed)
}

/// What a browser downloads, in the words of the one line an export prints without
/// `--verbose`: gzip's sizes, which is what a web host sends.
pub(crate) fn briefly(downloads: &[Download]) -> String {
    let gzipped = |build: &str| downloads.iter().find(|d| d.build == build).map(|d| size(d.total().1));
    match (gzipped("gpu"), gzipped("gl")) {
        (Some(gpu), Some(gl)) => {
            format!(
                ": a web page a browser downloads in {gpu} ({gl} where it has no WebGPU){}",
                while_it_plays(downloads)
            )
        }
        (Some(one), None) | (None, Some(one)) => {
            format!(": a web page a browser downloads in {one}{}", while_it_plays(downloads))
        }
        (None, None) => String::new(),
    }
}

/// What a page fetches while the game plays, as the one line says it: nothing when it
/// fetches everything first.
fn while_it_plays(downloads: &[Download]) -> String {
    let later = downloads.first().map_or(&[][..], |download| &download.later[..]);
    match later.iter().map(|(_, _, gzip)| gzip).sum::<u64>() {
        0 => String::new(),
        bytes => format!(", then {} more while it plays", size(bytes)),
    }
}

/// A desktop or phone export's folder: its size as a person reads it, and the lines
/// `--verbose` prints, each file with its bytes.
pub(crate) fn folder(files: &[(String, u64)]) -> (String, String) {
    let total: u64 = files.iter().map(|(_, bytes)| bytes).sum();
    let mut lines = format!("the folder is {} bytes:", grouped(total));
    for (path, bytes) in files {
        lines += &format!("\n  {path:<24} {:>11}", grouped(*bytes));
    }
    (size(total), lines)
}

/// The sizes as the lines `frost export` prints.
pub(crate) fn report(downloads: &[Download]) -> String {
    let mut text = String::new();
    for download in downloads {
        let build = build_of(download.build);
        let (raw, gzip) = download.total();
        text +=
            &format!("{} downloads {} bytes, {} with gzip:\n", build.browser, grouped(raw), grouped(gzip));
        for (path, raw, gzip) in &download.files {
            text += &format!("  {path:<24} {:>11} {:>11}\n", grouped(*raw), grouped(*gzip));
        }
        if !download.later.is_empty() {
            let (raw, gzip) =
                download.later.iter().fold((0, 0), |(raw, gzip), (_, a, b)| (raw + a, gzip + b));
            text += &format!(
                "  and while the game plays, {} bytes, {} with gzip:\n",
                grouped(raw),
                grouped(gzip)
            );
            for (path, raw, gzip) in &download.later {
                text += &format!("  {path:<24} {:>11} {:>11}\n", grouped(*raw), grouped(*gzip));
            }
        }
    }
    text
}

/// A number with a comma between each three digits.
pub(crate) fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
