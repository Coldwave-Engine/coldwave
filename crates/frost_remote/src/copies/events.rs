//! What a party is doing, as a stream (`copy.events`): each copy made, working (the files,
//! things and fields its folder changed since it was last seen, found when the events or
//! the list are asked), asked to land, tested, landed, held, refused (with its clashes),
//! queued, rebased, parked, given and dropped, in order, each with the copy, who has it and
//! when. What an editor's Party column and an office of agents read once a second; the
//! session keeps the last 10,000 and numbers them on. The stream is the session's, in
//! memory: served again, it starts again from 0 with a later `started`, and a client that
//! sees `started` change (or `n` below the `after` it asked with) lists afresh (`copy.list`). An ask looks at folders for at most
//! 20 ms, the next going on from where it stopped: with hundreds of copies a save shows
//! as working within a few asks.

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use serde_json::{json, Map, Value};

use super::files::listed;
use super::{fields, files, keep, Copy};
use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

/// The most events one answer holds, asked or not.
const PAGE: usize = 500;

/// The most events kept.
const KEPT: usize = 10_000;

/// The session's events, and what each copy's folder was when last looked at.
#[derive(Default)]
pub(crate) struct Events {
    all: std::collections::VecDeque<Value>,
    /// The number of the last event, from 1.
    n: u64,
    /// Each copy's folder as last seen: a hash of each file's path, length and time.
    seen: std::collections::BTreeMap<String, u64>,
    /// Where the last look at the folders stopped: the next starts at the copy after it.
    cursor: usize,
    /// When the session began, in seconds since 1970: the stream's own, which starts again
    /// with the session.
    started: Option<f64>,
}

/// How long one ask may spend looking at folders: past it the rest are looked at by the
/// asks after, from where this one stopped, so an ask stays short with hundreds of copies.
const LOOK: std::time::Duration = std::time::Duration::from_millis(20);

impl Events {
    /// Lets go of what was seen of a copy dropped.
    pub(super) fn forget(&mut self, name: &str) {
        self.seen.remove(name);
    }
}

/// A hash of what `folder` holds: each file's path, length and time written. A file
/// saved changes it; nothing is read.
pub(super) fn signature(folder: &Path) -> u64 {
    let mut found = Vec::new();
    for path in listed(folder) {
        let Ok(meta) = fs::metadata(folder.join(&path)) else { continue };
        let at = meta.modified().ok().and_then(|at| at.duration_since(SystemTime::UNIX_EPOCH).ok());
        found.push(format!("{path}\0{}\0{}", meta.len(), at.map_or(0, |at| at.as_nanos())));
    }
    files::hash(found.join("\n").as_bytes())
}

/// Adds an event of copy `name`: `what` and the fields of `more`.
pub(super) fn push(session: &mut Session, name: &str, what: &str, more: Value) {
    let copy = session.copies.all.iter().find(|copy| copy.name == name);
    let who = copy
        .and_then(|copy| copy.hand)
        .and_then(|hand| session.hands.who(hand))
        .map(|(who, _)| who.to_owned());
    let events = &mut session.copies.events;
    events.n += 1;
    let at =
        SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0.0, |since| since.as_secs_f64());
    events.started.get_or_insert(at);
    let mut event = Map::new();
    event.insert("n".into(), json!(events.n));
    event.insert("at".into(), json!(at));
    event.insert("copy".into(), json!(name));
    event.insert("who".into(), json!(who));
    event.insert("what".into(), json!(what));
    if let Value::Object(more) = more {
        event.extend(more);
    }
    events.all.push_back(Value::Object(event));
    while events.all.len() > KEPT {
        events.all.pop_front();
    }
}

/// The same in place of the last such event at the same `place`, whose number is let go: gives
/// the new one's.
pub(super) fn push_newest(session: &mut Session, name: &str, what: &str, more: Value) -> u64 {
    let same =
        |event: &Value| event["copy"] == name && event["what"] == what && event["place"] == more["place"];
    let mut all = std::mem::take(&mut session.copies.events.all);
    all.retain(|event| !same(event));
    session.copies.events.all = all;
    push(session, name, what, more);
    session.copies.events.n
}

