//! `differs.comparison`: what a together test's first differing field held in each
//! change alone and in all together, at the step it differs and the four before.
//!
//! Nothing here runs while the test plays, so a test that passes costs what it did
//! before there was a comparison. Once the test has stopped on a field, each run the
//! answer names is loaded again, one at a time, with blame on, played to that step and
//! asked for that one field at its last five steps. That is at most `(hands + 1) * to`
//! steps, counted in `extra_steps`, and it keeps five samples a run: nothing that grows
//! with the recording or with how many fields the world has.

use crate::differs::{ask, folder_of};
use frost_platform::slashed;
use frost_remote::{Folders, Session};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const WINDOW: usize = 5;

struct Field<'a> {
    entity: &'a str,
    component: &'a str,
    field: &'a str,
}

fn run(samples: Vec<Value>, error: Option<String>) -> Value {
    let last = if error.is_none() { samples.last().cloned().unwrap_or_default() } else { Value::Null };
    json!({"present": last["present"], "value": last["value"], "writer": last["writer"], "samples": samples, "error": error})
}

fn covers(end: Option<u64>, step: u64) -> Result<(), String> {
    match end {
        Some(end) if end >= step => Ok(()),
        Some(end) => Err(format!("its own recorded run ends at step {end}, before step {step}")),
        None => Err("it has no recorded run of its own".into()),
    }
}

impl Field<'_> {
    fn play(
        &self,
        loaded: Result<Session, frost_remote::RemoteError>,
        to: u64,
        extra_steps: &mut u64,
    ) -> Value {
        frost_profile::count("change.replays", 1);
        let played = || -> Result<Vec<Value>, String> {
            let mut session = loaded.map_err(|error| error.to_string())?;
            covers(session.replay().map(|replay| replay.steps), to)?;
            ask(&mut session, "blame.on", json!({}))?;
            let from = to.saturating_sub(WINDOW as u64 - 1);
            let mut samples = Vec::with_capacity(WINDOW);
            loop {
                if session.steps() >= from {
                    samples.push(session.change_value(self.entity, self.component, self.field));
                }
                if session.steps() >= to {
                    return Ok(samples);
                }
                *extra_steps += 1;
                session.step_recorded().map_err(|error| error.to_string())?;
            }
        };
        match played() {
            Ok(samples) => run(samples, None),
            Err(error) => run(Vec::new(), Some(error)),
        }
    }
}

pub(crate) fn compare(game: &Path, folders: &Folders, differs: &Value) -> Value {
    let field = Field {
        entity: differs["entity"].as_str().unwrap_or_default(),
        component: differs["component"].as_str().unwrap_or_default(),
        field: differs["field"].as_str().unwrap_or_default(),
    };
    let to = differs["step"].as_u64().unwrap_or_default();
    let from = to.saturating_sub(WINDOW as u64 - 1);
    let home = folder_of(game);
    let mut alone = Vec::new();
    let mut extra_steps = 0;
    for (at, folder) in folders
        .with
        .iter()
        .map(|path| path.as_path())
        .chain(std::iter::once(folders.folder.as_deref().unwrap_or(home)))
        .enumerate()
    {
        // A change of `with` alone is over the game unchanged, which is `before` when
        // one is given: the served game is then the changed side, and over it the
        // change would be played together with the tested one. The tested change (the
        // last hand) is the served game's files, under `folder` when one is given.
        let base = if at < folders.with.len() { folders.before.as_deref().unwrap_or(home) } else { home };
        let loaded = Session::load_over(game, &[folder.to_owned()], &folders.gone, base);
        let mut one = field.play(loaded, to, &mut extra_steps);
        one["folder"] = json!(slashed(folder));
        alone.push(one);
    }
    let changed: Vec<PathBuf> = folders.folder.iter().chain(folders.with.iter().rev()).cloned().collect();
    let together = field.play(Session::load_over(game, &changed, &folders.gone, home), to, &mut extra_steps);
    json!({"window": WINDOW, "from": from, "to": to, "alone": alone, "together": together, "extra_steps": extra_steps})
}

#[cfg(test)]
#[path = "change_values_tests.rs"]
mod tests;
