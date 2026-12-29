//! What `dotnet` made of a folder the engine wrote, kept under a key of everything it was
//! made from, so that the same projects are not compiled twice: each script a game plays with
//! (`compiled.rs`, which makes the key of the same things itself), a game's scripts compiled
//! ahead of time for a desktop or a phone (`ship.rs`) and for a browser (`web.rs`),
//! Fusion's trees of a script (`fusion.rs`) and the machine code its module is compiled to
//! (`machine.rs`). One mechanism for every route.
//!
//! THE KEY. 128 bits over the path and bytes of every file in the folder as the
//! route hands it over (the scripts, the projects, `NuGet.config`: a route writes all it
//! asks for before it runs anything, or gives the same from memory: [`key`]), each command's program, arguments, working folder
//! (from the folder, when it is in it) and the variables it is given, and the bytes of every file outside it an argument names (read once for a program while its length and its time stay: [`known`]). What a
//! project reads outside its folder it names by a path written in it: the engine's
//! generator, in a folder named by the hash of every text of the engine's C# and of the
//! SDK's folder (`sdk::start`), and the packages, by name and version. A tool named by no
//! path with a version in it says its version into the folder (`machine.rs`: the C
//! compiler's `--version`).
//!
//! WHAT IT TAKES ON TRUST. The SDK in a folder of one name is one SDK (the folder names its
//! version). A package of one name and version is one package, as NuGet holds. A compile
//! reads nothing outside the folder that the folder or a command does not name. The
//! compilers give the same bytes for the same input (C# with `-deterministic`, Native AOT
//! and the WebAssembly tools of one SDK): and if one did not, a kept result is still one
//! the same input made.
//!
//! WHAT IS KEPT. Only a run that made `made`: one that failed runs again every time, so
//! that its errors are those of now. Only the files the route reads after it (`keep`), in
//! the route's own folder of the cache: every result used in the last [`WINDOW`], by any
//! program, and past that the [`MOST`] used last ([`SCRIPTS`] where each is one script's); a second writer that made the same key at
//! once, another process or another thread, keeps the first's. A result is taken away
//! whole (renamed away, then removed), so a reader finds all of it or none, and a reader
//! that finds none makes it again: slower, never wrong and never an error.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

/// How many results a route keeps: more than a gate compiles (about thirty games ahead of
/// time, 5 MB each).
const MOST: usize = 128;

/// How many a route keeps whose results are one script's each: a dozen versions of the largest
/// world there is, whose 154 scripts are half a megabyte each compiled for play. A gigabyte.
pub(super) const SCRIPTS: usize = 2000;

/// A key of 128 bits, eight bytes at a time as FNV-1a takes one: each word put in and
/// multiplied, then turned, so that what is high in a word reaches what is low in the key.
/// No two keys meet for a word that differs (each turn has an inverse).
pub(super) struct Key(u128);

impl Key {
    const START: u128 = 0x6C62_272E_07BB_0142_62B8_2175_6295_C58D;

    pub(super) fn new() -> Self {
        Self(Self::START)
    }

    fn word(&mut self, word: u64) {
        self.0 = (self.0 ^ u128::from(word)).wrapping_mul(Self::START).rotate_left(61);
    }

    /// The bytes, and how many they are.
    pub(super) fn add(&mut self, bytes: &[u8]) -> &mut Self {
        let (words, rest) = bytes.as_chunks::<8>();
        words.iter().for_each(|word| self.word(u64::from_le_bytes(*word)));
        let mut last = [0; 8];
        last[..rest.len()].copy_from_slice(rest);
        self.word(u64::from_le_bytes(last));
        self.word(bytes.len() as u64);
        self
    }

    /// As it names a folder.
    pub(super) fn text(&self) -> String {
        let mut end = Self(self.0);
        end.word(0);
        end.word(0);
        format!("{:032x}", end.0)
    }
}

/// The bytes of a file no run writes (a tool, what it reads), as 128 bits: read once for the
/// program while the file has the length and the time it had.
pub(super) fn known(file: &Path) -> [u8; 16] {
    type Known = HashMap<PathBuf, (u64, Option<SystemTime>, [u8; 16])>;
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let meta = fs::metadata(file).ok();
    let (long, when) = meta.map_or((0, None), |meta| (meta.len(), meta.modified().ok()));
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let known = known.get_or_insert_default();
    match known.get(file) {
        Some((length, time, bytes)) if when.is_some() && (*length, *time) == (long, when) => *bytes,
        _ => {
            let bytes = Key::new().add(&fs::read(file).unwrap_or_default()).0.to_le_bytes();
            known.insert(file.to_owned(), (long, when, bytes));
            bytes
        }
    }
}

