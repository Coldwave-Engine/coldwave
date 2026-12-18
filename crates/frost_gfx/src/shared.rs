//! Frames handed to another program on this machine with no copy through memory
//! (`frame.show`): three pictures the graphics card and the system share, the
//! frame copied into the next of them on the card, and the other program (the editor)
//! shows one as it is. Nothing is read back, written as a PNG or sent but the answer.
//!
//! The card is not waited for: each call copies this frame and answers the picture of
//! the call before, which the card finished long since (a frame of the editor's later),
//! so the answer costs the copy's submission and no wait. The first call after the
//! pictures are made has no picture before it and waits for its own. With three, the one
//! written is never the one the other program was just told, nor the one it showed before.
//!
//! The pictures themselves are the system's, made in `iosurface.rs`: the one file that may
//! do so. Elsewhere than macOS [`Gfx::share`] refuses with [`GfxError::Shared`].

use crate::error::GfxError;
use crate::gfx::{Gfx, Target};
use crate::iosurface::{self, Picture};

/// How many pictures are shared: one written, one shown, one the other program may still
/// be putting on the screen.
const PICTURES: usize = 3;

/// The pictures shared with another program, of one size, and what is on its way to them.
#[derive(Debug)]
pub struct Shared {
    width: u32,
    height: u32,
    pictures: Vec<Picture>,
    next: usize,
    /// The picture copied into last and its submission, which the next call shows.
    waiting: Option<(usize, wgpu::SubmissionIndex)>,
}

/// Which shared picture to show, and whether it is the frame just drawn or the one before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The index of the picture in [`Shared::ids`].
    pub index: usize,
    /// True when it holds the frame drawn for this call (the first after the pictures were
    /// made); false when it holds the frame of the call before.
    pub now: bool,
}

impl Shared {
    /// The pictures' size in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// The ids another program finds the pictures by (`IOSurfaceLookup`), in the order
    /// [`Shown::index`] counts them.
    pub fn ids(&self) -> Vec<u32> {
        self.pictures.iter().map(|picture| picture.id).collect()
    }
}

impl Gfx {
    /// Makes the pictures `width` by `height` (8-bit RGBA, rows from the top) that another
    /// program on this machine can show. Fails with [`GfxError::Shared`] elsewhere than
    /// macOS or on a device that is not Metal's, and with [`GfxError::BadSize`] for a side
    /// the device cannot make.
    pub fn share(&self, width: u32, height: u32) -> Result<Shared, GfxError> {
        let max = self.wgpu.device.limits().max_texture_dimension_2d;
        if width == 0 || height == 0 || width > max || height > max {
            return Err(GfxError::BadSize { width, height, max });
        }
        let pictures = (0..PICTURES)
            .map(|_| iosurface::picture(&self.wgpu.device, width, height))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Shared { width, height, pictures, next: 0, waiting: None })
    }

    /// Copies `target` into the next of the shared pictures on the card and says which
    /// picture to show: the one the call before copied into, which the card has finished,
    /// or this one, waited for, when there was none before. The target and the pictures
    /// are of one size ([`GfxError::BadSize`] otherwise).
    pub fn show_shared(&self, target: &Target, shared: &mut Shared) -> Result<Shown, GfxError> {
        if (target.width, target.height) != shared.size() {
            let max = self.wgpu.device.limits().max_texture_dimension_2d;
            return Err(GfxError::BadSize { width: target.width, height: target.height, max });
        }
        let index = shared.next;
        shared.next = (index + 1) % shared.pictures.len();
        let mut encoder = self
            .wgpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("shared") });
        encoder.copy_texture_to_texture(
            target.texture.as_image_copy(),
            shared.pictures[index].texture.as_image_copy(),
            wgpu::Extent3d { width: target.width, height: target.height, depth_or_array_layers: 1 },
        );
        let submitted = self.wgpu.queue.submit([encoder.finish()]);
        let (shown, now) = match shared.waiting.replace((index, submitted.clone())) {
            Some(before) => (before, false),
            None => ((index, submitted), true),
        };
        self.wgpu
            .device
            .poll(wgpu::PollType::Wait { submission_index: Some(shown.1), timeout: None })
            .map_err(|error| GfxError::Shared { reason: error.to_string() })?;
        Ok(Shown { index: shown.0, now })
    }
}
