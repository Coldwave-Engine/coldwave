//! Watching files by asking the file system for their modification times and sizes.
//!
//! A save is not one event. Most programs empty a file and then write it, so for a
//! moment the file is there, newer, and holds nothing or half of itself; a look in that
//! moment that reported the change would hand the reader a script of no lines. So a
//! change is reported only once the file has looked the same on two polls in a row.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// For a unit test: the test build's own folder for what a test writes, `tmp` in the
/// build's target folder (what Cargo names `CARGO_TARGET_TMPDIR` for an integration test,
/// and not for a unit test), made if it is not there. Not the system's folder for such
/// files: that is shared with every program, and an old folder of a reused process id, or
/// a sandbox that may not write there, failed a gate (10 Dec). A test removes what it
/// makes in it.
#[doc(hidden)]
pub fn test_folder() -> PathBuf {
    // The program is `TARGET/PROFILE/deps/NAME`.
    let program = std::env::current_exe().expect("a test knows its own program");
    let target = program.ancestors().nth(3).expect("a test's program is in TARGET/PROFILE/deps");
    let folder = target.join("tmp");
    fs::create_dir_all(&folder).expect("the test build's folder can be written");
    folder
}

/// A path as text with `/` between its parts on every system. Everything the engine
/// prints or reports a file by goes through this, so a message, a protocol reply and a
/// test read the same on Windows as elsewhere. Windows opens a path written this way.
/// `canonicalize` there gives a path in its long form (`\\?\C:\work`), which is written
/// here as people and other programs write it (`C:/work`).
pub fn slashed(path: &Path) -> String {
    with_slashes(&path.to_string_lossy(), std::path::MAIN_SEPARATOR)
}

/// `text` with `/` wherever it has `separator`, the system's own mark between the parts
/// of a path.
fn with_slashes(text: &str, separator: char) -> String {
    if separator == '/' {
        return text.to_owned();
    }
    let text = text.replace(separator, "/");
    match text.strip_prefix("//?/") {
        // A folder another machine shares: `\\?\UNC\server\share`.
        Some(shared) if shared.starts_with("UNC/") => format!("/{}", &shared[3..]),
        Some(drive) if drive.as_bytes().get(1) == Some(&b':') => drive.to_owned(),
        _ => text,
    }
}

/// A path beside `place` for something made to be renamed into it, given to no other
/// writer: not another program (its process id is in the name) and not another thread of
/// this one (nor another call of the same thread: a number this program counts up). A name
/// of the process alone was given to two threads of one `frost test` cooking one picture
/// at once, and the second one's rename found nothing (E0409). Every cache of the engine
/// stages here, and puts what it made in place by [`put_whole`].
pub fn beside(place: &Path) -> PathBuf {
    static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let number = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = place.file_name().map_or_else(|| "made".into(), |name| name.to_string_lossy());
    place.with_file_name(format!(".{name}.{}.{number}.making", std::process::id()))
}

/// Puts `made` (a file or a folder [`beside`] made) at `place` by one rename, so a reader
/// finds all of it or nothing. For what is kept under a key of its contents: when `place`
/// could not be renamed onto because another writer of the same key put it there first,
/// that one is this one's too, `made` is taken away and the answer is `Ok`. When what
/// refused the rename is gone by the time it is looked for (a cache that lets go of its
/// oldest, [`take_away`]), the place is free and `made` is put there after all. On any
/// error `made` is taken away.
pub fn put_whole(made: &Path, place: &Path) -> std::io::Result<()> {
    // Looked at before `made` is taken away: it is all there is if `place` is gone. Each
    // turn needs another program to put one there and take it away again in between.
    let mut turns = 0;
    let done = loop {
        match fs::rename(made, place) {
            Err(_) if place.exists() => break Ok(()),
            Err(_) if made.exists() && turns < 64 => turns += 1,
            done => break done,
        }
    };
    if made.exists() {
        let _ = if made.is_dir() { fs::remove_dir_all(made) } else { fs::remove_file(made) };
    }
    done
}

