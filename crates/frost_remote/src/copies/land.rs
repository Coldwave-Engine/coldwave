//! Landing a copy (`copy.land`), putting a copy on what has landed (`copy.rebase`) and
//! the landing log (`copy.landed`).
//!
//! A landing merges what the copy changed since its base onto the game's files as they
//! are now, line by line (`merge.rs`): a run of lines changed on both sides is a clash,
//! refused naming the file and the lines (`E0477`), nothing written. The merged files
//! are put in the copy's own `.frost/landing/` and played over the game beside it on the
//! recording, as `change.test {folder}` plays a folder, held to what the copy said. When
//! a landing since the copy's base said a part the copy says too, a third game plays the
//! copy alone (its whole folder), and that part must be in the merged game what it is
//! there. Only a change that passes is written: as one change of the session's journal,
//! which `project.undo` takes back byte for byte, with the recorded run it now comes to
//! and the shots it changed as said (a landing accepts the run).
//! The owner lands any copy; a copy's hand its own, in the mode `free` only: otherwise
//! it is told it waits for the person, with the test. A copy takes a landing in only at
//! its own `copy.rebase`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use frost_platform::slashed;
use serde_json::{json, Value};

use super::files::listed;
use super::{fields, files, merge, refused, unshared, whose, Copy};
use crate::catalogue::Args;
use crate::change::Folders;
use crate::error::RemoteError;
use crate::rename::Written;
use crate::session::Session;

/// One entry of the landing log: a landing, or one held.
pub(crate) struct Entry {
    /// Its place in the log, from 1.
    pub(super) n: u64,
    /// The landing's number, from 1; `None` for one held.
    pub(super) landing: Option<u64>,
    pub(super) copy: String,
    pub(super) who: Option<String>,
    pub(super) about: String,
    /// The lines it changed of the game: `{path, from, to}` each.
    pub(super) files: Value,
    pub(super) says: Vec<String>,
    /// The step each said part first differs at: `{part, step}` each.
    pub(super) first: Value,
    pub(super) line: String,
    /// "itself" (a free hand's own) or "the person" (the owner's).
    pub(super) by: &'static str,
    /// Seconds since 1970 when it was asked.
    pub(super) at: u64,
    /// The copy's tests until then, this one's among them.
    pub(super) tests: (u64, u64),
    /// The change of the session's journal it made.
    pub(super) change: Option<u64>,
    /// Whether it was made in an earlier session (read back from disk): its change was
    /// that session's journal's, which is gone, so it has none here.
    pub(super) earlier: bool,
    /// Whether `project.undo` took it back and that still stands, kept here because the
    /// journal lets a change go after 64 more (and an undone one at the next change),
    /// while the files stay as the undo left them.
    pub(super) undone: bool,
    /// What it wrote, each file's texts before and after by hash in the texts store, for
    /// `copy.diff` (`diff.rs`): null for one that wrote nothing, or an older engine's.
    pub(super) texts: Value,
    /// The stages its test answered: `{name, passes, line}` each.
    pub(super) stages: Value,
}

impl Entry {
    fn answer(&self) -> Value {
        let undone = match self.earlier {
            true => Value::Null,
            false => json!(self.undone),
        };
        json!({
            "n": self.n, "landing": self.landing, "copy": self.copy, "who": self.who, "about": self.about,
            "files": self.files, "says": self.says, "first": self.first,
            "verdict": if self.landing.is_some() { "landed" } else { "held" },
            "line": self.line, "by": self.by, "at": self.at,
            "tests": {"run": self.tests.0, "failed": self.tests.1},
            "change": self.change, "undone": undone, "stages": self.stages,
        })
    }

    /// As the log on disk keeps it: its answer with no `undone`.
    fn kept(&self) -> Value {
        json!({
            "n": self.n, "landing": self.landing, "copy": self.copy, "who": self.who, "about": self.about,
            "files": self.files, "says": self.says, "first": self.first, "line": self.line, "by": self.by,
            "at": self.at, "tests": {"run": self.tests.0, "failed": self.tests.1},
            "texts": self.texts, "stages": self.stages,
        })
    }

