//! A copy that follows the Stage: its folder shows what the Stage shows, and what its hand did is
//! kept apart from that.
//!
//! Others' changes come into the folder between the hand's commands, into what the hand made too:
//! at one place the later word shows, whoever's it is, and the hand whose word went under is told
//! (`copy.events`). What the hand itself did is its own (`Copy::work`): the folder's file, but where
//! that shows others' work, a text beside it. Its own is all that its landing lands, that is told
//! to the Stage and that `copy.list` lists.
//!
//! A save is held against every version the folder ever had (`versions.rs`): others' changes that
//! an old text would take back are kept, given back, and the hand told. Only what the Stage's game
//! has taken in is given: a save that does not load goes no further than the copy it was made in.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::{json, Value};

use super::super::files::{hash, Base};
use super::super::land::Over;
use super::super::{events, keep, merge, Copy};
use super::edits::{Edit, Place, To};
use super::look::{read, Folder, Seen};
use super::pieces::{changes, named, said, unread};
use super::versions::{self, meet, one_line, text_at, text_of, turns, with, Versions};
use super::view::show;
use super::world::{Party, Told, VALUE};
use super::NAME;
use crate::session::Session;

/// Where the file is that was in the folder before the last one given, from the copy's folder.
const BEFORE: &str = ".frost/given";

type Bytes = Option<Vec<u8>>;

/// What is kept of a copy that follows.
#[derive(Default)]
pub(crate) struct Follow {
    /// Each file that ever changed in the folder. Any other is as in the copy's base.
    files: BTreeMap<String, Versions>,
    /// The hand's own, where the folder shows others' work.
    pub(crate) over: Over,
    /// The folder as it was last read.
    pub(super) folder: Folder,
    /// Each file as saved that cannot be read, and why. Nothing is given to it, and nothing of it
    /// is told, until it is saved again.
    pub(crate) unread: BTreeMap<String, String>,
    /// Each file last given: when the one before it was last written. An editor that had that one
    /// open writes to it still.
    before: HashMap<String, (u64, SystemTime)>,
    /// How many texts went into the store since those no record names were taken out of it.
    stored: usize,
    /// How many of the steps of each file are on disk.
    written: BTreeMap<String, usize>,
    /// The Stage's turn last given, none when something is to be given again.
    at: Option<u64>,
    /// The look that took the hand's last save to the Stage: until that is taken in, nothing is
    /// given.
    pub(super) looked: u64,
    /// How often its own changed.
    pub(super) saves: u64,
    /// The greatest clock of the others' edits its folder has.
    seen: u64,
    /// The same of what the hand had read as it saved, when that was less.
    pub(super) saw: Option<u64>,
}

/// Something a copy is told: what, where, and the fields that are the event's own.
struct Event {
    what: &'static str,
    at: Place,
    more: Value,
}

impl Follow {
    /// What the folder is known to hold of the file `path`.
    fn text(&self, base: &Base, path: &str) -> Option<String> {
        match self.files.get(path) {
            Some(file) => file.text.clone(),
            None => base
                .file(path)
                .map(|(hashed, text)| text.map_or_else(|| format!("\0{hashed:016x}"), str::to_owned)),
        }
    }

    /// The clock its hand's changes are to be told with.
    pub(super) fn clock(&self) -> u64 {
        self.saw.unwrap_or(self.seen)
    }

    /// The copy landed, or was put on another base: what is its own is as the folder has it, but
    /// for `over`.
    pub(crate) fn put_on(&mut self, over: Over) {
        self.over = over;
        self.saves += 1;
        self.at = None;
    }