/// Every file under `folder`, by its path from there, in order.
fn files(folder: &Path, under: &Path, into: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    let mut entries: Vec<PathBuf> = entries.filter_map(|entry| Some(entry.ok()?.path())).collect();
    entries.sort();
    for entry in entries {
        if entry.is_dir() {
            files(&entry, under, into);
        } else if let Ok(name) = entry.strip_prefix(under) {
            into.push(name.to_owned());
        }
    }
}

/// The key of `folder` with these files in it (each by its path from there), run by `steps`.
pub(super) fn key<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
    folder: &Path,
    steps: &[Command],
) -> String {
    let mut key = Key::new();
    for (name, bytes) in files {
        key.add(name.as_bytes()).add(bytes);
    }
    for step in steps {
        let program = Path::new(step.get_program());
        key.add(program.as_os_str().as_encoded_bytes()).add(&known(program));
        for argument in step.get_args() {
            key.add(argument.as_encoded_bytes());
            // One in the folder is among its files.
            let named = Path::new(argument);
            if !named.starts_with(folder) && named.is_file() {
                key.add(&known(named));
            }
        }
        // The folder itself by no name: it is keyed by what is in it, and a route may write
        // it under a name of its own each time (`machine.rs`).
        let at = step.get_current_dir().unwrap_or(Path::new(""));
        key.add(at.strip_prefix(folder).unwrap_or(at).as_os_str().as_encoded_bytes());
        for (name, value) in step.get_envs() {
            key.add(name.as_encoded_bytes());
            key.add(value.map_or(&b"\0unset"[..], |value| value.as_encoded_bytes()));
        }
    }
    key.text()
}

/// The folder of `cache` a result is kept in under `key`, whether one is there or not.
pub(super) fn place(cache: &Path, key: &str) -> PathBuf {
    cache.join("kept").join(key)
}

/// The folder a result is kept in under `key`, whole and used now; none when none is.
pub(super) fn found(cache: &Path, key: &str) -> Option<PathBuf> {
    let kept = place(cache, key);
    // Whole: every file `used` names is still there. A cleaner that deletes files and leaves
    // their folders takes parts of a result; what is left of it goes, and the steps run again.
    let whole = fs::read_to_string(kept.join("used"))
        .is_ok_and(|names| names.lines().all(|name| kept.join(name).exists()));
    if !whole {
        if kept.is_dir() {
            let _ = frost_platform::take_away(&kept);
        }
        return None;
    }
    // Used now: the last to go.
    let used = fs::File::options().write(true).open(kept.join("used"));
    let _ = used.and_then(|file| file.set_modified(SystemTime::now()));
    Some(kept)
}

/// Copies `from` (a file or a folder) to `to`, replacing what is there.
fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy(&entry.path(), &to.join(entry.file_name()))?;
        }
        return Ok(());
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    let _ = fs::remove_file(to);
    fs::copy(from, to).map(|_| ())
}

/// Runs `steps` in turn, up to the first that fails, on `folder` as the route wrote it,
/// unless a result of the same key is kept in `cache`: then the files of `keep` (paths
/// from `folder`) are put back as those steps left them, and nothing runs. A run that made
/// `made` is kept. Gives the kept folder of the key, which is there when the run was kept.
pub(super) fn run(
    cache: &Path,
    folder: &Path,
    mut steps: Vec<Command>,
    made: &Path,
    keep: &[&str],
) -> Result<PathBuf, String> {
    let key = match kept_or_key(cache, folder, &steps, keep) {
        Ok(kept) => return Ok(kept),
        Err(key) => key,
    };
    for step in &mut steps {
        let status = step
            .status()
            .map_err(|error| format!("`{}`: {error}", super::slashed(Path::new(step.get_program()))))?;
        if !status.success() {
            break;
        }
    }
    store(cache, folder, &key, made, keep);
    Ok(place(cache, &key))
}

