//! The cache: a folder of cooked blobs, each a file named by its key.
//!
//! `KEY[..2]/KEY` under the folder, so no folder holds more than a few thousand files.
//! A blob is written to a file beside it and renamed into place, so a reader sees a whole
//! blob or none, and two programs cooking the same key at once both write the same bytes.
//! Every project and every worktree on a machine can share one folder: a key names its
//! contents. Nothing in it is ever edited; a folder deleted is only cooked again. What it
//! holds has a limit, past which the blobs used longest ago go (`cache/room.rs`).
//!
//! Beside the blobs, one file, `importers`: each importer's name, version and code as the
//! last program that cooked here knew them, a line each. It changes no key; it lets a program
//! say why a load cooked again, the engine's importers changed or the game's files did.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use crate::importer::Importer;
use crate::key::Key;

mod room;

pub use room::LIMIT;

/// What the cache's `importers` file says of the importers a program has now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Since {
    /// There is no such file: a cache folder no program has cooked in since it was made
    /// (or one from before the file was kept).
    First,
    /// Every importer has the version and the code the file gives.
    Same,
    /// These importers, by name in the order the program has them, have another version
    /// or code than the file gives, or are not in it.
    Changed(Vec<String>),
}

/// A cache folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cache {
    folder: PathBuf,
}

impl Cache {
    /// The cache in `folder`, which is made when the first blob is written.
    pub fn at(folder: impl Into<PathBuf>) -> Self {
        Self { folder: folder.into() }
    }

    /// Where this machine keeps the cache: `FROST_CACHE` when it is set, else the system's
    /// own folder for caches (macOS `~/Library/Caches`, Windows `%LOCALAPPDATA%`, else
    /// `$XDG_CACHE_HOME` or `~/.cache`), in `coldwave/cooked`. `env` reads a variable;
    /// `system` is `std::env::consts::OS`. `None` with no home folder to put it in.
    pub fn folder_for(system: &str, env: impl Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
        if let Some(chosen) = env("FROST_CACHE").filter(|path| !path.as_os_str().is_empty()) {
            return Some(chosen);
        }
        let set = |name: &str| env(name).filter(|path| path.is_absolute());
        let base = match system {
            "macos" => set("HOME")?.join("Library").join("Caches"),
            "windows" => {
                set("LOCALAPPDATA").or_else(|| Some(set("USERPROFILE")?.join("AppData").join("Local")))?
            }
            _ => set("XDG_CACHE_HOME").or_else(|| Some(set("HOME")?.join(".cache")))?,
        };
        Some(base.join("coldwave").join("cooked"))
    }

    /// The folder.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    fn file(&self, key: &Key) -> PathBuf {
        self.folder.join(&key.as_str()[..2]).join(key.as_str())
    }

    /// The blob kept under `key`, if there is one.
    pub fn get(&self, key: &Key) -> Option<Vec<u8>> {
        let path = self.file(key);
        let mut file = fs::File::open(&path).ok()?;
        let meta = file.metadata().ok()?;
        let mut blob = Vec::with_capacity(meta.len() as usize);
        file.read_to_end(&mut blob).ok()?;
        room::used(&path, &meta);
        Some(blob)
    }

    /// Where the blob kept under `key` is, if there is one: for a reader that takes it a
    /// part at a time (a picture's one level) and never the whole. The blob may be let go
    /// while the reader holds its path, days later: it then cooks it again.
    pub fn kept(&self, key: &Key) -> Option<PathBuf> {
        let file = self.file(key);
        let meta = fs::metadata(&file).ok().filter(fs::Metadata::is_file)?;
        room::used(&file, &meta);
        Some(file)
    }

    /// Keeps `blob` under `key`: written beside its place under a name no other writer has,
    /// another program or another thread of this one, then renamed into it.
    pub fn put(&self, key: &Key, blob: &[u8]) -> io::Result<()> {
        let file = self.file(key);
        let folder = file.parent().expect("a key's file is inside a folder");
        fs::create_dir_all(folder)?;
        let staged = beside(&file);
        written(&staged, blob)?;
        put_whole(&staged, &file)
    }

    /// The `importers` file, read against `now`.
    pub fn importers_since(&self, now: &[Importer]) -> Since {
        let Ok(text) = fs::read_to_string(self.folder.join("importers")) else { return Since::First };
        let known = |importer: &Importer| text.lines().any(|line| line == line_of(importer));
        let changed: Vec<String> =
            now.iter().filter(|importer| !known(importer)).map(|importer| importer.name.clone()).collect();
        if changed.is_empty() {
            Since::Same
        } else {
            Since::Changed(changed)
        }
    }

    /// Writes `now` into the `importers` file, a line `NAME VERSION CODE` each, written
    /// beside it and renamed into place as a blob is.
    pub fn keep_importers(&self, now: &[Importer]) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let text: String = now.iter().map(|importer| line_of(importer) + "\n").collect();
        let file = self.folder.join("importers");
        let staged = beside(&file);
        written(&staged, text.as_bytes())?;
        put_whole(&staged, &file)
    }
}

/// A path beside `place` that no other writer is given: not another program (its process
/// id) nor another thread of this one (a number counted up). A name of the process alone
/// was given to two threads of one `frost test` cooking one picture at once, and the
/// second's rename found nothing (E0409). The rule of `frost_platform::beside`, which every
/// other cache of the engine stages by; this crate does not depend on that one.
fn beside(place: &Path) -> PathBuf {
    static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let number = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = place.file_name().map_or_else(|| "made".into(), |name| name.to_string_lossy());
    place.with_file_name(format!(".{name}.{}.{number}.making", std::process::id()))
}