    /// Takes in the save `now` of the file `path`: what is the hand's word goes to its own, and
    /// what an old text would take back of others' stays theirs. `find` finds the bytes of a file
    /// that is no text by their mark.
    fn save(
        &mut self,
        base: &mut Base,
        path: &str,
        now: Option<&[u8]>,
        find: impl Fn(&str) -> Bytes,
        told: &mut Vec<Event>,
    ) {
        let last = self.text(base, path);
        let text = now.map(text_of);
        if last == text {
            self.unread.remove(path);
            if self.over.get(path).is_some_and(|own| own.as_deref() == now) {
                self.over.remove(path);
            }
            return;
        }
        let bytes = |text: &Option<String>| match text {
            Some(text) if text.starts_with('\0') => find(text),
            text => text.as_ref().map(|text| text.clone().into_bytes()),
        };
        let own = self.over.get(path).cloned().unwrap_or_else(|| bytes(&last));
        let half = |text: &Option<String>| text.as_deref().and_then(|text| unread(path, text));
        if let Some(why) = half(&text).filter(|_| half(&last).is_none()) {
            self.over.insert(path.to_owned(), own);
            self.unread.insert(path.to_owned(), format!("{path} as saved cannot be read: {why}"));
            return;
        }
        let file = self
            .files
            .entry(path.to_owned())
            .or_insert_with(|| Versions { text: last.clone(), ..Versions::default() });
        let mut meant = file.meant(path, now, self.seen);
        let (mine, why) = match meant.held.is_empty() && !self.over.contains_key(path) {
            true => (now.map(<[u8]>::to_vec), None),
            false => with(path, own.as_deref(), &meant.word),
        };
        if let Some(why) = why {
            self.over.insert(path.to_owned(), own);
            self.unread.insert(path.to_owned(), why);
            return;
        }
        self.unread.remove(path);
        // A value written over another hand's, which it had read, is a change of that one.
        for (keys, _) in &meant.word {
            let there = |bytes: Option<&[u8]>| text_at(path, keys, bytes.map(text_of).as_deref());
            let was = base.file(path).and_then(|(_, text)| text).map(str::to_owned);
            let read = text_at(path, keys, last.as_deref()).filter(|text| one_line(text));
            let (Some(read), Some(was)) = (read, was) else { continue };
            if there(own.as_deref()).as_ref() != Some(&read) && there(Some(was.as_bytes())).is_some() {
                let to = To::Text { base: None, text: read, after: None };
                base.put(path, with(path, Some(was.as_bytes()), &[(keys.clone(), to)]).0.as_deref());
            }
        }
        let theirs = |keys: &[String]| text_at(path, keys, last.as_deref());
        for held in meant.held.iter_mut().filter(|held| held.n == 0) {
            let at = Place { path: path.to_owned(), keys: held.keys.clone() };
            let more =
                json!({"yours": cut(held.had.as_deref()), "theirs": cut(theirs(&held.keys).as_deref())});
            told.push(Event { what: "kept", at, more });
        }
        file.held.retain(|had| {
            let again = meant.held.iter().any(|held| held.keys == had.keys);
            let word = meant.word.iter().any(|(keys, _)| *keys == had.keys);
            !again && !word
        });
        let old = !meant.held.is_empty();
        file.held.append(&mut meant.held);
        file.turn(path, text, true, meant.seen);
        if old {
            self.at = None;
            self.saw = Some(self.clock().min(meant.seen));
        }
        self.saves += u64::from(mine != own);
        self.keep_own(path, mine, now);
    }

    /// The hand's own of the file `path` is `own` where the folder has `shown`.
    fn keep_own(&mut self, path: &str, own: Bytes, shown: Option<&[u8]>) {
        match own.as_deref() == shown {
            true => drop(self.over.remove(path)),
            false => drop(self.over.insert(path.to_owned(), own)),
        }
    }

    /// The hand of the copy read the events up to number `n`, from past `after`: what they told it
    /// of is its word when it saves it again.
    pub(super) fn heard(&mut self, heard: &BTreeSet<u64>) {
        for held in self.files.values_mut().flat_map(|file| &mut file.held) {
            held.read |= heard.contains(&held.n);
        }
    }