/// What [`run`] does before it runs anything: the files of `keep` put back into `folder`
/// from a result kept under the key of `folder` and `steps`, giving the kept folder (`Ok`),
/// or that key, when none is kept (`Err`), for [`store`] once the steps were run some other
/// way that leaves the same files (`fusion.rs`: many scripts' walks in one process).
pub(super) fn kept_or_key(
    cache: &Path,
    folder: &Path,
    steps: &[Command],
    keep: &[&str],
) -> Result<PathBuf, String> {
    let mut written = Vec::new();
    files(folder, folder, &mut written);
    let read = |name: PathBuf| {
        let bytes = fs::read(folder.join(&name)).unwrap_or_default();
        (super::slashed(&name), bytes)
    };
    let written: Vec<(String, Vec<u8>)> = written.into_iter().map(read).collect();
    let files = written.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice()));
    let key = key(files, folder, steps);
    if let Some(kept) = found(cache, &key) {
        let back = keep.iter().try_for_each(|name| match kept.join(name).exists() {
            true => copy(&kept.join(name), &folder.join(name)),
            false => Ok(()),
        });
        if back.is_ok() {
            return Ok(kept);
        }
    }
    Err(key)
}

/// Keeps the files of `keep` in `folder` under `key` ([`kept_or_key`]), when the steps made `made`.
pub(super) fn store(cache: &Path, folder: &Path, key: &str, made: &Path, keep: &[&str]) {
    store_up_to(MOST, cache, folder, key, made, keep);
}

/// [`store`] in a route that keeps `most`.
pub(super) fn store_up_to(most: usize, cache: &Path, folder: &Path, key: &str, made: &Path, keep: &[&str]) {
    if !made.exists() {
        return;
    }
    let at = cache.join("kept");
    let kept = at.join(key);
    let making = frost_platform::beside(&kept);
    let copied = keep.iter().try_for_each(|name| match folder.join(name).exists() {
        true => copy(&folder.join(name), &making.join(name)),
        false => Ok(()),
    });
    // Whole or not at all: a folder of the key is one whose every file was copied.
    let names: Vec<&str> = keep.iter().copied().filter(|name| making.join(name).exists()).collect();
    match copied.and_then(|()| fs::write(making.join("used"), names.join("\n"))) {
        Ok(()) => {
            let _ = frost_platform::put_whole(&making, &kept);
        }
        Err(_) => {
            let _ = fs::remove_dir_all(&making);
        }
    }
    // Looked at once in every [`EVERY`] results kept, since each look reads every result's time.
    static KEPT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    if KEPT.fetch_add(1, std::sync::atomic::Ordering::Relaxed).is_multiple_of(EVERY) {
        prune(&at, most);
        clear(&at);
        clear(&cache.join("making"));
    }
}

/// How lately a result was used, by this program or another sharing the cache, for it to
/// be kept whatever the count: an hour. Longer than any one program goes between using a
/// result and asking for it again (the gate's C# lanes, which share one cache, took 23
/// minutes at a load of 100; an export walks every script and then reads every walk back),
/// so no program takes away what another is using: before, each kept only what it had
/// used itself since it started, and a program started later took away the walks of a
/// game of 200 scripts that another was about to read back. What the window holds past
/// [`MOST`] is what was made in an hour, and goes in the next look after it.
const WINDOW: std::time::Duration = std::time::Duration::from_secs(3600);

