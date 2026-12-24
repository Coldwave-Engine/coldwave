//! The landing queue (`copy.queue`, `copy.flush`): landings asked one after another, landed
//! in batches tested once.
//!
//! `copy.queue` puts a copy's landing at the end of the queue, in the order the requests
//! came. `copy.flush` lands the queue: from its head, a batch is the longest run of
//! landings that merge onto the game and onto each other with no clash and whose parts
//! said overlap no other member's (one thing's part and another thing's never do), up to
//! `max`. The batch is merged in queue order and tested once, as one change saying every
//! part its members say, with the saved tests once; passing, it is written as one change of
//! the journal and each member is a landing of its own in the log, in queue order. Failing,
//! it is cut in two and each half tested on the game as it is then (the first half landed
//! before the second is tried), down to the one landing that fails, which is held with its
//! sentence. A landing that clashes with the game is refused (`E0477`), one with nothing to
//! land too (`E0478`), and one that another landing since its base said a part of (the
//! third game, `land.rs`) lands by itself as `copy.land` lands it, held to the values those
//! landings made as `copy.land` holds it (`Folders::landed`): a batch member never overlaps
//! a part a landing since its base said. The order is the queue's:
//! the same requests in the same order land the same way.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use frost_platform::slashed;
use serde_json::{json, Value};

use super::land::{merged_over, on_own, overlap, under, Entry, Over};
use super::{refused, whose};
use crate::catalogue::Args;
use crate::change::Folders;
use crate::error::RemoteError;
use crate::rename::Written;
use crate::session::Session;

/// One landing asked for and not done yet.
#[derive(Clone)]
pub(crate) struct Queued {
    copy: String,
    says: Vec<String>,
    by: &'static str,
}

impl Queued {
    /// The copy whose landing it is.
    pub(crate) fn copy(&self) -> &str {
        &self.copy
    }
}

/// The most landings one batch holds, unless `copy.flush` says: a chosen number, not a
/// measured one (a batch of 64 with one landing that fails costs at most 13 runs). Each
/// flush answers its runs and what it held, so a real party's rate of failure can set it.
const BATCH: usize = 64;

/// `copy.queue`.
pub(crate) fn queue(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let Some(name) = whose(session, args, "copy.queue")? else {
        return Err(RemoteError::BadParams {
            command: "copy.queue".into(),
            problem: "\"copy\" is missing: name the copy whose landing to queue, as copy.list names it."
                .into(),
        });
    };
    let hand = session.hands.current();
    let (owner, free) = (session.hands.owner(), session.hands.mode(hand) == Some("free"));
    if !owner && !free {
        return Err(refused(
            "E0550",
            format!("copy.queue of \"{name}\" is refused: this hand is not free to land by itself. The session's owner queues it (copy.queue), or lands it (copy.land)."),
        ));
    }
    super::keep::look(session);
    super::keep::known(session, &name, "copy.queue")?;
    super::together::not_for(session, &name, "copy.queue")?;
    if let Some(at) = session.copies.queued.iter().position(|queued| queued.copy == name) {
        return Err(refused(
            "E0550",
            format!("copy.queue of \"{name}\" is refused: it is in the queue already, at place {}. copy.flush lands the queue.", at + 1),
        ));
    }
    let copy = session.copies.all.iter().find(|copy| copy.name == name).expect("known");
    let says: Vec<String> = match args.get("says").and_then(Value::as_array) {
        Some(said) => said.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
        None => copy.says.clone(),
    };
    let by = if owner { "the person" } else { "itself" };
    session.copies.queued.push(Queued { copy: name.clone(), says, by });
    let place = session.copies.queued.len();
    super::events::push(session, &name, "queued", json!({"place": place}));
    Ok(json!({"copy": name, "place": place, "queued": place}))
}

/// What a flush came to, as it goes.
#[derive(Default)]
struct Flushed {
    landed: Vec<Value>,
    held: Vec<Value>,
    refused: Vec<Value>,
    batches: Vec<Value>,
    runs: u64,
    /// Why each test of more than one landing failed, the batch then cut in two.
    split: Vec<String>,
}

