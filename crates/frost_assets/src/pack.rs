//! A sealed pack: an exported game's files as one file, `game.pack`, which a player checks
//! whole before it loads anything from it.
//!
//! `frost export` writes it from the files a loose export would write, each under the same
//! name and with the same bytes; a text (the project file, a scene, a script, a data file)
//! is stored deflated, so the pack is not read by opening it. The text stays the source of
//! truth: a pack is a cache that an export makes again.
//!
//! ```text
//! magic     8 bytes   "CWPACK\0" and the format's version, 1
//! seal      32 bytes  SHA-256 of the manifest
//! length    4 bytes   the manifest's length (little-endian, as every number here)
//! manifest  count (4 bytes), then each file in order: its name's length (2) and name
//!           (UTF-8, `/` between parts), how it is stored (1: 0 as it is, 1 deflated),
//!           its size (8), its stored size (8) and the SHA-256 of its stored bytes (32)
//! body      each file's stored bytes, in the manifest's order, and nothing after
//! ```
//!
//! Every byte is covered: the magic is compared, the seal is the manifest's hash, the
//! manifest gives each file's hash and length, and the lengths add up to the pack's. So a
//! pack changed by one byte anywhere, cut short or added to is refused ([`PackError`]).
//! On the web a pack is gzipped whole, so its texts are stored as they are, and cut into
//! pieces a host takes (`game.pack`, `game.2.pack`); [`Pack::open`] reads both.
//! What this is not: copy protection. Anyone who has the player can read what the player
//! reads, and no key is hidden in it; the seal says whether the pack is the one exported.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::sha256::sha256_digest;

/// The name an export gives the pack, and a player looks for.
pub const NAME: &str = "game.pack";

/// The first eight bytes of every pack: the format's name and version.
const MAGIC: [u8; 8] = *b"CWPACK\0\x01";
/// The magic, the seal and the manifest's length.
const HEAD: usize = 8 + 32 + 4;

/// How a file is stored in a pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stored {
    Plain,
    Deflated,
}

/// One file of a pack, as its manifest says.
#[derive(Clone, Debug)]
struct Entry {
    name: String,
    stored: Stored,
    /// Its size as the game reads it.
    size: u64,
    /// Where its stored bytes start in the pack, and how many there are.
    at: u64,
    length: u64,
    hash: [u8; 32],
}

/// Where a pack's bytes are: held in memory (a page's or an apk's, handed to the program),
/// or in a file that is read a file of the game at a time.
#[derive(Debug)]
enum Body {
    Held(Vec<u8>),
    File(PathBuf),
}

/// A pack whose seal held when it was opened.
#[derive(Debug)]
pub struct Pack {
    /// What the pack is called in a sentence: its path, or the name it was handed over by.
    called: String,
    entries: Vec<Entry>,
    body: Body,
}

/// Why a pack is refused. Each says, in a sentence with the code `E0803`, which pack and
/// what to do: a pack is the export's, never edited, so the fix is a fresh copy of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackError {
    /// The pack is not as it was exported.
    Changed {
        /// The pack, by its path or the name it was handed over by.
        pack: String,
        /// Where it first differs.
        what: String,
    },
    /// The pack cannot be read at all.
    Unread {
        /// The pack.
        pack: String,
        /// Why, as the system or the format says.
        reason: String,
    },
    /// The game asked for a file the pack does not hold.
    Missing {
        /// The pack.
        pack: String,
        /// The file asked for.
        name: String,
    },
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PackError::Changed { pack, what } => write!(
                f,
                "E0803: {pack} is not the game as it was exported ({what}), so it is not played. Install the game again from where it came; if you made it, export it again with `frost export`."
            ),
            PackError::Unread { pack, reason } => write!(
                f,
                "E0803: {pack} cannot be read ({reason}), so the game is not played. Install the game again from where it came; if you made it, export it again with `frost export`."
            ),
            PackError::Missing { pack, name } => {
                write!(f, "{pack} has no file {name}: the game names a file its export did not pack")
            }
        }
    }
}

impl std::error::Error for PackError {}

impl Pack {
    /// Opens the pack whose bytes are `bytes`, called `called` in what it says, and checks
    /// its seal and every file's hash. Nothing is read from a pack that fails.
    pub fn from_bytes(called: &str, bytes: Vec<u8>) -> Result<Self, PackError> {
        let (entries, _) = manifest(called, &bytes, bytes.len() as u64)?;
        for entry in &entries {
            let stored = &bytes[entry.at as usize..(entry.at + entry.length) as usize];
            check(called, entry, stored)?;
        }
        Ok(Pack { called: called.to_owned(), entries, body: Body::Held(bytes) })
    }

