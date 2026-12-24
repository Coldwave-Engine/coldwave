//! Keeping copies: parking and waking them, the limits, `copy.give`, and what is kept
//! on disk so a game served again finds its copies.
//!
//! A parked copy has no game: its folder, its base and one moment (about 40 KB for
//! Ballast), what it knows of itself with only a hash of each text, and its record on
//! disk, `.frost/copies/NAME.json` beside its folder: its base (each file's hash, and each
//! text whole), what it is about, its last test and where it last stood. The record holds
//! no token: a copy's hand is the session's, and its join file goes with the session.
//! Waking is making: the game loaded from the folder, the moment put back. A copy found
//! again when the game is served again has no moment: it wakes at the step it stood at,
//! played on the recording, as `copy.make {at}` plays one.

use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::files::Base;
use super::live::{Ask, Own, Seen, Start};
use super::{refused, whose, At, Copy, KEPT};
use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

/// The most copies live at once: past it, the one idle longest is parked.
pub(crate) const LIVE: usize = 16;

/// The most copies kept, live and parked: past it `copy.make` is refused (`E0479`).
pub(crate) const MOST: usize = 256;

/// [`MOST`], or, in a build for measuring a party (the `party-test` feature, which no
/// shipped `frost` has), what `FROST_KEPT_COPIES` says: how 1,024 copies are measured.
fn most() -> usize {
    #[cfg(feature = "party-test")]
    if let Some(most) = std::env::var("FROST_KEPT_COPIES").ok().and_then(|most| most.parse().ok()) {
        return most;
    }
    MOST
}

/// How long a copy is idle before it is parked, looked at as each request is taken in.
const IDLE: Duration = Duration::from_secs(600);

/// Where the landing log is kept, from the game's folder.
pub(super) const LOG: &str = ".frost/landings.json";

/// Where the tags given copies are kept, each with its copy, beside the copies' records.
pub(super) const TAGS: &str = ".tags.json";

/// The hand of `tag` was given the copy `name`: kept, on disk too, past the copy and the session.
pub(super) fn tag_given(session: &mut Session, tag: &str, name: &str) {
    session.copies.tags.insert(tag.to_owned(), name.to_owned());
    let Some(kept) = session.copies.kept.clone().filter(|kept| !kept.as_os_str().is_empty()) else { return };
    let written = kept.join(format!("{TAGS}.new"));
    let text = json!(session.copies.tags).to_string();
    if fs::create_dir_all(&kept).is_ok() && fs::write(&written, text + "\n").is_ok() {
        let _ = fs::rename(&written, kept.join(TAGS));
    }
}

/// Where the texts of copies' bases are kept, once each, by hash, beside their records.
pub(super) const TEXTS: &str = ".texts";

