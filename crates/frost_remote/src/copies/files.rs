//! A copy's folder: made from the game's, and held to the base it was made from, line
//! by line.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

/// A game's files as a copy sees them, in its folder or the game's: what `source::listed` finds,
/// less what a picture check leaves (`prove_shots::leftover`), which is never the game's. Every
/// copy, listing, landing and rebase reads a folder by this alone.
pub(crate) fn listed(folder: &Path) -> Vec<String> {
    let mut found = crate::source::listed(folder);
    found.retain(|path| !crate::prove_shots::leftover(path));
    found
}

#[cfg(test)]
thread_local! {
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    pub(super) static TEXT_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Reads one shared base text. Tests count these reads on the calling thread.
pub(super) fn stored_text(store: &Path, hash: u64) -> Option<String> {
    #[cfg(test)]
    TEXT_READS.with(|reads| reads.set(reads.get() + 1));
    fs::read_to_string(store.join(format!("{hash:016x}"))).ok()
}

/// Takes away each text of `store` that no record in `kept` names: once no copy keeps it.
pub(crate) fn sweep(kept: &Path, store: &Path) {
    let mut named = std::collections::BTreeSet::new();
    // What each landing wrote is kept too, for copy.diff (`diff.rs`).
    let log = kept.parent().map(|frost| frost.join("landings.json"));
    let said: Value = log
        .and_then(|log| fs::read(log).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    for entry in said["entries"].as_array().into_iter().flatten() {
        for file in entry["texts"].as_array().into_iter().flatten() {
            for side in ["before", "after"] {
                if let Some(hash) = file[side].as_str() {
                    named.insert(hash.to_owned());
                }
            }
        }
    }
    for entry in fs::read_dir(kept).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
            continue;
        }
        let Ok(said) = serde_json::from_slice::<Value>(&fs::read(&path).unwrap_or_default()) else {
            continue;
        };
        for file in said["base"]["files"].as_array().into_iter().flatten() {
            if file["stored"] == json!(true) {
                named.insert(file["hash"].as_str().unwrap_or_default().to_owned());
            }
        }
        // What a copy that follows keeps of its own, and of its folder.
        for file in ["files", "own"].iter().filter_map(|key| said["follow"][*key].as_array()).flatten() {
            named.extend(file["text"].as_str().map(str::to_owned));
        }
    }
    for entry in fs::read_dir(store).into_iter().flatten().flatten() {
        if !named.contains(entry.file_name().to_string_lossy().as_ref()) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// What a copy started from: the step and checksum its game started at, the landing it
/// is on (the number of the game's last landing when it was made or last rebased), and
/// every file as it was copied, by its path from the folder with `/` between its parts,
/// with a hash of its bytes and, for a text, the text. A parked copy's base is slim: its
/// texts are let go, kept only in its record on disk (`Base::slim`, `Base::json`).
#[derive(Clone)]
pub(crate) struct Base {
    pub(crate) step: u64,
    pub(crate) checksum: u64,
    pub(crate) landing: u64,
    files: Vec<(String, u64, Option<String>)>,
    /// What the copy's folder held when it was made.
    pub(crate) bytes: u64,
    /// Whether its texts were let go.
    pub(crate) slim: bool,
}

/// Whether a file's bytes are a session's join file (an object with an `address` and a
/// `token`): never copied into a copy, landed or rebased, whichever session wrote it.
pub(crate) fn joins(bytes: &[u8]) -> bool {
    if bytes.len() > 1 << 16 || bytes.trim_ascii_start().first() != Some(&b'{') {
        return false;
    }
    serde_json::from_slice::<Value>(bytes)
        .is_ok_and(|said| said.get("token").is_some_and(Value::is_string) && said.get("address").is_some())
}

/// A hash of bytes: enough to tell a file from the one it was (FNV-1a, 64 bits).
pub(crate) fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xCBF2_9CE4_8422_2325u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01B3)
    })
}

/// A file's bytes as a text, when they are one.
fn text(bytes: &[u8]) -> Option<String> {
    std::str::from_utf8(bytes).ok().filter(|text| !text.contains('\0')).map(str::to_owned)
}