    /// An entry the log on disk keeps ([`Entry::kept`]).
    fn read(said: &Value) -> Option<Entry> {
        let by = match said["by"].as_str()? {
            "itself" => "itself",
            _ => "the person",
        };
        Some(Entry {
            n: said["n"].as_u64()?,
            landing: said["landing"].as_u64(),
            copy: said["copy"].as_str()?.to_owned(),
            who: said["who"].as_str().map(str::to_owned),
            about: said["about"].as_str().unwrap_or_default().to_owned(),
            files: said["files"].clone(),
            says: said["says"].as_array()?.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
            first: said["first"].clone(),
            line: said["line"].as_str().unwrap_or_default().to_owned(),
            by,
            at: said["at"].as_u64().unwrap_or(0),
            tests: (
                said["tests"]["run"].as_u64().unwrap_or(0),
                said["tests"]["failed"].as_u64().unwrap_or(0),
            ),
            change: None,
            earlier: true,
            undone: false,
            texts: said["texts"].clone(),
            stages: said["stages"].clone(),
        })
    }
}

impl super::Copies {
    /// Remember a reversal beyond the journal's lifetime. A flushed batch can
    /// contain several landings sharing one change, so update every matching entry.
    pub(crate) fn landing_undone(&mut self, change: u64, undone: bool) {
        for entry in self.log.entries.iter_mut().filter(|entry| entry.change == Some(change)) {
            entry.undone = undone;
        }
    }
}

/// The landings made in the session, and those held.
#[derive(Default)]
pub(crate) struct Log {
    pub(super) entries: Vec<Entry>,
    /// How many landings were made.
    pub(crate) landed: u64,
}

