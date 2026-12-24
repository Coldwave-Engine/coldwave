//! Pictures on the WebGPU device (`browser_shelf.h`): those quads are filled with on shelves
//! (`shelf.rs`), those for meshes alone on textures of their own.

use super::{Gfx, Image};
use crate::shelf::{capacity, Class, Pixels};
use crate::{Filter, GfxError, Texels};
#[cfg(feature = "baked")]
use std::ffi::c_void;

impl Gfx {
    /// Puts a picture on the device: `width` by `height` pixels as RGBA bytes, top row
    /// first, sRGB with straight alpha. `filter` is how it is sampled from then on.
    ///
    /// Fails with [`GfxError::BadSize`] for a side of zero or longer than 8192 pixels,
    /// and with [`GfxError::PixelCount`] when `pixels` is not `width * height * 4` bytes.
    pub fn image(&self, width: u32, height: u32, pixels: &[u8], filter: Filter) -> Result<Image, GfxError> {
        let levels: &[&[u8]] = &[pixels];
        Ok(self.images(&[Pixels { width, height, levels, texels: Texels::Rgba8, filter }])?.remove(0))
    }

    /// Puts a picture on the device with its smaller levels: each of `levels` half the
    /// one before, level 0 the whole picture, as [`crate::texels::levels_fit`] checks.
    pub fn texture(
        &self,
        width: u32,
        height: u32,
        levels: &[&[u8]],
        filter: Filter,
    ) -> Result<Image, GfxError> {
        self.packed(width, height, levels, Texels::Rgba8, filter)
    }