/// `staged` renamed onto `place`, whole; when that fails because another writer of the same
/// key put the same bytes there first, theirs is ours. `staged` never stays behind.
fn put_whole(staged: &Path, place: &Path) -> io::Result<()> {
    let done = fs::rename(staged, place);
    if done.is_err() {
        let _ = fs::remove_file(staged);
    }
    match done {
        Err(_) if place.exists() => Ok(()),
        done => done,
    }
}

/// `bytes` written to `staged`, which is taken away when they could not all be.
fn written(staged: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::write(staged, bytes).inspect_err(|_| {
        let _ = fs::remove_file(staged);
    })
}

/// An importer's line in the `importers` file.
fn line_of(importer: &Importer) -> String {
    format!("{} {} {}", importer.name, importer.version, importer.code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_importers_file_says_which_importers_changed_since_the_last_cook() {
        let folder =
            frost_platform::test_folder().join(format!("frost_assets_importers_{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let cache = Cache::at(&folder);
        let made =
            |name: &str, version| Importer { name: name.into(), version, code: "a", extensions: Vec::new() };
        let before = [made("image", 1), made("model", 2), made("atlas", 1)];
        assert_eq!(cache.importers_since(&before), Since::First);
        cache.keep_importers(&before).unwrap();
        assert_eq!(
            fs::read_to_string(folder.join("importers")).unwrap(),
            "image 1 a\nmodel 2 a\natlas 1 a\n"
        );
        assert_eq!(cache.importers_since(&before), Since::Same);
        let now = [made("image", 2), made("model", 3), made("atlas", 1), made("sound", 1)];
        let changed = ["image", "model", "sound"].map(String::from).to_vec();
        assert_eq!(cache.importers_since(&now), Since::Changed(changed));
        cache.keep_importers(&now).unwrap();
        assert_eq!(cache.importers_since(&now), Since::Same);
        // Another build of the cook, every version as it was: every importer changed.
        let rebuilt = now.clone().map(|importer| Importer { code: "b", ..importer });
        let all = ["image", "model", "atlas", "sound"].map(String::from).to_vec();
        assert_eq!(cache.importers_since(&rebuilt), Since::Changed(all));
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1, "nothing but the file is left");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_blob_is_kept_under_its_key_and_found_again() {
        let folder = frost_platform::test_folder().join(format!("frost_assets_cache_{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let cache = Cache::at(&folder);
        let image = Importer { name: "image".into(), version: 1, code: "a", extensions: vec!["png".into()] };
        let key = Key::of(&image, "desktop", &[], b"pixels", &[]);
        assert_eq!(cache.get(&key), None);
        cache.put(&key, b"cooked").unwrap();
        assert_eq!(cache.get(&key).as_deref(), Some(&b"cooked"[..]));
        let file = folder.join(&key.as_str()[..2]).join(key.as_str());
        assert!(file.is_file());
        let staged = fs::read_dir(file.parent().unwrap()).unwrap().count();
        assert_eq!(staged, 1, "nothing but the blob is left beside it");
        fs::remove_dir_all(&folder).unwrap();
    }

    /// Threads of one program cooking at once, as `frost test` plays six games on threads:
    /// many putting one key, and many their own keys, each round; and the importers file.
    /// A staging name of the process alone failed the second rename of one key (E0409).
    #[test]
    fn many_threads_keep_one_key_and_their_own_keys_at_once() {
        let folder =
            frost_platform::test_folder().join(format!("frost_assets_threads_{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let cache = Cache::at(&folder);
        let image = Importer { name: "image".into(), version: 1, code: "a", extensions: vec!["png".into()] };
        for round in 0..20u32 {
            let shared = Key::of(&image, "desktop", &[], &round.to_le_bytes(), &[]);
            std::thread::scope(|threads| {
                for thread in 0..12u32 {
                    let (cache, image, shared) = (&cache, &image, &shared);
                    threads.spawn(move || {
                        cache.put(shared, b"the same bytes").unwrap();
                        let own = Key::of(
                            image,
                            "desktop",
                            &[],
                            &[round.to_le_bytes(), thread.to_le_bytes()].concat(),
                            &[],
                        );
                        cache.put(&own, &thread.to_le_bytes()).unwrap();
                        assert_eq!(cache.get(&own).unwrap(), thread.to_le_bytes());
                        cache.keep_importers(std::slice::from_ref(image)).unwrap();
                    });
                }
            });
            assert_eq!(cache.get(&shared).as_deref(), Some(&b"the same bytes"[..]));
        }
        let mut left = Vec::new();
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                left.extend(fs::read_dir(&path).unwrap().map(|entry| entry.unwrap().file_name()));
            }
        }
        assert_eq!(left.len(), 20 * 13, "a blob a key and nothing staged left: {left:?}");
        assert_eq!(cache.importers_since(std::slice::from_ref(&image)), Since::Same);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_cache_is_where_each_system_keeps_caches_unless_frost_cache_says() {
        let home = |name: &str| match name {
            "HOME" => Some(PathBuf::from("/home/ada")),
            "LOCALAPPDATA" => Some(PathBuf::from("C:\\Users\\ada\\AppData\\Local")),
            _ => None,
        };
        let at = |system| Cache::folder_for(system, home).unwrap();
        assert_eq!(at("macos"), PathBuf::from("/home/ada/Library/Caches/coldwave/cooked"));
        assert_eq!(at("linux"), PathBuf::from("/home/ada/.cache/coldwave/cooked"));
        let chosen = |name: &str| (name == "FROST_CACHE").then(|| PathBuf::from("shared/cooked"));
        assert_eq!(Cache::folder_for("linux", chosen), Some(PathBuf::from("shared/cooked")));
        assert_eq!(Cache::folder_for("linux", |_| None), None, "no home, no folder");
    }
}
