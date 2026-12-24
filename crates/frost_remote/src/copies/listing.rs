//! `copy.list`: every copy with what it changed, where it stands and what its last test said,
//! or their counts alone. Nothing here waits for a copy's thread, and a folder is read again
//! only when a file in it was saved.

use std::sync::Arc;

use serde_json::{json, Value};

use super::live::Own;
use super::{claims, events, keep, At, Copy};
use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

/// The most rows `copy.list` answers when no `limit` is asked: the rest come after `next`.
const ROWS: usize = 100;

/// The group a copy is counted in by `copy.list {summary}`: its hand's tag up to a `/`
/// (`red/a` is in `red`), or the first word of what it is about, or none.
fn group_of(session: &Session, copy: &Copy) -> String {
    let who = copy.hand.and_then(|hand| session.hands.who(hand)).map(|(who, _)| who);
    match who {
        Some(who) => who.split('/').next().unwrap_or_default().to_owned(),
        None => copy.about.split_whitespace().next().unwrap_or_default().to_owned(),
    }
}

/// `copy.list`.
pub(crate) fn list(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    keep::look(session);
    let queued: Vec<String> = session.copies.queued.iter().map(|one| one.copy().to_owned()).collect();
    let landing = session.copies.log.landed;
    if args.get("summary").and_then(Value::as_bool).unwrap_or(false) {
        return Ok(summary(session, landing, &queued));
    }
    let group = Some(args.text("group")).filter(|group| !group.is_empty());
    let after = Some(args.text("after")).filter(|after| !after.is_empty());
    let limit = args.get("limit").and_then(Value::as_u64).map_or(ROWS, |limit| limit.max(1) as usize);
    // The copies asked for, in the order they were made.
    let mut names: Vec<String> = session
        .copies
        .all
        .iter()
        .filter(|copy| group.is_none_or(|group| group_of(session, copy) == group))
        .map(|copy| copy.name.clone())
        .collect();
    if let Some(after) = after {
        let at = names.iter().position(|name| name == after).map_or(0, |at| at + 1);
        names.drain(..at);
    }
    let next = match names.len() > limit {
        true => {
            names.truncate(limit);
            names.last().cloned()
        }
        false => None,
    };
    let mut listed = Vec::new();
    // How many parked copies hold each moment.
    let mut sharing: std::collections::HashMap<*const crate::snapshot::Kept, usize> =
        std::collections::HashMap::new();
    for copy in &session.copies.all {
        if let At::Parked { moment: Some((moment, _)), .. } = &copy.at {
            *sharing.entry(Arc::as_ptr(moment)).or_default() += 1;
        }
    }
    for name in &names {
        let Some(copy) = session.copies.all.iter().find(|copy| copy.name == *name) else { continue };
        let (changed, bytes) = changed_of(session, copy);
        let hands = &session.hands;
        // Never waited for: a copy busy with a long command is listed as it last stood.
        let looked = copy.seen.last();
        let base = copy.known.then(|| {
            json!({"landing": copy.base.landing, "step": copy.base.step, "checksum": format!("{:016x}", copy.base.checksum)})
        });
        let (state, held, moment, shared) = match &copy.at {
            At::Live { .. } => ("live", Value::Null, Value::Null, Value::Null),
            At::Parked { moment, own } => {
                let shared = moment
                    .as_ref()
                    .map_or(1, |(moment, _)| sharing.get(&Arc::as_ptr(moment)).copied().unwrap_or(1));
                let held = moment.as_ref().map_or(0, |(moment, _)| moment.bytes / shared)
                    + own.as_ref().map_or(0, Own::held)
                    + copy.base.held();
                ("parked", json!(held), json!(moment.is_some()), json!(moment.as_ref().map(|_| shared)))
            }
        };
        let hand = copy.hand.unwrap_or(0);
        listed.push(json!({
            "copy": copy.name,
            "hand": copy.hand,
            "who": hands.who(hand).map(|(who, _)| who).or(copy.who.as_deref()),
            "for": copy.tag,
            "about": copy.about,
            "mode": copy.hand.and_then(|hand| hands.mode(hand)),
            "state": state,
            "busy": copy.busy(),
            "held": held,
            "moment": moment,
            "shared": shared,
            "step": looked["step"],
            "checksum": looked["checksum"],
            "base": base,
            "behind": copy.known.then(|| session.copies.log.behind(&copy.name, copy.base.landing)),
            "files": changed,
            "says": copy.says,
            "test": copy.test,
            "tests": {"run": copy.tests.0, "failed": copy.tests.1},
            "last_change": looked["last_change"],
            "last_run": looked["last_run"],
            "bytes": bytes,
            "idle_s": copy.used.elapsed().as_secs_f64(),
            "folder": frost_platform::slashed(&copy.folder),
            "follows": copy.follow.is_some(),
            "claims": claims::of(session, &copy.name),
            "of": (!copy.of.is_empty()).then(|| copy.of.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>()),
        }));
    }
    Ok(json!({"landing": landing, "queued": queued, "copies": listed, "next": next}))
}

/// What a copy changed of its base and the bytes its folder holds, read again only when
/// its folder (each file's length and time) or its base is not as when last read.
pub(super) fn changed_of(session: &Session, copy: &Copy) -> (Value, u64) {
    let key = (events::signature(&copy.folder) ^ copy.work().mark(), copy.base.fingerprint());
    if let Some((was, changed, bytes)) = session.copies.listed.borrow().get(&copy.name) {
        if *was == key {
            return (changed.clone(), *bytes);
        }
    }
    let kept = session.copies.kept.clone().unwrap_or_default();
    let (changed, bytes) = keep::changed(&kept, copy);
    session.copies.listed.borrow_mut().insert(copy.name.clone(), (key, changed.clone(), bytes));
    (changed, bytes)
}

/// `copy.list {summary}`: counts, by state, behind, last test and group, from what the
/// session holds: no folder is read.
fn summary(session: &Session, landing: u64, queued: &[String]) -> Value {
    let all = &session.copies.all;
    let behind = |copy: &Copy| {
        if copy.known {
            session.copies.log.behind(&copy.name, copy.base.landing)
        } else {
            0
        }
    };
    let count = |keep: &dyn Fn(&Copy) -> bool| all.iter().filter(|copy| keep(copy)).count();
    let mut groups: std::collections::BTreeMap<String, (usize, usize, usize)> =
        std::collections::BTreeMap::new();
    for copy in all {
        let entry = groups.entry(group_of(session, copy)).or_default();
        entry.0 += 1;
        entry.1 += usize::from(copy.live());
        entry.2 += usize::from(behind(copy) > 0);
    }
    let groups: Vec<Value> = groups
        .into_iter()
        .map(|(group, (count, live, behind))| json!({"group": group, "count": count, "live": live, "behind": behind}))
        .collect();
    let passes = |copy: &Copy| copy.test.as_ref().map(|test| test["passes"] == json!(true));
    json!({
        "landing": landing,
        "queued": queued,
        "count": all.len(),
        "states": {"live": count(&Copy::live), "parked": count(&|copy| !copy.live()), "busy": count(&Copy::busy)},
        "behind": {"0": count(&|copy| behind(copy) == 0), "1-9": count(&|copy| (1..10).contains(&behind(copy))), "10+": count(&|copy| behind(copy) >= 10)},
        "tests": {"passes": count(&|copy| passes(copy) == Some(true)), "failed": count(&|copy| passes(copy) == Some(false)), "none": count(&|copy| passes(copy).is_none())},
        "groups": groups,
        "claims": claims::count(session),
    })
}
