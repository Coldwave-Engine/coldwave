//! What `dotnet` made of a folder the engine wrote, kept under a key of everything it was
//! made from, so that the same projects are not compiled twice: a game's scripts compiled
//! ahead of time for a desktop or a phone (`ship.rs`) and for a browser (`web.rs`),
//! Fusion's trees of a script (`fusion.rs`) and the machine code its module is compiled to
//! (`machine.rs`). One mechanism for every route.
//!
//! THE KEY. 128 bits of FNV-1a over the path and bytes of every file in the folder as the
//! route hands it over (the scripts, the projects, `NuGet.config`: a route writes all it
//! asks for before it runs anything), each command's program, arguments, working folder
//! (from the folder, when it is in it) and the variables it is given, and the bytes of every file an argument names. What a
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
//! program, and past that the [`MOST`] used last; a second writer that made the same key at
//! once, another process or another thread, keeps the first's. A result is taken away
//! whole (renamed away, then removed), so a reader finds all of it or none, and a reader
//! that finds none makes it again: slower, never wrong and never an error.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// How many results a route keeps: more than a gate compiles (about thirty games ahead of
/// time, 5 MB each).
const MOST: usize = 128;

/// FNV-1a over 128 bits.
struct Key(u128);

impl Key {
    fn add(&mut self, bytes: &[u8]) {
        for &byte in bytes.iter().chain(&(bytes.len() as u64).to_le_bytes()) {
            self.0 = (self.0 ^ u128::from(byte)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013B);
        }
    }

    fn file(&mut self, file: &Path) {
        self.add(file.as_os_str().as_encoded_bytes());
        self.add(&fs::read(file).unwrap_or_default());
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

/// The key of `folder` as it stands, run by `steps`.
fn key(folder: &Path, steps: &[Command]) -> String {
    let mut key = Key(0x6C62_272E_07BB_0142_62B8_2175_6295_C58D);
    let mut written = Vec::new();
    files(folder, folder, &mut written);
    for name in written {
        key.add(name.as_os_str().as_encoded_bytes());
        key.add(&fs::read(folder.join(&name)).unwrap_or_default());
    }
    for step in steps {
        key.file(Path::new(step.get_program()));
        for argument in step.get_args() {
            key.add(argument.as_encoded_bytes());
            if Path::new(argument).is_file() {
                key.file(Path::new(argument));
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
    format!("{:032x}", key.0)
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
    Ok(cache.join("kept").join(key))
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
    let key = key(folder, steps);
    let kept = cache.join("kept").join(&key);
    if kept.is_dir() {
        // Used now: the last to go.
        let used = fs::File::options().write(true).open(kept.join("used"));
        let _ = used.and_then(|file| file.set_modified(std::time::SystemTime::now()));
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
    match copied.and_then(|()| fs::write(making.join("used"), "")) {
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
        prune(&at, MOST);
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
