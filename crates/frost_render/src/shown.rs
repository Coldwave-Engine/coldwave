//! What a window shows beside the world.

use crate::{Control, ControlsLook, Splash};

/// What a window shows beside the world: the part of it the frame may be in, and the
/// touch controls the player draws over the game. See [`Renderer::present`](crate::Renderer::present).
#[derive(Clone, Copy, Debug, Default)]
pub struct Shown<'a> {
    /// How far in from the window's left, top, right and bottom the frame may go, in
    /// pixels: a phone's notch and home bar. All 0 on a desktop.
    pub safe: [u32; 4],
    /// The touch controls (`src/controls.rs`): laid out on the screen, in points.
    pub controls: &'a [Control],
    /// How they look.
    pub look: ControlsLook,
    /// Pixels to a point: the system's scale (3 on a recent iPhone, 1 on most desktops).
    pub scale: f32,
    /// The frame runs under the notch and the home bar (`[window] safe = "under"`): it is
    /// fitted to the whole window, and only the controls keep inside `safe`.
    pub under: bool,
    /// The window shows more than the frame, which keeps its shape: the touch controls are
    /// laid out in the whole of `safe`'s part, their regions of it and not of the frame.
    pub beyond: bool,
    /// "Made with Coldwave" over all of it, laid out inside `safe` (`src/splash.rs`).
    pub splash: Option<Splash>,
    /// The live clock discarded catch-up time; show "Running slow" over the picture.
    pub running_slow: bool,
    /// The pictures shown over the last second, which a `Text` whose `source` is `"fps"`
    /// shows; `None` before a second of them, when it shows [`Renderer::set_rate`](crate::Renderer::set_rate)'s.
    pub rate: Option<u32>,
    /// The timings' lines (`[window] timings`, `src/timings.rs`), drawn over a window's
    /// picture alone; empty for none.
    #[cfg(feature = "timings")]
    pub timings: &'a str,
}