/// Lets go of all but the `most` results used last, and of none used in the last
/// [`WINDOW`], each taken away whole (`frost_platform::take_away`), so a reader finds all
/// of one or nothing.
pub(super) fn prune(at: &Path, most: usize) {
    let Ok(entries) = fs::read_dir(at) else { return };
    let used = |folder: &PathBuf| fs::metadata(folder.join("used")).and_then(|meta| meta.modified()).ok();
    let mut kept: Vec<(Option<std::time::SystemTime>, PathBuf)> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        // Not one being made beside them (`frost_platform::beside`, a name with a dot first).
        .filter(|folder| !folder.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.')))
        .filter(|folder| folder.join("used").is_file())
        .map(|folder| (used(&folder), folder))
        .collect();
    if kept.len() <= most {
        return;
    }
    kept.sort();
    let lately = std::time::SystemTime::now().checked_sub(WINDOW);
    for (when, folder) in &kept[..kept.len() - most] {
        if when.is_some_and(|when| lately.is_none_or(|lately| when >= lately)) {
            break;
        }
        let _ = frost_platform::take_away(folder);
    }
}

/// Takes away what was begun in `at` over a day ago and is no result: what a program that was
/// ended had half copied or half removed ([`frost_platform::beside`]), and in a route's
/// `making`, where nothing is one, the folders its results were made in, but one somebody has
/// the lock of (`sdk::alone`).
fn clear(at: &Path) {
    let day = std::time::Duration::from_secs(24 * 3600);
    for left in fs::read_dir(at).into_iter().flatten().flatten().map(|entry| entry.path()) {
        let when = fs::metadata(&left).and_then(|meta| meta.modified()).ok();
        let old = when.and_then(|when| when.elapsed().ok()).is_some_and(|old| old > day);
        let held = || fs::File::open(left.join("lock")).is_ok_and(|lock| lock.try_lock().is_err());
        if old && !left.join("used").is_file() && !held() {
            let _ = frost_platform::take_away(&left);
        }
    }
}

/// How many results are kept between two looks at what to let go of ([`prune`]).
const EVERY: usize = 32;

#[cfg(test)]
mod tests {
    use super::*;

    /// A step that counts its runs outside the folder and makes `made` from `input`.
    fn step(folder: &Path, runs: &Path) -> Command {
        let mut step = Command::new("sh");
        step.arg("-c")
            .arg(format!("echo ran >> '{}' && cp input made", super::super::slashed(runs)))
            .current_dir(folder);
        step
    }

    #[test]
    fn the_same_folder_and_steps_are_run_once_and_anything_changed_runs_again() {
        let cache = frost_platform::test_folder().join(format!("frost-kept-{}", std::process::id()));
        let (folder, runs) = (cache.join("work"), cache.join("runs.txt"));
        let _ = fs::remove_dir_all(&cache);
        let made = |input: &str| {
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("input"), input).unwrap();
            run(&cache, &folder, vec![step(&folder, &runs)], &folder.join("made"), &["made"]).unwrap();
            let ran = fs::read_to_string(&runs).unwrap_or_default().lines().count();
            (fs::read_to_string(folder.join("made")).unwrap(), ran)
        };
        assert_eq!(made("one"), ("one".to_owned(), 1));
        // Kept: put back as the step left it, and not run.
        assert_eq!(made("one"), ("one".to_owned(), 1));
        // A changed byte of the folder is another key.
        assert_eq!(made("two"), ("two".to_owned(), 2));
        assert_eq!(made("one"), ("one".to_owned(), 2));
        // So is another command.
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("input"), "one").unwrap();
        let mut other = step(&folder, &runs);
        other.env("ASKED", "1");
        run(&cache, &folder, vec![other], &folder.join("made"), &["made"]).unwrap();
        assert_eq!(fs::read_to_string(&runs).unwrap().lines().count(), 3);
        // A run that made nothing is not kept: it runs again.
        for _ in 0..2 {
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            let mut failing = Command::new("sh");
            failing
                .arg("-c")
                .arg(format!("echo ran >> '{}' && false", super::super::slashed(&runs)))
                .current_dir(&folder);
            run(&cache, &folder, vec![failing], &folder.join("made"), &["made"]).unwrap();
        }
        assert_eq!(fs::read_to_string(&runs).unwrap().lines().count(), 5);
        // The same files in a folder of another name, as each export writes its C in one of
        // its own: kept, and not run.
        let elsewhere = cache.join("another-name");
        fs::create_dir_all(&elsewhere).unwrap();
        fs::write(elsewhere.join("input"), "one").unwrap();
        let kept = run(&cache, &elsewhere, vec![step(&elsewhere, &runs)], &elsewhere.join("made"), &["made"]);
        assert!(kept.unwrap().is_dir());
        assert_eq!(fs::read_to_string(elsewhere.join("made")).unwrap(), "one");
        assert_eq!(fs::read_to_string(&runs).unwrap().lines().count(), 5);
        fs::remove_dir_all(&cache).unwrap();
    }

    /// A cleaner took a kept result's files: one of them, its mark, or all of them. The folder
    /// that is left is no result: the steps run again, and what they make is kept whole.
    #[test]
    fn a_result_whose_files_are_gone_is_made_again() {
        let cache = frost_platform::test_folder().join(format!("frost-kept-gone-{}", std::process::id()));
        let (folder, runs) = (cache.join("work"), cache.join("runs.txt"));
        let _ = fs::remove_dir_all(&cache);
        let made = || {
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("input"), "one").unwrap();
            let steps = vec![step(&folder, &runs)];
            let kept = run(&cache, &folder, steps, &folder.join("made"), &["made", "never"]).unwrap();
            assert_eq!(fs::read_to_string(kept.join("made")).unwrap(), "one");
            (kept, fs::read_to_string(&runs).unwrap().lines().count())
        };
        assert_eq!(made().1, 1);
        assert_eq!(made().1, 1, "kept, though one file it asks for was never made");
        for (ran, gone) in [(2, &["made"][..]), (3, &["used"]), (4, &["made", "used"])] {
            let (kept, _) = made();
            for name in gone {
                fs::remove_file(kept.join(name)).unwrap();
            }
            assert_eq!(made().1, ran, "without {gone:?}");
            assert_eq!(made().1, ran);
        }
        fs::remove_dir_all(&cache).unwrap();
    }

    /// `count` results made in `cache`, each of another input.
    fn many(cache: &Path, from: usize, count: usize) {
        let (folder, runs) = (cache.join(format!("work-{from}")), cache.join("runs.txt"));
        for at in from..from + count {
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("input"), at.to_string()).unwrap();
            run(cache, &folder, vec![step(&folder, &runs)], &folder.join("made"), &["made"]).unwrap();
        }
        let _ = fs::remove_dir_all(&folder);
    }

    fn kept_count(cache: &Path) -> usize {
        let kept = fs::read_dir(cache.join("kept")).unwrap();
        kept.filter(|entry| entry.as_ref().unwrap().path().join("used").is_file()).count()
    }

    #[test]
    fn what_was_begun_a_day_ago_goes_and_a_result_and_what_is_being_made_stay() {
        let cache = frost_platform::test_folder().join(format!("frost-kept-clear-{}", std::process::id()));
        let _ = fs::remove_dir_all(&cache);
        let begun = |name: &str, file: &str, hours: u64| {
            let folder = cache.join(name);
            fs::create_dir_all(&folder).unwrap();
            let file = fs::File::create(folder.join(file)).unwrap();
            let when = SystemTime::now() - std::time::Duration::from_secs(hours * 3600);
            fs::File::open(&folder).unwrap().set_modified(when).unwrap();
            file
        };
        begun("result", "used", 25);
        begun(".half.1.2.making", "made", 25);
        begun(".new.1.3.making", "made", 23);
        begun("left", "lock", 25);
        let held = begun("held", "lock", 25);
        held.lock().unwrap();
        clear(&cache);
        let mut stay: Vec<_> =
            fs::read_dir(&cache).unwrap().map(|entry| entry.unwrap().file_name()).collect();
        stay.sort();
        assert_eq!(stay, [".new.1.3.making", "held", "result"]);
        fs::remove_dir_all(&cache).unwrap();
    }

    /// The other program of [`what_another_program_uses_is_never_taken_away_by_this_one`]:
    /// more results than are kept, in the cache it names. Nothing without one.
    #[test]
    #[ignore = "run by the test that names it, as another program"]
    fn another_program_makes_more_results_than_are_kept() {
        if let Some(cache) = std::env::var_os("FROST_KEPT_ANOTHER") {
            many(Path::new(&cache), 1_000_000, MOST + EVERY + 3);
        }
    }

    #[test]
    fn what_another_program_uses_is_never_taken_away_by_this_one() {
        // A game of more scripts than MOST walked by one program (this one), and then, while
        // it holds them, more results than are kept made by another program sharing the
        // cache (the gate's lanes; an export beside `frost dev`): asked again, every one of
        // the first is there, and nothing runs.
        let cache = frost_platform::test_folder().join(format!("frost-kept-many-{}", std::process::id()));
        let _ = fs::remove_dir_all(&cache);
        let count = MOST + 72;
        many(&cache, 0, count);
        let other = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "csharp::kept::tests::another_program_makes_more_results_than_are_kept"])
            .args(["--ignored", "--quiet"])
            .env("FROST_KEPT_ANOTHER", &cache)
            .output()
            .unwrap();
        assert!(other.status.success(), "{}", String::from_utf8_lossy(&other.stdout));
        let runs = || fs::read_to_string(cache.join("runs.txt")).unwrap().lines().count();
        assert_eq!((kept_count(&cache), runs()), (count + MOST + EVERY + 3, count + MOST + EVERY + 3));
        many(&cache, 0, count);
        assert_eq!(runs(), count + MOST + EVERY + 3, "asked again, nothing runs");
        // Past the window, all but the MOST used last are let go of at the next look.
        let long_ago = std::time::SystemTime::now() - WINDOW - std::time::Duration::from_secs(60);
        for entry in fs::read_dir(cache.join("kept")).unwrap() {
            let used = fs::File::options().write(true).open(entry.unwrap().path().join("used"));
            used.and_then(|file| file.set_modified(long_ago)).unwrap();
        }
        prune(&cache.join("kept"), MOST);
        assert_eq!(kept_count(&cache), MOST);
        fs::remove_dir_all(&cache).unwrap();
    }
}
