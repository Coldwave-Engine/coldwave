//! What a captured picture is made of on its way to a client, besides its pixels: what it
//! took, the name a client knows a picture it holds by (`frame.capture {unless}`), and the
//! picture of the capture before, made while the game stepped (`frame.capture {behind}`).
//!
//! A capture waits for the card: the frame is handed to it and the program stands still
//! until its pixels are back, then writes them as a PNG and as text: 12 of a Night City
//! picture's 22 ms. A client that plays steps and captures in turn need not wait. Asked
//! `behind`, a capture hands the card this frame, leaves its read-back, its PNG and its
//! text to another thread, and answers the picture of the capture before, which that
//! thread finished while the game stepped. Only when a picture is ready moves with the
//! machine: its pixels are the frame's, as any capture's.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use frost_gfx::GfxError;

use super::{RemoteError, Session};

/// A capture's side of the session: see the file.
#[derive(Default)]
pub(crate) struct Shooting {
    /// What the last picture captured took: its drawing, its read back from the device
    /// (and its shrinking) and its PNG. For `frame.capture {times: true}`.
    pub(crate) took: [Duration; 3],
    /// The picture the next capture asked `behind` answers.
    waiting: Option<Waiting>,
    /// The name of the picture a client holds, when the capture being answered gave one.
    pub(crate) unless: Option<String>,
    /// The name of the picture last captured, when `unless` asked for it, and whether it
    /// is the one the client holds: it was not written again.
    pub(crate) named: Option<(String, bool)>,
    /// Whether the next picture read back follows the last ([`Session::frames_follow`]).
    pub(super) follows: bool,
}

/// How a picture is made of a frame's pixels: the bounds it is shrunk to fit, smoothly or
/// not, and whether its PNG is written fast.
#[derive(Clone, Copy, PartialEq)]
struct Recipe {
    within: (u32, u32),
    smooth: bool,
    fast: bool,
}

/// A picture as `frame.capture {behind}` answers it.
#[derive(Clone)]
pub(crate) struct Made {
    /// The PNG file as base64 text.
    pub(crate) png: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// Its name, as `unless` knows it.
    pub(crate) name: String,
    /// The step it shows.
    pub(crate) step: u64,
    /// Whether it is the picture of a capture before the one that answers it.
    pub(crate) late: bool,
    /// What the capture that drew it said of it besides: its view and its matrix.
    pub(crate) about: serde_json::Value,
    /// What its read back (and its shrinking), its PNG and its text took, on the thread
    /// that made it.
    pub(crate) took: [Duration; 3],
}

/// A picture drawn at a step of a frame `full` in size: being made, or here already.
struct Waiting {
    full: (u32, u32),
    recipe: Recipe,
    made: Result<Made, mpsc::Receiver<Result<Made, GfxError>>>,
}

impl Recipe {
    /// The picture of a frame's pixels once they are read (`pixels` waits for them).
    fn make(
        self,
        full: (u32, u32),
        step: u64,
        about: serde_json::Value,
        pixels: impl FnOnce() -> Result<Vec<u8>, GfxError>,
    ) -> Result<Made, GfxError> {
        let started = Instant::now();
        let rgba = pixels()?;
        let (width, height) = crate::scale::fit(full, (self.within.0.max(1), self.within.1.max(1)));
        let rgba = match (width, height) == full {
            true => rgba,
            false => crate::scale::shrink(&rgba, full, (width, height), self.smooth),
        };
        let read = Instant::now();
        let file = match self.fast {
            true => crate::picture::encode_fast(width, height, &rgba),
            false => crate::picture::encode(width, height, &rgba),
        };
        let written = Instant::now();
        let (png, name) = (crate::commands::base64(&file), name_of(width, height, &rgba));
        let took = [read - started, written - read, written.elapsed()];
        Ok(Made { png, width, height, name, step, late: false, about, took })
    }
}

impl Shooting {
    /// The game's own frame was captured as it stands: a picture waiting from before is
    /// older than what the client now shows, and is let go.
    pub(crate) fn caught_up(&mut self) {
        self.waiting = None;
    }
}

