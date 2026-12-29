//! Where a game's files are read from, and what each was when it was read: the disk,
//! files handed to the program, or folders of changed files over the game's own
//! (`change.test {folder}`). A seek back by a keyframe asks whether the files are still
//! what the game was loaded from (`keyframes.rs`).

use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};

use crate::error::RemoteError;

/// What a file on disk was when it was read: enough to tell later that it is another.
/// A text (a project, a scene, a script, a map) by what it says, so that a save of the
/// same text is no change (read again only once its size or time moved: a session asks
/// before every command, which must cost a `stat` a file, not a read); a picture, a sound
/// or a font by its size and its time.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Stamp {
    /// A text's hash, and its size and time when it was read: while those are the same
    /// the text is taken to be (no read to tell); when they move the text is read and
    /// hashed again, so a save of the same text is still no change.
    Text(u64, Option<Meta>),
    Bytes(u64, Option<std::time::SystemTime>),
}

/// A file's size and modification time.
type Meta = (u64, Option<std::time::SystemTime>);

fn meta(path: &Path) -> Option<Meta> {
    let file = fs::metadata(path).ok()?;
    Some((file.len(), file.modified().ok()))
}

impl Stamp {
    fn text(bytes: &[u8], meta: Option<Meta>) -> Self {
        let mut hash = 0xCBF2_9CE4_8422_2325u64;
        for byte in bytes {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01B3);
        }
        Stamp::Text(hash, meta)
    }

    fn bytes(path: &Path) -> Option<Self> {
        let file = fs::metadata(path).ok()?;
        Some(Stamp::Bytes(file.len(), file.modified().ok()))
    }

    /// What the file at `path` is now, stamped the same way; `None` when it is gone.
    /// A text whose size and time have not moved is not read.
    #[cfg(feature = "protocol")]
    fn now(&self, path: &Path) -> Option<Stamp> {
        match self {
            Stamp::Text(hash, was) => {
                let at = meta(path)?;
                if was.as_ref() == Some(&at) {
                    return Some(Stamp::Text(*hash, Some(at)));
                }
                fs::read(path).ok().map(|bytes| Stamp::text(&bytes, Some(at)))
            }
            Stamp::Bytes(..) => Stamp::bytes(path),
        }
    }

    /// Whether the file at `path` is another than this stamp says: by its text, for a
    /// text, so that a new time on the same words is no change.
    #[cfg(feature = "protocol")]
    fn moved(&self, path: &Path) -> bool {
        match (self, self.now(path)) {
            (Stamp::Text(was, _), Some(Stamp::Text(now, _))) => was != &now,
            (_, now) => now.as_ref() != Some(self),
        }
    }
}

/// What a load looked for besides the files it read: a folder listed, with its names, or
/// a file not there (`None`), in the order looked.
pub(crate) type Looked = Vec<(PathBuf, Option<Vec<String>>)>;

/// Where a game's files are read from.
#[derive(Clone, Debug)]
pub(crate) enum Source {
    /// The file system. Paths are as the operating system resolves them. With every
    /// file read from it, and what the file was then: see [`Source::unchanged`]; and a
    /// number that moves whenever the files read as bytes are other files than before
    /// (one added, one read now as the other kind, all forgotten or put back): see
    /// [`Source::bytes_set`]. And what was looked for besides: each folder listed with
    /// the names it held, and each file asked for and not there (`None`): see
    /// [`Source::looked`].
    Disk(std::cell::RefCell<Vec<(PathBuf, Stamp)>>, std::cell::Cell<u64>, std::cell::RefCell<Looked>),
    /// Files handed to the program, each under the path the game names it by: the
    /// project file's path as given, and every other file relative to its folder. Each
    /// file's bytes are held once: a model's cooked bytes are its own in place (see
    /// [`Source::read_shared`]), not a copy. These are the sole backing files for
    /// `Session::from_files`: keep them for reset, inspection and device recovery.
    /// Players use `Reader` instead, so each read is freed by its consumer.
    Memory(Vec<(PathBuf, std::sync::Arc<Vec<u8>>)>),
    /// A sealed pack an export wrote (`frost_assets::pack`), checked whole when it was
    /// opened: each file is found by its path from `folder`, the project file's folder.
    /// A file a web page fetches while the game plays is beside the pack, not in it: it is
    /// read from `host`, when the page has it, and held to its SHA-256 ([`Source::later`]).
    Pack {
        folder: PathBuf,
        pack: std::sync::Arc<frost_assets::pack::Pack>,
        host: Option<frost_platform::GameReader>,
        later: std::cell::OnceCell<crate::later::Later>,
    },
    /// A host that can read a file again (the browser's fetched files or an APK): each file
    /// by its path from `folder`, the project file's folder. No file bytes are kept here:
    /// resets and device recovery ask the host anew. A file it fetches while the game plays
    /// is held to its SHA-256 ([`Source::later`]).
    Reader {
        read: frost_platform::GameReader,
        folder: PathBuf,
        later: std::cell::OnceCell<crate::later::Later>,
    },
    /// Folders over the game's: a file the game names is read from the first folder of
    /// `over` that has it, by its path from the project file's folder (`folder`), and
    /// from `under` when none does. A file in `gone` (a folder of `over` joined to its
    /// path) is taken away by that folder: it is not read from any below it. Nothing is
    /// noted as read and nothing is written.
    #[cfg(feature = "protocol")]
    Over { folder: PathBuf, over: Vec<PathBuf>, gone: Vec<PathBuf>, under: PathBuf },
}