impl Log {
    /// The log kept at `file` by an earlier session, or none.
    pub(crate) fn load(file: &Path) -> Log {
        let said: Value =
            fs::read(file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        let entries: Vec<Entry> =
            said["entries"].as_array().into_iter().flatten().filter_map(Entry::read).collect();
        let landed = entries.iter().filter_map(|entry| entry.landing).max().unwrap_or(0);
        Log { entries, landed }
    }

    /// Writes the log at `file` (`.frost/landings.json`): written whole after each entry.
    pub(super) fn save(&self, file: &Path) {
        let entries: Vec<Value> = self.entries.iter().map(Entry::kept).collect();
        let said = json!({"landing": self.landed, "entries": entries});
        let written = file.with_extension("json.new");
        let _ = file.parent().map(fs::create_dir_all);
        if fs::write(&written, said.to_string() + "\n").is_ok() {
            let _ = fs::rename(&written, file);
        }
    }

    /// The landings after `landing` by copies other than `copy`: what that copy, on
    /// `landing`, has not taken in.
    pub(crate) fn behind(&self, copy: &str, landing: u64) -> u64 {
        let after = |entry: &&Entry| entry.landing.is_some_and(|number| number > landing);
        self.entries.iter().filter(after).filter(|entry| entry.copy != copy).count() as u64
    }

    /// The landings after `landing` by copies other than `copy` that changed `path`.
    pub(super) fn of_file(&self, copy: &str, landing: u64, path: &str) -> Vec<&Entry> {
        let after =
            |entry: &&Entry| entry.landing.is_some_and(|number| number > landing) && entry.copy != copy;
        let changed = |entry: &&Entry| {
            entry.files.as_array().into_iter().flatten().any(|file| file["path"].as_str() == Some(path))
        };
        self.entries.iter().filter(after).filter(changed).collect()
    }
}

/// What one file of the game comes to with a copy's changes on it.
pub(super) struct Merged {
    pub(super) path: String,
    /// The copy's file, the game's, and the two put together (`None`: no such file).
    ours: Option<Vec<u8>>,
    pub(super) theirs: Option<Vec<u8>>,
    pub(super) result: Option<Vec<u8>>,
    /// Whether the copy changed it since its base, and whether the game did.
    pub(super) changed: bool,
    moved: bool,
}

/// A range of a side's lines, from 0, as a sentence names them.
fn told(lines: &std::ops::Range<usize>) -> String {
    match lines.len() {
        0 => format!("between lines {} and {}", lines.start, lines.start + 1),
        1 => format!("line {}", lines.start + 1),
        _ => format!("lines {} to {}", lines.start + 1, lines.end),
    }
}

/// Every file of the copy and the game put together: the copy's changes since its base
/// on the game's files as they are now. Refused (`E0477`), naming each clash, when the
/// same lines were changed on both sides, or a file that is not text on both. `command`
/// is the asking command, for the sentence.
fn merged(session: &Session, copy: &Copy, command: &str) -> Result<Vec<Merged>, RemoteError> {
    merged_over(session, copy, command, &Over::new())
}

/// Files of the game as earlier changes of one batch left them, over the game's own
/// (`None`: taken away): what a later member of the batch is merged onto (`queue.rs`).
pub(super) type Over = std::collections::BTreeMap<String, Option<Vec<u8>>>;

/// [`merged`] onto the game's files with `over` over them.
pub(super) fn merged_over(
    session: &Session,
    copy: &Copy,
    command: &str,
    over: &Over,
) -> Result<Vec<Merged>, RemoteError> {
    if let Some(why) = copy.follow.as_ref().and_then(|follow| follow.unread.values().next()) {
        return Err(refused(
            "E0478",
            format!(
                "{command} wrote nothing: in the copy \"{}\", {why}. Save it again as it is meant to be.",
                copy.name
            ),
        ));
    }
    let home = session.folder().to_owned();
    let unshared = unshared(session);
    let mut paths: Vec<String> = copy.work().paths().into_iter().chain(listed(&home)).collect();
    paths.extend(over.keys().cloned());
    paths.extend(copy.base.paths().map(str::to_owned));
    paths.sort_unstable();
    paths.dedup();
    paths.retain(|path| !unshared.contains(path));
    let (mut all, mut clashes, mut data) = (Vec::new(), Vec::new(), Vec::new());
    for path in paths {
        let base = copy.base.file(&path);
        let theirs = match over.get(&path) {
            Some(bytes) => bytes.clone(),
            None => fs::read(home.join(&path)).ok(),
        };
        let ours = copy.work().read(&path);
        // A join file, of this session or another, never goes from one to the other.
        if [&ours, &theirs].into_iter().flatten().any(|bytes| files::joins(bytes)) {
            continue;
        }
        let same = |side: &Option<Vec<u8>>| match (side, base) {
            (None, None) => true,
            (Some(side), Some((hashed, _))) => files::hash(side) == hashed,
            _ => false,
        };
        let (changed, moved) = (!same(&ours), !same(&theirs));
        fn text(bytes: &Option<Vec<u8>>) -> Option<&str> {
            std::str::from_utf8(bytes.as_deref()?).ok().filter(|text| !text.contains('\0'))
        }
        let result = match (changed, moved) {
            (false, _) => theirs.clone(),
            (true, false) => ours.clone(),
            _ if ours == theirs => theirs.clone(),
            _ => match (base.map_or(Some(""), |(_, text)| text), text(&ours), text(&theirs)) {
                // A scene or a project file by thing, part and field; another text, or one
                // that cannot be read so, by lines.
                (Some(was), Some(one), Some(other)) => {
                    match path.ends_with(".toml").then(|| fields::merge(was, one, other)).flatten() {
                        Some(Ok(put)) => Some(put.into_bytes()),
                        Some(Err(found)) => {
                            let by = by_whom(session, copy, &path);
                            for clash in found {
                                clashes.push(said(&path, &clash, &by));
                                data.push(clash_data(&path, &clash, &by));
                            }
                            None
                        }
                        None => match merge::merge(was, one, other) {
                            Ok(put) => Some(put.into_bytes()),
                            Err(found) => {
                                let by = by_whom(session, copy, &path);
                                for clash in found {
                                    clashes.push(format!(
                                    "{path}: {} of this copy and {} of the game as it is now were both changed since the copy's base{by}",
                                    told(&clash.ours),
                                    told(&clash.theirs)
                                ));
                                    data.push(json!({"path": path, "thing": null, "part": null, "field": null, "base": null, "ours": null, "theirs": null, "lines": {"ours": [clash.ours.start + 1, clash.ours.end], "theirs": [clash.theirs.start + 1, clash.theirs.end]}, "by": by.trim_start_matches(", ")}));
                                }
                                None
                            }
                        },
                    }
                }
                _ => {
                    let (one, other) = match (&ours, &theirs) {
                        (None, _) => ("taken away in this copy", "changed in the game"),
                        (_, None) => ("changed in this copy", "taken away in the game"),
                        _ => ("changed in this copy", "in the game, and is not text to merge by lines"),
                    };
                    let by = by_whom(session, copy, &path);
                    clashes.push(format!("{path} was {one} and {other} since the copy's base{by}"));
                    data.push(json!({"path": path, "thing": null, "part": null, "field": null, "base": null, "ours": one, "theirs": other, "lines": null, "by": by.trim_start_matches(", ")}));
                    None
                }
            },
        };
        all.push(Merged { path, ours, theirs, result, changed, moved });
    }
    if !clashes.is_empty() {
        // What to do: in a field's words for each field, in lines for the rest.
        let mut steps: Vec<String> = data
            .iter()
            .filter(|clash| clash["field"].is_string() || clash["part"].is_string())
            .map(|clash| {
                let named = ["thing", "part", "field"]
                    .iter()
                    .filter_map(|key| clash[*key].as_str())
                    .collect::<Vec<_>>()
                    .join(".");
                let value = |key: &str| clash[key].as_str().map_or("nothing (taken away)".to_owned(), str::to_owned);
                format!(
                    "To go on, put {named} in this copy back to the game's {} and copy.rebase; to have {} after all, change it again on top and land, saying {named}",
                    value("theirs"),
                    value("ours")
                )
            })
            .collect();
        if data.iter().any(|clash| !clash["field"].is_string() && !clash["part"].is_string()) {
            steps.push(format!(
                "To go on, make those lines of the copy what the game has now (in {}), copy.rebase, and change them again on top",
                slashed(&home)
            ));
        }
        let problem = format!("{command} wrote nothing: {}. {}.", clashes.join("; "), steps.join(". "));
        return Err(RemoteError::Clashed { problem, clashes: data });
    }
    Ok(all)
}

/// A clash of a field as a sentence: "room1.toml: ball.Rect.color is 0xff0000 in this
/// copy (line 6) and 0x00ff00 in the game as it is now (line 6), 0x203040 at the copy's
/// base, by landing 1 (...)".
fn said(path: &str, clash: &fields::Clash, by: &str) -> String {
    let named: Vec<&str> =
        [&clash.thing, &clash.part, &clash.field].into_iter().filter_map(|name| name.as_deref()).collect();
    let what = match named.is_empty() {
        true => "the order of its things".to_owned(),
        false => named.join("."),
    };
    let value = |value: &Option<String>, line: Option<usize>| match (value, line) {
        (Some(value), Some(line)) => format!("{value} (line {line})"),
        (Some(value), None) => value.clone(),
        (None, _) => "taken away".to_owned(),
    };
    let base = clash.base.as_deref().map_or("not there".to_owned(), str::to_owned);
    format!(
        "{path}: {what} is {} in this copy and {} in the game as it is now, {base} at the copy's base{by}",
        value(&clash.ours, clash.lines.0),
        value(&clash.theirs, clash.lines.1)
    )
}

/// A clash as `data.clashes` gives it.
fn clash_data(path: &str, clash: &fields::Clash, by: &str) -> Value {
    json!({
        "path": path, "thing": clash.thing, "part": clash.part, "field": clash.field,
        "base": clash.base, "ours": clash.ours, "theirs": clash.theirs,
        "lines": {"ours": clash.lines.0, "theirs": clash.lines.1}, "by": by.trim_start_matches(", "),
    })
}

/// Who changed `path` of the game since the copy's base, as the end of a sentence: the
/// landings that did, or the game's own folder.
fn by_whom(session: &Session, copy: &Copy, path: &str) -> String {
    let landings = session.copies.log.of_file(&copy.name, copy.base.landing, path);
    let named: Vec<String> = landings
        .iter()
        .map(|entry| {
            let who = entry.who.as_ref().map(|who| format!(", {who}")).unwrap_or_default();
            format!("landing {} (the copy \"{}\"{who})", entry.landing.unwrap_or_default(), entry.copy)
        })
        .collect();
    match named.is_empty() {
        true if copy.follow.is_some() => ", or this copy, which follows the Stage, made it on a change of another copy that has not landed (copy.stage says whose): land that one first".to_owned(),
        true => ", in the game's folder (no landing changed it)".to_owned(),
        false => format!(", by {}", named.join(" and ")),
    }
}

/// Whether two parts as `world.checksum` names them (each maybe `@STEP`) overlap, read in
/// `session`'s game: the same, or one inside the other; one thing's part and another
/// thing's never do.
pub(crate) fn overlap(session: &Session, one: &str, other: &str) -> bool {
    let ((thing, one), (other_thing, other)) =
        (crate::sum::of_thing(session, one), crate::sum::of_thing(session, other));
    match (thing, other_thing) {
        (Some(thing), Some(other_thing)) if thing != other_thing => false,
        // A whole thing overlaps every part of it, and every part of every thing.
        _ if (thing.is_some() && one.is_empty()) || (other_thing.is_some() && other.is_empty()) => true,
        _ => parts_overlap(one, other),
    }
}

/// [`overlap`] of two parts of no one thing.
fn parts_overlap(one: &str, other: &str) -> bool {
    let bare =
        |part: &str| part.trim_end_matches('!').rsplit_once('@').map_or(part, |(part, _)| part).to_owned();
    let (one, other) = (bare(one), bare(other));
    let inside = |inner: &str, outer: &str| {
        inner.strip_prefix(outer).is_some_and(|rest| rest.starts_with('.') || rest.starts_with(':'))
    };
    one == other || inside(&one, &other) || inside(&other, &one)
}

/// `copy.land`.
pub(crate) fn land(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let started = Instant::now();
    let Some(name) = whose(session, args, "copy.land")? else {
        return Err(RemoteError::BadParams {
            command: "copy.land".into(),
            problem: "\"copy\" is missing: name the copy to land, as copy.list names it.".into(),
        });
    };
    let hand = session.hands.current();
    let (owner, free) = (session.hands.owner(), session.hands.mode(hand) == Some("free"));
    super::keep::look(session);
    super::stage::settle(session);
    super::keep::known(session, &name, "copy.land")?;
    super::together::not_for(session, &name, "copy.land")?;
    let copy = session.copies.all.iter().find(|copy| copy.name == name).expect("named");
    let (_, things, fields_of) = super::events::touched(session, copy);
    // Each file the copy changed, with its lines added and taken away: the log's cells.
    let kept = session.copies.kept.clone().unwrap_or_default();
    let counts: Vec<(String, Value, Value)> = super::keep::whole(&kept, copy)
        .map(|base| base.changed(&copy.work()).0)
        .unwrap_or_default()
        .into_iter()
        .map(|file| {
            (
                file["path"].as_str().unwrap_or_default().to_owned(),
                file["added"].clone(),
                file["removed"].clone(),
            )
        })
        .collect();
    let asked: Vec<String> = match args.get("says").and_then(Value::as_array) {
        Some(said) => said.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
        None => copy.says.clone(),
    };
    super::events::push(session, &name, "asked", json!({"says": asked}));
    let copy = session.copies.all.iter().find(|copy| copy.name == name).expect("named");
    let all = match merged(session, copy, "copy.land") {
        Ok(all) => all,
        Err(error) => {
            let clashes = match &error {
                RemoteError::Clashed { clashes, .. } => json!(clashes),
                _ => json!([]),
            };
            super::events::push(
                session,
                &name,
                "refused",
                json!({"code": error.code(), "line": error.to_string(), "clashes": clashes}),
            );
            return Err(error);
        }
    };
    let home = session.folder().to_owned();
    if !all.iter().any(|one| one.changed) {
        return Err(refused(
            "E0478",
            format!("copy.land wrote nothing: the copy \"{name}\" changed nothing since its base."),
        ));
    }
    let landing: Vec<&Merged> = all.iter().filter(|one| one.result != one.theirs).collect();
    if landing.is_empty() {
        return Err(refused(
            "E0478",
            format!("copy.land wrote nothing: every change of the copy \"{name}\" is in the game already."),
        ));
    }
    // The merged files over the game's, in the copy's own .frost/, to test.
    let staged = copy.folder.join(".frost/landing");
    let said = |error: std::io::Error, path: &Path| {
        refused("E0478", format!("copy.land wrote nothing: {} could not be written ({error})", slashed(path)))
    };
    match fs::remove_dir_all(&staged) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(said(error, &staged)),
        _ => {}
    }
    let mut gone = Vec::new();
    for one in &landing {
        let to = staged.join(&one.path);
        match &one.result {
            Some(bytes) => {
                fs::create_dir_all(to.parent().unwrap_or(&staged)).map_err(|error| said(error, &to))?;
                fs::write(&to, bytes).map_err(|error| said(error, &to))?;
            }
            None => gone.push(to),
        }
    }
    fs::create_dir_all(&staged).map_err(|error| said(error, &staged))?;
    let says: Vec<String> = match args.get("says").and_then(Value::as_array) {
        Some(said) => said.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
        None => copy.says.clone(),
    };
    // A landing since the copy's base that said a part this one says: the third game.
    let base = copy.base.landing;
    let log = &session.copies.log;
    let under: Vec<&Entry> = log
        .entries
        .iter()
        .filter(|entry| entry.landing.is_some_and(|number| number > base) && entry.copy != name)
        .filter(|entry| !entry.undone)
        .filter(|entry| {
            entry.says.iter().any(|theirs| says.iter().any(|ours| overlap(session, ours, theirs)))
        })
        .collect();
    let both: Vec<String> = says
        .iter()
        .filter(|ours| {
            under.iter().any(|entry| entry.says.iter().any(|theirs| overlap(session, ours, theirs)))
        })
        .cloned()
        .collect();
    let on_top = under.first().map(|entry| {
        let lines: Vec<String> = entry
            .files
            .as_array()
            .into_iter()
            .flatten()
            .map(|file| match file["from"].as_u64() {
                Some(from) => format!("{}:{from}", file["path"].as_str().unwrap_or_default()),
                None => file["path"].as_str().unwrap_or_default().to_owned(),
            })
            .collect();
        let who = entry.who.iter().cloned().chain(lines).collect::<Vec<_>>().join(", ");
        (entry.landing.unwrap_or_default(), format!("landing {} ({who})", entry.landing.unwrap_or_default()))
    });
    // The folder of a copy that follows the Stage may show another's change in place of its own.
    let alone = match &copy.follow {
        Some(follow) if !both.is_empty() && !follow.over.is_empty() => {
            let alone = copy.folder.join(".frost/alone");
            let _ = fs::remove_dir_all(&alone);
            files::copied(&copy.folder, &alone, &unshared(session))
                .and_then(|_| super::together::write(&alone, &follow.over))
                .map_err(|problem| refused("E0478", format!("copy.land wrote nothing: {problem}.")))?;
            alone
        }
        _ => copy.folder.clone(),
    };
    let project = alone.join(session.path().file_name().unwrap_or_default());
    let (about, who) = (
        copy.about.clone(),
        copy.hand.and_then(|hand| session.hands.who(hand)).map(|(who, _)| who.to_owned()),
    );
    let folders = Folders {
        folder: Some(staged.clone()),
        gone: gone.clone(),
        alone: (!both.is_empty()).then_some((project, both)),
        landed: landed_parts(session, &name),
        accept: true,
        ..Folders::default()
    };
    let named = [(staged.clone(), name.clone(), who.clone())];
    // The same change, said the same, on the same landing, that change.test passed: its
    // answer and what it accepted stand, and nothing is played again (`proved.rs`).
    let landed_now = super::landing(session);
    let copy = session.copies.all.iter().find(|copy| copy.name == name).expect("named");
    let (copy_folder, on_last) = (copy.folder.clone(), copy.base.landing == landed_now);
    let key = (on_last && folders.alone.is_none())
        .then(|| super::proved::proof_key(session, &name, &says, &folders.landed))
        .flatten();
    let reused = key.and_then(|key| super::proved::reused(session, &name, key, &copy_folder));
    let (test, staged) = match reused {
        Some((mut test, proved)) => {
            test["reused"] = json!(true);
            gone = gone.iter().map(|to| proved.join(to.strip_prefix(&staged).unwrap_or(to))).collect();
            (test, proved)
        }
        None => (crate::change::tested(session, &says, None, &folders, &named)?, staged),
    };
    super::remember(session, &name, &says, &test);
    let passes = test["passes"] == json!(true);
    let first = test["said"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|said| !said["first_differs"].is_null())
        .map(|said| json!({"part": said["part"], "step": said["first_differs"]}))
        .collect::<Vec<_>>();
    let files = super::diff::counted(&test["hands"][0]["lines"], &counts);
    let copy = session.copies.all.iter().find(|copy| copy.name == name).expect("named");
    let tests = copy.tests;
    let log = &mut session.copies.log;
    let mut entry = Entry {
        n: log.entries.len() as u64 + 1,
        landing: None,
        copy: name.clone(),
        who,
        about,
        files,
        says: says.clone(),
        first: json!(first),
        line: String::new(),
        by: if owner { "the person" } else { "itself" },
        at: SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_secs()),
        tests,
        change: None,
        earlier: false,
        undone: false,
        texts: Value::Null,
        stages: super::diff::stages(&test),
    };
    let ms = || started.elapsed().as_secs_f64() * 1000.0;
    let kept_log = home.join(super::keep::LOG);
    if !passes {
        let together = test["differs"].is_object()
            && test["stages"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|stage| stage["name"] == "plays" && stage["passes"] == json!(false));
        let tested = test["line"].as_str().unwrap_or_default();
        entry.line = match (together, &on_top) {
            (true, Some((number, landing))) => format!(
                "Not landed: on top of {landing}, {tested} copy.rebase puts this copy on landing {number}, and the change is played alone there."
            ),
            _ => format!("Not landed: {tested}"),
        };
        let line = entry.line.clone();
        log.entries.push(entry);
        log.save(&kept_log);
        super::keep::recorded(session, &name);
        super::events::push(
            session,
            &name,
            "held",
            json!({"line": line, "things": things, "fields": fields_of}),
        );
        return Ok(
            json!({"landed": false, "landing": null, "change": null, "wrote": [], "waits": null, "line": line, "test": test, "ms": ms()}),
        );
    }
    if !owner && !free {
        super::keep::recorded(session, &name);
        let line = "Not landed: the test passes, and this hand is not free to land by itself; the change waits for the person (the session's owner lands it with copy.land).";
        return Ok(
            json!({"landed": false, "landing": null, "change": null, "wrote": [], "waits": "the person", "line": line, "test": test, "ms": ms()}),
        );
    }
    let (change, wrote, problem, texts) = write(session, &staged, &gone, &name, "copy.land")?;
    let log = &mut session.copies.log;
    log.landed += 1;
    let number = log.landed;
    entry.landing = Some(number);
    entry.change = Some(change);
    entry.texts = texts;
    entry.line = format!(
        "Landed as landing {number}: {} file{} written as change {change}, which project.undo takes back. A copy plays it once it asks (copy.rebase); copy.list says how far behind each is.",
        wrote.len(),
        if wrote.len() == 1 { "" } else { "s" }
    );
    let line = entry.line.clone();
    log.entries.push(entry);
    log.save(&kept_log);
    super::diff::prune(session);
    on_own(session, &name);
    let paths: Vec<String> = wrote.iter().filter_map(|one| one["path"].as_str().map(str::to_owned)).collect();
    let claimed = super::claims::others(session, &name, &things, &paths);
    super::claims::landed(session, &name, &things, &paths);
    super::events::push(
        session,
        &name,
        "landed",
        json!({"landing": number, "change": change, "things": things, "fields": fields_of, "claimed": claimed}),
    );
    Ok(json!({
        "landed": true, "landing": number, "change": change, "wrote": wrote, "waits": null, "line": line,
        "test": test, "reloaded": problem.is_none(), "problem": problem, "claimed": claimed, "ms": ms(),
    }))
}

