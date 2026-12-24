//! A together copy (`copy.make {of: [copies]}`): the game as it stands with each named
//! copy's changes merged on top, as `copy.land` merges them (by thing, part and field), to
//! see what they come to before any lands. It is read like any copy (`copy: NAME`); it has
//! no hand, is never landed, rebased or queued (`E0552`), is parked like any copy, keeps no
//! record (it does not outlive the session: its folder goes with it), and goes as soon as
//! one of its copies changes: a request for it looks first and is refused naming that copy
//! (`E0552`); others find it gone within a few requests.

use std::fs;

use serde_json::json;

use super::land::{merged_over, Over};
use super::{events, refused, Copy};
use crate::error::RemoteError;
use crate::session::Session;

/// Its copies' changes merged on the game's files, in the order named: refused (`E0477`,
/// naming the field) when two changed one field two ways.
pub(super) fn merged(session: &Session, of: &[String], command: &str) -> Result<Over, RemoteError> {
    let mut over = Over::new();
    for name in of {
        let copy = session.copies.all.iter().find(|copy| copy.name == *name).expect("known");
        if !copy.lasts() {
            return Err(refused(
                "E0552",
                format!("no copy was made: \"{name}\" shows other copies' changes itself; name the copies they are of."),
            ));
        }
        for one in
            merged_over(session, copy, command, &over)?.into_iter().filter(|one| one.result != one.theirs)
        {
            over.insert(one.path.clone(), one.result.clone());
        }
    }
    Ok(over)
}

/// Writes the merged files into the together copy's folder, which holds the game's files.
pub(super) fn write(folder: &std::path::Path, over: &Over) -> Result<(), String> {
    for (path, bytes) in over {
        let to = folder.join(path);
        match bytes {
            Some(bytes) => {
                fs::create_dir_all(to.parent().unwrap_or(folder)).map_err(|error| error.to_string())?;
                fs::write(&to, bytes).map_err(|error| error.to_string())?;
            }
            None => {
                let _ = fs::remove_file(&to);
            }
        }
    }
    Ok(())
}

/// What each named copy is now: its folder's mark and its base's.
pub(super) fn marks(session: &Session, of: &[String]) -> Vec<(String, u64)> {
    of.iter()
        .map(|name| {
            let mark = session.copies.all.iter().find(|copy| copy.name == *name).map_or(0, |copy| {
                events::signature(&copy.folder) ^ copy.work().mark() ^ copy.base.fingerprint()
            });
            (name.clone(), mark)
        })
        .collect()
}

/// The first of the together copy `copy`'s copies that changed since it was made, gone or
/// moved: `None` while all are as they were.
fn moved(session: &Session, copy: &Copy) -> Option<String> {
    let of: Vec<String> = copy.of.iter().map(|(name, _)| name.clone()).collect();
    let now = marks(session, &of);
    copy.of
        .iter()
        .zip(now)
        .find(|((name, was), (_, is))| {
            *was != *is || !session.copies.all.iter().any(|other| other.name == *name)
        })
        .map(|((name, _), _)| name.clone())
}

/// Drops each together copy one of whose copies changed: `copy.list` and `copy.events`
/// see it gone.
pub(super) fn sweep(session: &mut Session) {
    let gone: Vec<(String, String)> = session
        .copies
        .all
        .iter()
        .filter(|copy| !copy.of.is_empty())
        .filter_map(|copy| moved(session, copy).map(|source| (copy.name.clone(), source)))
        .collect();
    for (name, source) in gone {
        drop_it(session, &name, &source);
    }
}

fn drop_it(session: &mut Session, name: &str, source: &str) {
    let Some(at) = session.copies.all.iter().position(|copy| copy.name == name) else { return };
    let mut copy = session.copies.all.remove(at);
    copy.stop();
    let _ = fs::remove_dir_all(&copy.folder);
    session.copies.events.forget(name);
    session.copies.unmade.insert(name.to_owned(), source.to_owned());
    events::push(session, name, "dropped", json!({"why": format!("its copy \"{source}\" changed")}));
}

/// Before a request reads the together copy `name`: refused, and the copy dropped, when one
/// of its copies changed since it was made.
pub(super) fn check(session: &mut Session, name: &str, command: &str) -> Result<(), RemoteError> {
    let source = match session.copies.all.iter().find(|copy| copy.name == name) {
        Some(copy) if !copy.of.is_empty() => match moved(session, copy) {
            Some(source) => {
                drop_it(session, name, &source);
                source
            }
            None => return Ok(()),
        },
        Some(_) => return Ok(()),
        // Dropped already, by a look made for another request.
        None => match session.copies.unmade.get(name) {
            Some(source) => source.clone(),
            None => return Ok(()),
        },
    };
    Err(refused(
        "E0552",
        format!("{command} in the together copy \"{name}\" is refused: its copy \"{source}\" changed since it was made, so it no longer shows them together, and it was dropped. Make it again (copy.make {{of}})."),
    ))
}

/// Refused for a together copy, and for the Stage: it is never landed, rebased, queued or given.
pub(super) fn not_for(session: &Session, name: &str, command: &str) -> Result<(), RemoteError> {
    let copy = session.copies.all.iter().find(|copy| copy.name == name);
    if copy.is_some_and(|copy| copy.stage.is_some()) {
        return Err(super::stage::refusal(command, "it shows every copy's changes and has none of its own, so it is never landed, rebased, queued or given. Land the copies"));
    }
    match copy.is_some_and(|copy| !copy.of.is_empty()) {
        true => Err(refused(
            "E0552",
            format!("{command} is refused: \"{name}\" is a together copy, made to see its copies' changes together; it is never landed, rebased, queued or given. Land the copies it is of."),
        )),
        false => Ok(()),
    }
}