/// Finds the copies and the landing log kept in the game's folder, once a session: each
/// folder of `.frost/copies` is a copy, parked, with what its record says; a folder with
/// no record is listed with no base, and never woken, landed, rebased or written to.
pub(crate) fn look(session: &mut Session) {
    if session.copies.kept.is_some() {
        return;
    }
    if !matches!(session.source(), crate::source::Source::Disk(..)) {
        session.copies.kept = Some(PathBuf::new());
        return;
    }
    let home = session.folder().to_owned();
    let kept = home.join(KEPT);
    session.copies.kept = Some(kept.clone());
    session.copies.log = super::land::Log::load(&home.join(LOG));
    let tags = fs::read(kept.join(TAGS)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
    session.copies.tags = tags.unwrap_or_default();
    let Ok(entries) = fs::read_dir(&kept) else { return };
    let mut found: Vec<Copy> = Vec::new();
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue };
        // `.texts` is the store of their bases' texts, no copy.
        if name.starts_with('.')
            || !entry.file_type().is_ok_and(|kind| kind.is_dir())
            || session.copies.all.iter().any(|copy| copy.name == name)
        {
            continue;
        }
        // The Stage of a session that did not end by itself: made afresh when asked for. One
        // with a record is a copy of that name from before the name was the Stage's.
        if name == super::stage::NAME && !kept.join(format!("{name}.json")).exists() {
            continue;
        }
        let said: Value = fs::read(kept.join(format!("{name}.json")))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or(Value::Null);
        let base = Base::from_json(&said["base"], None);
        let known = base.is_some();
        let mut base = base.unwrap_or_else(Base::empty);
        base.slim();
        let tests = &said["tests"];
        let stood = match known {
            true => said["stood"].clone(),
            false => json!({"step": null, "checksum": null, "last_change": null, "last_run": null}),
        };
        found.push(Copy {
            folder: kept.join(&name),
            hand: None,
            tag: said["for"].as_str().map(str::to_owned),
            who: said["who"].as_str().map(str::to_owned),
            about: said["about"].as_str().unwrap_or_default().to_owned(),
            base,
            known,
            says: said["says"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
            test: Some(said["test"].clone()).filter(|test| !test.is_null()),
            tests: (tests["run"].as_u64().unwrap_or(0), tests["failed"].as_u64().unwrap_or(0)),
            n: Arc::new(AtomicU64::new(said["n"].as_u64().unwrap_or(0))),
            seen: Arc::new(Seen::at(stood)),
            used: Instant::now(),
            made: said["made"].as_u64().unwrap_or(u64::MAX),
            at: At::Parked { moment: None, own: None },
            born: None,
            of: Vec::new(),
            follow: said["follow"].is_object().then(|| {
                super::stage::Follow::read(&said["follow"], &kept.join(TEXTS), &steps(&kept, &name))
            }),
            edits: super::stage::edits(&name, &said["edits"]),
            stage: None,
            name,
        });
    }
    found.sort_by(|one, other| (one.made, &one.name).cmp(&(other.made, &other.name)));
    let copies = &mut session.copies;
    // A record says the tag its copy is for: a copy kept before there were `.tags.json` is
    // still that tag's, never the person's game.
    for copy in &found {
        if let Some(tag) = &copy.tag {
            copies.tags.entry(tag.clone()).or_insert_with(|| copy.name.clone());
        }
    }
    found.append(&mut copies.all);
    copies.all = found;
}

/// Writes the record of `copy` in `kept`: see the top of this file. A slim base is kept
/// as the record already has it.
pub(super) fn record(kept: &Path, copy: &mut Copy) {
    if kept.as_os_str().is_empty() || !copy.known || !copy.lasts() {
        return;
    }
    let file = kept.join(format!("{}.json", copy.name));
    let base = copy.base.json(&kept.join(TEXTS)).or_else(|| {
        let was: Value = serde_json::from_slice(&fs::read(&file).ok()?).ok()?;
        Some(was["base"].clone())
    });
    let Some(base) = base else { return };
    let follow = copy.follow.as_mut().map(|follow| follow.json(&kept.join(TEXTS), &steps(kept, &copy.name)));
    let edits: Vec<Value> = copy.edits.iter().map(|edit| edit.json()).collect();
    let said = json!({
        "follow": follow, "edits": edits, "copy": copy.name, "for": copy.tag, "who": copy.who, "about": copy.about, "made": copy.made, "base": base, "says": copy.says, "test": copy.test, "tests": {"run": copy.tests.0, "failed": copy.tests.1},
        "n": copy.n.load(Ordering::Relaxed), "stood": copy.seen.last(),
    });
    let written = file.with_extension("json.new");
    if fs::write(&written, said.to_string() + "\n").is_ok() {
        let _ = fs::rename(&written, &file);
    }
}

/// Where every version of the files of the copy `name` that follows the Stage is kept.
pub(super) fn steps(kept: &Path, name: &str) -> PathBuf {
    kept.join(format!("{name}.steps"))
}

