//! The plan: the run played once with no picture, keeping where every thing a camera file
//! names is at every step ([`Paths`]), then the camera file held to the run (a thing gone,
//! a cut past the end) and cut into segments, each a camera over a stretch of the run or
//! over time held at a step, each written by an encoder of its own.

use super::camera::Paths;
use super::track::{Camera, CutRun, Point, Spot, Track};
use super::FilmError;
use crate::session::Session;

/// A camera file held to a run, and what it films.
#[derive(Clone, Debug)]
pub struct Plan {
    /// The camera file.
    pub track: Track,
    /// Where the things it names are at each step.
    pub paths: Paths,
    /// The run's last step: the recording's, or what the file names.
    pub end: u64,
    /// In a 2D game, how many world units its frame shows from bottom to top.
    pub flat: Option<f64>,
    /// What is written: each camera's take, then the edit.
    pub outputs: Vec<Output>,
    /// Every output's segments.
    pub segments: Vec<Segment>,
    /// Things with a name and a place at the run's first step, for errors.
    pub named: Vec<String>,
}

/// One film written: a camera's take (`CAMERA.mp4`) or the edit (`film.mp4`).
#[derive(Clone, Debug)]
pub struct Output {
    /// The camera's name, or `film`.
    pub name: String,
    /// Its segments, in film order.
    pub segments: Vec<usize>,
}

/// A camera over a stretch of the run, or over time held at a step.
#[derive(Clone, Copy, Debug)]
pub struct Segment {
    /// The output it is part of.
    pub output: usize,
    /// The camera it is filmed through.
    pub camera: usize,
    /// What of the run it shows.
    pub run: CutRun,
}

/// One picture of a film frame: run position `p`, camera clock `c` (both in steps), of
/// `frame` of `segment`, the `k`th of the frame's moments.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(missing_docs)] // the line above says each
pub struct Moment {
    pub p: f64,
    pub c: f64,
    pub segment: u32,
    pub frame: u32,
    pub k: u16,
}

impl Segment {
    /// How many film frames it lasts at `fps`.
    pub fn frames(&self, fps: f64) -> u32 {
        let frames = match self.run {
            CutRun::Steps { from, to, rate } => (to - from) / rate * fps / 60.0,
            CutRun::Hold { seconds, .. } => seconds * fps,
        };
        frames.round().max(1.0) as u32
    }

    /// Where moment `k` of `shutter` of film frame `frame` is, `(p, c)`: the frame shows
    /// the film time up to its end, the moments spread over the part of it the shutter is
    /// open (`angle` of 360), in their middles.
    pub fn at(&self, fps: f64, frame: u32, k: u16, shutter: u16, angle: f64) -> (f64, f64) {
        let tau = (f64::from(frame) + 1.0
            - angle / 360.0 * (1.0 - (f64::from(k) + 0.5) / f64::from(shutter)))
            * 60.0
            / fps;
        match self.run {
            CutRun::Steps { from, to, rate } => {
                // A frame count is rounded: the last frame never looks past the cut's end.
                let p = (from + rate * tau).clamp(0.0, to);
                (p, p)
            }
            CutRun::Hold { step, .. } => (step, step + tau),
        }
    }
}

impl Plan {
    /// Every moment of every segment asked for, in the order of the run: one pass forward
    /// draws them all, and each segment's frames come in its own order.
    pub fn moments(&self, wanted: &[usize], fps: f64, shutter: u16, angle: f64) -> Vec<Moment> {
        let mut all = Vec::new();
        for &at in wanted {
            let segment = &self.segments[at];
            for frame in 0..segment.frames(fps) {
                for k in 0..shutter {
                    let (p, c) = segment.at(fps, frame, k, shutter, angle);
                    all.push(Moment { p, c, segment: at as u32, frame, k });
                }
            }
        }
        all.sort_by(|a, b| {
            a.p.total_cmp(&b.p)
                .then(a.segment.cmp(&b.segment))
                .then(a.frame.cmp(&b.frame))
                .then(a.k.cmp(&b.k))
        });
        all
    }