/// Copies every file of the game in `home` into `folder`, a folder made for it, as
/// `listed` finds them (a folder whose name starts with `.`, the copies' own among them,
/// is left out, and so is each path of `unshared`, the session's join files): the base
/// of a new copy, or what went wrong in words.
pub(crate) fn copied(home: &Path, folder: &Path, unshared: &[String]) -> Result<Base, String> {
    fs::create_dir_all(folder).map_err(|error| said(error, folder))?;
    let mut base = Base::empty();
    for path in listed(home).into_iter().filter(|path| !unshared.contains(path)) {
        let (from, to) = (home.join(&path), folder.join(&path));
        let bytes = fs::read(&from)
            .map_err(|error| format!("{} could not be read ({error})", frost_platform::slashed(&from)))?;
        if joins(&bytes) {
            continue;
        }
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|error| said(error, parent))?;
        }
        // A copy of the file the system may make by sharing its blocks until one side writes
        // (a clone on APFS, a reflink where the kernel has one): never a link, so a write to
        // either is to that file alone.
        fs::copy(&from, &to).map_err(|error| said(error, &to))?;
        base.bytes += bytes.len() as u64;
        base.files.push((path, hash(&bytes), text(&bytes)));
    }
    Ok(base)
}

/// A copy's own files: its folder's, but for those kept beside it, where the folder shows others'
/// changes too (`stage/follow.rs`). All that is listed, tested and landed of a copy is read by this.
#[derive(Clone, Copy)]
pub(crate) struct Work<'c> {
    folder: &'c Path,
    over: Option<&'c super::land::Over>,
}

impl<'c> Work<'c> {
    /// The files of a folder, as they are.
    pub(crate) fn of(folder: &'c Path) -> Work<'c> {
        Work { folder, over: None }
    }

    pub(super) fn with(folder: &'c Path, over: &'c super::land::Over) -> Work<'c> {
        Work { folder, over: Some(over) }
    }

    /// Of a file kept beside the folder, its bytes, or none for no such file.
    pub(super) fn over(&self, path: &str) -> Option<Option<&'c [u8]>> {
        self.over?.get(path).map(Option::as_deref)
    }

    /// The paths of those.
    pub(super) fn overs(&self) -> impl Iterator<Item = &'c str> {
        self.over.into_iter().flat_map(|over| over.keys().map(String::as_str))
    }

    pub(crate) fn paths(&self) -> Vec<String> {
        let mut paths = listed(self.folder);
        paths.retain(|path| self.over(path).is_none());
        paths.extend(self.overs().filter(|path| self.over(path) != Some(None)).map(str::to_owned));
        paths.sort_unstable();
        paths
    }

    pub(crate) fn read(&self, path: &str) -> Option<Vec<u8>> {
        match self.over(path) {
            Some(own) => own.map(<[u8]>::to_vec),
            None => fs::read(self.folder.join(path)).ok(),
        }
    }

    /// A mark of what is kept beside the folder.
    pub(super) fn mark(&self) -> u64 {
        let each = self.overs().map(|path| format!("{path}\0{:?}", self.over(path).flatten().map(hash)));
        hash(each.collect::<Vec<_>>().join("\n").as_bytes())
    }
}

impl Base {
    /// A base of no files.
    pub(crate) fn empty() -> Base {
        Base { step: 0, checksum: 0, landing: 0, files: Vec::new(), bytes: 0, slim: false }
    }

    /// Every file of `work` as it is now, but those of `unshared` and join files, as a
    /// base: what a copy is on once it landed (its own files) or was rebased (the game's).
    pub(crate) fn read(work: &Work, unshared: &[String]) -> Base {
        let mut base = Base::empty();
        for path in work.paths().into_iter().filter(|path| !unshared.contains(path)) {
            let Some(bytes) = work.read(&path) else { continue };
            if joins(&bytes) {
                continue;
            }
            base.bytes += bytes.len() as u64;
            base.files.push((path, hash(&bytes), text(&bytes)));
        }
        base
    }

    /// As a copy's record keeps it (`{landing, step, checksum, bytes, files: [{path, hash,
    /// text}]}`, hashes and the checksum in hexadecimal), or `None` for a slim base, whose
    /// texts are only in the record already written.
    pub(crate) fn json(&self, store: &Path) -> Option<Value> {
        if self.slim {
            return None;
        }
        let _ = fs::create_dir_all(store);
        // Each text once in the store, by its hash, for every copy that has it: a record
        // names it. One that cannot be written stays in the record.
        let kept = |hash: u64, text: &str| {
            let file = store.join(format!("{hash:016x}"));
            file.is_file() || {
                let written = file.with_extension("new");
                fs::write(&written, text).is_ok() && fs::rename(&written, &file).is_ok()
            }
        };
        let files: Vec<Value> = self
            .files
            .iter()
            .map(|(path, hash, text)| match text {
                Some(text) if kept(*hash, text) => {
                    json!({"path": path, "hash": format!("{hash:016x}"), "text": null, "stored": true})
                }
                _ => json!({"path": path, "hash": format!("{hash:016x}"), "text": text}),
            })
            .collect();
        Some(json!({
            "landing": self.landing, "step": self.step, "checksum": format!("{:016x}", self.checksum),
            "bytes": self.bytes, "files": files,
        }))
    }