/// A file's bytes, read once, by the first that asks for them and on its thread.
#[cfg(feature = "render")]
pub(crate) type Behind = std::sync::LazyLock<Shared, Box<dyn FnOnce() -> Shared + Send>>;
#[cfg(feature = "render")]
type Shared = Result<std::sync::Arc<Vec<u8>>, String>;

impl Source {
    /// Files held in memory, each named by its path from the project file's folder, the
    /// way the project file writes it; `path` names the project file among them.
    pub(crate) fn memory<B: Into<Vec<u8>>>(
        path: &Path,
        files: impl IntoIterator<Item = (String, B)>,
    ) -> Self {
        let folder = path.parent().unwrap_or(Path::new(""));
        let named = |(name, contents): (String, B)| match Path::new(&name) == path {
            true => (path.to_owned(), std::sync::Arc::new(contents.into())),
            false => (folder.join(name), std::sync::Arc::new(contents.into())),
        };
        Source::Memory(files.into_iter().map(named).collect())
    }

    /// A host that reads the game's files, each by its path from `folder`.
    pub(crate) fn host(read: frost_platform::GameReader, folder: &Path) -> Self {
        Source::Reader { read, folder: folder.to_owned(), later: Default::default() }
    }

    /// What the game's `later.toml` says (`later.rs`), read once: the files a web page
    /// fetches while the game plays. Nothing for a game that is not a host's (on disk, in
    /// memory), which has none, and for one with no such file of the export's.
    pub(crate) fn later(&self) -> &crate::later::Later {
        static NONE: std::sync::OnceLock<crate::later::Later> = std::sync::OnceLock::new();
        let (folder, later) = match self {
            Source::Reader { folder, later, .. } | Source::Pack { folder, later, .. } => (folder, later),
            _ => return NONE.get_or_init(Default::default),
        };
        later.get_or_init(|| {
            let text = match self {
                Source::Pack { pack, .. } => pack.read(crate::later::FILE).ok(),
                Source::Reader { read, .. } => read(&folder.join(crate::later::FILE)).ok(),
                _ => None,
            };
            crate::later::Later::read(&String::from_utf8_lossy(&text.unwrap_or_default()))
        })
    }

    /// `bytes`, read from a host as the file at `path`, when they are that file: one the
    /// game's `later.toml` names is taken only with the SHA-256 it gives, whichever host it
    /// came from.
    fn sealed<'a>(&self, folder: &Path, path: &Path, bytes: Vec<u8>) -> Result<Cow<'a, [u8]>, RemoteError> {
        let name = inside(folder, path).unwrap_or_default();
        let later = self.later();
        match name == crate::later::FILE || later.head(&name).is_none() || later.holds(&name, &bytes) {
            true => Ok(Cow::Owned(bytes)),
            false => Err(RemoteError::Read {
                path: path.to_owned(),
                reason: format!(
                    "it is not the file this game was exported with: its SHA-256 is not the one {} gives it. Install the game again, or export it again",
                    crate::later::FILE
                ),
            }),
        }
    }

    /// Whether its files cannot change while the program runs: an exported game's, which a
    /// page or a phone holds. One loaded again from it is made of the same bytes, but for a
    /// file that had yet to arrive.
    pub(crate) fn unchanging(&self) -> bool {
        matches!(self, Source::Pack { .. } | Source::Reader { .. })
    }

    /// Whether the host has handed over the file at `path`, good or not: false for one
    /// on its way (`later.rs`) that has not arrived. Every other source has what it has.
    pub(crate) fn arrived(&self, path: &Path) -> bool {
        match self {
            Source::Reader { read, .. } => read(path).is_ok(),
            Source::Pack { folder, pack, host, .. } => {
                inside(folder, path).is_some_and(|name| pack.read(&name).is_ok())
                    || host.is_some_and(|host| host(path).is_ok())
            }
            _ => true,
        }
    }

    /// The header of the model's picture at `path`, of the game in `folder`, when it is one on
    /// its way that has not arrived: a cooked texture's, of the size `later.toml` gives.
    #[cfg(feature = "render")]
    pub(crate) fn later_head(&self, folder: &Path, path: &Path) -> Option<Vec<u8>> {
        match self.later().head(&inside(folder, path)?)? {
            crate::later::Head::Picture(width, height) if !self.arrived(path) => {
                Some(frost_assets::Texture::header((width, height)))
            }
            _ => None,
        }
    }

    /// The file system, with nothing read from it yet.
    pub(crate) fn disk() -> Self {
        Source::Disk(Default::default(), Default::default(), Default::default())
    }