    /// The camera named `name`.
    pub fn camera(&self, name: &str) -> Option<usize> {
        self.track.cameras.iter().position(|camera| camera.name == name)
    }

    /// The steps a camera films: its cuts', else its keys', else the whole run.
    pub fn span(&self, camera: usize) -> (f64, f64) {
        span(&self.track, camera, self.end)
    }
}

fn span(track: &Track, camera: usize, end: u64) -> (f64, f64) {
    let name = &track.cameras[camera].name;
    let cuts = track.cuts.iter().filter(|cut| cut.camera == *name);
    let stretches: Vec<(f64, f64)> = cuts
        .map(|cut| match cut.run {
            CutRun::Steps { from, to, .. } => (from, to),
            CutRun::Hold { step, .. } => (step, step),
        })
        .collect();
    if !stretches.is_empty() {
        let from = stretches.iter().map(|s| s.0).fold(f64::INFINITY, f64::min);
        let to = stretches.iter().map(|s| s.1).fold(0.0, f64::max);
        return (from, to);
    }
    let keys = &track.cameras[camera].keys;
    match (keys.first(), keys.last()) {
        (Some(first), Some(last)) if last.step > first.step => (first.step, last.step.min(end as f64)),
        _ => (0.0, end as f64),
    }
}

/// Every thing a camera names, with where it is named and the steps it must live across.
fn named(track: &Track, end: u64) -> Vec<(String, Spot, f64, f64)> {
    let mut out = Vec::new();
    for (at, camera) in track.cameras.iter().enumerate() {
        let whole = span(track, at, end);
        let mut add = |point: &Point, from: f64, to: f64| {
            if let Some(of) = &point.of {
                out.push((of.clone(), point.spot.clone(), from, to));
            }
        };
        for point in [&camera.at, &camera.look].into_iter().flatten() {
            add(point, whole.0, whole.1);
        }
        if let Some(orbit) = &camera.orbit {
            add(&orbit.around, whole.0, whole.1);
        }
        // A key's place holds from its step until a later key gives that field again (from
        // the camera's first step, for the first that gives it), so the thing must live there.
        let fields: [fn(&super::track::Key) -> Option<&Point>; 2] =
            [|key| key.at.as_ref(), |key| key.look.as_ref()];
        for field in fields {
            let given: Vec<(f64, &Point)> =
                camera.keys.iter().filter_map(|key| field(key).map(|point| (key.step, point))).collect();
            for (i, (step, point)) in given.iter().enumerate() {
                let from = if i == 0 { step.min(whole.0) } else { *step };
                let to = given.get(i + 1).map_or(whole.1.max(*step), |next| next.0);
                add(point, from.min(end as f64), to.min(end as f64));
            }
        }
        if let Some(follow) = &camera.follow {
            out.push((follow.of.clone(), follow.spot.clone(), whole.0, whole.1));
        }
    }
    out
}

/// The most steps a game with no recorded run is played for: an hour.
const UNRECORDED: u64 = 60 * 60 * 60;

