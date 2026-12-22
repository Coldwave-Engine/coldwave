//! `frost export web --compressed`: every file a browser downloads written again beside
//! itself packed, `FILE.gz` (gzip) and `FILE.br` (Brotli), for a static host that serves
//! such a file in place of the plain one to a browser that takes it (nginx's `gzip_static`
//! and `brotli_static`, Caddy's `precompressed`, and their kin). The plain files stay, and
//! the page asks for them by their own names: a host that compresses by itself, or not at
//! all, serves the same game.
//!
//! Gzip is the engine's own. Brotli is the `brotli` program's, when one is on `PATH`: the
//! engine has no Brotli of its own, and says so when it wrote none.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use flate2::write::GzEncoder;
use flate2::Compression;

use super::{build_of, grouped, on_path, written, Download};
use crate::run::RunError;

/// The endings of the packed files, which no listing of a download counts as a file of
/// the game's.
pub(super) const ENDINGS: [&str; 2] = [".gz", ".br"];

/// The size from which a file of the game's is packed with Brotli's next best level, not its
/// best. The page, the players and .NET's files always have the best.
const LARGE: u64 = 1_000_000;

/// A file's size packed with gzip, and with Brotli when it was packed so.
type Packed = (u64, Option<u64>);

/// Writes each file of `downloads` packed beside itself in `out`, when packed it is
/// smaller, and gives the lines that say what each kind of browser then downloads from a
/// host that serves them.
pub(super) fn write(out: &Path, downloads: &[Download]) -> Result<String, RunError> {
    let brotli = on_path("brotli");
    // Each file once: the two browsers share the page, the game and .NET's files.
    let mut sizes: BTreeMap<&str, Packed> = BTreeMap::new();
    // The files fetched while the game plays are sent too: packed the same way.
    for (path, raw, _) in downloads.iter().flat_map(|download| download.files.iter().chain(&download.later)) {
        if sizes.contains_key(path.as_str()) {
            continue;
        }
        let file = out.join(path);
        let bytes = fs::read(&file).map_err(written(&file))?;
        let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
        let packed = encoder.write_all(&bytes).and_then(|()| encoder.finish()).map_err(written(&file))?;
        let gz = out.join(format!("{path}.gz"));
        let mut gzip = *raw;
        if (packed.len() as u64) < *raw {
            fs::write(&gz, &packed).map_err(written(&gz))?;
            gzip = packed.len() as u64;
        } else {
            let _ = fs::remove_file(&gz);
        }
        let br = out.join(format!("{path}.br"));
        let _ = fs::remove_file(&br);
        let mut smallest = None;
        if brotli {
            // The best Brotli is a second or two a megabyte, and a large game has hundreds of
            // megabytes: its files over a megabyte are packed at the next level, about 1%
            // larger and thirty times as fast (a large 3D game's).
            let quality = match path.starts_with("game/") && *raw > LARGE {
                true => "9",
                false => "11",
            };
            let made = Command::new("brotli")
                .args(["-q", quality, "-f", "-k", "-o"])
                .arg(&br)
                .arg(&file)
                .stdin(Stdio::null())
                .output()
                .map_err(written(&br))?;
            let size = fs::metadata(&br).map(|file| file.len()).unwrap_or(u64::MAX);
            if !made.status.success() {
                let reason = String::from_utf8_lossy(&made.stderr).trim().to_owned();
                return Err(RunError::Write { path: br, reason: format!("`brotli` failed: {reason}") });
            }
            if size < *raw {
                smallest = Some(size);
            } else {
                let _ = fs::remove_file(&br);
                smallest = Some(*raw);
            }
        }
        sizes.insert(path, (gzip, smallest));
    }
    let mut text = String::new();
    for download in downloads {
        let build = build_of(download.build);
        let sum = |pick: &dyn Fn(&Packed) -> u64| -> u64 {
            download.files.iter().map(|(path, ..)| pick(&sizes[path.as_str()])).sum()
        };
        let gzip = sum(&|(gzip, _)| *gzip);
        text += &match brotli {
            true => format!(
                "{} downloads {} bytes from a host that serves the .br files, {} from one that serves the .gz\n",
                build.browser,
                grouped(sum(&|(gzip, brotli)| brotli.unwrap_or(*gzip))),
                grouped(gzip)
            ),
            false => format!(
                "{} downloads {} bytes from a host that serves the .gz files\n",
                build.browser,
                grouped(gzip)
            ),
        };
    }
    text += match brotli {
        true => "each file is beside itself as FILE.br (Brotli) and FILE.gz (gzip) where that is smaller; the page asks for the plain names\n",
        false => "each file is beside itself as FILE.gz where that is smaller; no FILE.br was written: no `brotli` program is on PATH, and Brotli is about a quarter smaller\n",
    };
    Ok(text)
}
