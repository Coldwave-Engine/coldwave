//! What moved in the party's folders since the last look at them: the game's own, and every
//! copy's. It is taken in the game's own session, where a landing, a rebase or a drop is never
//! half done, and handed to the Stage's thread, which makes the rest of it (`world.rs`). Each file
//! is asked for its length and time; only one that moved is read.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::super::files::{hash, joins, listed, Base, Work};
use super::super::{keep, unshared, Copy};
use super::world::{On, Told};
use crate::session::Session;

/// A file's bytes, or none for no such file.
pub(super) type Bytes = Option<Arc<[u8]>>;

/// What the last look found.
#[derive(Default)]
pub(crate) struct Seen {
    /// The game's files as they were when the Stage was made.
    pub(super) first: Option<Base>,
    pub(super) on: On,
    /// The game's own folder.
    home: Folder,
    copies: BTreeMap<String, (Folder, u64)>,
    hands: Hands,
    unread: Vec<(String, String, String)>,
    /// How many looks found something.
    n: u64,
}

impl Seen {
    /// Nothing looked at yet, for a Stage made of the files `first`.
    pub(super) fn new(first: Base) -> Seen {
        Seen { first: Some(first), ..Seen::default() }
    }

    /// What the Stage's game has taken in: none before its first look.
    pub(super) fn told(&self) -> Option<Arc<Told>> {
        self.on.lock().ok()?.clone()
    }
}

/// Each copy the Stage shows, by its name, with the hand it is of and who that is.
pub(super) type Hands = BTreeMap<String, (Option<u32>, Option<String>)>;

/// The files of a folder, each with its length and time when it was read, and a hash of it: none
/// for one that is no part of the game (a join file).
pub(super) type Folder = HashMap<String, (u64, SystemTime, Option<u64>)>;

/// How long a file just emptied is taken for one being written: a program that saves in place
/// empties the file first.
const EMPTIED: Duration = Duration::from_secs(1);

/// What a look found that the one before had not.
#[derive(Default)]
pub(crate) struct Look {
    pub(super) n: u64,
    pub(super) hands: Hands,
    /// The game's own files that moved.
    pub(super) game: Vec<(String, Bytes)>,
    /// Of each copy that moved, or whose base did, the greatest clock of others' edits it has in its
    /// folder, and every file that is not as in its base.
    pub(super) copies: Vec<(String, u64, Vec<Change>)>,
    /// Each file of a copy that cannot be read as it was saved, and why.
    pub(super) unread: Vec<(String, String, String)>,
}

/// A file a copy changed: its text in the copy's base (none for one that is no text or was not
/// there), and what it is now.
pub(super) struct Change {
    pub(super) path: String,
    pub(super) was: Option<String>,
    pub(super) now: Bytes,
}

/// Looks at the folders of the game and of every copy for `stage`: `None` when nothing moved. The
/// base of the Stage's copy is the game's files as they are.
pub(super) fn look(session: &Session, stage: &mut Copy) -> Option<Look> {
    let game = &mut stage.base;
    let seen = stage.stage.get_or_insert_default();
    game.landing = session.copies.log.landed;
    let unshared = unshared(session);
    let home = session.folder();
    let (mut look, mut moved) = (Look::default(), false);
    read(home, &unshared, &mut seen.home, |_, _| moved = true);
    if moved {
        // One written over just now is found again at the next look.
        look.game = differing(&Work::of(home), &seen.home, game).unwrap_or_else(|| {
            seen.home.clear();
            Vec::new()
        });
        for (path, now) in &look.game {
            game.put(path, now.as_deref());
        }
    }
    let kept = session.copies.kept.clone().unwrap_or_default();
    for copy in session.copies.all.iter().filter(|copy| copy.known && copy.lasts()) {
        let who = copy.hand.and_then(|hand| session.hands.who(hand)).map(|(who, _)| who.to_owned());
        look.hands.insert(copy.name.clone(), (copy.hand, who.or(copy.who.clone())));
        let (folder, base) = seen.copies.entry(copy.name.clone()).or_default();
        let (mut on, mut moved, mut clock) = (copy.base.fingerprint(), false, 0);
        match &copy.follow {
            // `settle` has read its folder.
            Some(follow) => {
                on ^= follow.saves.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                clock = follow.clock();
                let why = |(path, why): (&String, &String)| (copy.name.clone(), path.clone(), why.clone());
                look.unread.extend(follow.unread.iter().map(why));
                if *base != on {
                    folder.clone_from(&follow.folder);
                }
            }
            None => read(&copy.folder, &[], folder, |_, _| moved = true),
        }
        if moved || *base != on {
            // A base that cannot be read (its record is gone) is looked for again, and so is a file
            // written while it was looked at.
            let Some(changed) = changed(&kept, copy, folder) else {
                *base = !on;
                continue;
            };
            look.copies.push((copy.name.clone(), clock, changed));
            *base = on;
        }
    }
    seen.copies.retain(|name, _| look.hands.contains_key(name));
    // The first look is handed on whatever it found: the Stage has then taken one in.
    let first = seen.told().is_none();
    let moved = first
        || look.hands != seen.hands
        || look.unread != seen.unread
        || !look.game.is_empty()
        || !look.copies.is_empty();
    seen.hands.clone_from(&look.hands);
    seen.unread.clone_from(&look.unread);
    seen.n += u64::from(moved);
    look.n = seen.n;
    moved.then_some(look)
}