    /// The base a record keeps ([`Base::json`]), or `None` when it is not one.
    pub(crate) fn from_json(said: &Value, store: Option<&Path>) -> Option<Base> {
        let hex = |value: &Value| u64::from_str_radix(value.as_str()?, 16).ok();
        let mut base = Base::empty();
        (base.landing, base.step) = (said["landing"].as_u64()?, said["step"].as_u64()?);
        (base.checksum, base.bytes) = (hex(&said["checksum"])?, said["bytes"].as_u64()?);
        for file in said["files"].as_array()? {
            let hash = hex(&file["hash"])?;
            let text = match (file["text"].as_str(), file["stored"].as_bool(), store) {
                (Some(text), ..) => Some(text.to_owned()),
                (None, Some(true), Some(store)) => stored_text(store, hash),
                _ => None,
            };
            base.files.push((file["path"].as_str()?.to_owned(), hash, text));
        }
        Some(base)
    }

    /// A mark of which files the base holds, by path and hash: another base, another mark.
    pub(crate) fn fingerprint(&self) -> u64 {
        let listed: Vec<String> =
            self.files.iter().map(|(path, hash, _)| format!("{path}\0{hash:016x}")).collect();
        hash(listed.join("\n").as_bytes()) ^ self.landing
    }

    /// Lets go of the texts: a parked copy's, whose record keeps them.
    pub(crate) fn slim(&mut self) {
        self.files.iter_mut().for_each(|(.., text)| *text = None);
        self.slim = true;
    }

    /// The bytes the base holds.
    pub(crate) fn held(&self) -> usize {
        let each = |(path, _, text): &(String, u64, Option<String>)| {
            path.len() + 8 + text.as_ref().map_or(0, String::len)
        };
        self.files.iter().map(each).sum()
    }

    /// The hash of each text of the base, by its path in `folder`.
    pub(crate) fn hashes(&self, folder: &Path) -> Vec<(PathBuf, u64)> {
        self.files
            .iter()
            .filter(|(.., text)| text.is_some() || self.slim)
            .map(|(path, hash, _)| (folder.join(path), *hash))
            .collect()
    }

    /// The paths of the base's files.
    pub(crate) fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|(path, ..)| path.as_str())
    }

    /// The base's file at `path`: the hash of its bytes and, for a text, the text.
    pub(crate) fn file(&self, path: &str) -> Option<(u64, Option<&str>)> {
        self.files
            .iter()
            .find(|(known, ..)| known == path)
            .map(|(_, hashed, text)| (*hashed, text.as_deref()))
    }

    /// Has the file at `path` be `bytes` from now on (`None`: no such file).
    pub(super) fn put(&mut self, path: &str, bytes: Option<&[u8]>) {
        self.files.retain(|(known, ..)| known != path);
        self.files.extend(bytes.map(|bytes| (path.to_owned(), hash(bytes), text(bytes))));
    }

    /// The texts of the base, each by its path in `folder`.
    pub(crate) fn texts(&self, folder: &Path) -> Vec<(PathBuf, String)> {
        self.files.iter().filter_map(|(path, _, text)| Some((folder.join(path), text.clone()?))).collect()
    }

    /// What the copy whose own files are `work` changed from its base: one `{path, line, added, removed}`
    /// per file changed, added or taken away, in the order of their paths (`line` the
    /// first line, from 1, that is not as it was, and the counts of lines added and
    /// taken away; for a file that is not text, all three null), and the bytes the
    /// files hold now.
    pub(crate) fn changed(&self, work: &Work) -> (Vec<Value>, u64) {
        self.changed_with(work, |_, _| None)
    }

    /// Like `changed`, reading a slim base's old text only after its hash differs.
    pub(super) fn changed_with(
        &self,
        work: &Work,
        mut saved: impl FnMut(&str, u64) -> Option<String>,
    ) -> (Vec<Value>, u64) {
        let now = work.paths();
        let mut bytes = 0;
        let mut changed = Vec::new();
        let mut paths: Vec<&str> =
            now.iter().map(String::as_str).chain(self.files.iter().map(|(path, ..)| path.as_str())).collect();
        paths.sort_unstable();
        paths.dedup();
        for path in paths {
            let is = work.read(path);
            bytes += is.as_ref().map_or(0, |is| is.len() as u64);
            let was = self.files.iter().find(|(known, ..)| known == path);
            if let (Some(is), Some((_, hashed, _))) = (&is, was) {
                if hash(is) == *hashed {
                    continue;
                }
            }
            let was_text = match was {
                Some((_, hash, text)) => {
                    text.clone().or_else(|| self.slim.then(|| saved(path, *hash)).flatten())
                }
                None => Some(String::new()),
            };
            let is_text = match &is {
                Some(is) => text(is),
                None => Some(String::new()),
            };
            let (line, added, removed) = match (was_text, is_text) {
                (Some(was), Some(is)) => {
                    let (line, added, removed) = lines(&was, &is);
                    (json!(line), json!(added), json!(removed))
                }
                _ => (Value::Null, Value::Null, Value::Null),
            };
            changed.push(json!({"path": path, "line": line, "added": added, "removed": removed}));
        }
        (changed, bytes)
    }
}