    /// Opens the pack in the file at `path` and checks its seal and every file's hash, one
    /// file of the game at a time. Each file read afterwards is checked again as it is read,
    /// so a pack changed while the game runs is refused too.
    pub fn open(path: &Path) -> Result<Self, PackError> {
        use std::io::Read;
        // With `/` between the parts on every system, as every path the engine says.
        let called = path.to_string_lossy().replace('\\', "/");
        let unread =
            |error: std::io::Error| PackError::Unread { pack: called.clone(), reason: error.to_string() };
        if let Some(bytes) = for_a_page(path).map_err(unread)? {
            return Pack::from_bytes(&called, bytes);
        }
        let mut file = std::fs::File::open(path).map_err(unread)?;
        let total = file.metadata().map_err(unread)?.len();
        let mut head = vec![0; HEAD.min(total as usize)];
        file.read_exact(&mut head).map_err(unread)?;
        let length = match head.get(HEAD - 4..HEAD) {
            Some(four) => u32::from_le_bytes(four.try_into().expect("four bytes")) as usize,
            None => 0,
        };
        let mut start = head;
        let more = length.min(total.saturating_sub(HEAD as u64) as usize);
        start.resize(HEAD + more, 0);
        file.read_exact(&mut start[HEAD..]).map_err(unread)?;
        let (entries, _) = manifest(&called, &start, total)?;
        let mut stored = Vec::new();
        for entry in &entries {
            stored.resize(entry.length as usize, 0);
            file.read_exact(&mut stored).map_err(unread)?;
            check(&called, entry, &stored)?;
        }
        Ok(Pack { called, entries, body: Body::File(path.to_owned()) })
    }

    /// Each file's name and its size as the game reads it, in the pack's order: what
    /// `frost pack list` says. Never what is in them.
    pub fn list(&self) -> impl Iterator<Item = (&str, u64)> {
        self.entries.iter().map(|entry| (entry.name.as_str(), entry.size))
    }

    /// The bytes of the file `name` (`/` between its parts), as the game reads them.
    pub fn read(&self, name: &str) -> Result<Vec<u8>, PackError> {
        let missing = || PackError::Missing { pack: self.called.clone(), name: name.to_owned() };
        let entry = self.entries.iter().find(|entry| entry.name == name).ok_or_else(missing)?;
        let stored = match &self.body {
            Body::Held(bytes) => {
                std::borrow::Cow::Borrowed(&bytes[entry.at as usize..(entry.at + entry.length) as usize])
            }
            Body::File(path) => {
                use std::io::{Read, Seek, SeekFrom};
                let unread = |error: std::io::Error| PackError::Unread {
                    pack: self.called.clone(),
                    reason: error.to_string(),
                };
                let mut file = std::fs::File::open(path).map_err(unread)?;
                file.seek(SeekFrom::Start(entry.at)).map_err(unread)?;
                let mut stored = vec![0; entry.length as usize];
                file.read_exact(&mut stored).map_err(unread)?;
                check(&self.called, entry, &stored)?;
                std::borrow::Cow::Owned(stored)
            }
        };
        match entry.stored {
            Stored::Plain => Ok(stored.into_owned()),
            Stored::Deflated => {
                miniz_oxide::inflate::decompress_to_vec_with_limit(&stored, entry.size as usize)
                    .ok()
                    .filter(|bytes| bytes.len() as u64 == entry.size)
                    .ok_or_else(|| PackError::Changed {
                        pack: self.called.clone(),
                        what: format!("{} does not unpack to its size", entry.name),
                    })
            }
        }
    }
}

/// The name of a pack's piece `at`, counted from 1: `game.pack`, `game.2.pack`,
/// `game.3.pack`: one ending for every file, for a host that takes only those it knows.
pub fn piece(name: &str, at: usize) -> String {
    match at {
        1 => name.to_owned(),
        _ => format!("{}.{at}.pack", name.strip_suffix(".pack").unwrap_or(name)),
    }
}

/// The bytes of a pack as an export for a page wrote it at `path`, gzipped or in pieces, and
/// None for any other pack.
fn for_a_page(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    use std::io::Read;
    let more = |at: usize| PathBuf::from(piece(&path.to_string_lossy(), at));
    let mut start = Vec::new();
    std::fs::File::open(path)?.take(2).read_to_end(&mut start)?;
    let gzipped = start == [0x1f, 0x8b];
    if !gzipped && !more(2).is_file() {
        return Ok(None);
    }
    let mut bytes = std::fs::read(path)?;
    for piece in (2..).map(more).take_while(|piece| piece.is_file()) {
        bytes.extend(std::fs::read(piece)?);
    }
    if !gzipped {
        return Ok(Some(bytes));
    }
    // Ten bytes of gzip's own first and eight last; the seal covers what is between.
    let packed = bytes.get(10..bytes.len().saturating_sub(8)).unwrap_or_default();
    let unpacked = miniz_oxide::inflate::decompress_to_vec(packed);
    unpacked.map(Some).map_err(|_| std::io::Error::other("it is cut short or changed"))
}

/// Whether a file's stored bytes are what its manifest says.
fn check(called: &str, entry: &Entry, stored: &[u8]) -> Result<(), PackError> {
    match sha256_digest(stored) == entry.hash {
        true => Ok(()),
        false => {
            Err(PackError::Changed { pack: called.to_owned(), what: format!("{} was changed", entry.name) })
        }
    }
}