/// Brings `seen` to what `folder` holds, reading each file that moved: `moved` is told each, with
/// its bytes, or none for one that is gone.
pub(super) fn read(
    folder: &Path,
    unshared: &[String],
    seen: &mut Folder,
    mut moved: impl FnMut(&str, Option<Vec<u8>>),
) {
    let mut now = Folder::new();
    for path in listed(folder) {
        let Ok(meta) = fs::metadata(folder.join(&path)) else { continue };
        let at = (meta.len(), meta.modified().unwrap_or(SystemTime::UNIX_EPOCH));
        let had = seen.remove(&path);
        let emptied = || at.0 == 0 && at.1.elapsed().is_ok_and(|since| since < EMPTIED);
        let hashed = match had {
            Some((len, time, hashed)) if (len, time) == at => hashed,
            Some(had) if had.0 > 0 && emptied() => {
                now.insert(path, had);
                continue;
            }
            had => {
                let Ok(bytes) = fs::read(folder.join(&path)) else { continue };
                if bytes.is_empty() && at.0 > 0 {
                    // Emptied since its length was asked.
                    now.extend(had.map(|had| (path, had)));
                    continue;
                }
                let hashed = (!unshared.contains(&path) && !joins(&bytes)).then(|| hash(&bytes));
                if hashed.is_some() {
                    moved(&path, Some(bytes));
                }
                hashed
            }
        };
        now.insert(path, (at.0, at.1, hashed));
    }
    seen.keys().for_each(|path| moved(path, None));
    *seen = now;
}

/// The files of `work` that are not as in `base`, by their paths: `seen` is its folder. `None` when
/// one of them was written over just now.
fn differing(work: &Work, seen: &Folder, base: &Base) -> Option<Vec<(String, Bytes)>> {
    let was = |path: &str| base.file(path).map(|(hashed, _)| hashed);
    let is = |path: &str| match work.over(path) {
        Some(own) => own.map(hash),
        None => seen.get(path).and_then(|(.., hashed)| *hashed),
    };
    let mut paths: Vec<&str> = seen.keys().map(String::as_str).chain(base.paths()).collect();
    paths.extend(work.overs());
    paths.sort_unstable();
    paths.dedup();
    let differs = paths.into_iter().filter(|path| was(path) != is(path));
    let now = |path: &str| {
        let bytes = is(path).and_then(|_| work.read(path));
        (bytes.as_deref().map(hash) == is(path)).then(|| (path.to_owned(), bytes.map(Arc::from)))
    };
    differs.map(now).collect()
}

/// What `copy` changed of its base, its folder as `seen`.
fn changed(kept: &Path, copy: &Copy, seen: &Folder) -> Option<Vec<Change>> {
    let found = differing(&copy.work(), seen, &copy.base)?;
    // The texts of a parked copy's base are in its record.
    let base = match found.is_empty() {
        true => return Some(Vec::new()),
        false => keep::whole(kept, copy)?,
    };
    let was = |path: &str| base.file(path).and_then(|(_, text)| text).map(str::to_owned);
    Some(found.into_iter().map(|(path, now)| Change { was: was(&path), path, now }).collect())
}
