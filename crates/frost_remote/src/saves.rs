//! A game's saves: what its scripts keep from one run to the next.
//!
//! A save is a slot, a short name, holding one table of plain data. The scripts read
//! and write slots through [`Store`], which is all in memory. What the store holds when
//! the game is loaded is input to the run, like the keys pressed in it, and comes from
//! one of two places:
//!
//! - what the game declares (`saves` beside `recording`, in the project file or in a
//!   recording's own file), or nothing. This is every run that is not given a place:
//!   `frost run`, `frost test`, `frost check`, a server without `--saves`, a player that replays
//!   its recording.
//!   Such a run reads no file of the person at the machine and writes none.
//! - a [`SavePlace`], when the session was given one ([`Session::load_keeping`]): a folder,
//!   or a browser's storage. Then what the scripts change is written there after the
//!   step that changed it, each changed slot once, by the place's own thread.
//!
//! A slot is kept as TOML text (`saves/text.rs`), at most [`MOST_BYTES`] of it, and a
//! game has at most [`MOST_SLOTS`] slots.

#[cfg(feature = "protocol")]
pub(crate) mod protocol;
mod text;
#[cfg(feature = "page")]
pub(crate) use text::read;
pub(crate) use text::{data, inline, quoted, Unfit};

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::rc::Rc;

use frost_core::{Data, DataKey, Saves};
use frost_platform::SavePlace;

use crate::error::RemoteError;
use crate::game::{Carried, Game, Source};
use crate::session::Session;

pub(crate) use text::table;

/// The most text a slot holds, in bytes: 64 KB.
pub const MOST_BYTES: usize = 64 * 1024;
/// The most slots a game has.
pub const MOST_SLOTS: usize = 32;

/// Slots by name, in name order, each with what it holds.
pub(crate) type Slots = Vec<(String, Data)>;

/// Whether `id` can be a game's id: 1 to 64 of a to z, the digits, `-`, `_` and `.`,
/// starting with a letter or a digit. It names a folder and part of a browser's key.
pub fn is_id(id: &str) -> bool {
    let fits = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-_.".contains(&byte);
    (1..=64).contains(&id.len()) && id.bytes().all(fits) && !id.starts_with(['-', '_', '.'])
}

/// An id made from a name that may not be one, such as a folder's: capitals become
/// small letters, anything else that does not fit becomes `-`, and a name with nothing
/// left is `game`.
pub fn id_from(name: &str) -> String {
    let fitted: String = name
        .chars()
        .map(|letter| letter.to_ascii_lowercase())
        .map(|letter| if is_id(&format!("a{letter}")) { letter } else { '-' })
        .collect();
    let id: String = fitted.trim_start_matches(['-', '_', '.']).chars().take(64).collect();
    if id.is_empty() {
        "game".to_owned()
    } else {
        id
    }
}

/// Checks a slot's name: it becomes a file's name and part of a browser's key.
pub(crate) fn named(slot: &str) -> Result<(), String> {
    let fits = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_';
    match (1..=32).contains(&slot.len()) && slot.bytes().all(fits) {
        true => Ok(()),
        false => Err(format!(
            "{slot:?} cannot be a slot's name. A name is 1 to 32 of the letters a to z, the digits, `-` and `_`, like \"profile\" or \"slot-1\": it becomes a file's name."
        )),
    }
}

/// The text `data` is kept as in the slot `slot`, or why it cannot be kept there.
pub(crate) fn written(slot: &str, data: &Data) -> Result<String, String> {
    named(slot)?;
    let text = text::document(data).map_err(|unfit| {
        format!("the slot \"{slot}\" cannot hold `{}`: it {}.", unfit.path, unfit.problem)
    })?;
    match text.len() <= MOST_BYTES {
        true => Ok(text),
        false => Err(format!(
            "the slot \"{slot}\" would be {} bytes as text, and a slot holds at most {MOST_BYTES} (64 KB). Keep less in it, or spread it over more slots.",
            text.len()
        )),
    }
}

/// The slots of one run of the game, in memory.
pub(crate) struct Store {
    inner: RefCell<Inner>,
}

