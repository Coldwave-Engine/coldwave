//! An inverse of one landing, merged onto the game and tested before it is written.
//! Kept as a new journal change, so ordinary undo/redo also undo/redo the inverse.

use std::fs;
use std::path::PathBuf;

use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::change::Folders;
use crate::error::RemoteError;
use crate::rename::Written;
use crate::session::Session;

/// The folder the inverse is merged into (`.frost/undo-landing`), taken away when the
/// attempt ends, however it ends: written, refused or failed.
struct Staging(PathBuf);

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn refused(problem: impl std::fmt::Display) -> RemoteError {
    super::refused("E0470", format!("project.undo changed nothing: {problem}."))
}

/// Reverse a file's change, retaining edits made since it landed. Text follows the
/// landing's own merge rules; binary data, additions and removals must still agree.
fn inverse(one: &Written, now: Option<Vec<u8>>) -> Result<Option<Vec<u8>>, RemoteError> {
    if now == one.after {
        return Ok(one.before.clone());
    }
    if now == one.before || one.before == one.after {
        return Ok(now);
    }
    let text = |bytes: &Option<Vec<u8>>| {
        bytes
            .as_deref()
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .filter(|text| !text.contains('\0'))
            .map(str::to_owned)
    };
    let (Some(base), Some(ours), Some(theirs)) = (text(&one.after), text(&one.before), text(&now)) else {
        return Err(refused(format!(
            "{} changed since the landing; undo the later change first or reconcile this file by hand",
            one.path
        )));
    };
    if let Some(merged) =
        one.path.ends_with(".toml").then(|| super::fields::merge(&base, &ours, &theirs)).flatten()
    {
        return merged.map(|text| Some(text.into_bytes())).map_err(|clashes| {
            let fields: Vec<String> = clashes
                .iter()
                .map(|clash| {
                    [&clash.thing, &clash.part, &clash.field]
                        .into_iter()
                        .filter_map(|part| part.as_deref())
                        .collect::<Vec<_>>()
                        .join(".")
                })
                .collect();
            refused(format!(
                "{} has later changes to {}; undo those first or reconcile the fields by hand",
                one.path,
                fields.join(", ")
            ))
        });
    }
    super::merge::merge(&base, &ours, &theirs).map(|text| Some(text.into_bytes())).map_err(|_| {
        refused(format!(
            "{} has later changes to the same lines; undo those first or reconcile the file by hand",
            one.path
        ))
    })
}

/// `project.undo {landing}`: only a landing whose full writes the journal still keeps.
pub(crate) fn undo(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    if args.get("change").is_some() {
        return Err(refused("give landing or change, not both"));
    }
    let number = args
        .get("landing")
        .and_then(Value::as_u64)
        .ok_or_else(|| refused("landing must be a positive landing number from copy.landed"))?;
    super::keep::look(session);
    let entry = session
        .copies
        .log
        .entries
        .iter()
        .find(|entry| entry.landing == Some(number))
        .ok_or_else(|| refused(format!("there is no landing {number}; copy.landed lists them")))?;
    let original = entry.change.filter(|_| !entry.earlier).ok_or_else(|| {
        refused(format!("landing {number} belongs to an earlier session; its undo journal is no longer kept"))
    })?;
    let writes = session.renames.to_reverse(original)
        .ok_or_else(|| refused(format!("landing {number} is undone already or its change is past the latest 64 kept; copy.landed says whether it is undone")))?;
    let (says, name) = (entry.says.clone(), entry.copy.clone());
    let home = session.folder().to_owned();
    let shots: Vec<String> = session.shots().iter().map(|shot| format!("shots/{}.png", shot.name)).collect();
    let mut changes = Vec::new();
    for one in &writes {
        // Shots and replay sums are the result of the merged game. The change test
        // writes them afresh; copying an old shot would erase later visual changes.
        // A picture the landing added or took away is not such a result: it goes, or
        // comes back, with its entry in the project file.
        if shots.contains(&one.path) && one.before.is_some() && one.after.is_some() {
            continue;
        }
        let now = fs::read(home.join(&one.path)).ok();
        let after = inverse(one, now.clone())?;
        if after != now {
            changes.push(Written { path: one.path.clone(), before: now, after });
        }
    }
    if changes.is_empty() {
        return Err(refused(format!("landing {number}'s changes are absent already; nothing to reverse")));
    }
    let staged = home.join(".frost/undo-landing");
    match fs::remove_dir_all(&staged) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(refused(error)),
        _ => {}
    }
    fs::create_dir_all(&staged).map_err(refused)?;
    let _staging = Staging(staged.clone());
    let mut gone = Vec::new();
    for one in changes {
        let path = staged.join(&one.path);
        match one.after {
            Some(bytes) => {
                fs::create_dir_all(path.parent().unwrap_or(&staged)).map_err(refused)?;
                fs::write(path, bytes).map_err(refused)?;
            }
            None => gone.push(path),
        }
    }
    let folders =
        Folders { folder: Some(staged.clone()), gone: gone.clone(), accept: true, ..Folders::default() };
    let test = crate::change::tested(session, &says, None, &folders, &[])?;
    if test["passes"] != true {
        return Err(refused(format!(
            "landing {number}'s inverse failed its test: {}",
            test["line"].as_str().unwrap_or_default()
        )));
    }
    if test["line"].as_str().is_some_and(|line| line.contains("shots skipped")) {
        return Err(refused("the inverse needs the game's shots checked on a machine with a graphics adapter (E0201); run it there"));
    }
    let (change, wrote, problem, _) = super::land::write(session, &staged, &gone, &name, "project.undo")?;
    session.renames.reversed(change, original);
    session.copies.landing_undone(original, true);
    // The inverse is kept by the journal, not a landing-log entry. Its temporary
    // stored texts need no additional hold beyond the bases and logged landings.
    if let Some(kept) = &session.copies.kept {
        super::files::sweep(kept, &kept.join(super::keep::TEXTS));
    }
    super::events::push(session, &name, "undone", json!({"landing": number, "change": change}));
    Ok(json!({
        "landing": number, "change": change, "from": format!("landing {number}"), "to": ".",
        "wrote": wrote.iter().map(|file| &file["path"]).collect::<Vec<_>>(), "moved": [],
        "reloaded": problem.is_none(), "problem": problem,
    }))
}