impl Session {
    /// Draws the world as it is now, off-screen, and answers the picture of the call
    /// before this one, made on another thread since: nothing here waits for the card or
    /// writes a PNG. `about` is kept with the frame drawn and comes back with its
    /// picture. This frame's own picture is answered, waited for, when none is waiting
    /// that was drawn at this size, made this way (`width` and `height` to fit, `fast`)
    /// and at no later step (a game wound back shows nothing from ahead); the next call
    /// answers that one again, so that it has one made before it.
    pub(crate) fn capture_behind(
        &mut self,
        (width, height): (u32, u32),
        fast: bool,
        about: impl FnOnce(&Session) -> serde_json::Value,
    ) -> Result<Made, RemoteError> {
        let started = Instant::now();
        self.draw()?;
        let (step, about) = (self.steps(), about(self));
        let recipe = Recipe { within: (width, height), smooth: self.game.smooth, fast };
        let screen = self.screen.as_mut().expect("drawing opened the device");
        let target = screen.target.as_ref().expect("drawing made the target");
        let (full, coming) = ((target.width(), target.height()), screen.gfx.read_begin(target));
        let drawn = Instant::now();
        let before = self.shot.waiting.take().filter(|before| before.full == full && before.recipe == recipe);
        let before = before.map(|before| {
            before.made.or_else(|coming| match coming.recv() {
                Ok(made) => made,
                Err(gone) => Err(GfxError::Readback { reason: gone.to_string() }),
            })
        });
        let made = match before.transpose().map_err(RemoteError::Gfx)?.filter(|before| before.step <= step) {
            Some(before) => {
                let (sender, made) = mpsc::channel();
                std::thread::spawn(move || {
                    // A picture let go of before it is made has no receiver: nothing to tell.
                    let _ = sender.send(recipe.make(full, step, about, || coming.finish()));
                });
                self.shot.waiting = Some(Waiting { full, recipe, made: Err(made) });
                Made { late: true, ..before }
            }
            None => {
                let made = recipe.make(full, step, about, || coming.finish()).map_err(RemoteError::Gfx)?;
                self.shot.waiting = Some(Waiting { full, recipe, made: Ok(made.clone()) });
                made
            }
        };
        self.shot.took = [drawn - started, drawn.elapsed(), Duration::ZERO];
        Ok(made)
    }

    /// A captured picture as a PNG: as small as it can be, or with `fast` as quickly
    /// written. What the capture took is kept, from `started` to `drawn` to now. Not
    /// written, and empty, when it is the picture the client named (`unless`).
    pub(super) fn encoded(
        &mut self,
        width: u32,
        height: u32,
        rgba: &[u8],
        fast: bool,
        started: Instant,
        drawn: Instant,
    ) -> Vec<u8> {
        let read = Instant::now();
        let name = self.shot.unless.take().map(|held| (name_of(width, height, rgba), held));
        self.shot.named = name.map(|(name, held)| {
            let same = name == held;
            (name, same)
        });
        let png = match (&self.shot.named, fast) {
            (Some((_, true)), _) => Vec::new(),
            (_, true) => crate::picture::encode_fast(width, height, rgba),
            (_, false) => crate::picture::encode(width, height, rgba),
        };
        self.shot.took = [drawn - started, read - drawn, read.elapsed()];
        png
    }
}

/// The name of a picture: its size and every pixel, folded eight bytes at a time. The
/// same picture has the same name in every run; two that differ share one by chance
/// once in 2^64.
fn name_of(width: u32, height: u32, rgba: &[u8]) -> String {
    let fold = |hash: u64, word: u64| {
        let hash = (hash ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        hash ^ (hash >> 29)
    };
    let (words, rest) = rgba.as_chunks::<8>();
    let mut hash = fold(u64::from(width) << 32 | u64::from(height), rgba.len() as u64);
    for word in words {
        hash = fold(hash, u64::from_le_bytes(*word));
    }
    for byte in rest {
        hash = fold(hash, u64::from(*byte));
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::name_of;

    #[test]
    fn a_picture_has_one_name_and_another_picture_another() {
        let pixels: Vec<u8> = (0..4 * 7 * 5).map(|at| (at * 31 % 251) as u8).collect();
        let name = name_of(7, 5, &pixels);
        assert_eq!(name, name_of(7, 5, &pixels));
        assert_eq!(name.len(), 16);
        // One bit of one pixel, in the words and in the bytes past them; and the shape.
        for at in [0, 9, pixels.len() - 1] {
            let mut other = pixels.clone();
            other[at] ^= 1;
            assert_ne!(name, name_of(7, 5, &other), "byte {at}");
        }
        assert_ne!(name, name_of(5, 7, &pixels));
    }
}