    /// Puts pictures on the device for quads to be filled with, each a layer of a shelf
    /// (`shelf.rs`): quads whose pictures share one are one draw call. Handed over together,
    /// those of a class share a shelf made with room for them all. Fails as
    /// [`Gfx::packed`] does, for the first picture that would.
    pub fn images(&self, pictures: &[Pixels<'_>]) -> Result<Vec<Image>, GfxError> {
        let mut out = Vec::with_capacity(pictures.len());
        for (at, pixels) in pictures.iter().enumerate() {
            let class = Class::of(pixels);
            let coming = pictures[at..].iter().filter(|other| Class::of(other) == class).count() as u32;
            // The device's most layers, and a later shelf's room, are the C side's to keep to.
            out.push(self.put(pixels, capacity(&class, coming, 0, (1, u32::MAX)))?);
        }
        Ok(out)
    }

    /// Puts pictures on the device each with its normal map, as the `wgpu` backend's
    /// `Gfx::paired` does: the picture on an even layer of a shelf of pairs and its normal
    /// map on the next (`browser_shelf.h`, told so by the top bits of the room it is given).
    #[cfg(feature = "normals2d")]
    pub fn paired(&self, pairs: &[[Pixels<'_>; 2]]) -> Result<Vec<[Image; 2]>, GfxError> {
        let mut out = Vec::with_capacity(pairs.len());
        let class_of = |pixels: &Pixels<'_>| Class { paired: true, ..Class::of(pixels) };
        for (at, [colour, normal]) in pairs.iter().enumerate() {
            let class = class_of(colour);
            if colour.texels != Texels::Rgba8 || colour.levels.len() != 1 || class_of(normal) != class {
                return Err(GfxError::Unsupported {
                    what: "a normal map of another size or kind than its picture",
                });
            }
            let coming = pairs[at..].iter().filter(|[other, _]| class_of(other) == class).count() as u32;
            let room = capacity(&class, 2 * coming, 0, (2, u32::MAX)) & !1;
            let colour = self.put(colour, room | PAIRED)?;
            out.push([colour, self.put(normal, NORMAL)?]);
        }
        Ok(out)
    }
}

/// In the room a picture is put with: it has a normal map, put next (`browser_shelf.h`).
#[cfg(feature = "normals2d")]
const PAIRED: u32 = 1 << 31;
/// In the room a picture is put with: the normal map of the picture put before it.
#[cfg(feature = "normals2d")]
const NORMAL: u32 = 1 << 30;

impl Image {
    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }
}

/// The second bit of a mesh or sky pipeline's `pictured` (or `half`) for the C: over the
/// view of a game with baked light (`browser_baked.h`); 0 in a program without it.
pub(super) fn baked_bit(mode: &crate::raster::Mode) -> std::ffi::c_int {
    #[cfg(feature = "baked")]
    return std::ffi::c_int::from(mode.baked) << 1;
    #[cfg(not(feature = "baked"))]
    {
        let _ = mode;
        0
    }
}

/// What the device holds of baked light (`browser_baked.h`, `browser_relight.h`): the grid
/// its texture has, whether it traces live light itself (once asked), and the scene it holds
/// for that with the start its grid was made at.
#[cfg(feature = "baked")]
#[derive(Debug, Default)]
pub(super) struct Held {
    pub(super) grid: Option<std::sync::Arc<Vec<u8>>>,
    pub(super) relights: Option<bool>,
    pub(super) scene: crate::relight::Holding,
}

/// A game with baked light's grid (a texel of nothing until it is there) and its size,
/// handed to `hand` for the view groups made from now on (`browser_baked.h`); nothing, an
/// empty grid, for a game with none: the bytes' pointer, alive for the call. Not when the
/// texture has those bytes already (`Held::grid`, as wgpu's `write_baked`): a view group is made again whenever the frame's targets turn,
/// and the grid written then would undo what live light on the card wrote into it.
#[cfg(feature = "baked")]
pub(super) fn grid(held: &mut Held, data: crate::run::Read<'_>, hand: impl FnOnce(*const c_void, [u32; 3])) {
    let bytes = data.baked.filter(|_| data.bakes).map(crate::Baked::shared);
    if bytes.is_some()
        && held.grid.as_ref().zip(bytes.as_ref()).is_some_and(|(a, b)| std::sync::Arc::ptr_eq(a, b))
    {
        return;
    }
    held.grid = bytes;
    if data.bakes {
        let size = data.baked.map_or([1, 1, 1], crate::Baked::size);
        hand(data.baked.map_or(&[0u8; 8][..], |baked| baked.bytes()).as_ptr().cast(), size);
    } else {
        hand(std::ptr::null(), [0, 0, 0]);
    }
}

/// A flat mirror's part says so in its paint's number, whose top bit `paint_group` sets for
/// one (the C side's numbers never reach it); `words.rs` takes it off before the C side.
#[cfg(feature = "mirror")]
impl crate::run::Part for super::Mesh {
    fn mirror(&self) -> bool {
        self.paint >> 31 == 1
    }
}

/// A mesh on the graphics device: its corners and its triangles, two buffers on the C
/// side, or a tiled mesh's levels, two each. Its memory there is freed when it is dropped.
#[derive(Debug)]
pub struct Mesh {
    /// One level for a plain mesh, drawn whole; a tiled mesh's, finest first, a tile at a time.
    pub(super) levels: Vec<Level>,
    /// The bytes of every buffer it has on the device.
    pub(super) held: u64,
    /// Its paint's bind group.
    pub(super) paint: u32,
    /// A painted ground's layers' two atlases (`Paint::own`) by their numbers on the C side,
    /// the second 16 bits up; None for a mesh with none.
    pub(super) own: Option<u32>,
    pub(super) raster: (bool, bool),
    /// Whether its paint is see-through.
    pub(super) blends: bool,
    /// What a rewrite packs its corners and triangles into ([`Gfx::rewrite`]).
    pub(super) packed: Vec<u8>,
    /// Its smoothed normals' buffer and its bytes, for an outline (`outlines.rs`), once
    /// one needs it.
    pub(super) hull: Option<(u32, u64)>,
}

/// One level of a mesh on the device.
#[derive(Debug)]
pub(super) struct Level {
    pub(super) corners: u32,
    pub(super) indices: u32,
    /// How many corners its triangles name: three a triangle.
    pub(super) count: u32,
    /// The bytes of one tile's corners; 0 for a plain mesh, whose triangles name corners
    /// in 32 bits (a tile's in 16).
    pub(super) tile: u64,
    /// The bytes of its corners.
    pub(super) size: u64,
    /// The bytes of its triangles' buffer.
    pub(super) room: u64,
}

impl Mesh {
    /// Its levels, holding `held` bytes, drawn with `paint`, whose bind group is `group`.
    pub(super) fn painted(levels: Vec<Level>, held: u64, group: u32, paint: &crate::Paint<'_>) -> Self {
        let raster = (paint.double_sided, paint.glow_factor[3] > 0.0);
        let own =
            paint.own[0].map(|first| first.picture | paint.own[1].map_or(0, |image| image.picture) << 16);
        Self { levels, held, paint: group, own, raster, blends: paint.blend, packed: Vec::new(), hull: None }
    }

    /// Its paint's bind group as the C side knows it: without a flat mirror's bit.
    pub(super) fn painted_with(&self) -> u32 {
        self.paint & !(1 << 31)
    }

    /// Whether its smoothed normals are on the device, for an outline: [`Gfx::hull`].
    pub fn has_hull(&self) -> bool {
        self.hull.is_some()
    }

    /// How many triangles it has: a tiled mesh, one tile of its finest level.
    pub fn triangles(&self) -> u32 {
        self.levels[0].count / 3
    }

    /// The bytes of every buffer it holds on the device.
    pub fn device_bytes(&self) -> u64 {
        self.held
    }
}
