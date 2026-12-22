//! Proof pictures are evidence, kept in the proof's own folder and never among the game's
//! files. A proof never accepts pixels.
use crate::Session;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// Whether `path` (from a game's folder, `/` between its parts) is what a picture check leaves
/// beside a kept picture in a `shots` folder: the frame now (`NAME.new.png`) and what changed
/// (`NAME.diff.png`), a held `frost test --write`'s or an older proof's. Evidence for a person
/// to look at, never a file of the game: a copy never takes, lists, lands or rebases one.
pub(crate) fn leftover(path: &str) -> bool {
    path.rsplit_once('/').is_some_and(|(folder, name)| {
        (folder == "shots" || folder.ends_with("/shots"))
            && (name.ends_with(".new.png") || name.ends_with(".diff.png"))
    })
}

/// Where a proof keeps what it found of a shot that changed, for the game in `folder`: the
/// frame now (`NAME.new.png`, what `frost review` accepts) and what changed (`NAME.diff.png`).
/// Beside its edits in `.frost/prove`, the engine's own: never the game's source, so never in
/// a copy, a landing or a commit, whoever runs the proof (an agent's, in the person's game).
pub fn evidence(folder: &Path) -> PathBuf {
    folder.join(".frost/prove/shots")
}

pub(crate) fn at(
    old: &mut Session,
    new: &mut Session,
    shots: &mut Vec<Value>,
    unavailable: &mut Option<String>,
) {
    if unavailable.is_some() {
        return;
    }
    let step = new.steps();
    let named: Vec<_> = new.shots().iter().filter(|shot| shot.step == step).cloned().collect();
    for shot in named {
        let captured = new
            .capture_with(u32::MAX, u32::MAX, shot.overlay)
            .and_then(|now| old.capture_with(u32::MAX, u32::MAX, shot.overlay).map(|was| (was, now)));
        let (was, now) = match captured {
            Ok(pair) => pair,
            Err(error) => {
                *unavailable = Some(error.to_string());
                return;
            }
        };
        let kept = new.folder().join("shots").join(format!("{}.png", shot.name));
        let folder = evidence(new.folder());
        let diff = folder.join(format!("{}.diff.png", shot.name));
        let pending = folder.join(format!("{}.new.png", shot.name));
        let found = (|| {
            let changed = !crate::compare(&kept, &was.png, &now.png)?.same();
            if !changed {
                // A shot as it was leaves nothing, and what an earlier proof left of it goes.
                let _ = (fs::remove_file(&diff), fs::remove_file(&pending));
                return Ok(json!({"name":shot.name,"step":step,"changed":false}));
            }
            // The diff compares the two runs; the pending picture is what Review accepts.
            let pixels = crate::difference(&kept, &was.png, &now.png)?;
            let write = || -> std::io::Result<()> {
                fs::create_dir_all(&folder)?;
                fs::write(&diff, pixels)?;
                fs::write(&pending, &now.png)
            };
            if let Err(error) = write() {
                return Err(crate::RemoteError::BadParams {
                    command: "change.prove".into(),
                    problem: format!("could not keep shot evidence: {error}"),
                });
            }
            Ok(
                json!({"name":shot.name,"step":step,"changed":true,"diff":frost_platform::slashed(&diff),"new":frost_platform::slashed(&pending)}),
            )
        })();
        match found {
            Ok(row) => shots.push(row),
            Err(error) => {
                *unavailable = Some(error.to_string());
                return;
            }
        }
    }
}