/// After its landing a copy is on what it landed: nothing of it is left to land.
pub(super) fn on_own(session: &mut Session, name: &str) {
    let unshared = unshared(session);
    if let Some(copy) = session.copies.all.iter_mut().find(|copy| copy.name == name) {
        let mut now = files::Base::read(&copy.work(), &unshared);
        (now.step, now.checksum, now.landing) = (copy.base.step, copy.base.checksum, copy.base.landing);
        let own = copy.follow.as_ref().map(|follow| follow.over.clone()).unwrap_or_default();
        copy.put_on(now, own.into_iter());
    }
    super::keep::recorded(session, name);
}

/// The parts landings since the copy `name`'s base by other copies, not taken back, said, each with the step
/// it first differed at in that landing's test (else the step it was said from) and the
/// landing as a sentence names it: what a test of `name` may not write over unsaid
/// ([`crate::change::Folders::landed`]).
pub(crate) fn landed_parts(session: &Session, name: &str) -> Vec<(String, u64, String)> {
    let mut parts = Vec::new();
    // The landings since the copy's base: what it was made or last rebased without.
    let base = session.copies.all.iter().find(|copy| copy.name == name).map_or(0, |copy| copy.base.landing);
    for entry in &session.copies.log.entries {
        let mine = |number: &u64| entry.copy != name && !entry.undone && *number > base;
        let Some(number) = entry.landing.filter(mine) else { continue };
        let who = entry.who.as_ref().map(|who| format!(", {who}")).unwrap_or_default();
        let told = format!("landing {number} (the copy \"{}\"{who})", entry.copy);
        for said in &entry.says {
            let bare = said.trim_end_matches('!');
            let (part, from) = match bare.rsplit_once('@') {
                Some((part, step)) => (part, step.parse().unwrap_or(0)),
                None => (bare, 0),
            };
            let first = entry.first.as_array().into_iter().flatten().find(|first| first["part"] == part);
            let from = first.and_then(|first| first["step"].as_u64()).unwrap_or(from);
            parts.push((part.to_owned(), from, told.clone()));
        }
    }
    parts
}