    /// The first `count` bytes of a file the game names (fewer when it is shorter), noted
    /// as read: enough of a picture to know it is one without reading the rest.
    #[cfg(any(feature = "render", feature = "protocol"))]
    pub(crate) fn head(&self, path: &Path, count: usize) -> Result<Vec<u8>, RemoteError> {
        let failed = |reason: String| RemoteError::Read { path: path.to_owned(), reason };
        let bytes = match (self, self.on_disk(path)) {
            (Source::Memory(files), _) => match files.iter().find(|(name, _)| named(name, path)) {
                Some((_, contents)) => contents[..contents.len().min(count)].to_vec(),
                None => return Err(failed("the file was not handed to the program".to_owned())),
            },
            (Source::Reader { .. } | Source::Pack { .. }, _) => {
                let bytes = self.raw(path)?;
                bytes[..bytes.len().min(count)].to_vec()
            }
            (_, file) => {
                use std::io::Read;
                let mut bytes = Vec::with_capacity(count);
                let file = fs::File::open(file).map_err(|error| failed(error.to_string()))?;
                file.take(count as u64).read_to_end(&mut bytes).map_err(|error| failed(error.to_string()))?;
                bytes
            }
        };
        self.note(path, Stamp::bytes(path));
        Ok(bytes)
    }