/// Takes `place` (a kept folder) away so that a reader finds all of it or nothing: it is
/// renamed out of the way first, then removed.
pub fn take_away(place: &Path) -> std::io::Result<()> {
    let gone = beside(place);
    fs::rename(place, &gone)?;
    fs::remove_dir_all(&gone)
}

/// Writes a file that only the user who runs the program may read (mode 0600 where the
/// system has modes), whole or not at all: the contents go to a file beside it first,
/// which is then renamed over it, so a reader never sees half of it. For a secret
/// another program of the same user reads, such as a session's token.
pub fn write_private(file: &Path, contents: &[u8]) -> std::io::Result<()> {
    let beside = beside(file);
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let written =
        options.open(&beside).and_then(|mut opened| std::io::Write::write_all(&mut opened, contents));
    match written.and_then(|()| fs::rename(&beside, file)) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = fs::remove_file(&beside);
            Err(error)
        }
    }
}

/// What a file looks like from outside: when it was modified, and how long it is.
type Stamp = (SystemTime, u64);

/// One watched file.
#[derive(Clone, Debug)]
struct Watched {
    path: PathBuf,
    /// What the file looked like when it was last reported, or when the watch began.
    told: Option<Stamp>,
    /// What it looked like at the last poll, when that was something new.
    pending: Option<Stamp>,
}

impl Watched {
    /// Takes in what the file looks like now. Returns the stamp to report: a look that
    /// differs from what was told and is the same as the poll before saw.
    fn look(&mut self, now: Option<Stamp>) -> Option<Stamp> {
        // A file that is missing right now is being replaced: wait for it.
        let now = now?;
        if Some(now) == self.told {
            self.pending = None;
            return None;
        }
        if self.pending != Some(now) {
            self.pending = Some(now);
            return None;
        }
        (self.told, self.pending) = (Some(now), None);
        Some(now)
    }
}

/// A set of files, and what each looked like when it was last reported.
#[derive(Clone, Debug)]
pub struct Watch {
    files: Vec<Watched>,
}

impl Watch {
    /// Starts watching files as they are now. A file that does not exist yet is watched
    /// too, and counts as changed when it appears.
    pub fn new(paths: impl IntoIterator<Item = PathBuf>) -> Self {
        let watched = |path: PathBuf| Watched { told: stamp(&path), pending: None, path };
        Self { files: paths.into_iter().map(watched).collect() }
    }

    /// The files being watched.
    pub fn paths(&self) -> impl Iterator<Item = &Path> {
        self.files.iter().map(|file| file.path.as_path())
    }

    /// Looks at every file once and calls `changed`, with the new modification time, for
    /// each that changed and has settled: its time or size is not what was reported
    /// last, and is what the poll before this one saw. So a change is reported one poll
    /// after it is first seen, and a file caught half-written is not reported until it
    /// is whole. Poll at a steady pace, such as once a frame. A file that is missing
    /// right now is skipped and keeps its old time: editors that save by replacing a
    /// file make it vanish for a moment.
    pub fn poll(&mut self, mut changed: impl FnMut(&Path, SystemTime)) {
        for file in &mut self.files {
            if let Some((time, _)) = file.look(stamp(&file.path)) {
                changed(&file.path, time);
            }
        }
    }
}

/// How often a [`Watcher`] looks at its files at most. A save is noticed within two looks.
const EVERY: Duration = Duration::from_millis(10);

/// How many times a look's own time a [`Watcher`] rests after it, when that is longer than
/// [`EVERY`]: its thread is at work a tenth of the time at most, whatever the number of files
/// (measured: a look at 10,000 files takes some 10 ms, and resting 10 ms after each kept half
/// a core asking the file system). A few files are looked at every 10 ms; many, less often,
/// so a save is noticed within about two rests and a look, which grows with the files.
const REST: u32 = 9;

/// One change a [`Watcher`] saw: the file, its new modification time, and when it was
/// noticed.
pub type Seen = (PathBuf, SystemTime, Instant);