    /// What the copy's record keeps, each text in `store` by its hash; the steps go on the end of
    /// the file `steps`.
    pub(crate) fn json(&mut self, store: &Path, steps: &Path) -> Value {
        let mut lines = String::new();
        for (path, file) in &self.files {
            let written = self.written.entry(path.clone()).or_default();
            lines += &versions::lines(path, &file.steps[*written..]);
            *written = file.steps.len();
        }
        if !lines.is_empty() {
            let open = fs::OpenOptions::new().create(true).append(true).open(steps);
            let _ = open.and_then(|mut file| file.write_all(lines.as_bytes()));
        }
        let _ = fs::create_dir_all(store);
        let mut stored = self.stored;
        let mut kept = |bytes: Option<&[u8]>| {
            bytes.map(|bytes| {
                let name = format!("{:016x}", hash(bytes));
                let file = store.join(&name);
                if !file.is_file() {
                    stored += 1;
                    let new = file.with_extension("new");
                    let _ = fs::write(&new, bytes).and_then(|()| fs::rename(&new, &file));
                }
                name
            })
        };
        let mut files = Vec::new();
        for (path, file) in &self.files {
            let mark = file.text.as_deref().filter(|text| text.starts_with('\0'));
            let text = file.text.as_deref().filter(|_| mark.is_none()).map(str::as_bytes);
            files.push(json!({"path": path, "mark": mark, "text": kept(text)}));
        }
        let own = self.over.iter().map(|(path, own)| json!({"path": path, "text": kept(own.as_deref())}));
        let own: Vec<Value> = own.collect();
        self.stored = stored;
        json!({"seen": self.seen, "files": files, "own": own})
    }

    /// Whether it is time to take the texts no record names out of the store.
    pub(crate) fn full(&mut self) -> bool {
        let full = self.stored >= 64;
        self.stored *= usize::from(!full);
        full
    }

    /// What a record keeps ([`Follow::json`]). An event of an earlier session is read by no one any
    /// more: what it told of is told again.
    pub(crate) fn read(said: &Value, store: &Path, steps: &Path) -> Follow {
        let mut follow = Follow { seen: said["seen"].as_u64().unwrap_or(0), ..Follow::default() };
        let text = |file: &Value| fs::read(store.join(file["text"].as_str()?)).ok();
        for file in said["files"].as_array().into_iter().flatten() {
            let Some(path) = file["path"].as_str() else { continue };
            let known = file["mark"].as_str().map(str::to_owned);
            let text = known.or_else(|| text(file).map(|bytes| text_of(&bytes)));
            follow.files.insert(path.to_owned(), Versions { text, ..Versions::default() });
        }
        for file in said["own"].as_array().into_iter().flatten() {
            follow.over.extend(file["path"].as_str().map(|path| (path.to_owned(), text(file))));
        }
        for (path, step) in versions::read(&fs::read_to_string(steps).unwrap_or_default()) {
            if let Some(file) = follow.files.get_mut(&path) {
                file.steps.push(step);
                *follow.written.entry(path).or_default() += 1;
            }
        }
        follow
    }
}

/// As much of a text as an answer holds.
fn cut(text: Option<&str>) -> Option<String> {
    text.map(|text| text.trim().chars().take(VALUE).collect())
}

/// Has the file `file` of the copy in `folder` hold `bytes` at one moment: whoever reads it reads the
/// text before, or this one.
pub(super) fn replace(folder: &Path, file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let new = beside(folder, bytes)?;
    fs::create_dir_all(file.parent().unwrap_or(folder))?;
    fs::rename(&new, file)
}

/// Writes `bytes` where no game's listing finds them, to take their place from there.
fn beside(folder: &Path, bytes: &[u8]) -> std::io::Result<PathBuf> {
    let new = folder.join(".frost/new");
    fs::create_dir_all(new.parent().unwrap_or(folder))?;
    fs::write(&new, bytes)?;
    Ok(new)
}

