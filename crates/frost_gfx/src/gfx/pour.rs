//! A picture put on the device a part a frame, and a mesh painted with it afterwards.
//!
//! A picture that arrives while a game plays (a finer level of one already drawn, the
//! view ring's work in `frost_remote`) is not written in one call: a level of a 4096
//! picture is 64 MiB, and a frame that copies that much is a frame late. It is poured: a
//! texture nothing binds is made ([`Gfx::pouring`]), each frame writes as many rows of it
//! as the frame's allowance has room for ([`Gfx::pour`]), and only when every level is
//! whole does it become an [`Image`] ([`Gfx::poured`]). So no frame draws a texture half
//! filled, and none copies more than the allowance.
//!
//! The allowance is this file's: [`BYTES`] a frame and [`NANOS`] of it, counted for every
//! picture poured in the frame together and made whole again as each frame is submitted.
//! A picture a tool takes is poured whole (`all`), outside it.
//!
//! A mesh already on the device is then painted again ([`Gfx::repaint`]): its bind group
//! made anew with the new picture, between frames, its corners and triangles untouched.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use super::{shelves, Gfx, Image};
use crate::batch::MeshData;
use crate::mesh::Mesh;
use crate::shelf::Class;
use crate::{Filter, GfxError, Paint, Texels};

/// The most bytes of pictures a frame pours for later frames.
const BYTES: u64 = 4 << 20;
/// The longest a frame spends pouring them, in nanoseconds: half of the two milliseconds a
/// frame gives the view ring, whose other half is the renderer's to work out its wants.
const NANOS: u64 = 1_000_000;
/// The most bytes one write hands the device: the clock is read between writes.
const BAND: u64 = 1 << 19;
/// The most levels a picture has: one of 8192 a side has 14.
const LEVELS: usize = 16;

static WRITTEN: AtomicU64 = AtomicU64::new(0);
static SPENT: AtomicU64 = AtomicU64::new(0);

/// A frame was submitted: the next has its whole allowance.
pub(super) fn frame() {
    WRITTEN.store(0, Ordering::Relaxed);
    SPENT.store(0, Ordering::Relaxed);
}

/// A picture on its way to the device: its texture, which nothing draws with, and how
/// much of each level is written. Dropped unfinished, its memory on the device is freed.
#[derive(Debug)]
pub struct Pouring {
    texture: wgpu::Texture,
    class: Class,
    /// Of each level, the rows written: of pixels, or of blocks.
    rows: [u32; LEVELS],
}

impl Pouring {
    /// A level's size as it is written, the bytes of one of its rows (of pixels, or of
    /// blocks), how many rows it has and how many pixels high a row is.
    fn level(&self, level: u32) -> ([u32; 2], u64, u32, u32) {
        let (width, height) = ((self.class.width >> level).max(1), (self.class.height >> level).max(1));
        let (row, size) = self.class.texels.written(width, height);
        let high = if self.class.texels == Texels::Rgba8 { 1 } else { 4 };
        (size, u64::from(row), size[1] / high, high)
    }

    /// Whether every level is whole.
    pub fn whole(&self) -> bool {
        (0..self.class.levels).all(|level| self.rows[level as usize] == self.level(level).2)
    }
}

impl Drop for Pouring {
    fn drop(&mut self) {
        // Its bytes are counted until an image takes the texture over (`Gfx::poured` leaves
        // none behind: the image's own drop counts them down).
        if self.rows[LEVELS - 1] != u32::MAX {
            super::Held::Texture.take(super::texture_bytes(&self.texture));
        }
    }
}

impl Gfx {
    /// Begins a picture for meshes, `width` by `height` with `levels` levels in `texels`,
    /// each half the one before: a texture with nothing written, which [`Gfx::pour`] fills
    /// and [`Gfx::poured`] makes an [`Image`]. Fails as [`Gfx::packed`] does.
    pub fn pouring(
        &self,
        (width, height): (u32, u32),
        levels: u32,
        texels: Texels,
        filter: Filter,
    ) -> Result<Pouring, GfxError> {
        let wgpu = &self.wgpu;
        let max = wgpu.device.limits().max_texture_dimension_2d;
        if width == 0 || height == 0 || width > max || height > max {
            return Err(GfxError::BadSize { width, height, max });
        }
        let most = 32 - width.max(height).leading_zeros();
        if levels == 0 || levels > most || levels as usize >= LEVELS {
            return Err(GfxError::Graph {
                reason: format!(
                    "a {width} by {height} picture has 1 to {most} levels, and was given {levels}"
                ),
            });
        }
        if !texels.holds(width, height) {
            return Err(GfxError::Graph {
                reason: format!("a {width} by {height} picture is no whole number of 4 by 4 blocks"),
            });
        }
        if texels != Texels::Rgba8 && !self.blocks().any(|had| had == texels) {
            return Err(GfxError::Unsupported { what: "a picture in blocks of this kind" });
        }
        let (texture, class) = shelves::empty(&wgpu.device, (width, height), (levels, texels), filter);
        Ok(Pouring { texture, class, rows: [0; LEVELS] })
    }

