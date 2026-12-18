//! The players that read KTX2 pictures: a download of their own, so that the download every
//! game starts from carries no second set of players for the few games that show one.
//!
//! ```text
//! frost
//! players/ktx2.txt               the archive's name and its sha256 (and, once releases
//!                                are public, the address it is fetched from)
//! players-ktx2/source.txt        (when unpacked beside `frost`) the source number, then
//! players-ktx2/desktop-ktx2/     a line for each player, as in `players/`
//! ```
//!
//! `frost export` of a game that shows a KTX2 picture takes them from `players-ktx2`
//! beside `frost`, or from frost's cache (`players-ktx2/SOURCE` in it), where
//! `frost export --fetch` puts them once: the archive `ktx2.txt` names, from
//! `FROST_KTX2_PLAYERS_FROM` (an address, or a folder that holds the file) or else the
//! address the file names, taken only when its sha256 is the one written there. A release
//! names no address while there is no public place for one, and says so. With the players
//! nowhere, and no `--fetch`, the export stops and says the ways on (`E0554`); nothing is
//! fetched unasked.

use std::path::{Path, PathBuf};
use std::process::Command;

use frost_platform::slashed;

use super::Shipped;
use crate::run::RunError;

/// The folder's name, beside the program and in the archive.
const FOLDER: &str = "players-ktx2";
/// The file in `players/` that names the archive.
const PIN: &str = "ktx2.txt";
/// The variable that says where the archive is fetched from, in place of the file's own.
const FROM: &str = "FROST_KTX2_PLAYERS_FROM";

/// The players with the reader that go with `base`: beside `frost`, else in the cache.
/// Ones of another source than `base`'s are not its players, and are not taken.
pub(super) fn find(base: &Shipped) -> Option<Shipped> {
    let beside = base.folder.parent().map(|home| home.join(FOLDER));
    let cached = cache().map(|cache| cache.join(&base.source));
    [beside, cached].into_iter().flatten().find_map(|folder| read(&folder, base))
}

fn read(folder: &Path, base: &Shipped) -> Option<Shipped> {
    Shipped::read(folder).filter(|more| more.source == base.source)
}

/// Where fetched players are kept: in frost's cache, when there is one.
fn cache() -> Option<PathBuf> {
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    if env("FROST_CACHE").is_some_and(|chosen| chosen.as_os_str() == "off") {
        return None;
    }
    Some(frost_assets::Cache::folder_for(std::env::consts::OS, env)?.join(FOLDER))
}

/// What `players/ktx2.txt` says: the archive, its sum, and where it is fetched from, when
/// the release or the person named a place.
pub(super) struct Pin {
    archive: String,
    sum: String,
    from: Option<String>,
}

impl Pin {
    /// Reads it from the folder of players `folder`; `None` for a download that has none.
    pub(super) fn read(folder: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(folder.join(PIN)).ok()?;
        let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
        let (archive, sum, from) = (lines.next()?.to_owned(), lines.next()?.to_owned(), lines.next());
        let said = std::env::var(FROM).ok().filter(|said| !said.is_empty());
        let from = said.or_else(|| from.map(str::to_owned));
        Some(Self { archive, sum, from })
    }

    /// The error for an export that needs the players and was not told it may fetch them.
    pub(super) fn asked(&self) -> RunError {
        RunError::Ktx2Players { archive: self.archive.clone(), from: self.from.clone(), why: None }
    }

    fn failed(&self, why: String) -> RunError {
        RunError::Ktx2Players { archive: self.archive.clone(), from: self.from.clone(), why: Some(why) }
    }

    /// Fetches the archive into the cache, once, and reads the players it holds: `curl`
    /// for an address, a copy for a folder; unpacked by `tar`. Nothing is kept of a file
    /// whose sum is another, or whose players are of another source than `base`'s.
    pub(super) fn fetch(&self, base: &Shipped) -> Result<Shipped, RunError> {
        let none = "this build names no place to fetch it from, and FROST_KTX2_PLAYERS_FROM names none";
        let from = self.from.as_deref().ok_or_else(|| self.failed(none.into()))?;
        let cache = cache().ok_or_else(|| {
            self.failed(
                "frost has no cache folder to keep it in (FROST_CACHE is `off`, or there is no home folder)"
                    .into(),
            )
        })?;
        let work = frost_platform::beside(&cache.join("fetch"));
        let done = self.fetch_into(from, &work, &cache.join(&base.source), base);
        // Whatever came of it, the working folder goes.
        let _ = std::fs::remove_dir_all(&work);
        done.map_err(|why| self.failed(why))
    }

    fn fetch_into(&self, from: &str, work: &Path, kept: &Path, base: &Shipped) -> Result<Shipped, String> {
        let said = |what: &str, path: &Path| {
            let (what, path) = (what.to_owned(), slashed(path));
            move |error: std::io::Error| format!("{what} {path}: {error}")
        };
        let _ = std::fs::remove_dir_all(work);
        std::fs::create_dir_all(work).map_err(said("could not make", work))?;
        let file = work.join(&self.archive);
        let folder = Path::new(from);
        if folder.is_dir() {
            let there = folder.join(&self.archive);
            std::fs::copy(&there, &file).map_err(said("could not read", &there))?;
        } else {
            let address = format!("{}/{}", from.trim_end_matches('/'), self.archive);
            ran(Command::new("curl").args(["-fsSL", "--retry", "2", "-o"]).arg(&file).arg(&address), "curl")?;
        }
        let bytes = std::fs::read(&file).map_err(said("could not read", &file))?;
        let sum = frost_assets::sha256::sha256(&bytes);
        let sum = sum.trim_start_matches("sha256:");
        if sum != self.sum {
            return Err(format!(
                "the file there is not the one this frost was released with (its sha256 is {sum}, not {})",
                self.sum
            ));
        }
        ran(Command::new("tar").arg("-xzf").arg(&file).arg("-C").arg(work), "tar")?;
        let unpacked = work.join(FOLDER);
        if read(&unpacked, base).is_none() {
            return Err(format!("it holds no players of this frost's source ({})", base.source));
        }
        let _ = std::fs::remove_dir_all(kept);
        std::fs::rename(&unpacked, kept).map_err(said("could not keep it at", kept))?;
        eprintln!(
            "fetched {} ({} bytes) from {} into frost's cache, {}: every later export finds it there",
            self.archive,
            bytes.len(),
            from,
            slashed(kept)
        );
        read(kept, base).ok_or_else(|| format!("{} does not read", slashed(kept)))
    }
}

/// Runs a program of the system's, and says what it said when it fails or is not there.
fn ran(command: &mut Command, name: &str) -> Result<(), String> {
    match command.output() {
        Ok(done) if done.status.success() => Ok(()),
        Ok(done) => Err(format!("`{name}` said: {}", String::from_utf8_lossy(&done.stderr).trim())),
        Err(error) => {
            Err(format!("`{name}` did not start ({error}); it is how this is fetched and unpacked"))
        }
    }
}