/// Plays `session` (just loaded) through its recorded run with no picture, keeping the
/// places of the things `track` names, and holds the file to the run. `takes`: each
/// camera's take is written beside the edit (always, when the file has no cuts); `only`:
/// these cameras alone.
pub fn plan(session: &mut Session, track: Track, takes: bool, only: &[String]) -> Result<Plan, FilmError> {
    // A run with a `replay` is filmed as far as its checksum holds it; one without, as far
    // as it is recorded.
    let mut end = session.replay().map_or(session.recorded_steps(), |replay| replay.steps);
    if end == 0 {
        // A game with no recording plays with nothing pressed: as long as the file says.
        let keys = track.cameras.iter().flat_map(|camera| camera.keys.iter().map(|key| key.step));
        let cuts = track.cuts.iter().map(|cut| match cut.run {
            CutRun::Steps { to, .. } => to,
            CutRun::Hold { step, .. } => step,
        });
        let last = keys.chain(cuts).fold(0.0, f64::max);
        if last > UNRECORDED as f64 {
            return Err(FilmError::Plan(format!(
                "the game has no recorded run, and the camera file goes to step {last}: a run played with nothing pressed is filmed for at most {UNRECORDED} steps (an hour). Record a run, or end the file's steps sooner."
            )));
        }
        end = last.ceil() as u64;
    }
    if end == 0 {
        return Err(FilmError::Plan(
            "the game has no recorded run and the camera file names no step, so the film has no length. Give a camera `keys` with steps, or a `[[cut]]` with `steps = [FIRST, LAST]`.".into(),
        ));
    }
    for name in only {
        if !track.cameras.iter().any(|camera| camera.name == *name) {
            let names: Vec<&str> = track.cameras.iter().map(|camera| camera.name.as_str()).collect();
            return Err(FilmError::Plan(format!(
                "`--only {name}` names no camera. The cameras: {}.",
                names.join(", ")
            )));
        }
    }
    let wanted = named(&track, end);
    let flat = session.game.painter.flat().then(|| {
        let [_, bottom, _, top] = session.game.painter.seen(&session.game.world);
        f64::from((top - bottom).abs())
    });
    for camera in &track.cameras {
        check_space(camera, flat.is_some())?;
    }
    let mut paths = Paths::default();
    let mut names: Vec<String> = wanted.iter().map(|(name, ..)| name.clone()).collect();
    names.sort();
    names.dedup();
    for name in &names {
        paths.things.insert(name.clone(), Vec::with_capacity(end as usize + 1));
    }
    let mut first_named = Vec::new();
    let mut held = super::Held::new(session.replay());
    crate::keyframes::quietly(|| -> Result<(), FilmError> {
        loop {
            let world = session.world();
            if session.steps() == 0 {
                first_named = world
                    .names()
                    .filter(|(_, e)| world.place(*e).is_some())
                    .map(|(n, _)| n.to_owned())
                    .collect();
            }
            for name in &names {
                let place = world
                    .named(name)
                    .and_then(|entity| world.place(entity))
                    .map(|place| (place.at, place.turn));
                paths.things.get_mut(name).expect("inserted above").push(place);
            }
            held.add(session.steps(), session.checksum())?;
            if session.steps() >= end.max(held.until()) {
                return Ok(());
            }
            session.step_recorded().map_err(|error| {
                FilmError::Plan(format!("the run stopped at step {}: {error}", session.steps() + 1))
            })?;
        }
    })?;
    for (name, spot, from, to) in &wanted {
        let path = &paths.things[name];
        let gone = (from.floor() as usize..=(to.ceil() as usize).min(path.len() - 1))
            .find(|step| path[*step].is_none());
        if let Some(step) = gone {
            let said = match paths.alive(name) {
                None => format!(
                    "`{name}` names no thing in this run. Things with a name and a place at step 0: {}.",
                    if first_named.is_empty() { "none".to_owned() } else { first_named.join(", ") }
                ),
                Some((first, last)) => format!("`{name}` is not there at step {step}: it lives from step {first} to step {last}. Film it in those steps, or name another thing."),
            };
            return Err(FilmError::Track { spot: spot.clone(), said });
        }
    }
    let mut outputs = Vec::new();
    let mut segments = Vec::new();
    for cut in &track.cuts {
        if !track.cameras.iter().any(|camera| camera.name == cut.camera) {
            let names: Vec<&str> = track.cameras.iter().map(|camera| camera.name.as_str()).collect();
            return Err(FilmError::Track {
                spot: cut.spot.clone(),
                said: format!(
                    "this cut names camera `{}`, and there is none of that name. The cameras: {}.",
                    cut.camera,
                    names.join(", ")
                ),
            });
        }
        let last = match cut.run {
            CutRun::Steps { to, .. } => to,
            CutRun::Hold { step, .. } => step,
        };
        if last > end as f64 {
            return Err(FilmError::Track { spot: cut.spot.clone(), said: format!("this cut goes to step {last}, past the run, which ends at step {end}. End it at {end} or before, or record a longer run.") });
        }
    }
    let edit = !track.cuts.is_empty() && only.is_empty();
    for (at, camera) in track.cameras.iter().enumerate() {
        let filmed = if only.is_empty() { !edit || takes } else { only.contains(&camera.name) };
        let (from, to) = span(&track, at, end);
        if !filmed {
            continue;
        }
        let output = outputs.len();
        let list = if to > from {
            segments.push(Segment { output, camera: at, run: CutRun::Steps { from, to, rate: 1.0 } });
            vec![segments.len() - 1]
        } else {
            // A camera only cut to while the run is held: its take is its holds.
            let holds = track.cuts.iter().filter(|cut| cut.camera == camera.name);
            holds
                .map(|cut| {
                    segments.push(Segment { output, camera: at, run: cut.run });
                    segments.len() - 1
                })
                .collect()
        };
        outputs.push(Output { name: camera.name.clone(), segments: list });
    }
    if edit {
        let output = outputs.len();
        let mut list = Vec::new();
        for cut in &track.cuts {
            let camera =
                track.cameras.iter().position(|camera| camera.name == cut.camera).expect("checked above");
            segments.push(Segment { output, camera, run: cut.run });
            list.push(segments.len() - 1);
        }
        outputs.push(Output { name: "film".into(), segments: list });
    }
    Ok(Plan { track, paths, end, flat, outputs, segments, named: first_named })
}