/// Writes the record of the copy named `name`, and lets go of its base's texts when it
/// is parked.
pub(super) fn recorded(session: &mut Session, name: &str) {
    let Some(kept) = session.copies.kept.clone() else { return };
    let Some(copy) = session.copies.all.iter_mut().find(|copy| copy.name == name) else { return };
    record(&kept, copy);
    if copy.follow.as_mut().is_some_and(super::stage::Follow::full) {
        super::files::sweep(&kept, &kept.join(TEXTS));
    }
    if !copy.live() && !kept.as_os_str().is_empty() && copy.lasts() {
        copy.base.slim();
    }
}

/// The copy's whole base, its texts read from its record when it is slim: `None` for a
/// copy whose base is not known.
pub(super) fn whole<'a>(kept: &Path, copy: &'a Copy) -> Option<Cow<'a, Base>> {
    if !copy.known {
        return None;
    }
    if !copy.base.slim {
        return Some(Cow::Borrowed(&copy.base));
    }
    let said: Value =
        serde_json::from_slice(&fs::read(kept.join(format!("{}.json", copy.name))).ok()?).ok()?;
    let mut base = Base::from_json(&said["base"], Some(&kept.join(TEXTS)))?;
    (base.step, base.checksum, base.landing) = (copy.base.step, copy.base.checksum, copy.base.landing);
    Some(Cow::Owned(base))
}

/// A list row's changes, fetching saved text only for files that differ.
pub(super) fn changed(kept: &Path, copy: &Copy) -> (Value, u64) {
    if !copy.known {
        return (Value::Null, bytes(&copy.folder));
    }
    // Most parked copies have changed nothing: their in-memory hashes suffice. Even
    // on the first list, fetch the record and only the old texts whose hashes differ.
    // Older records and failed store writes keep inline text, so read that too.
    let record = std::cell::OnceCell::<Value>::new();
    let (changed, bytes) = copy.base.changed_with(&copy.work(), |path, hash| {
        let said = record.get_or_init(|| {
            fs::read(kept.join(format!("{}.json", copy.name)))
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default()
        });
        let file = said["base"]["files"].as_array()?.iter().find(|file| file["path"] == path)?;
        match file["text"].as_str() {
            Some(text) => Some(text.to_owned()),
            None if file["stored"] == true => super::files::stored_text(&kept.join(TEXTS), hash),
            None => None,
        }
    });
    (json!(changed), bytes)
}

/// The bytes the files of `folder` hold, as the game's listing finds them.
pub(super) fn bytes(folder: &Path) -> u64 {
    super::files::listed(folder)
        .iter()
        .filter_map(|path| fs::metadata(folder.join(path)).ok())
        .map(|file| file.len())
        .sum()
}

/// Refused (`E0481`) for a copy whose base is not known; else its base made whole, to
/// be read and changed.
pub(super) fn known(session: &mut Session, name: &str, command: &str) -> Result<(), RemoteError> {
    let kept = session.copies.kept.clone().unwrap_or_default();
    let copy = session.copies.named(name)?;
    if !copy.known {
        return Err(refused(
            "E0481",
            format!("{command} is refused: the copy \"{name}\" was found in {} with no record of what it was made from (a session that ended before writing one, or another program), so what it changed cannot be told. Its folder is as it was: read what you need from it, then copy.drop it.", frost_platform::slashed(&copy.folder)),
        ));
    }
    if copy.base.slim {
        let base = whole(&kept, copy).map(Cow::into_owned);
        match base {
            Some(base) => copy.base = base,
            None => {
                return Err(refused(
                    "E0481",
                    format!("{command} is refused: the record of the copy \"{name}\" ({}.json beside its folder) could not be read.", frost_platform::slashed(&copy.folder)),
                ))
            }
        }
    }
    Ok(())
}

/// The copy idle longest of those `fits` lets through, by name.
fn idle_longest(session: &Session, fits: impl Fn(&Copy) -> bool) -> Option<String> {
    let copies = session.copies.all.iter().filter(|copy| fits(copy));
    copies.min_by_key(|copy| copy.used).map(|copy| copy.name.clone())
}

