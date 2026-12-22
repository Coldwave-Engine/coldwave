//! `film.check` and `film.still`: an agent directing a film through the protocol. Both
//! read: the run is played aside from the game's own files, so the served game, its step
//! and its checksum are as they were, and several agents can ask at once.

use serde_json::{json, Value};

use super::{plan, read_all, shot, FilmError, Lens, Plan};
use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

impl From<FilmError> for RemoteError {
    fn from(error: FilmError) -> Self {
        match error {
            FilmError::Game(error) => error,
            other => {
                let code = other.code();
                let said = other.to_string();
                let problem = said
                    .strip_prefix(&format!("{code}: "))
                    .unwrap_or(&said)
                    .replace(&format!(": {code}: "), ": ");
                RemoteError::Film { code, problem }
            }
        }
    }
}

/// The camera file a command names: its text, given whole (it has a line break or a
/// `[`), or the file of that name beside the project file.
fn cameras(session: &Session, command: &str, args: &Args) -> Result<(String, String), RemoteError> {
    let given = args.text("cameras");
    if given.contains('\n') || given.contains('[') {
        return Ok(("cameras".into(), given.to_owned()));
    }
    let file = session.path.parent().unwrap_or(std::path::Path::new("")).join(given);
    std::fs::read_to_string(&file).map(|text| (given.to_owned(), text)).map_err(|error| RemoteError::BadParams {
        command: command.into(),
        problem: format!("\"cameras\" is {given:?}, and there is no camera file of that name beside the project file ({error}). Give a file's name, or the camera file's text itself."),
    })
}

/// The track read and planned on a game played aside.
fn planned(session: &Session, command: &str, args: &Args) -> Result<Plan, FilmError> {
    let file = cameras(session, command, args)?;
    let track = read_all(&[file])?;
    let mut aside = session.aside(false)?;
    plan(&mut aside, track, true, &[])
}

/// `{width, height}` of a command, 640 by 360 where left out: a picture to look at.
fn size(args: &Args) -> (u32, u32) {
    let side = |name: &str, otherwise: u32| {
        args.get(name)
            .and_then(Value::as_u64)
            .filter(|n| (2..=8192).contains(n))
            .map_or(otherwise, |n| n as u32)
    };
    (side("width", 640), side("height", 360))
}

pub(crate) fn film_check(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let fps = args.get("fps").and_then(Value::as_f64).filter(|n| (1.0..=240.0).contains(n)).unwrap_or(60.0);
    let plan = match planned(session, "film.check", args) {
        Ok(plan) => plan,
        Err(FilmError::Game(error)) => return Err(error),
        Err(error) => {
            let (file, line, column) = match &error {
                FilmError::Track { spot, .. } => {
                    (Value::from(spot.file.clone()), Value::from(spot.line), Value::from(spot.column))
                }
                _ => (Value::Null, Value::Null, Value::Null),
            };
            let said = error.to_string();
            let words =
                said.split_once(&format!("{}: ", error.code())).map_or(said.as_str(), |(_, words)| words);
            let errors = json!([{ "file": file, "line": line, "column": column, "code": error.code(), "said": words }]);
            return Ok(
                json!({ "ok": false, "errors": errors, "end": Value::Null, "cameras": [], "films": [], "seconds": 0 }),
            );
        }
    };
    let cameras: Vec<Value> = (0..plan.track.cameras.len())
        .map(|at| {
            let (from, to) = plan.span(at);
            json!({ "name": plan.track.cameras[at].name, "from": from, "to": to })
        })
        .collect();
    let films: Vec<Value> = plan
        .outputs
        .iter()
        .map(|output| {
            let frames: u32 = output.segments.iter().map(|s| plan.segments[*s].frames(fps)).sum();
            json!({ "name": output.name, "frames": frames, "seconds": f64::from(frames) / fps, "segments": output.segments.len() })
        })
        .collect();
    let seconds: f64 = films.iter().filter_map(|film| film["seconds"].as_f64()).fold(0.0, f64::max);
    Ok(
        json!({ "ok": true, "errors": [], "end": plan.end, "cameras": cameras, "films": films, "seconds": seconds }),
    )
}

pub(crate) fn film_still(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let plan = planned(session, "film.still", args)?;
    let name = args.text("camera");
    let camera = plan.camera(name).ok_or_else(|| {
        let names: Vec<&str> = plan.track.cameras.iter().map(|camera| camera.name.as_str()).collect();
        RemoteError::BadParams {
            command: "film.still".into(),
            problem: format!(
                "\"camera\" is {name:?}, and the file has no camera of that name. Its cameras: {}.",
                names.join(", ")
            ),
        }
    })?;
    let steps: Vec<u64> = match args.get("steps").and_then(Value::as_array) {
        Some(list) => list.iter().filter_map(Value::as_u64).map(|step| step.min(plan.end)).collect(),
        None => vec![plan.span(camera).0 as u64],
    };
    if steps.is_empty() || steps.len() > 16 {
        return Err(RemoteError::BadParams {
            command: "film.still".into(),
            problem: "\"steps\" is a list of 1 to 16 steps of the run, each a picture side by side.".into(),
        });
    }
    let size = size(args);
    let lens = Lens { aspect: f64::from(size.0) / f64::from(size.1), flat: plan.flat };
    let mut row = vec![0u8; size.0 as usize * size.1 as usize * 4 * steps.len()];
    let line = size.0 as usize * 4;
    for (at, step) in steps.iter().enumerate() {
        let p = *step as f64;
        let shot = shot(&plan.track.cameras[camera], &plan.paths, p, p, lens);
        // One picture read back alone: a still, the world's picture at that step whatever
        // was drawn before it (a film's frames follow one another instead).
        let rgba = session.at_recorded_step(*step, |session| {
            session.still();
            session.film_picture(None, &shot, size, [0.0; 2])
        })?;
        for (y, source) in rgba.chunks_exact(line).enumerate() {
            let into = (y * steps.len() + at) * line;
            row[into..into + line].copy_from_slice(source);
        }
    }
    let width = size.0 * steps.len() as u32;
    let png = frost_assets::image::encode(width, size.1, &row);
    Ok(json!({ "png": crate::commands::base64(&png), "width": width, "height": size.1, "steps": steps }))
}
