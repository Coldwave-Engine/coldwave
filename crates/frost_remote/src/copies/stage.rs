//! The Stage: one live world that shows every hand's work at once (`copy: "stage"`).
//!
//! It is a copy like any other, in `.frost/copies/stage/`, held by no hand and made at the
//! first ask. Before a command reaches it, every copy's folder is looked at (`look.rs`), and
//! what each hand changed of its base becomes edits that merge by themselves (`edits.rs`,
//! `pieces.rs`). Its files are the game's with those edits put on them (`view.rs`), and its
//! running game takes each change in where it stands (`world.rs`). It lands nothing and stops
//! no one: tests and proof stay at a copy's landing. It goes with the session.

mod edits;
mod follow;
#[cfg(test)]
mod follow_tests;
mod functions;
mod look;
mod pieces;
#[cfg(test)]
mod tests;
mod versions;
mod view;
mod world;
#[cfg(test)]
mod world_tests;

pub(crate) use edits::Edit;
pub(crate) use follow::{settle, Follow};
pub(crate) use look::{Look, Seen};
pub(crate) use world::World;

use std::sync::atomic::AtomicU64;
use std::sync::{mpsc, Arc};
use std::time::Instant;

use serde_json::{json, Value};

use super::live::{self, Ask, Own, Start};
use super::{files, keep, refused, At, Copy, There, Way, KEPT};
use crate::catalogue::{Args, Command, Trust};
use crate::error::RemoteError;
use crate::server::Dialect;
use crate::session::Session;

/// The name of the Stage among the copies.
pub(super) const NAME: &str = "stage";

/// The command that says what is on it.
pub(super) const COMMAND: &str = "copy.stage";

pub(super) fn refusal(command: &str, why: &str) -> RemoteError {
    refused("E0615", format!("{command} on the Stage is refused: {why}."))
}

/// Before `command` reaches the Stage: refused for one that writes files.
pub(super) fn ask(session: &mut Session, command: &Command) -> Result<(), RemoteError> {
    if command.trust == Trust::Trusted {
        return Err(refusal(command.name, "it is every copy's changes put together, and shows only what is in their files. Send the command to the copy you work in, or save the change in its folder"));
    }
    keep_up(session, command.name)
}

/// Before a command reaches the copy `name`, which follows the Stage: has what others did come
/// into its folder, and says whether a file of it was written. A Stage that cannot be made or
/// woken now gives nothing, and keeps no one from their own copy.
pub(super) fn follow(session: &mut Session, name: &str) -> Result<bool, RemoteError> {
    keep::known(session, name, "a command")?;
    Ok(keep_up(session, COMMAND).is_ok() && follow::give(session, name))
}

/// The copies that follow whose events the asker reads as theirs: its own copy's, and for the
/// session's owner each that no hand is in.
pub(super) fn read_by(session: &Session) -> Vec<String> {
    let (hand, owner) = (session.hands.current(), session.hands.owner());
    let own = session.copies.of_hand(hand);
    let reads = |copy: &&Copy| own == Some(copy.name.as_str()) || (owner && copy.hand.is_none());
    let follows = session.copies.all.iter().filter(|copy| copy.follow.is_some() && copy.known);
    follows.filter(reads).map(|copy| copy.name.clone()).collect()
}

/// The hands of the copies `names` were handed `events`.
pub(super) fn heard(session: &mut Session, names: &[String], events: &Value) {
    let numbers = events.as_array().into_iter().flatten().filter_map(|event| event["n"].as_u64()).collect();
    for copy in session.copies.all.iter_mut().filter(|copy| names.contains(&copy.name)) {
        copy.follow.iter_mut().for_each(|follow| follow.heard(&numbers));
    }
}

/// The edits of the copy `name` its record keeps.
pub(super) fn edits(name: &str, said: &Value) -> Vec<Arc<Edit>> {
    said.as_array().into_iter().flatten().filter_map(|said| Edit::read(name, said)).map(Arc::new).collect()
}