/// Whether a landing since the copy `name`'s base (on landing `base`), not taken back,
/// said a part that `says` says too: then the copy must be played alone too (the third
/// game), and it lands by itself, not in a batch.
pub(super) fn under(session: &Session, name: &str, base: u64, says: &[String]) -> bool {
    session.copies.log.entries.iter().any(|entry| {
        entry.landing.is_some_and(|number| number > base)
            && entry.copy != name
            && !entry.undone
            && entry.says.iter().any(|theirs| says.iter().any(|ours| overlap(session, ours, theirs)))
    })
}

/// Writes what a passing test left in `staged` (the merged files, and what it accepted:
/// the run, the shots) and takes away `gone`, as one change of the session's journal named
/// for `origin` (a copy, or the queue), and loads the game again: the change, each file
/// written as `{path, sha256}`, and why the game did not load again, if it did not.
pub(super) fn write(
    session: &mut Session,
    staged: &Path,
    gone: &[PathBuf],
    origin: &str,
    command: &str,
) -> Result<(u64, Vec<Value>, Option<String>, Value), RemoteError> {
    let home = session.folder().to_owned();
    let mut writes: Vec<Written> = listed(staged)
        .into_iter()
        .filter_map(|path| {
            let after = fs::read(staged.join(&path)).ok()?;
            let before = fs::read(home.join(&path)).ok();
            (before.as_ref() != Some(&after)).then_some(Written { path, before, after: Some(after) })
        })
        .collect();
    for gone in gone {
        let path = slashed(gone.strip_prefix(staged).unwrap_or(gone));
        writes.push(Written { before: fs::read(home.join(&path)).ok(), path, after: None });
    }
    writes.sort_by(|one, other| one.path.cmp(&other.path));
    let wrote: Vec<Value> = writes
        .iter()
        .map(|one| {
            let sha = one
                .after
                .as_ref()
                .map(|bytes| frost_assets::sha256::sha256(bytes).trim_start_matches("sha256:").to_owned());
            json!({"path": one.path, "sha256": sha})
        })
        .collect();
    let store = session.copies.kept.clone().unwrap_or_default().join(super::keep::TEXTS);
    let texts = super::diff::keep_texts(&store, &writes);
    let change =
        crate::rename::landed(session, slashed(&PathBuf::from(super::KEPT).join(origin)), ".".into(), writes)
            .map_err(|problem| refused("E0478", format!("{command} wrote nothing: {problem}.")))?;
    let problem = session.reset().err().map(|error| error.to_string());
    Ok((change, wrote, problem, texts))
}

