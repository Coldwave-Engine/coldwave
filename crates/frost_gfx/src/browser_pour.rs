//! A picture put on the device level by level, and a mesh painted with it afterwards: the
//! WebGPU side of what `gfx/pour.rs` is on a `wgpu` device, with the same calls.
//!
//! A page's frame has no allowance yet: a level poured is kept here until every level has
//! come, and the picture is then made in one call, as [`Gfx::packed`] makes it. The view
//! ring takes its turns within the frame on the web for now (`frost_remote`'s `ring`), so
//! nothing here is spread over frames.

use super::{Gfx, Image, Mesh};
use crate::batch::MeshData;
use crate::run::Device;
use crate::shelf::Pixels;
use crate::{Filter, GfxError, Paint, Texels};

/// A picture on its way to the device: its size and each level's bytes as they came.
#[derive(Debug)]
pub struct Pouring {
    size: (u32, u32),
    texels: Texels,
    filter: Filter,
    levels: Vec<Option<Vec<u8>>>,
}

impl Pouring {
    /// Whether every level has come.
    pub fn whole(&self) -> bool {
        self.levels.iter().all(Option::is_some)
    }
}

impl Gfx {
    /// Begins a picture for meshes, as the `wgpu` backend's `Gfx::pouring` does.
    pub fn pouring(
        &self,
        (width, height): (u32, u32),
        levels: u32,
        texels: Texels,
        filter: Filter,
    ) -> Result<Pouring, GfxError> {
        let most = 32 - width.max(height).leading_zeros();
        if width == 0 || height == 0 || levels == 0 || levels > most || !texels.holds(width, height) {
            return Err(GfxError::BadSize { width, height, max: super::MAX_SIDE });
        }
        Ok(Pouring { size: (width, height), texels, filter, levels: vec![None; levels as usize] })
    }

    /// Keeps `level` of `pouring`, the whole of it at once whatever `all` says: true.
    pub fn pour(
        &mut self,
        pouring: &mut Pouring,
        level: u32,
        bytes: &[u8],
        _all: bool,
    ) -> Result<bool, GfxError> {
        let (width, height) = ((pouring.size.0 >> level).max(1), (pouring.size.1 >> level).max(1));
        let slot = pouring.levels.get_mut(level as usize);
        let Some(slot) = slot.filter(|_| pouring.texels.bytes(width, height) == bytes.len() as u64) else {
            return Err(GfxError::PixelCount { width, height, bytes: bytes.len() });
        };
        *slot = Some(bytes.to_vec());
        Ok(true)
    }

    /// The picture `pouring` has become, once every level has come.
    pub fn poured(&self, pouring: Pouring) -> Result<Image, GfxError> {
        if !pouring.whole() {
            return Err(GfxError::Graph { reason: "a picture was bound before it was whole".to_owned() });
        }
        let levels: Vec<&[u8]> = pouring.levels.iter().flatten().map(Vec::as_slice).collect();
        let (width, height) = pouring.size;
        let pixels =
            Pixels { width, height, levels: &levels, texels: pouring.texels, filter: pouring.filter };
        self.put(&pixels, 0)
    }

    /// The picture for meshes the page's own browser has read from the game's JPEG in the file
    /// `name` (`frost.pictures` in `web/index.html`), taken from the page: it goes to the card
    /// past the program's memory, and its smaller levels are made there as the cook makes them,
    /// to within a level (`browser_page.h`). None when the page has none of that size.
    pub fn read_by_page(
        &self,
        name: &str,
        (width, height): (u32, u32),
        levels: u32,
        colour: bool,
    ) -> Option<Image> {
        #[cfg(all(feature = "3d", feature = "jpeg"))]
        {
            let (name, mut of) = (std::ffi::CString::new(name).ok()?, [width, height, 0, 0, 0]);
            let picture = Gfx::page_image(&name, &mut of, levels, colour, crate::stage::HALVE);
            (picture > 0).then_some(Image { picture, placed: (of[3], of[4], levels > 1), width, height })
        }
        #[cfg(not(all(feature = "3d", feature = "jpeg")))]
        {
            let _ = (name, width, height, levels, colour);
            None
        }
    }

    /// Paints `mesh` with `paint` in place of what it was painted with, as the `wgpu`
    /// backend's `Gfx::repaint` does (the joints of a skinned mesh's corners, `data`'s, go
    /// with it again): false where the browser makes no paint, with nothing changed.
    pub fn repaint(&mut self, mesh: &mut Mesh, data: &MeshData, paint: &Paint<'_>) -> bool {
        if mesh.raster.1 || mesh.blends {
            self.runner.forget_shadows();
        }
        #[cfg(feature = "mirror")]
        let paint = &self.runner.mirrored(paint);
        let skin = crate::skin::corner_texels(data);
        let Ok(group) = super::paint_group(paint, self.browser.file_samplers, skin.as_ref()) else {
            return false;
        };
        self.browser.free_group(mesh.painted_with());
        mesh.paint = group;
        mesh.own =
            paint.own[0].map(|first| first.picture | paint.own[1].map_or(0, |image| image.picture) << 16);
        true
    }
}