/// Has the file `path` of `folder` hold `now` in place of `was`, with nothing lost that its hand
/// saves at this very moment: the file there is put aside, whatever it holds by then, and `now` takes
/// a place that is free or none. What was put aside is looked at again (`settle`).
fn swap(folder: &Path, path: &str, was: bool, now: Option<&[u8]>) -> std::io::Result<()> {
    let (file, before) = (folder.join(path), folder.join(BEFORE).join(path));
    fs::create_dir_all(before.parent().unwrap_or(folder))?;
    let _ = fs::remove_file(&before);
    let new = now.map(|now| beside(folder, now)).transpose()?;
    if was {
        fs::rename(&file, &before)?;
    }
    let Some(new) = new else { return Ok(()) };
    fs::create_dir_all(file.parent().unwrap_or(folder))?;
    let done = match fs::hard_link(&new, &file) {
        // Where a file cannot have two names it takes the place as it is.
        Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => return fs::rename(&new, &file),
        done => done,
    };
    let _ = fs::remove_file(&new);
    done
}

/// Tells the copy `name`: the newest event of a place takes the place of the one before it, so a
/// copy nobody reads has one for each place at most.
fn tell(session: &mut Session, name: &str, event: Event, by: &[String]) -> u64 {
    let Event { what, at, mut more } = event;
    let who = match by {
        [] => "the game's own folder".to_owned(),
        by => by.iter().map(|by| format!("\"{by}\"")).collect::<Vec<_>>().join(" and "),
    };
    let place = said(&at);
    more["place"] = named(&at);
    more["by"] = json!(by);
    more["line"] = json!(match what {
        "kept" => format!("{place} was saved as it was before {who} changed it, which looks like a file read before that change came in: the change is kept, and put back in the file. To have the old text all the same, save it again now that this is read."),
        _ => format!("{who} changed {place} after this copy did: that shows, on the Stage and in this copy's file. What this copy made of it is still its own, and is what it lands; to have it show again, save it again."),
    });
    events::push_newest(session, name, what, more)
}

/// Before the folders are looked at: takes in what each copy that follows has saved since the last
/// time.
pub(crate) fn settle(session: &mut Session) {
    let names: Vec<String> = session
        .copies
        .all
        .iter()
        .filter(|copy| copy.follow.is_some() && copy.known)
        .map(|copy| copy.name.clone())
        .collect();
    let home = session.folder().to_owned();
    for name in names {
        let copy = session.copies.named(&name).expect("there");
        let folder = copy.folder.clone();
        let mut follow = copy.follow.take().expect("it follows");
        let mut saved: Vec<(String, Bytes, bool)> = Vec::new();
        for (path, stamp) in &mut follow.before {
            let file = folder.join(BEFORE).join(path);
            let Ok(meta) = fs::metadata(&file) else { continue };
            let now = (meta.len(), meta.modified().unwrap_or(SystemTime::UNIX_EPOCH));
            if *stamp != now {
                *stamp = now;
                saved.extend(fs::read(&file).ok().map(|bytes| (path.clone(), Some(bytes), true)));
            }
        }
        let (files, base) = (&follow.files, &copy.base);
        let known = |path: &str, bytes: &Bytes| match files.get(path) {
            Some(file) => file.text == bytes.as_deref().map(text_of),
            None => base.file(path).map(|(hashed, _)| hashed) == bytes.as_deref().map(hash),
        };
        let halted: Vec<String> = follow.unread.keys().cloned().collect();
        read(&folder, &[], &mut follow.folder, |path, bytes| {
            if !known(path, &bytes) || halted.iter().any(|halted| halted == path) {
                saved.push((path.to_owned(), bytes, false));
            }
        });
        let mut told = Vec::new();
        if !saved.is_empty() {
            let _ = keep::known(session, &name, "a save");
        }
        let copy = session.copies.named(&name).expect("there");
        let stage = folder.with_file_name(NAME);
        for (path, bytes, before) in saved {
            let find = |mark: &str| {
                let there = [&home, &stage].map(|folder| fs::read(folder.join(&path)).ok());
                there.into_iter().flatten().find(|bytes| text_of(bytes) == mark)
            };
            let shown = follow.text(&copy.base, &path);
            if before && shown == bytes.as_deref().map(text_of) {
                continue;
            }
            follow.save(&mut copy.base, &path, bytes.as_deref(), find, &mut told);
            if before {
                // Written into the file that was put aside, so the folder has not got it.
                let own = follow.over.get(&path).cloned().unwrap_or(bytes);
                if let Some(file) = follow.files.get_mut(&path) {
                    file.turn(&path, shown.clone(), false, follow.seen);
                }
                follow.keep_own(&path, own, shown.as_deref().map(str::as_bytes));
                follow.unread.remove(&path);
                follow.at = None;
            }
        }
        copy.follow = Some(follow);
        for event in told {
            let by = whose(session, &name, &event.at);
            let at = event.at.clone();
            let n = tell(session, &name, event, &by);
            let follow = session.copies.named(&name).expect("there").follow.as_mut().expect("it follows");
            let held = follow.files.get_mut(&at.path).into_iter().flat_map(|file| &mut file.held);
            held.filter(|held| held.keys == at.keys).for_each(|held| held.n = n);
        }
    }
}