/// `copy.flush`.
pub(crate) fn flush(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let started = Instant::now();
    if !session.hands.owner() {
        return Err(refused(
            "E0550",
            "copy.flush is refused: only the session's owner lands the queue; a free hand lands its own with copy.land.".into(),
        ));
    }
    let most = args.get("max").and_then(Value::as_u64).map_or(BATCH, |most| most.clamp(1, 256) as usize);
    super::keep::look(session);
    super::stage::settle(session);
    let mut pending: Vec<Queued> = std::mem::take(&mut session.copies.queued);
    let mut out = Flushed::default();
    while !pending.is_empty() {
        let mut batch: Vec<Queued> = Vec::new();
        let mut rest = Vec::new();
        let mut over = Over::new();
        for queued in pending {
            let Some(copy) = session.copies.all.iter().find(|copy| copy.name == queued.copy) else {
                out.refused.push(json!({"copy": queued.copy, "code": "E0473", "line": "the copy is gone"}));
                continue;
            };
            let alone = under(session, &queued.copy, copy.base.landing, &queued.says);
            let apart = batch.iter().all(|one| {
                !one.says.iter().any(|theirs| queued.says.iter().any(|ours| overlap(session, ours, theirs)))
            });
            if batch.len() >= most || !apart || (alone && !batch.is_empty()) {
                rest.push(queued);
                continue;
            }
            if alone {
                // The third game: it lands as copy.land lands it, by itself.
                let mut asked = serde_json::Map::new();
                asked.insert("copy".into(), json!(queued.copy));
                asked.insert("says".into(), json!(queued.says));
                single(session, &Args::of(&asked), &queued, &mut out)?;
                continue;
            }
            match merged_over(session, copy, "copy.flush", &over) {
                Err(error) if batch.is_empty() => {
                    out.refused
                        .push(json!({"copy": queued.copy, "code": error.code(), "line": error.to_string()}));
                }
                // It may clash only with a member: the next batch, on the game they made, says.
                Err(_) => rest.push(queued),
                Ok(all) => {
                    let landing: Vec<_> = all.iter().filter(|one| one.result != one.theirs).collect();
                    if !all.iter().any(|one| one.changed) || landing.is_empty() {
                        let line = format!("the copy \"{}\" has nothing to land: it changed nothing since its base, or every change is in the game already", queued.copy);
                        out.refused.push(json!({"copy": queued.copy, "code": "E0478", "line": line}));
                        continue;
                    }
                    for one in landing {
                        over.insert(one.path.clone(), one.result.clone());
                    }
                    batch.push(queued);
                }
            }
        }
        pending = rest;
        if !batch.is_empty() {
            let runs = out.runs;
            let members: Vec<String> = batch.iter().map(|queued| queued.copy.clone()).collect();
            group(session, &batch, &mut out)?;
            let split = std::mem::take(&mut out.split);
            out.batches.push(json!({"copies": members, "runs": out.runs - runs, "split": split}));
        }
    }
    let line = format!(
        "{} landed, {} held, {} refused, in {} batch{} and {} test run{}.",
        out.landed.len(),
        out.held.len(),
        out.refused.len(),
        out.batches.len(),
        if out.batches.len() == 1 { "" } else { "es" },
        out.runs,
        if out.runs == 1 { "" } else { "s" },
    );
    Ok(json!({
        "landed": out.landed, "held": out.held, "refused": out.refused, "batches": out.batches,
        "runs": out.runs, "max": most, "line": line, "ms": started.elapsed().as_secs_f64() * 1000.0,
    }))
}

/// One landing that must be played alone too: `copy.land`'s own way.
fn single(
    session: &mut Session,
    asked: &Args,
    queued: &Queued,
    out: &mut Flushed,
) -> Result<(), RemoteError> {
    out.runs += 1;
    match super::land::land(session, asked) {
        Ok(answer) if answer["landed"] == json!(true) => {
            out.landed
                .push(json!({"copy": queued.copy, "landing": answer["landing"], "change": answer["change"]}));
        }
        Ok(answer) => out.held.push(json!({"copy": queued.copy, "line": answer["line"]})),
        Err(error) => {
            out.refused.push(json!({"copy": queued.copy, "code": error.code(), "line": error.to_string()}))
        }
    }
    Ok(())
}