struct Inner {
    /// What the run started from.
    start: Slots,
    /// Whether that was read from the session's place, which then takes the changes.
    live: bool,
    /// Each slot that holds something: the data, and the text it is kept as.
    slots: BTreeMap<String, (Data, String)>,
    /// The slots changed since the changes were last taken.
    changed: BTreeSet<String>,
}

impl Store {
    /// A store that starts from `start`, whose slots have been checked.
    pub(crate) fn new(start: Slots, live: bool) -> Rc<Self> {
        let kept = |(slot, data): &(String, Data)| {
            (slot.clone(), (data.clone(), text::document(data).unwrap_or_default()))
        };
        let slots = start.iter().map(kept).collect();
        Rc::new(Self { inner: RefCell::new(Inner { start, live, slots, changed: BTreeSet::new() }) })
    }

    /// What the run started from.
    pub(crate) fn start(&self) -> Slots {
        self.inner.borrow().start.clone()
    }

    /// Whether the changes are to be written to the session's place.
    pub(crate) fn live(&self) -> bool {
        self.inner.borrow().live
    }

    /// What the run started from as a recording declares it: the `saves` key on one
    /// line, or nothing for a run that started from none.
    pub(crate) fn declared(&self) -> String {
        let inner = self.inner.borrow();
        if inner.start.is_empty() {
            return String::new();
        }
        let slots =
            inner.start.iter().map(|(slot, data)| (DataKey::Text(slot.as_str().into()), data.clone()));
        let mut line = String::from("saves = ");
        // Checked when the run started: every slot is a table TOML can write.
        let _ = text::inline(&Data::Table(slots.collect()), "saves", &mut line);
        line + "\n"
    }

    /// Every slot that holds something now, in name order.
    pub(crate) fn all(&self) -> Slots {
        self.inner.borrow().slots.iter().map(|(slot, (data, _))| (slot.clone(), data.clone())).collect()
    }

    /// Makes the store hold exactly `slots`, as it did when they were taken with
    /// [`Store::all`]: what a snapshot of the game puts back with the world. Every slot
    /// that is not as it was is a change, so a place follows at the next step.
    pub(crate) fn restore(&self, slots: Slots) {
        let mut inner = self.inner.borrow_mut();
        let mut next = BTreeMap::new();
        for (slot, data) in slots {
            let text = text::document(&data).unwrap_or_default();
            if inner.slots.get(&slot).is_none_or(|(_, held)| *held != text) {
                inner.changed.insert(slot.clone());
            }
            next.insert(slot, (data, text));
        }
        let gone: Vec<String> =
            inner.slots.keys().filter(|slot| !next.contains_key(*slot)).cloned().collect();
        inner.changed.extend(gone);
        inner.slots = next;
    }

    /// The slots changed since the last call, each with its text, or `None` for one
    /// that was emptied.
    pub(crate) fn take_changed(&self) -> Vec<(String, Option<String>)> {
        let mut inner = self.inner.borrow_mut();
        let changed = std::mem::take(&mut inner.changed);
        changed
            .into_iter()
            .map(|slot| {
                let text = inner.slots.get(&slot).map(|(_, text)| text.clone());
                (slot, text)
            })
            .collect()
    }
}

impl Saves for Store {
    fn get(&self, slot: &str) -> Result<Option<Data>, String> {
        named(slot)?;
        Ok(self.inner.borrow().slots.get(slot).map(|(data, _)| data.clone()))
    }

    fn set(&self, slot: &str, data: Data) -> Result<(), String> {
        let text = written(slot, &data)?;
        let mut inner = self.inner.borrow_mut();
        match inner.slots.get(slot) {
            // Kept already: nothing to write.
            Some((_, held)) if *held == text => return Ok(()),
            None if inner.slots.len() >= MOST_SLOTS => {
                return Err(format!(
                    "the game has {MOST_SLOTS} slots already, and that is the most. Empty one first (save.delete), or keep more in one slot."
                ));
            }
            _ => {}
        }
        inner.slots.insert(slot.to_owned(), (data, text));
        inner.changed.insert(slot.to_owned());
        Ok(())
    }

    fn delete(&self, slot: &str) -> Result<(), String> {
        named(slot)?;
        let mut inner = self.inner.borrow_mut();
        if inner.slots.remove(slot).is_some() {
            inner.changed.insert(slot.to_owned());
        }
        Ok(())
    }

