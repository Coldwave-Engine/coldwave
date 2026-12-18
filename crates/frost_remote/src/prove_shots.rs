//! Proof pictures are evidence beside the kept shots. A proof never accepts pixels.
use crate::Session;
use serde_json::{json, Value};
use std::fs;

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
        let folder = new.folder().join("shots");
        let kept = folder.join(format!("{}.png", shot.name));
        let evidence = (|| {
            let changed = !crate::compare(&kept, &was.png, &now.png)?.same();
            if !changed {
                return Ok(json!({"name":shot.name,"step":step,"changed":false}));
            }
            // The diff compares the two runs; the pending picture is what Review accepts.
            let diff = folder.join(format!("{}.diff.png", shot.name));
            let pending = folder.join(format!("{}.new.png", shot.name));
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
        match evidence {
            Ok(row) => shots.push(row),
            Err(error) => {
                *unavailable = Some(error.to_string());
                return;
            }
        }
    }
}