/// Tests the members together on the game as it is now and lands them, or cuts them in
/// two and does each half, down to the one that fails.
fn group(session: &mut Session, members: &[Queued], out: &mut Flushed) -> Result<(), RemoteError> {
    // Merged again on the game as it is now: a half before may have landed.
    let mut over = Over::new();
    let mut taken = Vec::new();
    for queued in members {
        let Some(copy) = session.copies.all.iter().find(|copy| copy.name == queued.copy) else { continue };
        match merged_over(session, copy, "copy.flush", &over) {
            Ok(all) => {
                for one in all.iter().filter(|one| one.result != one.theirs) {
                    over.insert(one.path.clone(), one.result.clone());
                }
                taken.push(queued.clone());
            }
            Err(error) => {
                out.refused
                    .push(json!({"copy": queued.copy, "code": error.code(), "line": error.to_string()}));
            }
        }
    }
    if taken.is_empty() {
        return Ok(());
    }
    let home = session.folder().to_owned();
    let staged = home.join(".frost/queue/landing");
    let said = |error: std::io::Error, path: &std::path::Path| {
        refused(
            "E0478",
            format!("copy.flush wrote nothing: {} could not be written ({error})", slashed(path)),
        )
    };
    match fs::remove_dir_all(&staged) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(said(error, &staged)),
        _ => {}
    }
    fs::create_dir_all(&staged).map_err(|error| said(error, &staged))?;
    let mut gone: Vec<PathBuf> = Vec::new();
    for (path, bytes) in &over {
        let to = staged.join(path);
        match bytes {
            Some(bytes) => {
                fs::create_dir_all(to.parent().unwrap_or(&staged)).map_err(|error| said(error, &to))?;
                fs::write(&to, bytes).map_err(|error| said(error, &to))?;
            }
            None => gone.push(to),
        }
    }
    let mut says: Vec<String> = Vec::new();
    for queued in &taken {
        for part in &queued.says {
            if !says.contains(part) {
                says.push(part.clone());
            }
        }
    }
    let folders =
        Folders { folder: Some(staged.clone()), gone: gone.clone(), accept: true, ..Folders::default() };
    let label = match taken.len() {
        1 => taken[0].copy.clone(),
        count => format!("a batch of {count}"),
    };
    let named = [(staged.clone(), label, None)];
    let test = crate::change::tested(session, &says, None, &folders, &named)?;
    out.runs += 1;
    if test["passes"] == json!(true) {
        // Each member a change of its own, in queue order, merged on the game as the ones
        // before it left it, as the test merged them; the last carries what the test wrote
        // (the run it comes to, the shots).
        for (at, queued) in taken.iter().enumerate() {
            let Some(copy) = session.copies.all.iter().find(|copy| copy.name == queued.copy) else {
                continue;
            };
            let all = merged_over(session, copy, "copy.flush", &Over::new())?;
            let mut mine: Over = all
                .iter()
                .filter(|one| one.result != one.theirs)
                .map(|one| (one.path.clone(), one.result.clone()))
                .collect();
            if at + 1 == taken.len() {
                for path in super::files::listed(&staged) {
                    let after = fs::read(staged.join(&path)).ok();
                    let now = mine.get(&path).cloned().unwrap_or_else(|| fs::read(home.join(&path)).ok());
                    if after != now {
                        mine.insert(path, after);
                    }
                }
                for gone in &gone {
                    mine.insert(slashed(gone.strip_prefix(&staged).unwrap_or(gone)), None);
                }
            }
            let writes: Vec<Written> = mine
                .into_iter()
                .map(|(path, after)| Written { before: fs::read(home.join(&path)).ok(), path, after })
                .filter(|one| one.before != one.after)
                .collect();
            let lines = lines_of(&writes);
            let store = session.copies.kept.clone().unwrap_or_default().join(super::keep::TEXTS);
            let texts = super::diff::keep_texts(&store, &writes);
            let origin = format!("queue/{}", queued.copy);
            let change = crate::rename::landed(
                session,
                slashed(&PathBuf::from(super::KEPT).join(&origin)),
                ".".into(),
                writes,
            )
            .map_err(|problem| refused("E0478", format!("copy.flush wrote nothing more: {problem}.")))?;
            let number = entry(session, queued, &test, Some(change), lines, texts);
            super::diff::prune(session);
            out.landed.push(json!({"copy": queued.copy, "landing": number, "change": change}));
            on_own(session, &queued.copy);
            super::events::push(
                session,
                &queued.copy,
                "landed",
                json!({"landing": number, "change": change, "batch": taken.len()}),
            );
        }
        let _ = session.reset();
        return Ok(());
    }
    if taken.len() == 1 {
        let queued = &taken[0];
        entry(session, queued, &test, None, test["hands"][0]["lines"].clone(), Value::Null);
        super::remember(session, &queued.copy, &queued.says, &test);
        let line = format!("Not landed: {}", test["line"].as_str().unwrap_or_default());
        super::events::push(session, &queued.copy, "held", json!({"line": line}));
        out.held.push(json!({"copy": queued.copy, "line": line}));
        return Ok(());
    }
    out.split.push(test["line"].as_str().unwrap_or_default().to_owned());
    let half = taken.len() / 2;
    group(session, &taken[..half], out)?;
    group(session, &taken[half..], out)
}