    fn slots(&self) -> Vec<String> {
        self.inner.borrow().slots.keys().cloned().collect()
    }
}

/// What a session knows of where saves are kept.
pub(crate) struct Kept {
    /// Where the saves are kept, when the session was given somewhere.
    place: Option<SavePlace>,
    /// What went wrong reading or writing there that nobody has been told of yet.
    problems: Vec<String>,
    /// The same, not yet in the log a protocol client reads.
    unlogged: Vec<String>,
}

impl Kept {
    /// Takes in the writes the place says failed since it was last asked.
    fn gather(&mut self) {
        let failed = self.place.iter().flat_map(|place| place.failures());
        let failed: Vec<String> = failed.map(|failure| failure.to_string()).collect();
        self.problems.extend(failed.iter().cloned());
        // A client that never asks is not owed an endless list.
        self.unlogged.extend(failed);
        self.unlogged.truncate(64);
    }

    pub(crate) fn at(place: Option<SavePlace>) -> Self {
        Self { place, problems: Vec::new(), unlogged: Vec::new() }
    }
}

impl Kept {
    /// What a game loaded now starts from: what the place holds. With no place, nothing
    /// is given and the game starts from what it declares.
    pub(crate) fn held(&mut self) -> Option<Rc<Store>> {
        let place = self.place.as_ref()?;
        let about = place.about().unwrap_or_default();
        let mut start = Slots::new();
        for (slot, kept) in place.read() {
            let read =
                named(&slot).and_then(|()| text::read(&kept).map_err(|problem| format!("it {problem}.")));
            let read = read.and_then(|data| written(&slot, &data).map(|_| data));
            let fits = read.and_then(|data| match start.len() < MOST_SLOTS {
                true => Ok(data),
                false => Err(format!(
                    "there are more than {MOST_SLOTS} slots there, and a game has at most that many."
                )),
            });
            match fits {
                Ok(data) => start.push((slot, data)),
                Err(problem) => {
                    let unread = RemoteError::Unread { slot, place: about.clone(), problem };
                    self.problems.push(unread.to_string());
                    self.unlogged.push(unread.to_string());
                }
            }
        }
        Some(Store::new(start, true))
    }
}

/// What `place` is asked of a game before it is loaded: the project's `id`, when it
/// gives one, and whether a script or a library of the game names `save.`.
fn asked(path: &Path, source: &Source) -> (Option<String>, bool) {
    let project = source.read(path).ok().and_then(|text| crate::project::parse(&text).ok().flatten());
    let Some(project) = project else { return (None, false) };
    let folder = path.parent().unwrap_or(Path::new(""));
    let saves = |name: &String| source.read(&folder.join(name)).is_ok_and(|text| text.contains("save."));
    let uses = project.scripts.iter().chain(&project.libraries).any(saves);
    (project.id, uses)
}

impl Session {
    /// Loads a game from disk as [`Session::load`] does, keeping its saves where `place`
    /// says. `place` is asked once, before any script runs, with the project's `id`
    /// (when it gives one) and whether the game's scripts save at all; with `None` the
    /// session starts from the saves the game declares, or none, and writes nowhere, as
    /// one from [`Session::load`] does. Given a place, the game starts from what the
    /// place holds and every [`Session::reset`] does again.
    pub fn load_keeping(
        path: &Path,
        place: impl FnOnce(Option<&str>, bool) -> Option<SavePlace>,
    ) -> Result<Self, RemoteError> {
        let (id, uses) = asked(path, &Source::disk());
        Self::from_source(path, Source::disk(), place(id.as_deref(), uses), &[], None)
    }

    /// Loads a game from disk as [`Session::load_keeping`] does, with tuning values set
    /// before any script runs: the game [`Session::tune`] and then [`Session::reset`]
    /// leave, loaded once. So the top of each script runs once, and what it saves as it
    /// loads is saved once. A name the project does not have (`E0415`) or a value it
    /// does not allow (`E0435`) is refused before anything is loaded.
    pub fn load_keeping_tuned(
        path: &Path,
        place: impl FnOnce(Option<&str>, bool) -> Option<SavePlace>,
        tuned: &[(String, f64)],
    ) -> Result<Self, RemoteError> {
        crate::tuning::Tuning::check(path, &Source::disk(), tuned)?;
        let (id, uses) = asked(path, &Source::disk());
        Self::from_source(path, Source::disk(), place(id.as_deref(), uses), tuned, None)
    }