    pub(crate) fn raw(&self, path: &Path) -> Result<Cow<'_, [u8]>, RemoteError> {
        // What a game's screens compiled to is in `screens/` in an export, where `.frost/`
        // would be a hidden folder a web host does not serve (`screens.rs`).
        #[cfg(feature = "screens")]
        if let Some(exported) = crate::screens::exported(path) {
            if let (Err(_), Ok(found)) = (self.raw_at(path), self.raw_at(&exported)) {
                return Ok(found);
            }
        }
        self.raw_at(path)
    }

    fn raw_at(&self, path: &Path) -> Result<Cow<'_, [u8]>, RemoteError> {
        let failed = |reason: String| RemoteError::Read { path: path.to_owned(), reason };
        match self {
            Source::Memory(files) => files
                .iter()
                .find(|(name, _)| named(name, path))
                .map(|(_, contents)| Cow::Borrowed(contents.as_slice()))
                .ok_or_else(|| failed("the file was not handed to the program".to_owned())),
            Source::Reader { read, folder, .. } => self.sealed(folder, path, read(path).map_err(failed)?),
            Source::Pack { folder, pack, host, .. } => match inside(folder, path) {
                Some(name) => match (pack.read(&name), host) {
                    (Err(frost_assets::pack::PackError::Missing { .. }), Some(host))
                        if self.later().head(&name).is_some() =>
                    {
                        self.sealed(folder, path, host(path).map_err(failed)?)
                    }
                    (read, _) => read.map(Cow::Owned).map_err(|error| failed(error.to_string())),
                },
                None => {
                    Err(failed("the file is outside the game's folder, and so not in its pack".to_owned()))
                }
            },
            _ => fs::read(self.on_disk(path)).map(Cow::Owned).map_err(|error| {
                if let Source::Disk(.., looked) = self {
                    looked.borrow_mut().push((path.to_owned(), None));
                }
                failed(error.to_string())
            }),
        }
    }

    /// What was looked for on disk besides the files read since the reads were last
    /// forgotten: the folders listed and the files not there ([`Looked`]). What a kept
    /// load is keyed by beside the files (`session/recall.rs`).
    #[cfg(feature = "dotnet")]
    pub(crate) fn looked(&self) -> Looked {
        match self {
            Source::Disk(.., looked) => looked.borrow().clone(),
            _ => Vec::new(),
        }
    }

    /// Where on disk a file the game names is read from: where it is named, or for
    /// folders over the game's, the first of them that has it.
    fn on_disk(&self, path: &Path) -> PathBuf {
        #[cfg(feature = "protocol")]
        if let Source::Over { folder, over, gone, under } = self {
            let Ok(named) = path.strip_prefix(folder) else { return path.to_owned() };
            // A folder that took the file away answers with its own path, where it is not.
            return over
                .iter()
                .map(|top| top.join(named))
                .find(|file| file.is_file() || gone.contains(file))
                .unwrap_or_else(|| under.join(named));
        }
        path.to_owned()
    }

    fn note(&self, path: &Path, stamp: Option<Stamp>) {
        if let Some(stamp) = stamp {
            self.put_stamp(path, stamp, |known, path| known == path);
        }
    }

    /// Notes `stamp` for the file `same` finds `path` to be, or for a file not read before,
    /// moving [`Source::bytes_set`] when the files read as bytes are others after it.
    fn put_stamp(&self, path: &Path, stamp: Stamp, same: fn(&Path, &Path) -> bool) {
        let Source::Disk(read, set, _) = self else { return };
        let mut read = read.borrow_mut();
        let bytes = matches!(stamp, Stamp::Bytes(..));
        match read.iter_mut().find(|(known, _)| same(known, path)) {
            Some((_, old)) => {
                if matches!(old, Stamp::Bytes(..)) != bytes {
                    set.set(set.get() + 1);
                }
                *old = stamp;
            }
            None => {
                if bytes {
                    set.set(set.get() + 1);
                }
                read.push((path.to_owned(), stamp));
            }
        }
    }

    /// Reads a file the game names, as it is.
    pub(crate) fn read_bytes(&self, path: &Path) -> Result<Cow<'_, [u8]>, RemoteError> {
        let bytes = self.raw(path)?;
        self.note(path, Stamp::bytes(path));
        Ok(bytes)
    }

    /// A file's bytes as [`Source::read_bytes`] reads them, shared with the source where it
    /// holds them: a file handed to the program is not copied (a page holds a game's files
    /// in its own memory, and a large game's models would be there twice).
    #[cfg(feature = "render")]
    pub(crate) fn read_shared(&self, path: &Path) -> Result<std::sync::Arc<Vec<u8>>, RemoteError> {
        let held = match self {
            Source::Memory(files) => {
                files.iter().find(|(name, _)| named(name, path)).map(|(_, bytes)| bytes.clone())
            }
            _ => None,
        };
        let bytes = match held {
            Some(bytes) => bytes,
            None => std::sync::Arc::new(self.raw(path)?.into_owned()),
        };
        self.note(path, Stamp::bytes(path));
        Ok(bytes)
    }

    /// A file as [`Source::read_shared`] reads it, for a job on another thread: read there,
    /// when the job asks for it, and noted as read now.
    #[cfg(feature = "render")]
    pub(crate) fn read_behind(&self, path: &Path) -> Behind {
        self.note(path, Stamp::bytes(path));
        // The job's own way to the files: what this one noted stays with it.
        let source = match self {
            Source::Disk(..) => Source::disk(),
            other => other.clone(),
        };
        let path = path.to_owned();
        Behind::new(Box::new(move || source.read_shared(&path).map_err(|error| error.to_string())))
    }

    /// The stamp of a text just read: the one noted for it when its size and time are as
    /// they were then (as [`Stamp::now`] has it, the text is taken to be the same), else
    /// the hash of its bytes. Tools only: a player notes nothing.
    fn text_stamp(&self, path: &Path, bytes: &[u8], at: Option<Meta>) -> Stamp {
        #[cfg(feature = "protocol")]
        if let (Source::Disk(read, ..), Some(now)) = (self, at) {
            let read = read.borrow();
            let noted = read.iter().find(|(known, _)| same_path(known, path));
            if let Some((_, Stamp::Text(hash, Some(was)))) = noted {
                if *was == now {
                    return Stamp::Text(*hash, at);
                }
            }
        }
        #[cfg(not(feature = "protocol"))]
        let _ = path;
        Stamp::text(bytes, at)
    }

    /// Reads a text file the game names.
    pub(crate) fn read(&self, path: &Path) -> Result<String, RemoteError> {
        // The size and time first: a save between them and the read is seen next time.
        let at = matches!(self, Source::Disk(..)).then(|| meta(path)).flatten();
        let bytes = self.raw(path)?;
        self.note(path, Some(self.text_stamp(path, &bytes, at)));
        String::from_utf8(bytes.into_owned()).map_err(|_| RemoteError::Read {
            path: path.to_owned(),
            reason: "the file is not text: it is not valid UTF-8".to_owned(),
        })
    }

    /// The files in `folder` and below, each by its path from there with `/` between its
    /// parts, sorted: what an atlas's patterns are matched against. On disk, eight
    /// folders deep at most, and a folder whose name starts with `.` is left out. Only a
    /// program with the cook matches patterns: a player reads atlases cooked.
    #[cfg(feature = "protocol")]
    pub(crate) fn list(&self, folder: &Path) -> Vec<String> {
        let mut names = match self {
            Source::Disk(.., looked) => {
                let names = listed(folder);
                looked.borrow_mut().push((folder.to_owned(), Some(names.clone())));
                names
            }
            Source::Reader { .. } => Vec::new(),
            Source::Pack { folder: game, pack, .. } => {
                let under = inside(game, folder).map(|named| format!("{named}/")).unwrap_or_default();
                let names = pack.list().filter_map(|(name, _)| name.strip_prefix(under.as_str()));
                names.map(str::to_owned).collect()
            }
            Source::Over { folder: game, over, under, .. } => {
                let named = folder.strip_prefix(game).unwrap_or(folder);
                let mut names: Vec<String> =
                    over.iter().chain([under]).flat_map(|top| listed(&top.join(named))).collect();
                names.sort();
                names.dedup();
                names.retain(|name| self.on_disk(&folder.join(name)).is_file());
                names
            }
            Source::Memory(files) => files
                .iter()
                .filter_map(|(name, _)| name.strip_prefix(folder).ok())
                .filter_map(|path| {
                    let parts: Option<Vec<&str>> =
                        path.components().map(|part| part.as_os_str().to_str()).collect();
                    parts.map(|parts| parts.join("/"))
                })
                .collect(),
        };
        names.sort();
        names
    }

    /// Forgets what was read: the game is about to be loaded again.
    pub(crate) fn forget_reads(&self) {
        if let Source::Disk(read, set, looked) = self {
            looked.borrow_mut().clear();
            read.borrow_mut().clear();
            set.set(set.get() + 1);
        }
    }

    /// Whether every file read from disk is still what it was when it was read. Files
    /// held in memory change only by [`Source::put`], which its caller knows of; folders
    /// over the game's are read for one test and not looked at again.
    #[cfg(feature = "protocol")]
    pub(crate) fn unchanged(&self) -> bool {
        let Source::Disk(read, ..) = self else { return true };
        read.borrow().iter().all(|(path, stamp)| !stamp.moved(path))
    }

    /// The files read from disk that are no longer what they were when they were read,
    /// in the order they were first read: what a copy takes in before its next command
    /// (`copies.rs`).
    #[cfg(feature = "protocol")]
    pub(crate) fn changed(&self) -> Vec<PathBuf> {
        self.changed_among(None)
    }

    /// [`Source::changed`], of the files read as text and, of those read as bytes, only the
    /// ones `seen` names (all of them with `None`): what a session takes in before a
    /// command while a watcher looks at the files read as bytes (`watching.rs`).
    #[cfg(feature = "protocol")]
    pub(crate) fn changed_among(&self, seen: Option<&[PathBuf]>) -> Vec<PathBuf> {
        let Source::Disk(read, ..) = self else { return Vec::new() };
        let read = read.borrow();
        let asked = |path: &PathBuf, stamp: &Stamp| match (stamp, seen) {
            (Stamp::Bytes(..), Some(seen)) => seen.contains(path),
            _ => true,
        };
        read.iter()
            .filter(|(path, stamp)| asked(path, stamp) && stamp.moved(path))
            .map(|(path, _)| path.clone())
            .collect()
    }

    /// The files read from disk as bytes (pictures, sounds, fonts, models: what is cooked
    /// or played as it is), in the order they were first read.
    #[cfg(feature = "protocol")]
    pub(crate) fn bytes_read(&self) -> Vec<PathBuf> {
        let Source::Disk(read, ..) = self else { return Vec::new() };
        let read = read.borrow();
        read.iter()
            .filter(|(_, stamp)| matches!(stamp, Stamp::Bytes(..)))
            .map(|(path, _)| path.clone())
            .collect()
    }

    /// A number that is the same for as long as the files read as bytes are the same files:
    /// a watcher over [`Source::bytes_read`] watches what it should while it is.
    #[cfg(feature = "protocol")]
    pub(crate) fn bytes_set(&self) -> u64 {
        match self {
            Source::Disk(_, set, _) => set.get(),
            _ => 0,
        }
    }

    /// Whether `path` was read and is no longer what it was then.
    #[cfg(feature = "protocol")]
    pub(crate) fn moved(&self, path: &Path) -> bool {
        let Source::Disk(read, ..) = self else { return false };
        let read = read.borrow();
        read.iter().find(|(known, _)| known == path).is_some_and(|(path, stamp)| stamp.moved(path))
    }

    /// Every file read from disk with what it was then, to be put back by
    /// [`Source::put_reads`] when a load that cleared them fails part way: the game runs
    /// on as it was, and so must the watch over its files.
    #[cfg(feature = "protocol")]
    pub(crate) fn reads(&self) -> Option<Vec<(PathBuf, Stamp)>> {
        let Source::Disk(read, ..) = self else { return None };
        Some(read.borrow().clone())
    }

    /// Puts back what [`Source::reads`] answered, keeping any file read since that it
    /// did not have.
    #[cfg(feature = "protocol")]
    pub(crate) fn put_reads(&self, reads: Vec<(PathBuf, Stamp)>) {
        let Source::Disk(read, set, _) = self else { return };
        set.set(set.get() + 1);
        let mut read = read.borrow_mut();
        let since: Vec<_> =
            read.drain(..).filter(|(path, _)| !reads.iter().any(|(known, _)| known == path)).collect();
        read.extend(reads);
        read.extend(since);
    }

    /// Where on disk a file the game names is to be written so that this source reads it
    /// back: where it is named, or for folders over the game's, in the first of them.
    /// None for files held in memory or read from a host.
    #[cfg(feature = "tsx")]
    pub(crate) fn place_for(&self, path: &Path) -> Option<PathBuf> {
        match self {
            Source::Disk(..) => Some(path.to_owned()),
            #[cfg(feature = "protocol")]
            Source::Over { folder, over, .. } => {
                let named = path.strip_prefix(folder).ok()?;
                over.first().map(|top| top.join(named))
            }
            _ => None,
        }
    }

    /// Notes a file as it is now, as if it had just been read: a change that was taken
    /// in, or that could not be and is not to be taken in again until it changes again.
    #[cfg(feature = "protocol")]
    pub(crate) fn seen(&self, path: &Path) {
        let Source::Disk(read, ..) = self else { return };
        let mut read = read.borrow_mut();
        let Some((_, stamp)) = read.iter_mut().find(|(known, _)| known == path) else { return };
        let now = stamp.now(path);
        // A file that is gone stays as it was, and is found changed until it is back.
        if let Some(now) = now {
            *stamp = now;
        }
    }

    /// Replaces a file held in memory, or adds it. The disk is never written.
    pub(crate) fn put(&mut self, path: &Path, contents: Vec<u8>) {
        let Source::Memory(files) = self else { return };
        match files.iter_mut().find(|(name, _)| name == path) {
            Some((_, old)) => *old = std::sync::Arc::new(contents),
            None => files.push((path.to_owned(), std::sync::Arc::new(contents))),
        }
    }
}