/// `copy.rebase`.
pub(crate) fn rebase(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let started = Instant::now();
    let Some(name) = whose(session, args, "copy.rebase")? else {
        return Err(RemoteError::BadParams {
            command: "copy.rebase".into(),
            problem: "\"copy\" is missing: name the copy to put on what has landed, as copy.list names it."
                .into(),
        });
    };
    super::keep::look(session);
    super::stage::settle(session);
    super::keep::known(session, &name, "copy.rebase")?;
    super::together::not_for(session, &name, "copy.rebase")?;
    let copy = session.copies.all.iter().find(|copy| copy.name == name).expect("named");
    let all = merged(session, copy, "copy.rebase")?;
    let folder = copy.folder.clone();
    let (mut merged_in, mut untouched) = (Vec::new(), Vec::new());
    // The folder of one that follows shows more than its own: that comes in as others' does.
    let follows = copy.follow.is_some();
    for one in &all {
        if one.result != one.ours && follows {
            merged_in.push(one.path.clone());
        } else if one.result != one.ours {
            let to = folder.join(&one.path);
            let wrote = match &one.result {
                Some(bytes) => {
                    fs::create_dir_all(to.parent().unwrap_or(&folder)).and_then(|()| fs::write(&to, bytes))
                }
                None => fs::remove_file(&to),
            };
            wrote.map_err(|error| {
                refused("E0478", format!("copy.rebase stopped part way: {} could not be written ({error}); the copy's other files are as merged so far.", slashed(&to)))
            })?;
            merged_in.push(one.path.clone());
        } else if one.changed && !one.moved {
            untouched.push(one.path.clone());
        }
    }
    let home = session.folder().to_owned();
    let unshared = unshared(session);
    let landing = session.copies.log.landed;
    let copy = session.copies.named(&name)?;
    let mut base = files::Base::read(&files::Work::of(&home), &unshared);
    (base.step, base.checksum, base.landing) = (copy.base.step, copy.base.checksum, landing);
    copy.put_on(base, all.into_iter().map(|one| (one.path, one.result)));
    super::keep::recorded(session, &name);
    super::events::push(session, &name, "rebased", json!({"landing": landing, "merged": merged_in}));
    super::events::seen_now(session, &name);
    Ok(json!({
        "copy": name, "base": {"landing": landing}, "merged": merged_in, "untouched": untouched,
        "ms": started.elapsed().as_secs_f64() * 1000.0,
    }))
}

/// `copy.landed`.
pub(crate) fn landed(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    super::keep::look(session);
    let after = args.get("after").and_then(Value::as_u64).unwrap_or(0);
    let log = &session.copies.log;
    let entries: Vec<Value> = log.entries.iter().filter(|entry| entry.n > after).map(Entry::answer).collect();
    Ok(json!({"landing": log.landed, "entries": entries}))
}

#[cfg(test)]
mod tests {
    use super::parts_overlap as overlap;

    #[test]
    fn parts_overlap_when_one_is_inside_the_other() {
        assert!(overlap("Transform.x@362", "Transform.x"));
        assert!(overlap("Transform", "Transform.x@10"));
        assert!(overlap("state", "state:ball.luau"));
        assert!(!overlap("Transform.x", "Transform.y"));
        assert!(!overlap("Rotation", "Transform"));
        assert!(!overlap("Rect", "RectX"));
    }
}
