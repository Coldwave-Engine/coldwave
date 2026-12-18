//! Who holds what (`copy.claim`): a light claim a copy puts on scene things and files, so two
//! agents do not build the same enemy. Advisory: everyone sees it (`copy.list`'s `claims`,
//! `copy.events`' `claimed`), a landing that touches a thing or file another copy claims
//! lands and says whose it was (`claimed`), and nothing ever waits on one, so a party cannot
//! deadlock. A claim ends when its copy lands what it claimed, is dropped, or releases it.
//! In memory: the session's. Served again, every claim is gone while the copies stay, and a
//! client that sees `copy.events`' `started` change claims again.

use serde_json::{json, Value};

use super::whose;
use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

/// One copy's claim.
#[derive(Clone, Default)]
pub(crate) struct Claim {
    things: Vec<String>,
    files: Vec<String>,
    about: String,
}

impl Claim {
    fn answer(&self) -> Value {
        json!({"things": self.things, "files": self.files, "about": self.about})
    }
}

/// Each copy's claim, by its name.
pub(crate) type Claims = std::collections::BTreeMap<String, Claim>;

/// What copy `name` claims, as `copy.list` answers it: null for none.
pub(super) fn of(session: &Session, name: &str) -> Value {
    session.copies.claims.get(name).map_or(Value::Null, Claim::answer)
}

/// How many copies claim anything.
pub(super) fn count(session: &Session) -> usize {
    session.copies.claims.len()
}

/// The claims of other copies than `name` on any of `things` or `files`: `{thing | file,
/// copy, about}` each.
pub(super) fn others(session: &Session, name: &str, things: &[String], files: &[String]) -> Vec<Value> {
    let mut found = Vec::new();
    for (copy, claim) in &session.copies.claims {
        if copy == name {
            continue;
        }
        for thing in claim.things.iter().filter(|thing| things.contains(thing)) {
            found.push(json!({"thing": thing, "copy": copy, "about": claim.about}));
        }
        for file in claim.files.iter().filter(|file| files.contains(file)) {
            found.push(json!({"file": file, "copy": copy, "about": claim.about}));
        }
    }
    found
}

/// After copy `name` landed `things` and `files`: its claims on them end.
pub(super) fn landed(session: &mut Session, name: &str, things: &[String], files: &[String]) {
    let Some(claim) = session.copies.claims.get_mut(name) else { return };
    claim.things.retain(|thing| !things.contains(thing));
    claim.files.retain(|file| !files.contains(file));
    if claim.things.is_empty() && claim.files.is_empty() {
        session.copies.claims.remove(name);
    }
}

/// `copy.claim`.
pub(crate) fn claim(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let Some(name) = whose(session, args, "copy.claim")? else {
        return Err(RemoteError::BadParams {
            command: "copy.claim".into(),
            problem: "\"copy\" is missing: name the copy that claims, as copy.list names it.".into(),
        });
    };
    super::keep::look(session);
    session.copies.named(&name)?;
    let texts = |key: &str| -> Vec<String> {
        args.get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    };
    if args.get("release").and_then(Value::as_bool).unwrap_or(false) {
        session.copies.claims.remove(&name);
        super::events::push(session, &name, "released", json!({}));
        return Ok(json!({"copy": name, "claims": null, "others": []}));
    }
    let (things, files) = (texts("things"), texts("files"));
    let about = args.text("about").to_owned();
    let claim = session.copies.claims.entry(name.clone()).or_default();
    for thing in things {
        if !claim.things.contains(&thing) {
            claim.things.push(thing);
        }
    }
    for file in files {
        if !claim.files.contains(&file) {
            claim.files.push(file);
        }
    }
    if !about.is_empty() {
        claim.about = about;
    }
    let claim = claim.clone();
    let others = others(session, &name, &claim.things, &claim.files);
    super::events::push(session, &name, "claimed", claim.answer());
    Ok(json!({"copy": name, "claims": claim.answer(), "others": others}))
}