/// Has the Stage be there and awake, and hands it what moved.
fn keep_up(session: &mut Session, command: &str) -> Result<(), RemoteError> {
    match session.copies.all.iter().find(|copy| copy.name == NAME) {
        None => make(session)?,
        Some(copy) if copy.stage.is_none() => {
            return Err(refusal(command, "a copy of the name \"stage\", from before that was the Stage's, is in its place. Land what it changed or copy.drop it"));
        }
        Some(_) => keep::wake(session, NAME, command)?,
    }
    let at = session.copies.all.iter().position(|copy| copy.name == NAME).expect("there");
    settle(session);
    // Taken out of the copies while they are looked at: it is not one of those it shows.
    let mut copy = session.copies.all.remove(at);
    let look = look::look(session, &mut copy);
    let told = copy.stage.as_ref().and_then(Seen::told);
    for copy in &mut session.copies.all {
        if let Some(told) = &told {
            copy.edits = told.now.by(&copy.name);
        }
        if let (Some(look), Some(follow)) = (&look, &mut copy.follow) {
            if look.copies.iter().any(|(name, ..)| *name == copy.name) {
                (follow.looked, follow.saw) = (look.n, None);
            }
        }
    }
    if let (Some(look), At::Live { asks, .. }) = (look, &copy.at) {
        // A Stage whose thread is gone says so to the command itself.
        let _ = asks.send(Ask::Show(look));
    }
    session.copies.all.insert(at, copy);
    Ok(())
}

/// Makes the Stage: the game's files and the game as it stands, no copy's change on it yet.
fn make(session: &mut Session) -> Result<(), RemoteError> {
    let none = |problem: String| refused("E0476", format!("the Stage was not made: {problem}"));
    if !matches!(session.source(), crate::source::Source::Disk(..)) {
        return Err(none("the game served was handed to the program, not read from a folder, so there is no folder to copy.".into()));
    }
    session.running(COMMAND)?;
    keep::room_kept(session)?;
    keep::room_live(session, None)?;
    let folder = session.folder().join(KEPT).join(NAME);
    let _ = std::fs::remove_dir_all(&folder);
    let start = Start::Now(super::born(session), session.game.strayed);
    let unshared = super::unshared(session);
    let mut base = files::copied(session.folder(), &folder, &unshared).map_err(none)?;
    let (n, seen) = (Arc::new(AtomicU64::new(0)), Arc::new(live::Seen::default()));
    let mut own = Own::new(n.clone(), base.texts(&folder));
    let looks = Seen::new(base.clone());
    own.world = Some(Box::new(World::new(
        looks.on.clone(),
        session.copies.all.iter().flat_map(|copy| copy.edits.clone()),
    )));
    let (at, step, checksum) =
        super::started_in(session, NAME, &folder, start, own, Vec::new(), seen.clone()).map_err(
            |problem| {
                let _ = std::fs::remove_dir_all(&folder);
                none(problem)
            },
        )?;
    (base.step, base.checksum, base.landing) = (step, checksum, session.copies.log.landed);
    session.copies.all.push(Copy {
        name: NAME.to_owned(),
        folder,
        hand: None,
        tag: None,
        who: None,
        about: "every copy's changes at once".to_owned(),
        base,
        known: true,
        says: Vec::new(),
        test: None,
        tests: (0, 0),
        n,
        seen,
        used: Instant::now(),
        made: 0,
        born: None,
        of: Vec::new(),
        follow: None,
        edits: Vec::new(),
        stage: Some(looks),
        at,
    });
    Ok(())
}

/// On the Stage's thread: takes in what a look found.
pub(super) fn show(session: &mut Session, look: Look) {
    if let Some(mut world) = session.copies.world.take() {
        world.take(session, look);
        session.copies.world = Some(world);
    }
}

/// `copy.stage`: answered on the Stage's thread. Asked of the game's own session (a program that
/// calls it with no server between), it goes the way a server sends it, and waits.
pub(crate) fn stage(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let number = |name: &str| args.get(name).and_then(Value::as_u64);
    if let Some(world) = &session.copies.world {
        return Ok(world.answer(
            session,
            number("after").unwrap_or(0),
            number("limit").map(|limit| limit as usize),
        ));
    }
    let line = json!({"jsonrpc": "2.0", "id": 0, "method": COMMAND, "params": args.map()}).to_string();
    let there: There = match super::way(session, Dialect::Protocol, &line) {
        Way::There(there) => there,
        Way::Refused(error) => return Err(error),
        Way::Here => return Err(RemoteError::Internal { reason: "the Stage has no thread".into() }),
    };
    let (reply, answer) = mpsc::channel();
    there.send(Dialect::Protocol, Trust::Read, reply);
    let said: Value =
        answer.recv().ok().flatten().and_then(|said| serde_json::from_str(&said).ok()).unwrap_or_default();
    match said.get("result") {
        Some(result) => Ok(result.clone()),
        None => Err(RemoteError::Internal { reason: said["error"]["message"].to_string() }),
    }
}
