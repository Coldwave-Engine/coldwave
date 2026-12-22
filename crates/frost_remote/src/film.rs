//! `frost film`: a recorded run filmed from cameras that are not in the game. The camera
//! file (`track.rs`) says what to film, the plan (`plan.rs`) plays the run once and holds
//! the file to it, a camera at a moment (`camera.rs`) is the eye or the rectangle a
//! picture is drawn through (`Session::film_picture`), and each film frame is several
//! moments added up in linear light (`pixels.rs`): the shutter's motion blur, and the
//! eight sub-pixel places TAA uses, for edges that do not shimmer. Nothing of it is the
//! world's: the eye is put back after each picture, the moments between steps are put
//! back to the bit, and [`Held`] refuses a film whose run checksum is not the recording's.
//! The encoder is `frost_cli`'s (ffmpeg, found on PATH).

mod camera;
mod pixels;
mod plan;
mod serve;
mod track;

pub use camera::{shot, Lens, Paths, Shot};
pub use pixels::{Overlaid, Sum};
pub use plan::{plan, Moment, Output, Plan, Segment};
pub(crate) use serve::{film_check, film_still};
pub use track::{read, Camera, Cut, CutRun, Overlay, Spot, Track, EASES, KEYS};

use crate::project::RunSum;
use crate::{RemoteError, Replay};

/// What stops a film, each with its code.
#[derive(Debug)]
#[allow(missing_docs)] // each variant says its fields
pub enum FilmError {
    /// The camera file is wrong at a place (`E0596`).
    Track {
        spot: Spot,
        said: String,
    },
    /// The camera file and the run do not fit, or the run cannot be played (`E0591`).
    Plan(String),
    /// The filmed run is not the recorded one (`E0593`): something moved the world.
    Moved {
        step: u64,
        now: u64,
        was: u64,
    },
    Game(RemoteError),
}

impl FilmError {
    /// Its stable code.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Track { .. } => "E0596",
            Self::Plan(_) => "E0591",
            Self::Moved { .. } => "E0593",
            Self::Game(error) => error.code(),
        }
    }
}

impl std::fmt::Display for FilmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Track { spot, said } => write!(f, "{}:{}:{}: E0596: {said}", spot.file, spot.line, spot.column),
            Self::Plan(said) => write!(f, "E0591: {said}"),
            Self::Moved { step, now, was } => write!(
                f,
                "E0593: the filmed run's checksum is {now:016x} at step {step}, and the recording's is {was:016x}: this is not the recorded run, so no film is made of it. A film reads the world and never writes it; `frost test` on the game says whether the game itself still holds its recording."
            ),
            Self::Game(error) => write!(f, "{error}"),
        }
    }
}

impl From<RemoteError> for FilmError {
    fn from(error: RemoteError) -> Self {
        Self::Game(error)
    }
}

/// Holds a run to its recording's `replay` as it is played: the run's sum at each
/// checkpoint and at the replay's end (or the world's own checksum there, for a project
/// that keeps no checkpoints).
#[derive(Debug)]
pub struct Held {
    replay: Option<Replay>,
    sum: RunSum,
    /// The world's checksum at the step the replay ends, once played.
    last: Option<u64>,
}

impl Held {
    /// Holds a run to `replay`, or to nothing with None.
    pub fn new(replay: Option<&Replay>) -> Self {
        Self { replay: replay.cloned(), sum: RunSum::new(), last: None }
    }

    /// The step the run is held to: none past the replay's end.
    pub fn until(&self) -> u64 {
        self.replay.as_ref().map_or(0, |replay| replay.steps)
    }

    /// The world's `checksum` after step `step` (0: as loaded), in order.
    pub fn add(&mut self, step: u64, checksum: u64) -> Result<(), FilmError> {
        let Some(replay) = &self.replay else { return Ok(()) };
        if step > replay.steps {
            return Ok(());
        }
        self.sum.add(checksum);
        let now = self.sum.get();
        if let Some(checkpoints) = &replay.checkpoints {
            if let Some((_, was)) = checkpoints.iter().find(|(at, _)| *at == step) {
                if *was != now {
                    return Err(FilmError::Moved { step, now, was: *was });
                }
            }
        }
        if step == replay.steps {
            let now = if replay.checkpoints.is_some() { now } else { checksum };
            if now != replay.checksum {
                return Err(FilmError::Moved { step, now, was: replay.checksum });
            }
            self.last = Some(now);
        }
        Ok(())
    }

    /// The run checksum the recording holds, once the run has played to it: what
    /// `film.txt` names. None with no `replay`.
    pub fn held(&self) -> Option<u64> {
        self.last
    }
}

/// Where moment `k` of a frame `size` pixels is drawn, in clip space across and up: one of
/// the eight sub-pixel places TAA goes round (`frost_gfx::steady::jitter`), so the moments
/// of a frame see eight points of each pixel. None for a frame of one moment.
pub fn jitter(k: u16, shutter: u16, size: (u32, u32)) -> [f32; 2] {
    if shutter <= 1 {
        return [0.0; 2];
    }
    let [x, y] = frost_gfx::steady::jitter(u32::from(k));
    [2.0 * x / size.0.max(1) as f32, 2.0 * y / size.1.max(1) as f32]
}

/// One camera file's text or several, read in order into one track.
pub fn read_all(files: &[(String, String)]) -> Result<Track, FilmError> {
    let mut track = Track::default();
    for (file, text) in files {
        read(file, text, &mut track)?;
    }
    if track.cameras.is_empty() {
        let file = files.first().map_or("", |(file, _)| file.as_str());
        return Err(FilmError::Track { spot: Spot { file: file.to_owned(), line: 1, column: 1 }, said: "there is no camera here. A camera is `[camera.NAME]` with `keys`, `follow`, `orbit`, `at` or `game = true`.".into() });
    }
    Ok(track)
}

#[cfg(test)]
mod tests;