/// Refused (`E0479`) when [`MOST`] copies are kept, naming the one idle longest.
pub(super) fn room_kept(session: &Session) -> Result<(), RemoteError> {
    let most = most();
    if session.copies.all.len() < most {
        return Ok(());
    }
    let idle = idle_longest(session, |_| true).unwrap_or_default();
    Err(refused(
        "E0479",
        format!("no copy was made: {most} copies are kept, live and parked, the most a game keeps. The one idle longest is \"{idle}\": land what it changed or copy.drop it, then ask again."),
    ))
}

/// Room for one more live copy: when [`LIVE`] are live, the one idle longest that is not
/// busy (and not `except`) is parked, and named. Refused (`E0479`) when each is busy.
pub(super) fn room_live(session: &mut Session, except: Option<&str>) -> Result<Option<String>, RemoteError> {
    if session.copies.live() < LIVE {
        return Ok(None);
    }
    let fits = |copy: &Copy| copy.live() && !copy.busy() && Some(copy.name.as_str()) != except;
    let Some(idle) = idle_longest(session, fits) else {
        return Err(refused(
            "E0479",
            format!("{LIVE} copies are live, the most at once, and each is busy with a command: none could be parked to make room. Ask again once one is done, or copy.park one."),
        ));
    };
    parked(session, &idle)?;
    Ok(Some(idle))
}

/// Parks every live copy idle for ten minutes or more.
pub(crate) fn park_idle(session: &mut Session) {
    let idle: Vec<String> = session
        .copies
        .all
        .iter()
        .filter(|copy| copy.live() && !copy.busy() && copy.used.elapsed() >= IDLE)
        .map(|copy| copy.name.clone())
        .collect();
    for name in idle {
        let _ = parked(session, &name);
    }
}

/// Parks the live copy `name`: its thread hands back one moment of its game and ends.
/// Refused (`E0481`) while it is busy.
fn parked(session: &mut Session, name: &str) -> Result<(), RemoteError> {
    let copy = session.copies.named(name)?;
    if copy.busy() {
        return Err(refused(
            "E0481",
            format!("copy.park is refused: the copy \"{name}\" is busy with a command. Park it once that is done (copy.list says busy)."),
        ));
    }
    let At::Live { asks, thread } = std::mem::replace(&mut copy.at, At::Parked { moment: None, own: None })
    else {
        return Ok(());
    };
    let (reply, answer) = mpsc::channel();
    let _ = asks.send(Ask::Park { reply });
    drop(asks);
    let parked = answer.recv().ok();
    let _ = thread.join();
    // A copy that has not moved since it was made parks with the moment it was made from,
    // which the copies made from it share.
    let stood = copy.seen.last();
    let still = copy.n.load(Ordering::Relaxed) == 0
        && stood["step"].as_u64() == Some(copy.base.step)
        && stood["checksum"].as_str() == Some(format!("{:016x}", copy.base.checksum).as_str());
    let born = copy.born.take();
    copy.at = match parked {
        Some(parked) => {
            let moment = match (still, born) {
                (true, Some(born)) => born,
                _ => Arc::from(parked.moment),
            };
            At::Parked { moment: Some((moment, parked.strayed)), own: Some(parked.own) }
        }
        None => At::Parked { moment: None, own: None },
    };
    recorded(session, name);
    Ok(())
}