/// Says that copy `name`'s folder is as it is now: nothing in it is new work.
pub(super) fn seen_now(session: &mut Session, name: &str) {
    let Some(copy) = session.copies.all.iter().find(|copy| copy.name == name) else { return };
    let now = signature(&copy.folder);
    session.copies.events.seen.insert(name.to_owned(), now);
}

/// What copy `copy` changed of its base: the files, and of each scene or project file the
/// things and the fields (`thing.part.field`, or `thing.part` for a value that is not an
/// inline table's field).
pub(super) fn touched(session: &Session, copy: &Copy) -> (Vec<String>, Vec<String>, Vec<String>) {
    let kept = session.copies.kept.clone().unwrap_or_default();
    let Some(base) = keep::whole(&kept, copy) else { return Default::default() };
    let (changed, _) = base.changed(&copy.work());
    let (mut paths, mut things, mut fields_of) = (Vec::new(), Vec::new(), Vec::new());
    for file in changed {
        let path = file["path"].as_str().unwrap_or_default().to_owned();
        if path.ends_with(".toml") {
            let was = base.file(&path).and_then(|(_, text)| text).unwrap_or_default();
            let is = copy.work().read(&path).and_then(|is| String::from_utf8(is).ok()).unwrap_or_default();
            if let Some((one, other)) = fields::touched(was, &is) {
                things.extend(one.into_iter().filter(|thing| !things.contains(thing)).collect::<Vec<_>>());
                fields_of
                    .extend(other.into_iter().filter(|field| !fields_of.contains(field)).collect::<Vec<_>>());
            }
        }
        paths.push(path);
    }
    (paths, things, fields_of)
}

/// Looks at the copies' folders, from where the last look stopped and for at most
/// [`LOOK`]: one saved since it was last seen is working, an event with what it changed.
pub(super) fn scan(session: &mut Session) {
    let started = std::time::Instant::now();
    let count = session.copies.all.len();
    let start = session.copies.events.cursor;
    for step in 0..count {
        if step > 0 && started.elapsed() > LOOK {
            session.copies.events.cursor = (start + step) % count.max(1);
            return;
        }
        let at = (start + step) % count;
        let copy = &session.copies.all[at];
        // What moves the Stage is said of the copies it shows.
        if !copy.known || copy.stage.is_some() {
            continue;
        }
        let (name, now) = (copy.name.clone(), signature(&copy.folder));
        let was = session.copies.events.seen.insert(name.clone(), now);
        if was.is_none_or(|was| was == now) {
            continue;
        }
        let copy = &session.copies.all[at];
        let (paths, things, fields) = touched(session, copy);
        if !paths.is_empty() {
            push(session, &name, "working", json!({"files": paths, "things": things, "fields": fields}));
        }
    }
    session.copies.events.cursor = start % count.max(1);
}

/// `copy.events`.
pub(crate) fn events(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    keep::look(session);
    let readers = super::stage::read_by(session);
    for name in &readers {
        // What others changed is given, and what an old text would have taken back is said, now.
        super::stage::follow(session, name)?;
    }
    scan(session);
    let after = args.get("after").and_then(Value::as_u64).unwrap_or(0);
    let now =
        SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0.0, |since| since.as_secs_f64());
    let events = &mut session.copies.events;
    let started = *events.started.get_or_insert(now);
    let limit =
        args.get("limit").and_then(Value::as_u64).map_or(PAGE, |limit| (limit.max(1) as usize).min(PAGE));
    let mut found: Vec<&Value> = events
        .all
        .iter()
        .filter(|event| event["n"].as_u64().is_some_and(|n| n > after))
        .take(limit + 1)
        .collect();
    let next = match found.len() > limit {
        true => {
            found.truncate(limit);
            found.last().map(|event| event["n"].clone())
        }
        false => None,
    };
    let said = json!({"n": events.n, "started": started, "events": found, "next": next});
    super::stage::heard(session, &readers, &said["events"]);
    Ok(said)
}
