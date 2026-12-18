//! 2D normal maps on `wgpu` (the `normals2d` feature): a picture and its normal map put on
//! a shelf of pairs (`shelf.rs`'s `Class::paired`), the picture at an even layer and its
//! normal map at the next, where the lit quads read it (`normals2d.wgsl`).

use crate::shelf::Pixels;
use crate::{Gfx, GfxError, Image, Texels};

impl Gfx {
    /// Puts pictures on the device each with its normal map, `[picture, normal map]`, the
    /// two of one size, RGBA bytes of one level: each picture on a layer of a shelf of pairs,
    /// as [`Gfx::images`] puts one, and its normal map on the next, where a lit quad of the
    /// picture reads it. The images, the picture's first; quads are given the picture's.
    pub fn paired(&self, pairs: &[[Pixels<'_>; 2]]) -> Result<Vec<[Image; 2]>, GfxError> {
        if pairs.iter().flatten().any(|pixels| pixels.texels != Texels::Rgba8 || pixels.levels.len() != 1) {
            return Err(GfxError::Unsupported {
                what: "a normal map beside a picture of more than RGBA bytes",
            });
        }
        let wgpu = &self.wgpu;
        wgpu.shelves.borrow_mut().put_pairs(&wgpu.device, &wgpu.queue, pairs)
    }
}