/// Whose change stands at the place `at`, or in it or over it, but the copy `name`'s: the latest.
fn whose(session: &Session, name: &str, at: &Place) -> Vec<String> {
    let stage = session.copies.all.iter().find_map(|copy| copy.stage.as_ref());
    let Some(on) = stage.and_then(Seen::told) else { return Vec::new() };
    let edits = on.on.state.of(&at.path).filter(|edit| edit.hand != name && meet(&edit.at.keys, &at.keys));
    edits
        .max_by_key(|edit| (edit.clock, edit.hand.clone()))
        .map(|edit| edit.hand.clone())
        .into_iter()
        .collect()
}

/// Has the folder of the copy `name` hold what the Stage shows: whether a file of it was written. It
/// is left for its next command while it is busy with one, or the Stage has not yet taken in what
/// its hand saved last.
pub(super) fn give(session: &mut Session, name: &str) -> bool {
    let stage = session.copies.all.iter().find(|copy| copy.name == NAME);
    let stage = stage.and_then(|copy| copy.stage.as_ref());
    let Some((first, told)) = stage.and_then(|seen| Some((seen.first.as_ref()?, seen.told()?))) else {
        return false;
    };
    let Some(copy) = session.copies.all.iter().find(|copy| copy.name == name) else { return false };
    let Some(follow) = &copy.follow else { return false };
    let on: &Party = &told.on;
    if copy.busy() || told.look < follow.looked || follow.at == Some(on.turn) {
        return false;
    }
    let mut paths: BTreeSet<&str> = first.paths().chain(copy.base.paths()).collect();
    paths.extend(on.game.keys().map(String::as_str));
    paths.extend(on.state.standing().map(|edit| edit.at.path.as_str()));
    let given = paths.into_iter().map(|path| Given::of(&told, first, session.folder(), copy, path));
    // One that waits, or cannot be read as it was, is looked at again at the next command.
    let (given, late): (Vec<_>, Vec<_>) = given.partition(Result::is_ok);
    let mut all = late.is_empty();
    let given: Vec<Given> = given.into_iter().filter_map(|given| given.ok().flatten()).collect();
    let seen = on.state.standing().filter(|edit| edit.hand != name).map(|edit| edit.clock).max().unwrap_or(0);
    let (turn, landed) = (on.turn, session.copies.log.landed);
    let mut events = Vec::new();
    let mut to_write = Vec::new();
    let copy = session.copies.named(name).expect("there");
    let follow = copy.follow.as_mut().expect("it follows");
    for one in given {
        all &= one.whole;
        copy.base.put(&one.path, one.base.as_deref());
        follow.keep_own(&one.path, one.own, one.shown.as_deref());
        if one.shown == one.folder {
            continue;
        }
        let file = follow.files.entry(one.path.clone()).or_default();
        file.text = one.folder.as_deref().map(text_of);
        file.turn(&one.path, one.shown.as_deref().map(text_of), false, seen);
        events.extend(one.over);
        to_write.push((one.path, one.folder.is_some(), one.shown));
    }
    follow.seen = seen;
    follow.at = Some(turn);
    if all {
        copy.base.landing = landed;
    }
    // On disk before it is in the folder: a session that ends here finds an old text, not a hand's
    // change.
    keep::recorded(session, name);
    let copy = session.copies.named(name).expect("there");
    let folder = copy.folder.clone();
    let follow = copy.follow.as_mut().expect("it follows");
    let wrote = !to_write.is_empty();
    for (path, was, now) in to_write {
        let stood = follow.folder.get(&path).map(|(len, time, _)| (*len, *time));
        // Whatever is there after this, the next look reads.
        follow.folder.remove(&path);
        if swap(&folder, &path, was, now.as_deref()).is_err() {
            follow.at = None;
        }
        // The one before, when it is as it was looked at, is not read again.
        follow.before.remove(&path);
        follow.before.extend(stood.map(|stood| (path, stood)));
    }
    for event in events {
        let by = whose(session, name, &event.at);
        tell(session, name, event, &by);
    }
    if wrote {
        // What it was given is not its hand's work.
        events::seen_now(session, name);
    }
    wrote
}

