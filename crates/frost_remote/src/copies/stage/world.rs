//! What the Stage's thread keeps, and how its running game takes a change in.
//!
//! It knows two parties: `now`, every edit and every file of the game, and `on`, those its game
//! has taken in. What differs between the two is taken in a file of a hand at a time, all of
//! them at once when that loads and plays on; else by halves, until each one that does not is
//! found. That one waits with its reason, what stood before it stays, and it is tried again when
//! another has joined, which it may have needed.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{json, Value};

use super::edits::{Edit, State, To};
use super::follow::replace;
use super::look::{Bytes, Hands, Look};
use super::pieces::{changes, named};
use super::view::{show, Shown, Under, Waits};
use crate::reloads::Changed;
use crate::session::Session;

/// The most edits the log keeps.
const KEPT: usize = 10_000;

/// The most edits one answer holds, asked or not.
const PAGE: usize = 500;

/// The most characters of a value an answer holds.
pub(super) const VALUE: usize = 200;

/// How many steps the game plays aside with a change before the change is on the Stage.
const TRIED: usize = 60;

/// The edits of every hand, and the game's own files they are of.
#[derive(Clone, Default)]
pub(super) struct Party {
    pub(super) state: State,
    /// Each file any hand changed, or that changed in the game since the Stage was made. Any
    /// other is on the Stage as it was copied.
    pub(super) game: BTreeMap<String, Bytes>,
    /// How often something joined it.
    pub(super) turn: u64,
}

/// What the Stage's thread last said: the last look it has taken in, what its game shows, and every
/// edit, those that wait too.
pub(super) struct Told {
    pub(super) look: u64,
    pub(super) on: Party,
    pub(super) now: State,
}

/// None before its first look.
pub(super) type On = Arc<Mutex<Option<Arc<Told>>>>;

/// One file as one hand made it, or as the game has it now (no hand): what joins the Stage
/// whole or waits. The game's own come first.
type Unit = (Option<String>, String);

/// See the top of this file.
#[derive(Default)]
pub(crate) struct World {
    /// `on`, for the copies that follow (`follow.rs`).
    told: On,
    now: Party,
    on: Party,
    /// What of `now` is not in `on`, and why.
    refused: BTreeMap<Unit, String>,
    /// Each file of a copy that cannot be read as it was saved, and why.
    unread: Vec<(String, String, String)>,
    /// What the files `on` shows say of themselves, by their paths.
    said: BTreeMap<String, (Vec<Under>, Vec<Waits>)>,
    hands: Hands,
    clock: u64,
    /// How many edits each hand has made.
    counts: BTreeMap<String, u64>,
    log: VecDeque<Value>,
    /// How many edits were ever put in the log.
    n: u64,
}

impl Party {
    /// Takes over what `now` has for `unit`.
    fn follow(&mut self, now: &Party, (hand, path): &Unit) {
        match hand {
            Some(hand) => self.state.follow(&now.state, hand, path),
            None => {
                self.game.insert(path.clone(), now.game.get(path).cloned().flatten());
            }
        }
    }

    fn shown(&self, path: &str) -> Shown {
        let edits: Vec<&Edit> = self.state.of(path).map(Arc::as_ref).collect();
        show(path, self.game.get(path).and_then(|game| game.as_deref()), &edits)
    }
}

impl World {
    /// The world of a Stage just made, that says in `told` what it takes in, with the edits an
    /// earlier one had.
    pub(super) fn new(told: On, edits: impl Iterator<Item = Arc<Edit>>) -> World {
        let mut world = World { told, ..World::default() };
        for edit in edits {
            world.clock = world.clock.max(edit.clock);
            let n = world.counts.entry(edit.hand.clone()).or_default();
            *n = (*n).max(edit.n);
            world.now.state.join(&edit);
        }
        world
    }