    /// Writes more of `level` of `pouring`, whose bytes are `bytes` (the whole level, the
    /// same at every call), from where the last call for that level stopped: as many rows as
    /// the frame's allowance has room for, or with `all` every row left, whatever the
    /// allowance. A frame that has poured nothing yet always writes one row at least. Says
    /// whether the level is whole now. Fails with [`GfxError::PixelCount`] for bytes that
    /// are not the level's.
    pub fn pour(
        &mut self,
        pouring: &mut Pouring,
        level: u32,
        bytes: &[u8],
        all: bool,
    ) -> Result<bool, GfxError> {
        let _span = frost_profile::span("stream.upload");
        let ([width, height], row, rows, high) = pouring.level(level);
        if level >= pouring.class.levels || bytes.len() as u64 != row * u64::from(rows) {
            return Err(GfxError::PixelCount { width, height, bytes: bytes.len() });
        }
        let started = Instant::now();
        let done = &mut pouring.rows[level as usize];
        while *done < rows {
            let (written, spent) = (WRITTEN.load(Ordering::Relaxed), SPENT.load(Ordering::Relaxed));
            let room = match all {
                true => u64::MAX,
                false if spent + started.elapsed().as_nanos() as u64 >= NANOS => 0,
                false => (BYTES.saturating_sub(written) / row).max(u64::from(written == 0)),
            };
            let count = room.min((BAND / row).max(1)).min(u64::from(rows - *done)) as u32;
            if count == 0 {
                break;
            }
            let from = (u64::from(*done) * row) as usize;
            self.wgpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    mip_level: level,
                    origin: wgpu::Origin3d { x: 0, y: *done * high, z: 0 },
                    ..pouring.texture.as_image_copy()
                },
                &bytes[from..from + (u64::from(count) * row) as usize],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row as u32),
                    rows_per_image: None,
                },
                wgpu::Extent3d { width, height: count * high, depth_or_array_layers: 1 },
            );
            *done += count;
            if !all {
                WRITTEN.fetch_add(u64::from(count) * row, Ordering::Relaxed);
            }
            frost_profile::work("picture_bytes", u64::from(count) * row);
        }
        if !all {
            SPENT.fetch_add(started.elapsed().as_nanos() as u64, Ordering::Relaxed);
        }
        Ok(*done == rows)
    }

    /// The picture `pouring` has become, every level whole, for meshes to be painted with.
    /// Fails with [`GfxError::Graph`], and frees it, while a level is not whole.
    pub fn poured(&self, mut pouring: Pouring) -> Result<Image, GfxError> {
        if !pouring.whole() {
            return Err(GfxError::Graph { reason: "a picture was bound before it was whole".to_owned() });
        }
        let wgpu = &self.wgpu;
        let plain = shelves::bound(&wgpu.device, &wgpu.image_layout, &pouring.texture, pouring.class.filter);
        // The image counts its bytes from here on.
        pouring.rows[LEVELS - 1] = u32::MAX;
        frost_profile::work("picture_uploads", 1);
        Ok(Image::plain_only(pouring.class.width, pouring.class.height, plain))
    }

    /// The picture a web page's own browser has read from the file `name`: none here, where
    /// the engine reads every picture itself.
    pub fn read_by_page(&self, _name: &str, _size: (u32, u32), _levels: u32, _colour: bool) -> Option<Image> {
        None
    }

    /// The picture `image`, one a [`Pouring`] became, as it is from its level `level` down: the
    /// same texture on the device, seen from there, so a picture that arrived whole can
    /// sharpen a level at a time. A level it has not is its last.
    pub fn from_level(&self, image: &Image, level: u32) -> Image {
        let wgpu = &self.wgpu;
        let whole = &image.plain(&wgpu.device, &wgpu.queue, &wgpu.image_layout).view;
        let plain = shelves::seen(&wgpu.device, &wgpu.image_layout, whole.texture(), level, Filter::Linear);
        // Each image counts the texture down when it goes.
        super::Held::Texture.add(super::texture_bytes(whole.texture()));
        Image::plain_only((image.width() >> level).max(1), (image.height() >> level).max(1), plain)
    }

    /// Paints `mesh`, already on the device, with `paint` in place of what it was painted
    /// with: `data` is what it was made from. Its corners and triangles stay where they
    /// are; only what binds its pictures is made anew, so a picture that arrived is drawn
    /// with from the next frame on. False, with nothing changed, where the browser makes no
    /// paint: that mesh is put on the device again ([`Gfx::mesh`]).
    pub fn repaint(&mut self, mesh: &mut Mesh, _data: &MeshData, paint: &Paint<'_>) -> bool {
        let _span = frost_profile::span("stream.swap");
        // What a picture cuts out or lets through shows in a shadow kept from before.
        if mesh.raster.1 || mesh.blends {
            self.runner.forget_shadows();
        }
        #[cfg(feature = "mirror")]
        let mirrored = self.runner.mirrored(paint);
        #[cfg(feature = "mirror")]
        let paint = &mirrored;
        mesh.own = self.wgpu.own_group(paint);
        mesh.paint = self.paint_group(paint, mesh.skin.as_ref()).0;
        true
    }
}