/// A [`Watch`] looked at on a thread of its own, resting `EVERY` or `REST` times a look's
/// own time after each look, whichever is longer, so that a save is noticed
/// when it has settled and not when a frame comes round to look: a game whose frame takes
/// 200 ms noticed a save 200 to 400 ms late. What changed is handed to `then` on that
/// thread first (a C# script's compile starts there at once, beside the frame), and is
/// then kept for [`Watcher::changed`]. The thread ends soon after the watcher is dropped,
/// and with the program. Two looks `EVERY` apart, where they were a frame apart: a
/// display at 120 frames a second looked 8 ms apart.
pub struct Watcher {
    seen: Arc<Mutex<Vec<Seen>>>,
    /// Set as something is kept for [`Watcher::changed`], cleared as it is taken: see
    /// [`Watcher::waiting`].
    waiting: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    /// How many looks have ended: see [`Watcher::looks`].
    looks: Arc<AtomicU64>,
    paths: Vec<PathBuf>,
    /// For a test that runs frames by hand: no thread, and one look each time it is asked.
    by_hand: Option<Mutex<Watch>>,
}

impl Watcher {
    /// Watches `paths` as they are now (see [`Watch::new`]) on a thread of its own.
    pub fn start(paths: impl IntoIterator<Item = PathBuf>, then: impl Fn(&Path) + Send + 'static) -> Self {
        let mut watch = Watch::new(paths);
        let paths: Vec<PathBuf> = watch.paths().map(Path::to_owned).collect();
        let (seen, stop) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicBool::new(false)));
        let (keep, stopped) = (Arc::clone(&seen), Arc::clone(&stop));
        let waiting = Arc::new(AtomicBool::new(false));
        let raise = Arc::clone(&waiting);
        let counted = Arc::new(AtomicU64::new(0));
        let count = Arc::clone(&counted);
        std::thread::spawn(move || {
            while !stopped.load(Ordering::Relaxed) {
                let (mut changed, began) = (Vec::new(), Instant::now());
                watch.poll(|path, saved| changed.push((path.to_owned(), saved)));
                let rest = EVERY.max(began.elapsed() * REST);
                for (path, saved) in changed {
                    let noticed = Instant::now();
                    then(&path);
                    keep.lock().unwrap_or_else(PoisonError::into_inner).push((path, saved, noticed));
                    raise.store(true, Ordering::Release);
                }
                count.fetch_add(1, Ordering::Release);
                std::thread::sleep(rest);
            }
        });
        Self { seen, waiting, stop, looks: counted, paths, by_hand: None }
    }

    /// For a test that runs frames by hand: a watch with no thread, which looks once each
    /// time [`Watcher::changed`] is asked, as a frame looked before there was a thread.
    #[doc(hidden)]
    pub fn by_hand(paths: impl IntoIterator<Item = PathBuf>) -> Self {
        let watch = Watch::new(paths);
        let paths = watch.paths().map(Path::to_owned).collect();
        let (seen, stop) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicBool::new(false)));
        Self {
            seen,
            waiting: Arc::new(AtomicBool::new(false)),
            stop,
            looks: Arc::new(AtomicU64::new(0)),
            paths,
            by_hand: Some(Mutex::new(watch)),
        }
    }

    /// What changed since this was last asked, in the order it was seen.
    pub fn changed(&self) -> Vec<Seen> {
        let mut kept = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        self.waiting.store(false, Ordering::Release);
        let mut seen = std::mem::take(&mut *kept);
        drop(kept);
        if let Some(watch) = &self.by_hand {
            let mut watch = watch.lock().unwrap_or_else(PoisonError::into_inner);
            watch.poll(|path, saved| seen.push((path.to_owned(), saved, Instant::now())));
        }
        seen
    }

    /// The files being watched.
    pub fn paths(&self) -> impl Iterator<Item = &Path> {
        self.paths.iter().map(PathBuf::as_path)
    }

    /// How many looks its thread has ended, each with what it saw kept for
    /// [`Watcher::changed`]: a save made before a look began and settled is kept by the end
    /// of the second look that begins after it, whatever the machine's load.
    pub fn looks(&self) -> u64 {
        self.looks.load(Ordering::Acquire)
    }

    /// True from the moment a change is kept for [`Watcher::changed`] until it is taken: what
    /// was handed to `then` is done with (a C# script's compile has ended), so a frame of
    /// several steps can stop between two and take the change in at once, rather than after
    /// its last (`Play::stop_when`). A watch looked at by hand never raises it.
    pub fn waiting(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.waiting)
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn stamp(path: &Path) -> Option<Stamp> {
    let metadata = fs::metadata(path).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

/// Whether users other than a file's owner may read it (a secret's file must not let
/// them). Where the system keeps no such modes, `false`: say so where it matters.
pub fn others_may_read(file: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(file).is_ok_and(|meta| meta.permissions().mode() & 0o077 != 0)
    }
    #[cfg(not(unix))]
    {
        let _ = file;
        false
    }
}