/// A file of a copy with what the Stage has taken in.
struct Given {
    path: String,
    /// The copy's base and its own, with others' changes in both but where its hand changed the
    /// same, and whether that was all of them.
    base: Bytes,
    own: Bytes,
    whole: bool,
    /// What the folder held, and what it is to show.
    folder: Bytes,
    shown: Bytes,
    /// Where another's word went over the hand's.
    over: Vec<Event>,
}

impl Given {
    /// The file `path` of `copy`: `None` where nothing is new, and an error for one that cannot be
    /// given now.
    fn of(told: &Told, first: &Base, home: &Path, copy: &Copy, path: &str) -> Result<Option<Given>, ()> {
        let (on, follow) = (&told.on, copy.follow.as_ref().ok_or(())?);
        let base = copy.base.file(path);
        let met = on.game.get(path);
        let hashed = |file: Option<(u64, Option<&str>)>| file.map(|(hashed, _)| hashed);
        if met.is_none() && hashed(first.file(path)) == hashed(base) && !follow.files.contains_key(path) {
            return Ok(None);
        }
        if follow.unread.contains_key(path) {
            return Err(());
        }
        // A text is known; any other file is read while it is still the one it was.
        let read = |known: Option<(u64, Option<&str>)>| match known {
            None => Ok(None),
            Some((_, Some(text))) => Ok(Some(text.as_bytes().to_vec())),
            Some((hashed, None)) => {
                let there = [home, &copy.folder].map(|folder| fs::read(folder.join(path)).ok());
                there.into_iter().flatten().find(|bytes| hash(bytes) == hashed).map(Some).ok_or(())
            }
        };
        let game = match met {
            Some(bytes) => bytes.as_deref().map(<[u8]>::to_vec),
            None => read(first.file(path))?,
        };
        let theirs: Vec<&Edit> =
            on.state.of(path).map(AsRef::as_ref).filter(|edit| edit.hand != copy.name).collect();
        let others = show(path, game.as_deref(), &theirs).bytes;
        let mut both = theirs;
        both.extend(told.now.of(path).map(AsRef::as_ref).filter(|edit| edit.hand == copy.name));
        both.sort_by(|one, other| (&one.at, &one.hand).cmp(&(&other.at, &other.hand)));
        let shown = show(path, game.as_deref(), &both);
        let last = follow.text(&copy.base, path);
        let still = shown.bytes.as_deref().map(text_of) == last;
        if still && others.as_deref().map(hash) == hashed(base) {
            return Ok(None);
        }
        let folder = fs::read(copy.folder.join(path)).ok();
        // One its hand saved this moment is given at the next command.
        if folder.as_deref().map(text_of) != last {
            return Err(());
        }
        let (was, own) = (read(base)?, copy.work().read(path));
        let mut over = Vec::new();
        if !still {
            let mine = changes(path, was.as_deref().map(text_of).as_deref(), own.as_deref());
            let [own, now] = [&own, &shown.bytes].map(|bytes| bytes.as_deref().map(text_of));
            for turn in turns(path, last.as_deref(), now.as_deref()) {
                let held = follow
                    .files
                    .get(path)
                    .is_some_and(|file| file.held.iter().any(|held| held.keys == turn.keys));
                let yours = text_at(path, &turn.keys, own.as_deref());
                // Of a text of several lines, only when a line of the hand's went under.
                let under = match &turn.now {
                    Some(now) if !one_line(now) => shown.waits.iter().any(|waits| waits.hand == copy.name),
                    now => *now != yours,
                };
                if under && !held && mine.iter().any(|(keys, _)| meet(keys, &turn.keys)) {
                    let more = json!({"yours": cut(yours.as_deref()), "theirs": cut(turn.now.as_deref())});
                    over.push(Event {
                        what: "over",
                        at: Place { path: path.to_owned(), keys: turn.keys },
                        more,
                    });
                }
            }
        }
        let (whole, (base, own)) = match put(path, was.as_deref(), own.as_deref(), others.as_deref()) {
            Some(both) => (both.0 == others, both),
            None => (false, (was, own)),
        };
        Ok(Some(Given { path: path.to_owned(), base, own, whole, folder, shown: shown.bytes, over }))
    }
}

