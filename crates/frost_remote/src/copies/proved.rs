//! What a passing `change.test {copy}` proved, kept for the copy's `copy.land`: a landing
//! of the same change, said the same, on the same landing, is the same test, and plays
//! nothing again. On Cinder (3,509 steps and three shots) the test took 4.9 s and the
//! landing played it again for 5.3 s.
//!
//! The proof is keyed by everything the test played: what the change says, the landing
//! the game is on, the parts other landings said, and each file the copy changed or took
//! away, by the hash of its bytes. Any of them other, and the landing tests as before. A
//! proof is used only where the landing would play exactly the copy's changes over the
//! game: the copy is on the game's last landing, so nothing has to be merged, and no
//! landing under it said a part it says (the third game, played alone).

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::files::{hash, joins, Base};
use crate::session::Session;
use crate::source::listed;

/// The key of a test of the copy whose folder is `folder` and base `base`: what it says,
/// the landing the game is on, the parts landed under it, and its changed and taken-away
/// files with the hashes of their bytes. Read from the copy's folder; nothing is written.
pub(super) fn key(
    base: &Base,
    folder: &Path,
    says: &[String],
    landing: u64,
    landed: &[(String, u64, String)],
) -> u64 {
    let mut hasher = DefaultHasher::new();
    (says, landing, landed).hash(&mut hasher);
    for path in listed(folder) {
        let Ok(is) = fs::read(folder.join(&path)) else { continue };
        let hashed = hash(&is);
        if joins(&is) || base.file(&path).is_some_and(|(kept, _)| kept == hashed) {
            continue;
        }
        (&path, hashed).hash(&mut hasher);
    }
    for path in base.paths().filter(|path| !folder.join(path).is_file()) {
        ("gone", path).hash(&mut hasher);
    }
    hasher.finish()
}

/// Keeps what a test of the copy `name` came to, under its key, when it passes; forgets
/// the copy's proof when it does not.
pub(super) fn keep(session: &mut Session, name: &str, key: u64, answer: &Value) {
    match answer["passes"] == Value::Bool(true) {
        true => session.copies.proved.insert(name.to_owned(), (key, answer.clone())),
        false => session.copies.proved.remove(name),
    };
}

/// The passing answer kept for the copy `name` under `key`, with the folder its test left
/// its accepted files in (the copy's `.frost/changes`), while that folder is still there.
pub(super) fn reused(session: &Session, name: &str, key: u64, folder: &Path) -> Option<(Value, PathBuf)> {
    let (kept, answer) = session.copies.proved.get(name)?;
    let staged = folder.join(".frost/changes");
    (*kept == key && staged.is_dir()).then(|| (answer.clone(), staged))
}

/// The folder of the copy `name`, which holds the whole game as the copy has it.
pub(crate) fn folder_of(session: &Session, name: &str) -> Option<PathBuf> {
    session.copies.all.iter().find(|copy| copy.name == name).map(|copy| copy.folder.clone())
}

/// The key of a test of the copy `name` as it stands, saying `says` over the parts landed
/// under it (`proved.rs`); `None` for no such copy.
pub(crate) fn proof_key(
    session: &mut Session,
    name: &str,
    says: &[String],
    landed: &[(String, u64, String)],
) -> Option<u64> {
    let landing = super::landing(session);
    let copy = session.copies.named(name).ok()?;
    Some(key(&copy.base, &copy.folder, says, landing, landed))
}

/// Keeps a passing test of the copy `name` under `key`, for its landing to reuse.
pub(crate) fn proved(session: &mut Session, name: &str, key: u64, answer: &Value) {
    keep(session, name, key, answer);
}