/// The files on disk in `folder` and below, each by its path from there with `/` between
/// its parts, sorted: eight folders deep at most, leaving out a folder whose name starts
/// with `.`. What an atlas's patterns are matched against. A game served by a bare file
/// name (`frost mcp game.toml`, as `.mcp.json` starts it) has the empty path for its
/// folder, which is the folder the program runs in: it was read as no folder at all, so a
/// copy of such a game had no files (`E0476`).
pub fn listed(folder: &Path) -> Vec<String> {
    let folder = if folder.as_os_str().is_empty() { Path::new(".") } else { folder };
    fn walk(folder: &Path, at: &str, depth: u32, names: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(folder) else { return };
        for entry in entries.flatten() {
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue };
            let path = if at.is_empty() { name.clone() } else { format!("{at}/{name}") };
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => {
                    if depth < 8 && !name.starts_with('.') {
                        walk(&entry.path(), &path, depth + 1, names);
                    }
                }
                Ok(_) => names.push(path),
                Err(_) => {}
            }
        }
    }
    let mut names = Vec::new();
    walk(folder, "", 0, &mut names);
    names.sort();
    names
}

#[cfg(all(feature = "protocol", feature = "tsx"))]
impl Source {
    /// A text file the game names, as [`Source::read`] reads it, kept with its size and
    /// time in the tools: while those are the same it is that text again, at the cost of
    /// one `stat` (the rule [`Stamp::now`] holds a text to). The screens compiler reads so.
    pub(crate) fn read_kept(&self, path: &Path) -> Result<String, RemoteError> {
        let Some(at) = matches!(self, Source::Disk(..)).then(|| meta(path)).flatten() else {
            return self.read(path);
        };
        if let Some(text) = texts::kept(path, at) {
            let stamp = self.text_stamp(path, text.as_bytes(), Some(at));
            self.put_stamp(path, stamp, same_path);
            return Ok(text);
        }
        let text = self.read(path)?;
        texts::keep(path, at, &text);
        Ok(text)
    }
}