/// The file `path` of a copy with others' changes in it: its new base and its own. `base` is its
/// base, `own` what its hand made of that, and `others` what others did. `None` when nothing can
/// come in with the hand's changes kept as they are.
pub(super) fn put(
    path: &str,
    base: Option<&[u8]>,
    own: Option<&[u8]>,
    others: Option<&[u8]>,
) -> Option<(Bytes, Bytes)> {
    if own == base || own == others {
        return Some((others.map(<[u8]>::to_vec), others.map(<[u8]>::to_vec)));
    }
    let text = |bytes: Option<&[u8]>| bytes.map(|bytes| std::str::from_utf8(bytes).map(str::to_owned));
    let was = text(base).transpose().ok()?;
    let mut mine = changes(path, was.as_deref(), own);
    let mut theirs = changes(path, was.as_deref(), others);
    // Lines of one text, where neither changed the other's: the hand's go on theirs.
    let mut lines = Vec::new();
    theirs.retain(|(at, to)| {
        let To::Text { base: Some(base), text: theirs, .. } = to else { return true };
        let own = mine.iter_mut().find(|(own, _)| own == at).map(|(_, to)| to);
        let Some(To::Text { base: of, text: own, .. }) = own else { return true };
        let (both, under) = merge::weave(base, &[theirs, own], false);
        if under.is_empty() {
            lines.push((at.clone(), to.clone()));
            (*of, *own) = (Some(theirs.clone()), both);
        }
        false
    });
    theirs.retain(|(at, _)| !mine.iter().any(|(own, _)| meet(at, own)));
    theirs.append(&mut lines);
    if theirs.is_empty() {
        return None;
    }
    let base = with(path, base, &theirs).0;
    let own = with(path, base.as_deref(), &mine).0;
    // The hand's work is never lost: every piece of it is found again, or nothing comes in.
    let now = text(base.as_deref()).transpose().ok()?;
    let found = changes(path, now.as_deref(), own.as_deref());
    let same = |one: &To, other: &To| one == other || one.text().is_some_and(|one| other.text() == Some(one));
    let kept = |(at, to): &(Vec<String>, To)| found.iter().any(|(there, now)| there == at && same(to, now));
    (found.len() == mine.len() && mine.iter().all(kept)).then_some((base, own))
}