    /// Takes in what a look found: every new edit is in the log, and on the Stage or waiting.
    pub(super) fn take(&mut self, session: &mut Session, look: Look) {
        let mut units = BTreeSet::new();
        // What an earlier Stage had comes in with the first look.
        if self.told.lock().is_ok_and(|told| told.is_none()) {
            let edits: Vec<Arc<Edit>> = self.now.state.standing().cloned().collect();
            for edit in edits {
                self.meet(session, &edit.at.path);
                self.note(&edit, look.hands.get(&edit.hand));
                units.insert((Some(edit.hand.clone()), edit.at.path.clone()));
            }
        }
        self.unread = look.unread;
        for (path, bytes) in look.game {
            self.meet(session, &path);
            self.now.game.insert(path.clone(), bytes);
            units.insert((None, path));
        }
        let mut changed = look.copies;
        // A copy that is gone has changed nothing any more.
        changed.extend(
            self.hands
                .keys()
                .filter(|hand| !look.hands.contains_key(*hand))
                .map(|hand| (hand.clone(), 0, Vec::new())),
        );
        // What is found in one look was made at one time: the clock counts looks.
        let clock = self.clock + 1;
        for (hand, seen, files) in changed {
            let mut found: BTreeMap<String, Vec<_>> = self
                .now
                .state
                .standing()
                .filter(|edit| edit.hand == hand)
                .map(|edit| (edit.at.path.clone(), Vec::new()))
                .collect();
            for file in files {
                let edits = changes(&file.path, file.was.as_deref(), file.now.as_deref());
                found.insert(file.path, edits);
            }
            for (path, found) in found {
                self.meet(session, &path);
                let n = self.counts.entry(hand.clone()).or_default();
                let told = self.now.state.told(&hand, &path, found, (clock, seen), n);
                for edit in &told {
                    self.now.state.join(edit);
                    // One told again on another base is no news.
                    if edit.clock == clock {
                        self.clock = clock;
                        self.note(edit, look.hands.get(&hand));
                    }
                }
                if !told.is_empty() {
                    units.insert((Some(hand.clone()), path));
                }
            }
        }
        self.hands = look.hands;
        self.join(session, &units.into_iter().collect::<Vec<_>>());
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        *told = Some(Arc::new(Told { look: look.n, on: self.on.clone(), now: self.now.state.clone() }));
    }

    /// A file met for the first time is on the Stage as the game had it when it was copied.
    fn meet(&mut self, session: &Session, path: &str) {
        if !self.on.game.contains_key(path) {
            let bytes: Bytes = fs::read(session.folder().join(path)).ok().map(Arc::from);
            self.on.game.insert(path.to_owned(), bytes.clone());
            self.now.game.insert(path.to_owned(), bytes);
        }
    }

    /// Puts an edit in the log. `of` is its hand, when its copy is still there.
    fn note(&mut self, edit: &Edit, of: Option<&(Option<u32>, Option<String>)>) {
        let (hand, who) = of.or(self.hands.get(&edit.hand)).cloned().unwrap_or_default();
        let what = match &edit.to {
            To::Game => "back",
            To::Gone => "gone",
            To::Text { base: None, .. } => "made",
            To::Text { .. } | To::Bytes(_) => "changed",
        };
        let to = edit.to.text().map(|text| text.trim().chars().take(VALUE).collect::<String>());
        self.n += 1;
        self.log.push_back(json!({
            "n": self.n, "copy": edit.hand, "hand": hand, "who": who, "at": named(&edit.at), "what": what, "to": to,
        }));
        if self.log.len() > KEPT {
            self.log.pop_front();
        }
    }

    /// Has `units` join the Stage, and what waited, while something joins.
    fn join(&mut self, session: &mut Session, units: &[Unit]) {
        let mut joined = self.join_all(session, units);
        while joined && !self.refused.is_empty() {
            let waited: Vec<Unit> = self.refused.keys().cloned().collect();
            joined = self.join_all(session, &waited);
        }
    }

    /// Has each of `units` that can join the Stage: whether one did.
    fn join_all(&mut self, session: &mut Session, units: &[Unit]) -> bool {
        match (self.join_whole(session, units), units) {
            (_, []) => false,
            (Ok(()), _) => {
                units.iter().for_each(|unit| drop(self.refused.remove(unit)));
                true
            }
            (Err(why), [unit]) => {
                self.refused.insert(unit.clone(), why);
                false
            }
            (Err(_), _) => {
                let (one, other) = units.split_at(units.len() / 2);
                let (one, other) = (self.join_all(session, one), self.join_all(session, other));
                one || other
            }
        }
    }

    /// Has `units` join the Stage together, or none of them, and why not.
    fn join_whole(&mut self, session: &mut Session, units: &[Unit]) -> Result<(), String> {
        let mut next = self.on.clone();
        units.iter().for_each(|unit| next.follow(&self.now, unit));
        let paths: BTreeSet<&String> = units.iter().map(|(_, path)| path).collect();
        let (mut files, mut said) = (Vec::new(), Vec::new());
        for path in paths {
            let shown = next.shown(path);
            let file = session.folder().join(path);
            let was = fs::read(&file).ok();
            if was != shown.bytes {
                files.push(File { file, was, now: shown.bytes });
            }
            said.push((path.clone(), (shown.under, shown.waits)));
        }
        take_in(session, &files)?;
        next.turn += 1;
        self.on = next;
        self.said.extend(said);
        self.said.retain(|_, (under, waits)| !under.is_empty() || !waits.is_empty());
        Ok(())
    }