/// Wakes the copy `name` when it is parked, as the command `command` reaches it: its game
/// loaded from its folder, its moment put back (or, found again with none, played on the
/// recording to its step), on a thread of its own. Room is made as `copy.make` makes it.
/// Refused (`E0481`) for a copy whose base is not known, and for one that does not load
/// (it stays parked, its moment let go).
pub(super) fn wake(session: &mut Session, name: &str, command: &str) -> Result<(), RemoteError> {
    if session.copies.named(name)?.live() {
        return Ok(());
    }
    known(session, name, command)?;
    room_live(session, Some(name))?;
    let copy = session.copies.named(name)?;
    let At::Parked { moment, own } = std::mem::replace(&mut copy.at, At::Parked { moment: None, own: None })
    else {
        return Ok(());
    };
    let start = match moment {
        Some((moment, strayed)) => Start::Now(moment, strayed),
        None => Start::At(copy.seen.last()["step"].as_u64().unwrap_or(copy.base.step)),
    };
    let own = own.unwrap_or_else(|| Own::found(copy.n.clone(), copy.base.hashes(&copy.folder)));
    let (texts, folder, seen) = (copy.base.texts(&copy.folder), copy.folder.clone(), copy.seen.clone());
    match super::started_in(session, name, &folder, start, own, texts, seen) {
        Ok((at, ..)) => {
            let copy = session.copies.named(name)?;
            copy.at = at;
            Ok(())
        }
        Err(problem) => {
            recorded(session, name);
            Err(refused("E0481", format!("{command} is refused: the copy \"{name}\" is parked and could not be woken: {problem} It stays parked; its folder is as it was.")))
        }
    }
}

/// `copy.park`.
pub(crate) fn park(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let started = Instant::now();
    look(session);
    let Some(name) = whose(session, args, "copy.park")? else {
        return Err(RemoteError::BadParams {
            command: "copy.park".into(),
            problem: "\"copy\" is missing: name the copy to park, as copy.list names it.".into(),
        });
    };
    let copy = session.copies.named(&name)?;
    let was = copy.live();
    if was {
        parked(session, &name)?;
    }
    let copy = session.copies.named(&name)?;
    let stood = copy.seen.last();
    let held = match &copy.at {
        At::Parked { moment, own } => {
            moment.as_ref().map_or(0, |(moment, _)| moment.bytes)
                + own.as_ref().map_or(0, Own::held)
                + copy.base.held()
        }
        At::Live { .. } => 0,
    };
    super::events::push(session, &name, "parked", json!({}));
    Ok(json!({
        "copy": name, "parked": true, "was": if was { "live" } else { "parked" }, "step": stood["step"],
        "checksum": stood["checksum"], "held": held, "ms": started.elapsed().as_secs_f64() * 1000.0,
    }))
}

/// The hand of tag `tag` and the copy other than `name` it works in, when it works in
/// one: a hand is in one copy (`copy.give`, `copy.make {for}`). A hand whose copy was
/// dropped, or given on, is in none.
pub(super) fn in_another(session: &Session, tag: &str, name: &str) -> Option<(u32, String)> {
    let hand = session.hands.tagged(tag)?;
    let other = session.copies.of_hand(hand).filter(|other| *other != name)?;
    let copy = session.copies.all.iter().find(|copy| copy.name == other)?;
    (copy.hand == Some(hand)).then(|| (hand, other.to_owned()))
}

/// `copy.give`.
pub(crate) fn give(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    look(session);
    if !session.hands.owner() {
        return Err(refused("E0474", "copy.give is refused: only the session's owner (its standard streams, or its own token) gives a copy to a hand.".into()));
    }
    let bad = |problem: &str| RemoteError::BadParams { command: "copy.give".into(), problem: problem.into() };
    let name = args.text("copy").to_owned();
    if name.is_empty() {
        return Err(bad("\"copy\" is missing: name the copy to give, as copy.list names it."));
    }
    let tag = args.text("to").trim().to_owned();
    if tag.is_empty() || tag.chars().count() > super::LONGEST {
        return Err(bad("\"to\" is empty or longer than 64 characters: send the tag of the hand to give the copy to, as copy.make's for."));
    }
    let mode = crate::hands::mode_said(args, "copy.give")?;
    session.copies.named(&name)?;
    known(session, &name, "copy.give")?;
    super::together::not_for(session, &name, "copy.give")?;
    if let Some((hand, other)) = in_another(session, &tag, &name) {
        return Err(refused(
            "E0480",
            format!("copy.give is refused: the hand of \"{tag}\" (hand {hand}) is in the copy \"{other}\", and a hand is in one copy. Give \"{name}\" to another tag, or copy.drop \"{other}\" first."),
        ));
    }
    let (hand, file, from) = hand_over(session, &name, &tag, mode, "copy.give")?;
    let mode = session.hands.mode(hand);
    Ok(json!({"copy": name, "hand": hand, "file": file, "from": from, "mode": mode}))
}

