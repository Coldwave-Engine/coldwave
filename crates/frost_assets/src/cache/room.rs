//! What a cache folder is held to, and what is let go when it holds more.
//!
//! One rule: over [`LIMIT`], the blobs used longest ago go, one by one until the folder is
//! under it, but never one still of use. A blob is of use for a day after it was last
//! read, and for as long again as it had been read: a game worked on for a week is all there
//! after a week away, whatever its size, and what one change of the engine or of the art left
//! behind goes after a day. "Used" is the blob's modified time ([`used`]); there is no index.
//!
//! A program looks once, after it cooked something, and a folder is looked at once an hour
//! (its file `looked`). The look may be cut off anywhere: what it took away was whole and
//! is cooked again when it is wanted, and the next look goes on.

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use super::Cache;

/// The most a cache folder holds of blobs no longer of use, in bytes.
pub const LIMIT: u64 = 20 << 30;

const HOUR: Duration = Duration::from_secs(60 * 60);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// How long ago `then` was; nothing for a time that is not past.
fn since(then: SystemTime, now: SystemTime) -> Duration {
    now.duration_since(then).unwrap_or_default()
}

/// Notes that a blob, `file` with its `meta`, was read: its modified time is now, written
/// when the one it has is over an hour old. A file that cannot be written is only let go
/// sooner.
pub(super) fn used(file: &std::path::Path, meta: &fs::Metadata) {
    let now = SystemTime::now();
    if meta.modified().is_ok_and(|then| since(then, now) > HOUR) {
        let _ = fs::File::options().write(true).open(file).and_then(|file| file.set_modified(now));
    }
}

/// Whether a blob made at `made` and last read at `read` is still of use.
fn of_use(made: Option<SystemTime>, read: SystemTime, now: SystemTime) -> bool {
    since(read, now) <= made.map_or(DAY, |made| since(made, read).max(DAY))
}

impl Cache {
    /// Lets go of what the folder holds past [`LIMIT`] and of what a program that was stopped
    /// left staged, unless a program looked within the hour.
    pub fn make_room(&self) {
        let looked = self.folder.join("looked");
        let now = SystemTime::now();
        let last = fs::metadata(&looked).and_then(|meta| meta.modified());
        if last.is_ok_and(|then| then <= now && since(then, now) < HOUR) {
            return;
        }
        self.held_to(LIMIT, now);
        let _ = fs::write(&looked, "");
    }

