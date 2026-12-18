//! What every backend agrees on about windows: what counts as one, and what became of a
//! frame sent to it.

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

/// A window a device can draw into: anything that hands out the operating system's
/// window and display handles and may be shared between threads. Every windowing library
/// implements these two traits for its window type.
pub trait WindowSource: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static {}

impl<T: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static> WindowSource for T {}

/// What became of a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presented {
    /// The frame was handed to the display.
    Shown,
    /// Nothing was drawn: the window is hidden, minimised or not ready for a frame. Try
    /// again next frame.
    Skipped,
}