/// A 3D camera in a 2D game is refused, and the other way round.
fn check_space(camera: &Camera, flat: bool) -> Result<(), FilmError> {
    let three = camera.orbit.is_some()
        || camera.sides == 3
        || camera.keys.iter().any(|key| key.turn.is_some() || key.fov.is_some());
    if flat && three {
        return Err(FilmError::Track { spot: camera.spot.clone(), said: format!("camera `{}` is a 3D camera ([x, y, z], `orbit`, `fov` or `turn`), and this game is 2D: a 2D camera is `at = [x, y]` and `ortho`, the world units it shows from bottom to top.", camera.name) });
    }
    if !flat && camera.sides == 2 {
        return Err(FilmError::Track {
            spot: camera.spot.clone(),
            said: format!(
                "camera `{}` has 2D places ([x, y]), and this game is 3D: write [x, y, z].",
                camera.name
            ),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{named, CutRun, Segment};

    #[test]
    fn a_rounded_frame_never_looks_past_its_cut() {
        // 3 steps at 30 frames a second is a frame and a half: two frames, the second's
        // moments held at step 3, never into step 4.
        let cut = Segment { output: 0, camera: 0, run: CutRun::Steps { from: 0.0, to: 3.0, rate: 1.0 } };
        assert_eq!(cut.frames(30.0), 2);
        let last = (0..8).map(|k| cut.at(30.0, 1, k, 8, 360.0).0).fold(0.0, f64::max);
        assert_eq!(last, 3.0);
    }

    #[test]
    fn a_keyed_thing_must_live_as_long_as_its_key_holds() {
        let text = "[camera.a]\nkeys = [\n  { step = 0, at = [0, 9, 9], look = \"hero\" },\n  { step = 60, at = [5, 9, 9] },\n  { step = 90, look = \"crate\" },\n]\n\n[[cut]]\ncamera = \"a\"\nsteps = [0, 120]\n";
        let track = super::super::read_all(&[("shots.toml".into(), text.into())]).unwrap();
        let spans: Vec<(String, f64, f64)> =
            named(&track, 200).into_iter().map(|(name, _, from, to)| (name, from, to)).collect();
        assert_eq!(spans, [("hero".to_owned(), 0.0, 90.0), ("crate".to_owned(), 90.0, 120.0)]);
    }
}