    /// Lets go of blobs until the folder holds `limit` bytes of them or only ones of use, and
    /// says how many bytes it holds then.
    fn held_to(&self, limit: u64, now: SystemTime) -> u64 {
        let mut blobs: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
        let folders = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        // The folders of blobs alone: other caches of the engine lie beside them.
        for folder in folders.filter(|folder| folder.file_name().len() == 2) {
            for entry in fs::read_dir(folder.path()).into_iter().flatten().flatten() {
                let Ok(meta) = entry.metadata() else { continue };
                let Ok(read) = meta.modified() else { continue };
                let name = entry.file_name();
                if !meta.is_file() {
                    continue;
                }
                if name.to_string_lossy().ends_with(".making") {
                    if since(read, now) > DAY {
                        let _ = fs::remove_file(entry.path());
                    }
                } else {
                    let read = if of_use(meta.created().ok(), read, now) { now } else { read };
                    blobs.push((read, meta.len(), entry.path()));
                }
            }
        }
        let mut held = blobs.iter().map(|(_, bytes, _)| bytes).sum::<u64>();
        blobs.retain(|(read, ..)| *read < now);
        blobs.sort_unstable();
        for (read, bytes, file) in blobs {
            if held <= limit {
                break;
            }
            // Read by another program since: it stays.
            let same = fs::metadata(&file).and_then(|meta| meta.modified()).is_ok_and(|then| then == read);
            if same && fs::remove_file(&file).is_ok() {
                held -= bytes;
            }
        }
        held
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::importer::Importer;
    use crate::key::Key;

    fn hours(count: u64) -> Duration {
        HOUR * count as u32
    }

    #[test]
    fn a_blob_is_of_use_for_a_day_and_for_as_long_again_as_it_was_read() {
        let now = SystemTime::now();
        let held = |made: u64, read: u64| of_use(Some(now - hours(made)), now - hours(read), now);
        assert!(held(23, 23), "cooked yesterday and not read since");
        assert!(!held(25, 25));
        // Read for a week, then left for six days, and for eight.
        assert!(held(24 * 13, 24 * 6));
        assert!(!held(24 * 15, 24 * 8));
        // A system that keeps no time of making, and a clock that was put back.
        assert!(of_use(None, now - hours(23), now) && !of_use(None, now - hours(25), now));
        assert!(of_use(Some(now), now + hours(5), now));
    }

    #[test]
    fn a_folder_over_its_limit_lets_go_of_what_was_used_longest_ago() {
        let folder = frost_platform::test_folder().join(format!("frost_assets_room_{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let cache = Cache::at(&folder);
        let image = Importer { name: "image".into(), version: 1, code: "a", extensions: vec!["png".into()] };
        let now = SystemTime::now();
        let aged = |file: &std::path::Path, hours_ago: u64| {
            fs::File::options().write(true).open(file).unwrap().set_modified(now - hours(hours_ago)).unwrap();
        };
        // Ten bytes each, last read so many hours ago.
        let keys = [90, 2, 50, 70, 30].map(|ago| {
            let key = Key::of(&image, "desktop", &[], &[ago as u8], &[]);
            cache.put(&key, &[7; 10]).unwrap();
            aged(&cache.file(&key), ago);
            key
        });
        let staged = |ago: u64| {
            let file = cache.file(&keys[0]).with_file_name(format!(".blob.{ago}.0.making"));
            fs::write(&file, "half").unwrap();
            aged(&file, ago);
            file
        };
        let (left, making) = (staged(40), staged(1));
        fs::create_dir_all(folder.join("frost-csharp")).unwrap();
        fs::write(folder.join("frost-csharp").join("library"), [7; 100]).unwrap();
        let there = || keys.each_ref().map(|key| cache.file(key).is_file());

        assert_eq!(cache.held_to(50, now), 50, "at its limit it holds them all");
        assert_eq!(there(), [true; 5]);
        assert!(!left.exists() && making.exists(), "what a stopped program staged goes, a day old");
        assert_eq!(cache.held_to(35, now), 30);
        assert_eq!(there(), [false, true, true, false, true], "the two read longest ago");
        // Reading one again, either way, keeps it; what was read within the day stays, over
        // the limit or not.
        assert!(cache.get(&keys[2]).is_some());
        assert_eq!(cache.held_to(0, now + hours(1)), 20);
        assert_eq!(there(), [false, true, true, false, false]);
        aged(&cache.file(&keys[2]), 60);
        assert!(cache.kept(&keys[2]).is_some());
        assert_eq!(cache.held_to(0, now + hours(1)), 20);
        assert!(folder.join("frost-csharp").join("library").is_file(), "it is not the cook's");

        // Once an hour a folder.
        cache.make_room();
        let forgotten = staged(40);
        cache.make_room();
        assert!(forgotten.exists(), "looked at a moment ago");
        aged(&folder.join("looked"), 2);
        cache.make_room();
        assert!(!forgotten.exists());
        fs::remove_dir_all(&folder).unwrap();
    }

    /// Run by hand, with a folder to look at: `ROOM_IN=DIR cargo test -p frost_assets --release
    /// --lib a_look -- --ignored --nocapture`. Nothing of it is let go.
    #[test]
    #[ignore = "a measurement of a folder named by hand"]
    fn a_look_at_a_folder_takes() {
        let cache = Cache::at(std::env::var_os("ROOM_IN").expect("ROOM_IN names a folder"));
        for _ in 0..3 {
            let started = std::time::Instant::now();
            let held = cache.held_to(u64::MAX, SystemTime::now());
            println!("looked at {held} bytes in {:?}", started.elapsed());
        }
    }
}