#[cfg(all(feature = "tsx", not(feature = "protocol")))]
impl Source {
    /// A text file the game names: without the tools' protocol, as [`Source::read`] reads it.
    pub(crate) fn read_kept(&self, path: &Path) -> Result<String, RemoteError> {
        self.read(path)
    }
}

/// Whether two paths are one: the same bytes, or the same parts (`Path`'s `==`, which
/// reads every part). Two that end in a plain name (no separator or `.` last) are not one when
/// that last name differs, which is told without reading the parts. Tools only.
#[cfg(feature = "protocol")]
fn same_path(a: &Path, b: &Path) -> bool {
    let (x, y) = (a.as_os_str().as_encoded_bytes(), b.as_os_str().as_encoded_bytes());
    if x == y {
        return true;
    }
    let parted = |c: &u8| std::path::is_separator(char::from(*c));
    let plain = |p: &[u8]| p.last().is_some_and(|c| !parted(c) && *c != b'.');
    let last = |p: &'_ [u8]| -> usize { p.iter().rposition(parted).map_or(0, |at| at + 1) };
    if plain(x) && plain(y) && x[last(x)..] != y[last(y)..] {
        return false;
    }
    a == b
}

/// The texts the tools read from disk, each with the size and time it had: a text read
/// again while those are the same is this one, with no file opened. Per thread, as a
/// session is; a text over `MOST` bytes is not kept, nor more than `MANY` texts.
#[cfg(all(feature = "protocol", feature = "tsx"))]
mod texts {
    use super::Meta;
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};

    const MOST: usize = 1 << 20;
    const MANY: usize = 4096;

    thread_local! {
        static KEPT: std::cell::RefCell<HashMap<PathBuf, (Meta, String)>> = Default::default();
    }

    /// The text kept for `path` when it was kept at the size and time `at`.
    pub(super) fn kept(path: &Path, at: Meta) -> Option<String> {
        KEPT.with_borrow(|kept| kept.get(path).filter(|(was, _)| *was == at).map(|(_, text)| text.clone()))
    }

    pub(super) fn keep(path: &Path, at: Meta, text: &str) {
        if text.len() > MOST {
            return;
        }
        KEPT.with_borrow_mut(|kept| {
            if kept.len() >= MANY && !kept.contains_key(path) {
                kept.clear();
            }
            match kept.get_mut(path) {
                Some(old) => {
                    old.0 = at;
                    old.1.clear();
                    old.1.push_str(text);
                }
                None => drop(kept.insert(path.to_owned(), (at, text.to_owned()))),
            }
        });
    }
}

#[cfg(all(test, feature = "protocol"))]
mod tests {
    use super::*;

    /// The folder of a game named by a bare file name is the empty path: it lists what the
    /// folder the program runs in holds, as "." does (a copy of it was made empty).
    #[test]
    fn the_empty_folder_is_the_folder_the_program_runs_in() {
        let here = listed(Path::new("."));
        assert!(here.iter().any(|name| name == "Cargo.toml"), "{here:?}");
        assert_eq!(listed(Path::new("")), here);
    }

