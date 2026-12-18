//! What the engine has asked the graphics device to hold, in bytes: pictures, buffers
//! and the graph's targets, counted as each is made and let go of, and shown on every
//! frame as `frost_profile` levels (`gpu.texture_bytes`, `gpu.buffer_bytes`,
//! `gpu.target_bytes`).
//!
//! These are the sizes asked for (width × height × bytes a pixel × samples, every level,
//! or the bytes of its blocks;
//! a buffer's size), not what the driver holds: it may round up, compress, or keep a
//! picture in memory the processor shares. Counted for every device of the program
//! together. Not counted: the physical sky's data and the one-pixel pictures every
//! device makes once.

use std::sync::atomic::{AtomicU64, Ordering};

static TEXTURES: AtomicU64 = AtomicU64::new(0);
static BUFFERS: AtomicU64 = AtomicU64::new(0);
static TARGETS: AtomicU64 = AtomicU64::new(0);

/// What a kind of thing on the device is counted as.
#[derive(Clone, Copy)]
pub(crate) enum Held {
    /// A picture a game drew with.
    Texture,
    /// A buffer: instances, uniforms, a mesh's corners and triangles.
    Buffer,
    /// A target the graph draws into, or the joints picture.
    Target,
}

impl Held {
    fn counter(self) -> &'static AtomicU64 {
        match self {
            Self::Texture => &TEXTURES,
            Self::Buffer => &BUFFERS,
            Self::Target => &TARGETS,
        }
    }

    /// Counts `bytes` more of this kind.
    pub(crate) fn add(self, bytes: u64) {
        self.counter().fetch_add(bytes, Ordering::Relaxed);
    }

    /// Counts `bytes` fewer of this kind.
    pub(crate) fn take(self, bytes: u64) {
        let counter = self.counter();
        let _ =
            counter.try_update(Ordering::Relaxed, Ordering::Relaxed, |held| Some(held.saturating_sub(bytes)));
    }
}

/// The bytes `texture` was asked to hold: every level, every sample.
pub(crate) fn texture_bytes(texture: &wgpu::Texture) -> u64 {
    let size = texture.size();
    // A depth format has no size to copy by; every one the engine makes is four bytes.
    let pixel = u64::from(texture.format().block_copy_size(None).unwrap_or(4));
    let samples = u64::from(texture.sample_count());
    (0..texture.mip_level_count())
        .map(|level| {
            let (w, h) = ((size.width >> level).max(1), (size.height >> level).max(1));
            let (across, down) = texture.format().block_dimensions();
            let blocks = u64::from(w.div_ceil(across)) * u64::from(h.div_ceil(down));
            blocks * u64::from(size.depth_or_array_layers) * pixel * samples
        })
        .sum()
}

/// Shows what is held now on the frame open: called as each frame is submitted.
pub(crate) fn report() {
    frost_profile::level("gpu.texture_bytes", TEXTURES.load(Ordering::Relaxed));
    frost_profile::level("gpu.buffer_bytes", BUFFERS.load(Ordering::Relaxed));
    frost_profile::level("gpu.target_bytes", TARGETS.load(Ordering::Relaxed));
}

impl Drop for super::Target {
    fn drop(&mut self) {
        Held::Target.take(texture_bytes(&self.texture));
    }
}

impl Drop for crate::mesh::Mesh {
    fn drop(&mut self) {
        Held::Buffer.take(self.device_bytes());
    }
}