    /// The same for a game held in memory, as [`Session::from_files`] loads one.
    pub fn from_files_keeping<B: Into<Vec<u8>>>(
        path: &Path,
        files: impl IntoIterator<Item = (String, B)>,
        place: impl FnOnce(Option<&str>, bool) -> Option<SavePlace>,
    ) -> Result<Self, RemoteError> {
        let source = Source::memory(path, files);
        let (id, uses) = asked(path, &source);
        Self::from_source(path, source, place(id.as_deref(), uses), &[], None)
    }

    /// Loads an exported game from a host that can read its files again, without keeping their
    /// bytes in the session. The reader receives the project path and other paths
    /// joined to its folder, in the same way the disk does; it must also serve resets
    /// and device recovery. Assets must be cooked already: this reader cannot list folders.
    /// A changed file is read anew by [`Session::file_changed`]. A game that fills its
    /// screen is loaded in the shape of `screen`, where that is known ([`Session::filled`]).
    pub fn from_reader_keeping(
        path: &Path,
        read: fn(&Path) -> Result<Vec<u8>, String>,
        place: impl FnOnce(Option<&str>, bool) -> Option<SavePlace>,
        screen: Option<frost_platform::Screen>,
    ) -> Result<Self, RemoteError> {
        let source = Source::host(read, path.parent().unwrap_or(Path::new("")));
        let (id, uses) = asked(path, &source);
        let carried = Carried { screen, ..Carried::default() };
        Self::from_source_with(path, source, place(id.as_deref(), uses), None, carried)
    }

    /// Whether an export writes the game's files as they are, from the project's
    /// `[export] files = "loose"`, in place of one sealed pack.
    pub fn loose_files(&self) -> bool {
        self.game.stores.loose
    }

    /// Loads an exported game from its sealed pack, which was checked whole when it was
    /// opened ([`crate::Pack::open`], [`crate::Pack::from_bytes`]): the same loader as a game's own files,
    /// each read from the pack. `path` names the project file, `game.toml`, in the folder
    /// the pack stands for; C# compiled ahead of time is read from that folder on disk.
    /// `host`, a web page's, reads the files the page fetches while the game plays, which
    /// are beside the pack and not in it (`later.rs`). `screen` as in
    /// [`Session::from_reader_keeping`].
    pub fn from_pack_keeping(
        path: &Path,
        (pack, host): (crate::Pack, Option<frost_platform::GameReader>),
        place: impl FnOnce(Option<&str>, bool) -> Option<SavePlace>,
        screen: Option<frost_platform::Screen>,
    ) -> Result<Self, RemoteError> {
        let folder = path.parent().unwrap_or(Path::new("")).to_owned();
        let source =
            Source::Pack { folder, pack: std::sync::Arc::new(pack), host, later: Default::default() };
        let (id, uses) = asked(path, &source);
        let carried = Carried { screen, ..Carried::default() };
        Self::from_source_with(path, source, place(id.as_deref(), uses), None, carried)
    }

    /// Where the saves are kept, in words: a folder, or the browser's storage. `None`
    /// for a session that keeps them nowhere.
    pub fn saves_place(&self) -> Option<String> {
        self.kept.place.as_ref().and_then(SavePlace::about)
    }

    /// The game's id, when the project file gives one (`id`): what names its saves'
    /// folder on a person's machine.
    pub fn id(&self) -> Option<&str> {
        self.game.id.as_deref()
    }

    /// Whether a script or a library of the game names `save.`: an export gives a game
    /// that does not no code for saves and no folder. Only those files are read, as
    /// text: a picture read so was noted as a text, which every command then read whole
    /// to tell whether it changed (`game.info` asks this).
    pub fn uses_saves(&self) -> bool {
        self.scripts_name(&["save."])
    }

    /// Whether the text of a script or a library of the game has one of `words`.
    pub(crate) fn scripts_name(&self, words: &[&str]) -> bool {
        let named = |file: &std::path::PathBuf| {
            self.source.read(file).is_ok_and(|text| words.iter().any(|word| text.contains(word)))
        };
        let (scripts, game) = (self.game.scripts_at, &self.game);
        let code = scripts..scripts + game.script_names.len() + game.libraries.len();
        game.files.get(code).unwrap_or_default().iter().any(named)
    }