/// Fills `bytes` from the system's source of secret randomness: `/dev/urandom`, or the
/// browser's `crypto`. Where there is none we read yet, an error says so.
pub fn random_bytes(bytes: &mut [u8]) -> std::io::Result<()> {
    #[cfg(target_os = "emscripten")]
    {
        crate::web::random_bytes(bytes)
    }
    #[cfg(all(unix, not(target_os = "emscripten")))]
    {
        std::io::Read::read_exact(&mut fs::File::open("/dev/urandom")?, bytes)
    }
    #[cfg(not(unix))]
    {
        let _ = bytes;
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "secret random bytes are read on Unix only for now",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_private_file_is_written_whole_for_its_user_alone() {
        let folder = crate::test_folder().join(format!("frost_platform_private_{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("session.json");
        write_private(&file, b"one").unwrap();
        write_private(&file, b"two").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"two");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let left: Vec<_> = fs::read_dir(&folder).unwrap().flatten().map(|entry| entry.file_name()).collect();
        assert_eq!(left.len(), 1, "nothing is left beside it: {left:?}");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn what_a_cache_lets_go_of_while_another_puts_it_there_is_there_after_all() {
        // One key, made again and again by three at once while a fourth lets go of it, as
        // a cache's oldest is. A rename refused because the key was there used to answer
        // with that refusal when it was gone a moment later, and what was made with it.
        let folder = crate::test_folder().join(format!("frost_platform_whole_{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let place = folder.join("key");
        let over = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|scope| {
            let gone = scope.spawn(|| {
                while !over.load(std::sync::atomic::Ordering::Relaxed) {
                    let _ = take_away(&place);
                }
            });
            let made = [0, 1, 2].map(|_| {
                scope.spawn(|| {
                    (0..400).try_for_each(|_| {
                        let made = beside(&place);
                        fs::create_dir_all(&made)?;
                        for file in 0..8 {
                            fs::write(made.join(file.to_string()), "made")?;
                        }
                        put_whole(&made, &place)
                    })
                })
            });
            let made = made.map(|made| made.join().unwrap());
            over.store(true, std::sync::atomic::Ordering::Relaxed);
            gone.join().unwrap();
            for made in made {
                made.unwrap();
            }
        });
        let left = fs::read_dir(&folder).unwrap().filter(|entry| entry.as_ref().unwrap().path() != place);
        assert_eq!(left.count(), 0, "nothing half made or half gone is left");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_path_is_written_with_slashes_on_every_system() {
        // What Windows makes of a joined path, on any machine that runs this test.
        assert_eq!(with_slashes("game\\art\\tiles.png", '\\'), "game/art/tiles.png");
        assert_eq!(with_slashes("C:\\work\\game\\game.toml", '\\'), "C:/work/game/game.toml");
        // The long form `canonicalize` gives there, of a drive and of a shared folder.
        assert_eq!(with_slashes(r"\\?\C:\work\game.toml", '\\'), "C:/work/game.toml");
        assert_eq!(with_slashes(r"\\?\UNC\server\art\a.png", '\\'), "//server/art/a.png");
        assert_eq!(with_slashes(r"\\server\art\a.png", '\\'), "//server/art/a.png");
        // Where `/` is the separator a backslash is part of a name and is left alone.
        assert_eq!(with_slashes("game/odd\\name.png", '/'), "game/odd\\name.png");
        // And the real thing, whatever this system joins with.
        assert_eq!(slashed(&Path::new("game").join("art").join("tiles.png")), "game/art/tiles.png");
    }
    use std::time::Duration;

    /// What two polls report: the first sees a change, the second that it has settled.
    fn changes(watch: &mut Watch) -> Vec<PathBuf> {
        let mut changed = Vec::new();
        watch.poll(|path, _| changed.push(path.to_owned()));
        assert_eq!(changed, Vec::<PathBuf>::new(), "nothing is reported the moment it is first seen");
        watch.poll(|path, _| changed.push(path.to_owned()));
        changed
    }

    #[test]
    fn a_file_caught_half_written_is_reported_once_and_whole() {
        let at =
            |seconds: u64, length: u64| Some((SystemTime::UNIX_EPOCH + Duration::from_secs(seconds), length));
        let mut file = Watched { path: PathBuf::new(), told: at(1, 40), pending: None };
        // A save, seen in the middle: emptied, then written, then at rest.
        assert_eq!(file.look(at(2, 0)), None, "emptied: seen, not told");
        assert_eq!(file.look(at(2, 55)), None, "written: it changed again, so wait");
        assert_eq!(file.look(at(2, 55)), at(2, 55), "the same twice: told, whole");
        assert_eq!(file.look(at(2, 55)), None, "and told once");
        // Written again in the same tick of a coarse clock: the size gives it away.
        assert_eq!((file.look(at(2, 60)), file.look(at(2, 60))), (None, at(2, 60)));
        // Gone for a moment while an editor replaces it, then back as it was told: nothing.
        assert_eq!((file.look(None), file.look(at(2, 60)), file.look(at(2, 60))), (None, None, None));
        // A change that is undone before it settles was never one.
        assert_eq!((file.look(at(3, 0)), file.look(at(2, 60)), file.look(at(2, 60))), (None, None, None));
    }

    /// Sets a file's modification time, so the test does not depend on the clock's grain.
    fn touch(path: &Path, seconds_from_now: u64) {
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(SystemTime::now() + Duration::from_secs(seconds_from_now)).unwrap();
    }

    #[test]
    fn a_save_by_rename_or_by_delete_and_create_is_one_change_whatever_its_time() {
        // Many editors do not write a file in place: they write a new one beside it and
        // rename that over the old, or delete the old and create it again. The file is
        // then another one under the same name, missing for a moment in between, and its
        // time need not be later than the old one's. The watch looks at the name.
        let folder = crate::test_folder().join(format!("frost_platform_rename_{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (file, beside) = (folder.join("a.luau"), folder.join(".a.luau.tmp"));
        fs::write(&file, "one").unwrap();
        let mut watch = Watch::new([file.clone()]);
        let mut seen = Vec::new();
        let mut looks = |watch: &mut Watch, count: usize| {
            let before = seen.len();
            (0..count).for_each(|_| watch.poll(|_, time| seen.push(time)));
            seen.len() - before
        };

        // Written beside and renamed over, with a time an hour before the old file's.
        fs::write(&beside, "two!").unwrap();
        let earlier = SystemTime::now() - Duration::from_secs(3600);
        fs::File::options().write(true).open(&beside).unwrap().set_modified(earlier).unwrap();
        assert_eq!(looks(&mut watch, 2), 0, "the file beside it is not the watched one");
        fs::rename(&beside, &file).unwrap();
        assert_eq!(looks(&mut watch, 4), 1, "the rename is one change, though the time went back");

        // The same with the old file moved away first, and a look while there is none.
        fs::write(&beside, "three").unwrap();
        fs::rename(&file, folder.join("a.luau.bak")).unwrap();
        assert_eq!(looks(&mut watch, 2), 0, "missing: nothing to tell yet");
        fs::rename(&beside, &file).unwrap();
        assert_eq!(looks(&mut watch, 4), 1);

        // Deleted and created, seen between the two and while it is being written.
        fs::remove_file(&file).unwrap();
        assert_eq!(looks(&mut watch, 1), 0);
        fs::write(&file, "").unwrap();
        assert_eq!(looks(&mut watch, 1), 0, "created, and empty so far");
        fs::write(&file, "four, and longer").unwrap();
        assert_eq!(looks(&mut watch, 4), 1, "one change, of the whole file");
        assert_eq!(fs::read_to_string(&file).unwrap(), "four, and longer");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn only_files_whose_time_moved_are_reported_and_only_once() {
        let folder = crate::test_folder().join(format!("frost_platform_watch_{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (a, b, late) = (folder.join("a.luau"), folder.join("b.toml"), folder.join("late.luau"));
        fs::write(&a, "one").unwrap();
        fs::write(&b, "one").unwrap();
        let _ = fs::remove_file(&late);

        let mut watch = Watch::new([a.clone(), b.clone(), late.clone()]);
        assert_eq!(watch.paths().count(), 3);
        assert_eq!(changes(&mut watch), Vec::<PathBuf>::new(), "nothing changed since the watch began");

        touch(&a, 10);
        assert_eq!(changes(&mut watch), std::slice::from_ref(&a));
        assert_eq!(changes(&mut watch), Vec::<PathBuf>::new(), "a change is reported once");

        // A file that vanishes is not a change; it is one when it comes back different.
        fs::remove_file(&b).unwrap();
        assert_eq!(changes(&mut watch), Vec::<PathBuf>::new());
        fs::write(&b, "two").unwrap();
        touch(&b, 20);
        fs::write(&late, "new").unwrap();
        assert_eq!(changes(&mut watch), [b.clone(), late.clone()], "in the order they are watched");

        let mut seen = None;
        touch(&a, 30);
        let written = fs::metadata(&a).unwrap().modified().unwrap();
        watch.poll(|_, time| seen = Some(time));
        watch.poll(|_, time| seen = Some(time));
        assert_eq!(seen, Some(written), "the new time is passed on exactly");
        fs::remove_dir_all(&folder).unwrap();
    }
    #[test]
    fn a_watcher_notices_a_save_on_its_own_thread_and_hands_it_on_after_its_work() {
        let folder = crate::test_folder().join(format!("frost_platform_watcher_{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (a, b) = (folder.join("a.cs"), folder.join("b.cs"));
        fs::write(&a, "one").unwrap();
        fs::write(&b, "one").unwrap();
        let worked = Arc::new(Mutex::new(Vec::new()));
        let then = Arc::clone(&worked);
        let watcher =
            Watcher::start([a.clone(), b.clone()], move |path| then.lock().unwrap().push(path.to_owned()));
        assert_eq!(watcher.paths().collect::<Vec<_>>(), [a.as_path(), b.as_path()]);
        assert_eq!(watcher.changed(), Vec::<Seen>::new(), "nothing changed since the watch began");

        // Nobody polls: the watcher's thread looks by itself.
        touch(&b, 10);
        let written = fs::metadata(&b).unwrap().modified().unwrap();
        let began = Instant::now();
        let waiting = watcher.waiting();
        // Raised once the change is kept, after its work: what a frame stops its steps for.
        while !waiting.load(Ordering::Acquire) && began.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(EVERY);
        }
        assert_eq!(*worked.lock().unwrap(), std::slice::from_ref(&b), "raised after its work");
        let seen = watcher.changed();
        assert!(!waiting.load(Ordering::Acquire), "lowered as it is taken");
        let [(path, saved, noticed)] = &seen[..] else { panic!("one change, once: {seen:?}") };
        assert_eq!((path, *saved), (&b, written), "the file and its new time");
        assert!(*noticed >= began, "noticed after the save");
        assert_eq!(
            *worked.lock().unwrap(),
            std::slice::from_ref(&b),
            "its work was done before it was handed on"
        );
        std::thread::sleep(EVERY * 3);
        assert_eq!(watcher.changed(), Vec::<Seen>::new(), "and handed on once");
        drop(watcher);
        fs::remove_dir_all(&folder).unwrap();
    }
}