    /// What `copy.stage` answers: the edits after `after`, at most `limit`, and what stands now.
    pub(super) fn answer(&self, session: &Session, after: u64, limit: Option<usize>) -> Value {
        let limit = limit.unwrap_or(PAGE).clamp(1, PAGE);
        let first = self.log.partition_point(|edit| edit["n"].as_u64().is_some_and(|n| n <= after));
        let edits: Vec<&Value> = self.log.iter().skip(first).take(limit).collect();
        let next = (first + edits.len() < self.log.len()).then(|| edits.last().map(|edit| &edit["n"]));
        let refused =
            self.refused.iter().map(|((copy, path), why)| json!({"copy": copy, "path": path, "why": why}));
        let unread =
            self.unread.iter().map(|(copy, path, why)| json!({"copy": copy, "path": path, "why": why}));
        let (under, waits): (Vec<_>, Vec<_>) =
            self.said.values().map(|(under, waits)| (under, waits)).unzip();
        let waits = waits
            .into_iter()
            .flatten()
            .map(|waits| json!({"copy": waits.hand, "path": waits.path, "why": waits.why}));
        let under = under
            .into_iter()
            .flatten()
            .map(|under| json!({"at": named(&under.at), "copies": under.hands, "shows": under.shows}));
        json!({
            "n": self.n, "edits": edits, "next": next,
            "waits": refused.chain(unread).chain(waits).collect::<Vec<_>>(), "under": under.collect::<Vec<_>>(),
            "step": session.steps(), "checksum": format!("{:016x}", session.checksum()),
        })
    }
}

/// A file of the Stage to write: what is in it, and what is to be.
struct File {
    file: PathBuf,
    was: Option<Vec<u8>>,
    now: Option<Vec<u8>>,
}

/// Writes `files` and has the running game take them in where it stands. When it does not load
/// with them, or fails one of its next steps, the files and the game are put back as they were,
/// and this says why.
fn take_in(session: &mut Session, files: &[File]) -> Result<(), String> {
    if files.is_empty() {
        return Ok(());
    }
    // What is put into a scene or taken out goes into the running world: played again from its
    // start, the game would take the longer the longer it runs. Where a script cannot go on with
    // that, it is played again.
    let scenes = files.iter().any(|file| file.file.extension().is_some_and(|end| end == "toml"));
    let mut done = try_in(session, files, scenes);
    if scenes && done.is_err() {
        done = try_in(session, files, false);
    }
    done
}

/// [`take_in`], with what is put into a scene or taken out done in the running world (`goes_on`), or
/// the game started again for it.
fn try_in(session: &mut Session, files: &[File], goes_on: bool) -> Result<(), String> {
    let (kept, strayed, heard) = (session.game.keep(), session.game.strayed, session.heard_kept());
    let folder = session.folder().to_owned();
    let paths = || files.iter().map(|file| file.file.clone()).collect();
    session.copies.goes_on = goes_on;
    let done = files
        .iter()
        .try_for_each(|file| write(&folder, &file.file, file.now.as_deref()))
        .and_then(|()| taken(session, paths()))
        .and_then(|()| plays_on(session));
    session.copies.goes_on = false;
    if done.is_err() {
        for file in files {
            // What could be written over just now can be written again.
            let _ = write(&folder, &file.file, file.was.as_deref());
        }
        session.take_in_files(paths());
        session.game.put_back(&kept);
        session.game.strayed = strayed;
        session.heard_put_back(&heard);
    }
    done
}

/// Takes `files` in as a running game takes a save, and stands where it stood: a game that had
/// to start again is played on its recording to that step.
fn taken(session: &mut Session, files: Vec<PathBuf>) -> Result<(), String> {
    let (step, several) = (session.steps(), files.len() > 1);
    let mut again = false;
    for (_, taken) in session.take_in_files(files) {
        match taken {
            Ok(changed) => again |= changed == Changed::Restarted,
            // One may need another that comes after it: loaded together they say it.
            Err(_) if several => {
                session.reset().map_err(|error| error.to_string())?;
                again = true;
                break;
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    match again {
        true => session.seek(step).map_err(|error| error.to_string()),
        false => Ok(()),
    }
}

/// Whether the game plays its next steps, which are then as if they had never been.
fn plays_on(session: &mut Session) -> Result<(), String> {
    session.aside_from_here(|session| {
        for _ in 0..TRIED {
            session.game.step(false, frost_profile::Run::Aside).map_err(|error| error.to_string())?;
            session.game.sounds.asked.clear();
        }
        Ok(())
    })
}

/// Has the file `file` of the Stage's `folder` hold `bytes`, or not be there.
fn write(folder: &Path, file: &Path, bytes: Option<&[u8]>) -> Result<(), String> {
    let done = match bytes {
        Some(bytes) => replace(folder, file, bytes),
        None => match fs::remove_file(file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        },
    };
    done.map_err(|error| format!("{} could not be written ({error})", frost_platform::slashed(file)))
}