/// The first line, from 1, where `was` and `is` differ, and how many lines `is` adds and
/// takes away: the lines of neither common start nor common end, less the longest run
/// both keep in order. Past four million pairs of lines in between, every such line
/// counts.
fn lines(was: &str, is: &str) -> (usize, usize, usize) {
    let (was, is): (Vec<&str>, Vec<&str>) = (was.lines().collect(), is.lines().collect());
    let first = was.iter().zip(&is).take_while(|(a, b)| a == b).count();
    let most = was.len().min(is.len()) - first;
    let last = was.iter().rev().zip(is.iter().rev()).take(most).take_while(|(a, b)| a == b).count();
    let (was, is) = (&was[first..was.len() - last], &is[first..is.len() - last]);
    let kept = match was.len().saturating_mul(is.len()) <= 1 << 22 {
        true => {
            // The longest common run, one row at a time.
            let mut row = vec![0u32; is.len() + 1];
            for a in was {
                let mut diagonal = 0;
                for (at, b) in is.iter().enumerate() {
                    let above = row[at + 1];
                    row[at + 1] = if a == b { diagonal + 1 } else { above.max(row[at]) };
                    diagonal = above;
                }
            }
            row[is.len()] as usize
        }
        false => 0,
    };
    (first + 1, is.len() - kept, was.len() - kept)
}

fn said(error: std::io::Error, path: &Path) -> String {
    format!("{} could not be written ({error})", frost_platform::slashed(path))
}

/// The folder a copy's changes are put apart in, empty.
pub(super) fn staging(folder: &Path) -> Result<PathBuf, String> {
    let staged = folder.join(".frost/changes");
    match fs::remove_dir_all(&staged) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(said(error, &staged)),
        _ => {}
    }
    fs::create_dir_all(&staged).map_err(|error| said(error, &staged))?;
    Ok(staged)
}

/// The copy's changes alone, written afresh in its own `.frost/changes/`: every file it
/// changed or added, as it is now, and each file of its base it took away (that folder
/// joined to the file's path). That folder, read over another game with those taken
/// away, is the copy's change to it.
pub(crate) fn staged(base: &Base, folder: &Path) -> Result<(PathBuf, Vec<PathBuf>), String> {
    let staged = staging(folder)?;
    for path in listed(folder) {
        let Ok(is) = fs::read(folder.join(&path)) else { continue };
        if joins(&is) || base.files.iter().any(|(known, hashed, _)| *known == path && *hashed == hash(&is)) {
            continue;
        }
        let to = staged.join(&path);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|error| said(error, parent))?;
        }
        fs::write(&to, is).map_err(|error| said(error, &to))?;
    }
    let gone = base
        .files
        .iter()
        .filter(|(path, ..)| !folder.join(path).is_file())
        .map(|(path, ..)| staged.join(path));
    Ok((staged.clone(), gone.collect()))
}

#[cfg(test)]
mod tests {
    use super::lines;

    #[test]
    fn a_change_is_counted_by_the_lines_it_adds_and_takes_away() {
        assert_eq!(lines("a\nb\nc\n", "a\nB\nc\n"), (2, 1, 1));
        assert_eq!(lines("a\nb\n", "a\nb\nc\nd\n"), (3, 2, 0), "two lines added at the end");
        assert_eq!(lines("a\nb\nc\nd\n", "a\nd\n"), (2, 0, 2), "two taken out of the middle");
        assert_eq!(lines("x\na\nb\n", "a\nb\ny\n"), (1, 1, 1), "one off the top, one on the end");
        assert_eq!(lines("", "a\n"), (1, 1, 0), "a new file");
    }
}