/// Reads the head and the manifest from `start`, the first bytes of a pack `total` bytes
/// long, and checks the magic, the seal, the names and that the files fill the rest
/// exactly. Gives the files with where each starts, and where the body starts.
fn manifest(called: &str, start: &[u8], total: u64) -> Result<(Vec<Entry>, u64), PackError> {
    let changed = |what: &str| PackError::Changed { pack: called.to_owned(), what: what.to_owned() };
    if start.len() < HEAD || start[..7] != MAGIC[..7] {
        return Err(PackError::Unread {
            pack: called.to_owned(),
            reason: "it is not a game pack".to_owned(),
        });
    }
    if start[7] != MAGIC[7] {
        return Err(PackError::Unread {
            pack: called.to_owned(),
            reason: format!(
                "it is a pack of version {}, and this player reads version {}",
                start[7], MAGIC[7]
            ),
        });
    }
    let length = u32::from_le_bytes(start[HEAD - 4..HEAD].try_into().expect("four bytes")) as usize;
    let listed = start.get(HEAD..HEAD + length).ok_or_else(|| changed("it is cut short"))?;
    if sha256_digest(listed) != start[8..40] {
        return Err(changed("its manifest does not match its seal"));
    }
    let mut read = Reading { bytes: listed, at: 0 };
    let count = read.number(4).ok_or_else(|| changed("its manifest is cut short"))?;
    let mut entries = Vec::new();
    let mut at = (HEAD + length) as u64;
    for _ in 0..count {
        let entry = read.entry(at).ok_or_else(|| changed("its manifest cannot be read"))?;
        at = entry.at.checked_add(entry.length).ok_or_else(|| changed("its manifest cannot be read"))?;
        entries.push(entry);
    }
    if read.at != listed.len() {
        return Err(changed("its manifest has more than its files"));
    }
    match at.cmp(&total) {
        std::cmp::Ordering::Equal => Ok((entries, (HEAD + length) as u64)),
        std::cmp::Ordering::Greater => Err(changed("it is cut short")),
        std::cmp::Ordering::Less => Err(changed("it has bytes after its last file")),
    }
}

/// A manifest read from its start.
struct Reading<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reading<'_> {
    fn take(&mut self, count: usize) -> Option<&[u8]> {
        let taken = self.bytes.get(self.at..self.at.checked_add(count)?)?;
        self.at += count;
        Some(taken)
    }

    fn number(&mut self, width: usize) -> Option<u64> {
        let mut eight = [0; 8];
        eight[..width].copy_from_slice(self.take(width)?);
        Some(u64::from_le_bytes(eight))
    }

    fn entry(&mut self, at: u64) -> Option<Entry> {
        let length = self.number(2)? as usize;
        let name = std::str::from_utf8(self.take(length)?).ok()?.to_owned();
        let stored = match self.number(1)? {
            0 => Stored::Plain,
            1 => Stored::Deflated,
            _ => return None,
        };
        let size = self.number(8)?;
        let length = self.number(8)?;
        let hash = self.take(32)?.try_into().ok()?;
        (stored == Stored::Deflated || size == length).then_some(Entry {
            name,
            stored,
            size,
            at,
            length,
            hash,
        })
    }
}

/// How many bytes `bytes` come to deflated at the level a pack stores a text with: within
/// a few bytes of what a web host sends them as with gzip.
#[cfg(feature = "cook")]
pub fn deflated(bytes: &[u8]) -> usize {
    miniz_oxide::deflate::compress_to_vec(bytes, 9).len()
}

/// Writes a pack of `files`, each a name (`/` between its parts) and its bytes, in that
/// order. A file that is text is stored deflated; any other as it is, as the cook made it.
/// The same files give the same bytes on every machine.
#[cfg(feature = "cook")]
pub fn write(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    sealed(files, true)
}

/// [`write()`] with every file as it is, for a pack that is compressed whole.
#[cfg(feature = "cook")]
pub fn write_plain(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    sealed(files, false)
}

#[cfg(feature = "cook")]
fn sealed(files: &[(String, Vec<u8>)], deflate: bool) -> Vec<u8> {
    let mut listed = (files.len() as u32).to_le_bytes().to_vec();
    let mut body = Vec::new();
    for (name, bytes) in files {
        let deflated = std::str::from_utf8(bytes)
            .ok()
            .filter(|_| deflate)
            .map(|_| miniz_oxide::deflate::compress_to_vec(bytes, 9))
            .filter(|packed| packed.len() < bytes.len());
        let (stored, kind) = match &deflated {
            Some(packed) => (packed.as_slice(), 1u8),
            None => (bytes.as_slice(), 0),
        };
        listed.extend((name.len() as u16).to_le_bytes());
        listed.extend(name.as_bytes());
        listed.push(kind);
        listed.extend((bytes.len() as u64).to_le_bytes());
        listed.extend((stored.len() as u64).to_le_bytes());
        listed.extend(sha256_digest(stored));
        body.extend_from_slice(stored);
    }
    let mut pack = MAGIC.to_vec();
    pack.extend(sha256_digest(&listed));
    pack.extend((listed.len() as u32).to_le_bytes());
    pack.extend(listed);
    pack.extend(body);
    pack
}

#[cfg(test)]
#[path = "pack_tests.rs"]
mod tests;
