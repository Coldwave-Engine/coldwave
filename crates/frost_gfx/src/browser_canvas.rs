//! What the WebGPU backend has in place of the other's off-screen targets, and the page's
//! canvas as a surface: no `unsafe` here (that is `browser.rs`'s alone).

use std::convert::Infallible;

use super::{Gfx, Image, Mesh};
use crate::batch::Batch;
use crate::error::GfxError;

const NO_TARGETS: GfxError = GfxError::Unsupported { what: "drawing off-screen and reading pixels back" };

/// An off-screen colour image. This backend has none, so a value of this type cannot
/// exist; the type is here so that code written for the other backend compiles.
#[derive(Debug)]
pub struct Target(pub(super) Infallible);

/// A target's pixels on their way out: none exists here, as no [`Target`] does.
#[derive(Debug)]
pub struct Reading(pub(super) Infallible);

impl Reading {
    /// The pixels.
    pub fn finish(self) -> Result<Vec<u8>, GfxError> {
        match self.0 {}
    }
}

impl Target {
    /// Width in pixels.
    pub fn width(&self) -> u32 {
        match self.0 {}
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        match self.0 {}
    }
}

/// The drawable area of the page's canvas.
#[derive(Debug)]
pub struct Surface {
    /// The size asked for.
    pub(super) size: (u32, u32),
    /// The size the canvas is configured for.
    pub(super) configured: (u32, u32),
}

impl Surface {
    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.size.0
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.size.1
    }

    /// Tells the surface the canvas's size in pixels. The same size again costs nothing.
    /// A side of 0 means frames are skipped until the canvas has a size again.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.size = (width, height);
    }

    /// The page keeps its canvas while it is hidden, so there is nothing to let go of.
    pub fn let_go(&mut self) {}

    /// The page's canvas is never another, so there is nothing to make again.
    pub fn moved_to(&mut self, _window: impl crate::WindowSource) {}
}

/// What this backend has in place of drawing off-screen and reading back.
impl Gfx {
    /// Not available on this backend: it draws into the page's canvas only.
    pub fn headless() -> Result<Self, GfxError> {
        Err(NO_TARGETS)
    }

    /// Not available on this backend.
    pub fn target(&self, _width: u32, _height: u32) -> Result<Target, GfxError> {
        Err(NO_TARGETS)
    }

    /// Draws into an off-screen target. No target exists on this backend.
    pub fn render(&mut self, target: &Target, _batch: &Batch<'_>, _images: &[Image], _meshes: &[Mesh]) {
        match target.0 {}
    }

    /// Reads a target back. No target exists on this backend.
    pub fn read(&self, target: &Target) -> Result<Vec<u8>, GfxError> {
        match target.0 {}
    }

    /// Begins reading a target back. No target exists on this backend.
    pub fn read_begin(&self, target: &Target) -> Reading {
        match target.0 {}
    }

    /// Reads one of the frame graph's targets back. Not available on this backend: the
    /// browser's WebGPU hands pixels back only after the frame, never while it waits.
    pub fn read_target(&self, _name: &str) -> Result<(u32, u32, Vec<u8>), GfxError> {
        Err(NO_TARGETS)
    }

    /// Whether the device times each pass on the graphics card: never, in the browser's backend.
    pub fn times_passes(&self) -> bool {
        false
    }

    /// Waits until what was put on the device has reached it. The browser takes a
    /// picture's bytes during the call that puts it there, so there is nothing to wait for.
    pub fn settle(&self) {}

    /// The last frame is drawn again as it was: what it kept for the next frame is not
    /// counted twice. Never asked here, since a browser's frame is never drawn again.
    pub fn draw_again(&mut self) {
        self.runner.again();
    }

    /// Begins a still: the next frame keeps nothing of the frames drawn before (`taa`'s).
    /// Never asked here, since a browser's backend draws no picture to read.
    pub fn still(&mut self) {
        self.runner.still();
    }

    /// Whether the last frame drew a pipeline's first draw of a thing: never said by the
    /// browser's backend, which draws no picture to read (`E0206`).
    pub fn drew_anew(&self) -> bool {
        false
    }
}