    /// Every slot that holds something now, in name order, with what it holds.
    pub fn saves(&self) -> Vec<(String, Data)> {
        self.game.saves.all()
    }

    /// Makes the slots exactly what [`Session::saves`] returned at an earlier moment:
    /// what restoring a snapshot of the game does beside putting its world back. The
    /// slots that differ are written where the saves are kept after the next step.
    pub fn restore_saves(&mut self, slots: Vec<(String, Data)>) {
        self.game.saves.restore(slots);
    }

    /// Makes the slot hold `data`, or empties it with `None`, as a script's `save.set`
    /// and `save.delete` do, and writes the change where the saves are kept. This is
    /// not input: a recording made after it does not play back the same.
    pub fn set_save(&mut self, slot: &str, data: Option<Data>) -> Result<(), RemoteError> {
        let done = match data {
            Some(data) => self.game.saves.set(slot, data),
            None => self.game.saves.delete(slot),
        };
        done.map_err(|problem| RemoteError::Save { problem })?;
        self.game.edited();
        self.keep();
        Ok(())
    }

    /// What went wrong with the saves since the last call, one line each: a slot the
    /// place holds that cannot be read (the game starts without it), a write that
    /// failed (`E0604`).
    pub fn save_problems(&mut self) -> Vec<String> {
        self.kept.gather();
        std::mem::take(&mut self.kept.problems)
    }

    /// The same, for the log `log.since` reads: each problem is given here once too,
    /// whether or not the program printed it.
    #[cfg(all(feature = "protocol", feature = "script"))]
    pub(crate) fn save_problems_to_log(&mut self) -> Vec<String> {
        self.kept.gather();
        std::mem::take(&mut self.kept.unlogged)
    }

    /// Waits until every save written so far is on the disk, or has failed.
    pub fn settle_saves(&self) {
        if let Some(place) = &self.kept.place {
            place.settle();
        }
    }

    /// The game loaded from its files, starting from what the session's place holds;
    /// with no place, from what the game declares.
    pub(crate) fn fresh(&mut self, seed: Option<u64>) -> Result<Game, RemoteError> {
        let start = self.kept.held();
        self.load_game(seed, start)
    }

    /// Loads the game again as [`Session::reset`] does, but from the saves the game
    /// declares and not from the session's place: what a recording plays from.
    pub(crate) fn rewind(&mut self) -> Result<(), RemoteError> {
        let game = self.load_game(None, None)?;
        self.restart(game);
        Ok(())
    }

    /// Has `game`, loaded again from the files, take the place of the one that stands: with
    /// what that one has on the graphics device, where the files are the same.
    #[cfg_attr(not(feature = "render"), allow(unused_mut))]
    pub(crate) fn replace(&mut self, mut game: Game) {
        #[cfg(feature = "render")]
        if self.source.unchanging() {
            game.painter.take_over(&mut self.game.painter);
        }
        self.game = game;
    }

    pub(crate) fn restart(&mut self, game: Game) {
        self.replace(game);
        self.loaded_again();
        self.hear();
    }

    /// Writes the slots the last step changed to the session's place, each once. A game
    /// that did not start from the place has its changes dropped: they are a replay's.
    pub(crate) fn keep(&mut self) {
        let changed = self.game.saves.take_changed();
        if let Some(place) = self.kept.place.as_ref().filter(|_| self.game.saves.live()) {
            for (slot, text) in changed {
                place.write(&slot, text.as_deref());
            }
        }
    }

    /// A recording the project keeps in a file of its own is read when first needed.
    pub(crate) fn own_recording(&mut self) -> Result<(), RemoteError> {
        if let Some(file) = self.game.recording_file.clone() {
            let text = self.source.read(&file)?;
            self.take_recording(&file, &text, true)?;
        }
        Ok(())
    }