/// Gives the copy `name` to the hand of `tag`, in `mode` (trial when unsaid): its token and join
/// file, and the hand it had before. A copy given to another tag forgets the name the last one
/// went by; given back to its own, its hand goes by that name until it says another.
fn hand_over(
    session: &mut Session,
    name: &str,
    tag: &str,
    mode: Option<&'static str>,
    command: &str,
) -> Result<(u32, String, Option<u32>), RemoteError> {
    let (hand, file) = crate::hands::give(session, tag, Some(mode.unwrap_or("trial")), command)?;
    let copies = &mut session.copies;
    let copy = copies.named(name)?;
    let from = copy.hand.replace(hand);
    if copy.tag.as_deref() != Some(tag) {
        (copy.tag, copy.who) = (Some(tag.to_owned()), None);
    }
    let who = copy.who.clone();
    copies.hands.retain(|(given, _)| *given != hand);
    copies.hands.push((hand, name.to_owned()));
    tag_given(session, tag, name);
    if let Some(who) = who {
        session.hands.known_as(hand, &who);
    }
    recorded(session, name);
    let mode = session.hands.mode(hand);
    super::events::push(session, name, "given", json!({"hand": hand, "from": from, "mode": mode}));
    Ok((hand, file, from))
}

/// What `session.token` gives the hand of `tag`, where that tag was ever given a copy: its
/// copy's hand, while the copy is still the tag's (made for it, or given to it last: its record's
/// `for`), its hand made again in a session started since (as `copy.give` gives it); else a
/// refusal, never the person's game: its copy was dropped or given on. `copy`, when said, is the
/// copy the asker holds the tag to, held in the same ask: a hand that is not that copy's is
/// refused and given nothing. `None` for a tag never given a copy, none said: the game's hand.
pub(crate) fn token_for(
    session: &mut Session,
    tag: &str,
    copy: Option<&str>,
    mode: Option<&'static str>,
) -> Result<Option<(u32, String, String)>, RemoteError> {
    look(session);
    let had = session.copies.tags.get(tag).cloned();
    let none = |problem: String| refused("E0473", format!("no token was given: {problem}"));
    let name = match (had, copy) {
        (None, None) => return Ok(None),
        (None, Some(copy)) => {
            return Err(none(format!("the hand of \"{tag}\" is in no copy, and not in \"{copy}\".")))
        }
        (Some(name), Some(copy)) if name != copy => {
            return Err(none(format!("the hand of \"{tag}\" was given the copy \"{name}\", not \"{copy}\".")))
        }
        (Some(name), _) => name,
    };
    let held = session.copies.all.iter().find(|one| one.name == name && one.tag.as_deref() == Some(tag));
    let Some(hand) = held.map(|one| one.hand) else {
        return Err(none(format!("the copy \"{name}\" the hand of \"{tag}\" worked in was dropped or given to another: its hand has no game to act on any more.")));
    };
    let (hand, file) = match hand.filter(|hand| session.hands.tagged(tag) == Some(*hand)) {
        Some(_) => crate::hands::give(session, tag, mode, "session.token")?,
        None => {
            let (hand, file, _) = hand_over(session, &name, tag, mode, "session.token")?;
            (hand, file)
        }
    };
    Ok(Some((hand, file, name)))
}

/// The hand `hand` said who it is (`session.hello`): the copy it works in keeps the name.
pub(crate) fn said_who(session: &mut Session, hand: u32, who: &str) {
    let Some(name) = session.copies.of_hand(hand).map(str::to_owned) else { return };
    let Some(copy) = session.copies.all.iter_mut().find(|copy| copy.name == name && copy.hand == Some(hand))
    else {
        return;
    };
    if copy.who.as_deref() != Some(who) {
        copy.who = Some(who.to_owned());
        recorded(session, &name);
    }
}