/// The log's entry of one member: landed in `change`, or held. Its landing's number.
fn entry(
    session: &mut Session,
    queued: &Queued,
    test: &Value,
    change: Option<u64>,
    files: Value,
    texts: Value,
) -> Option<u64> {
    let home = session.folder().to_owned();
    let copy = session.copies.all.iter().find(|copy| copy.name == queued.copy);
    let (about, who, tests) = match copy {
        Some(copy) => (
            copy.about.clone(),
            copy.hand.and_then(|hand| session.hands.who(hand)).map(|(who, _)| who.to_owned()),
            copy.tests,
        ),
        None => (String::new(), None, (0, 0)),
    };
    let log = &mut session.copies.log;
    let landing = change.map(|_| {
        log.landed += 1;
        log.landed
    });
    let line = match (landing, change) {
        (Some(number), Some(change)) => format!(
            "Landed as landing {number}, in a batch tested once (copy.flush), written as change {change}, which project.undo takes back once every change after it is."
        ),
        _ => format!("Not landed: {}", test["line"].as_str().unwrap_or_default()),
    };
    log.entries.push(Entry {
        n: log.entries.len() as u64 + 1,
        landing,
        copy: queued.copy.clone(),
        who,
        about,
        files,
        says: queued.says.clone(),
        first: json!([]),
        line,
        by: queued.by,
        at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs()),
        tests,
        change,
        earlier: false,
        undone: false,
        texts,
        stages: super::diff::stages(test),
    });
    log.save(&home.join(super::keep::LOG));
    landing
}

/// The lines each write changed, as a test's `hands` gives them: `{path, from, to}`, the
/// first and last line, from 1, of the new text that are not as they were (`from` and `to`
/// null for a file that is not text or taken away).
fn lines_of(writes: &[Written]) -> Value {
    let text = |bytes: &Option<Vec<u8>>| {
        bytes.as_deref().and_then(|bytes| std::str::from_utf8(bytes).ok()).map(str::to_owned)
    };
    let mut found = Vec::new();
    for one in writes {
        let (before, after) = (text(&one.before).unwrap_or_default(), text(&one.after));
        let Some(after) = after else {
            found.push(json!({"path": one.path, "from": null, "to": null}));
            continue;
        };
        let (was, is): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
        let first = was.iter().zip(&is).take_while(|(a, b)| a == b).count();
        let most = was.len().min(is.len()) - first;
        let last = was.iter().rev().zip(is.iter().rev()).take(most).take_while(|(a, b)| a == b).count();
        let to = is.len() - last;
        let (added, removed) = super::diff::counts(&before, &after);
        found.push(json!({"path": one.path, "from": first + 1, "to": to.max(first + 1), "added": added, "removed": removed}));
    }
    json!(found)
}