    /// Makes the recording in `text`, which came from `file`, the one the game is
    /// stepped on. A recording says what saves its run started from (`saves`), or says
    /// nothing and started from none: when the game did not start from the same, it is
    /// loaded again from those first. `own` is the project's own recording file, read
    /// when first needed: it leaves the game where it is unless it declares saves, no
    /// step has been taken and the game is not on a place's saves; playing it is not
    /// straying.
    pub(crate) fn take_recording(&mut self, file: &Path, text: &str, own: bool) -> Result<(), RemoteError> {
        let strayed = self.game.strayed;
        let (declared, frame, safe) = self.game.take_recording(file, text)?;
        // A recording made in another frame is played in that frame: the game is loaded
        // again at its shape, as `Session::resize` does, before a step of it is taken.
        if let Some(frame) = frame.filter(|frame| *frame != self.game.size && (!own || self.steps() == 0)) {
            self.resize(frame.0, frame.1)?;
            self.game.take_recording(file, text)?;
        }
        // And with the insets it was made with: they are input, as the frame is.
        let insets = safe.unwrap_or_default();
        if insets != self.game.safe && (!own || self.steps() == 0) {
            self.set_safe(insets)?;
            self.game.take_recording(file, text)?;
        }
        let start = match (declared, own) {
            (Some(start), true) if self.steps() == 0 && !self.game.saves.live() => start,
            (_, true) => self.game.saves.start(),
            (declared, false) => declared.unwrap_or_default(),
        };
        if start != self.game.saves.start() {
            let game = self.load_game(None, Some(Store::new(start, false)))?;
            self.restart(game);
            let _ = self.game.take_recording(file, text)?;
        }
        if own {
            self.game.strayed = strayed;
        } else {
            // Another recording comes to other worlds.
            #[cfg(feature = "protocol")]
            self.frames.drop_all();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(best: f64) -> Data {
        Data::table(vec![(DataKey::Text("best".into()), Data::Number(best))])
    }

    #[test]
    fn a_slot_set_many_times_in_a_step_is_one_write_and_one_set_to_the_same_is_none() {
        let store = Store::new(vec![("profile".to_owned(), held(1.0))], true);
        assert_eq!(store.take_changed(), [], "what the run started from is on the disk already");
        store.set("profile", held(1.0)).unwrap();
        assert_eq!(store.take_changed(), [], "the same again is nothing to write");
        for best in [2.0, 3.0, 4.0] {
            store.set("profile", held(best)).unwrap();
        }
        store.set("fresh", held(0.0)).unwrap();
        store.delete("fresh").unwrap();
        store.delete("never").unwrap();
        let changed = store.take_changed();
        assert_eq!(
            changed,
            [("fresh".to_owned(), None), ("profile".to_owned(), Some("best = 4\n".to_owned()))]
        );
        assert_eq!(store.take_changed(), []);
        assert_eq!(
            (store.start(), store.declared()),
            (vec![("profile".to_owned(), held(1.0))], "saves = { profile = { best = 1 } }\n".to_owned())
        );
        assert_eq!(Store::new(Vec::new(), false).declared(), "");

        // A snapshot's slots put back: what differs is a change, what is the same is not.
        let kept = store.all();
        store.set("profile", held(9.0)).unwrap();
        store.set("extra", held(1.0)).unwrap();
        store.take_changed();
        store.restore(kept.clone());
        assert_eq!(store.all(), kept);
        assert_eq!(
            store.take_changed(),
            [("extra".to_owned(), None), ("profile".to_owned(), Some("best = 4\n".to_owned()))]
        );
        store.restore(kept);
        assert_eq!(store.take_changed(), []);
    }

    #[test]
    fn an_id_is_small_letters_digits_and_three_marks_and_any_name_can_be_made_one() {
        for id in ["cinder", "com.example.cinder", "a", "7-up_2", &"x".repeat(64)] {
            assert!(is_id(id), "{id}");
            assert_eq!(id_from(id), id);
        }
        for id in ["", "Cinder", ".hidden", "-dash", "a b", "a/b", "é", &"x".repeat(65)] {
            assert!(!is_id(id), "{id}");
            assert!(is_id(&id_from(id)), "{id} became {}", id_from(id));
        }
        assert_eq!(id_from("Night Signal"), "night-signal");
        assert_eq!(id_from("../.."), "game");
        assert_eq!(id_from("Ünï code"), "-n--code".trim_start_matches('-'));
    }
}