    /// Two paths are one exactly when `Path`'s `==` says so, told quickly when they differ.
    #[test]
    fn two_paths_are_one_as_path_says() {
        let pairs = [
            ("game/ui/a.tsx", "game/ui/a.tsx"),
            ("game/ui/a.tsx", "game/ui/b.tsx"),
            ("game/ui/a.tsx", "game/ui//a.tsx"),
            ("game/./ui/a.tsx", "game/ui/a.tsx"),
            ("game/ui/", "game/ui"),
            ("game/ui/.", "game/ui"),
            ("game/ui/..", "game"),
            ("a.tsx", "b/a.tsx"),
            ("", "."),
        ];
        for (a, b) in pairs {
            assert_eq!(same_path(Path::new(a), Path::new(b)), Path::new(a) == Path::new(b), "{a} {b}");
        }
    }

    /// A text read again while its size and time are as they were is the text kept from
    /// the read before, with no file opened; one whose size or time moved is read anew.
    #[cfg(feature = "tsx")]
    #[test]
    fn a_text_unchanged_by_its_size_and_time_is_not_read_again() {
        let root = frost_platform::test_folder().join(format!("frost_remote_kept_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let file = root.join("screen.tsx");
        fs::write(&file, "one").unwrap();
        let source = Source::disk();
        assert_eq!(source.read_kept(&file).unwrap(), "one");
        // Other bytes of the same size, put back at the time it had: taken to be the same.
        let time = fs::metadata(&file).unwrap().modified().unwrap();
        fs::write(&file, "two").unwrap();
        fs::File::options().write(true).open(&file).unwrap().set_modified(time).unwrap();
        assert_eq!(source.read_kept(&file).unwrap(), "one");
        assert!(source.unchanged(), "the kept read is noted as a read");
        fs::write(&file, "three").unwrap();
        assert_eq!(source.read_kept(&file).unwrap(), "three");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_folder_over_the_game_s_is_read_first_and_the_game_s_files_where_it_has_none() {
        let root = frost_platform::test_folder().join(format!("frost_remote_over_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (game, lower, top) = (root.join("game"), root.join("lower"), root.join("top"));
        for (folder, files) in [
            (&game, &[("a.luau", "game"), ("b.luau", "game"), ("art/c.png", "game")][..]),
            (&lower, &[("b.luau", "lower"), ("art/d.png", "lower")][..]),
            (&top, &[("a.luau", "top"), ("b.luau", "top")][..]),
        ] {
            for (name, text) in files {
                fs::create_dir_all(folder.join(name).parent().unwrap()).unwrap();
                fs::write(folder.join(name), text).unwrap();
            }
        }
        let read = |over: Vec<PathBuf>, name: &str| {
            let source = Source::Over { folder: game.clone(), over, gone: Vec::new(), under: game.clone() };
            source.read(&game.join(name)).unwrap()
        };
        assert_eq!(read(vec![top.clone(), lower.clone()], "a.luau"), "top");
        assert_eq!(read(vec![lower.clone()], "b.luau"), "lower");
        assert_eq!(read(vec![top.clone(), lower.clone()], "art/c.png"), "game");
        let source = Source::Over {
            folder: game.clone(),
            over: vec![top.clone(), lower.clone()],
            gone: Vec::new(),
            under: game.clone(),
        };
        assert_eq!(source.list(&game.join("art")), ["c.png", "d.png"]);
        assert!(source.unchanged(), "folders over the game's are not looked at again");
        // A folder that takes a file away hides it below it, and only below it.
        let gone = vec![top.join("art/c.png"), lower.join("b.luau")];
        let source = Source::Over { folder: game.clone(), over: vec![top, lower], gone, under: game.clone() };
        assert!(source.read(&game.join("art/c.png")).is_err());
        assert_eq!(source.read(&game.join("b.luau")).unwrap(), "top");
        assert_eq!(source.list(&game.join("art")), ["d.png"]);
        let _ = fs::remove_dir_all(&root);
    }
}

/// A path of the game as its name in a pack: from `folder`, with `/` between its parts,
/// a `..` taking back the part before it. `None` for a path outside `folder`; the empty
/// name for `folder` itself.
pub(crate) fn inside(folder: &Path, path: &Path) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    for part in path.strip_prefix(folder).ok()?.components() {
        match part {
            std::path::Component::Normal(name) => parts.push(name.to_str()?.to_owned()),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                parts.pop()?;
            }
            _ => return None,
        }
    }
    Some(parts.join("/"))
}

/// Whether the file handed over as `name` is the one a game asks for at `path`: the same
/// path, or the same once a `..` takes back the part before it (a model's picture named
/// from its own folder, `art/a/../textures/t.png`, handed over as `art/textures/t.png`).
fn named(name: &Path, path: &Path) -> bool {
    if name == path {
        return true;
    }
    let mut parts: Vec<std::path::Component> = Vec::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir
                if matches!(parts.last(), Some(std::path::Component::Normal(_))) =>
            {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.iter().collect::<PathBuf>() == name
}

#[cfg(test)]
mod lexical {
    use super::*;

    #[test]
    fn a_file_handed_over_is_found_by_a_name_that_goes_up_and_down_to_it() {
        let name = Path::new("game/art/textures/t.png");
        assert!(named(name, Path::new("game/art/a/../textures/t.png")));
        assert!(named(name, Path::new("game/./art/textures/t.png")));
        assert!(!named(name, Path::new("game/art/a/textures/t.png")));
        assert!(!named(name, Path::new("game/art/a/../../textures/t.png")));
    }
}

#[cfg(all(test, feature = "render"))]
mod bytes {
    use super::*;

    #[test]
    fn memory_reads_borrow_and_shared_reads_do_not_copy_a_files_bytes() {
        let source = Source::memory(Path::new("game.toml"), [("art/model.vmsh".into(), vec![7; 4096])]);
        let path = Path::new("art/model.vmsh");
        let first = source.raw(path).unwrap();
        assert!(matches!(first, Cow::Borrowed(_)));
        let second = source.read_shared(path).unwrap();
        assert_eq!(first.as_ptr(), second.as_ptr());
    }

    #[test]
    fn host_bytes_have_no_owner_after_the_consumer_drops_them() {
        let source = Source::host(|_| Ok(vec![7; 4096]), Path::new(""));
        let bytes = source.read_shared(Path::new("model.vmsh")).unwrap();
        let weak = std::sync::Arc::downgrade(&bytes);
        assert_eq!(std::sync::Arc::strong_count(&bytes), 1);
        drop(bytes);
        assert!(weak.upgrade().is_none(), "the source must not keep the raw file");
    }

    #[test]
    fn a_file_read_behind_is_read_where_its_bytes_are_asked_for_and_once() {
        thread_local!(static READS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        let source = Source::host(
            |path| {
                READS.set(READS.get() + u32::from(path.ends_with("a.png")));
                Ok(vec![7; 16])
            },
            Path::new(""),
        );
        let behind = std::sync::Arc::new(source.read_behind(Path::new("art/a.png")));
        let job = behind.clone();
        let there = std::thread::spawn(move || (job.is_ok(), READS.get())).join().unwrap();
        assert_eq!(there, (true, 1), "the job's thread reads it");
        assert_eq!(behind.as_ref().as_ref().unwrap()[..], [7; 16]);
        assert_eq!(READS.get(), 0, "and the thread that asked for the job never does");
    }

    #[cfg(feature = "protocol")]
    #[test]
    fn a_hosted_picture_is_read_again_on_reload_without_restarting_the_world() {
        use crate::{Changed, Session};
        thread_local! {
            // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
            #[allow(clippy::missing_const_for_thread_local)]
            static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        }
        fn read(path: &Path) -> Result<Vec<u8>, String> {
            // A host is asked for the list of files on their way (`later.rs`); this one has none.
            if path == Path::new(crate::later::FILE) {
                return Err("the page has no such file".to_owned());
            }
            if path == Path::new("scene.toml") {
                return Ok(
                    b"[hero]\nTransform = { x = 0.0, y = 0.0 }\nSprite = { image = 'hero.png' }".to_vec()
                );
            }
            assert_eq!(path, Path::new("hero.png"));
            let alpha = READS.with(|reads| {
                reads.set(reads.get() + 1);
                reads.get() as u8
            });
            Ok(frost_assets::image::encode(1, 1, &[255, 255, 255, alpha]))
        }
        let mut session =
            Session::from_reader_keeping(Path::new("scene.toml"), read, |_, _| None, None).unwrap();
        let before = session.checksum();
        let count = READS.with(std::cell::Cell::get);
        assert_eq!(
            session.file_changed(Path::new("hero.png"), std::time::SystemTime::now()).unwrap(),
            Changed::Redrawn("hero.png".into())
        );
        assert_eq!(READS.with(std::cell::Cell::get), count + 1);
        assert_eq!(session.checksum(), before);
    }

    #[test]
    fn a_hosted_game_reads_changed_files_again_and_can_reset() {
        use crate::Session;
        thread_local! {
            // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
            #[allow(clippy::missing_const_for_thread_local)]
            static FILES: std::cell::RefCell<(String, usize)> = const { std::cell::RefCell::new((String::new(), 0)) };
        }
        fn read(path: &Path) -> Result<Vec<u8>, String> {
            // A host is asked for the list of files on their way (`later.rs`); this one has none.
            if path == Path::new(crate::later::FILE) {
                return Err("the page has no such file".to_owned());
            }
            FILES.with_borrow_mut(|(scene, reads)| {
                assert_eq!(path, Path::new("scene.toml"));
                *reads += 1;
                Ok(scene.as_bytes().to_vec())
            })
        }
        FILES.with_borrow_mut(|(scene, _)| *scene = "[hero]\nTransform = { x = 1.0, y = 2.0 }".into());
        let mut session =
            Session::from_reader_keeping(Path::new("scene.toml"), read, |_, _| None, None).unwrap();
        let before = session.checksum();
        let reads = FILES.with_borrow(|(_, reads)| *reads);
        session.reset().unwrap();
        assert_eq!(session.checksum(), before);
        assert!(FILES.with_borrow(|(_, now)| *now) > reads);
        FILES.with_borrow_mut(|(scene, _)| *scene = "[hero]\nTransform = { x = 3.0, y = 2.0 }".into());
        session.file_changed(Path::new("scene.toml"), std::time::SystemTime::now()).unwrap();
        assert_ne!(session.checksum(), before);
        let changed = session.checksum();
        session.reset().unwrap();
        assert_eq!(session.checksum(), changed);
    }
}
