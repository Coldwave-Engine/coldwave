//! The variants of the lit pipelines that cut a masked part by its cutoff (`Mode::mask`,
//! `const MASK` in the module): the only lit modules that can discard a pixel. A graphics
//! card may shade a fragment function that can discard by another road than one that
//! cannot, whether or not a pixel is discarded: on an Apple card the levels of a picture
//! read between neighbouring pixels of two small triangles then differ from one frame to
//! the next of the same draws, in a few hundred pixels of a tree of leaves. So a
//! part with no mask is drawn by a module with no discard in it, and repeats; a masked
//! part with four samples is drawn by coverage, which discards nothing either; and only
//! a masked part with one sample is drawn by these. Made as the first masked mesh is put
//! on the device (the warm list, `warm.rs`), so a game with none builds none and none is
//! made while a frame is drawn; a graph made after its meshes makes them in its first frame.
use super::{Device, Runner};

impl Runner {
    /// Makes the masked variants, once, and puts each among its pipeline's choices, where
    /// `draws.rs` looks for a masked part's: when a masked mesh is put on the device
    /// (`warm.rs`), or for a graph made after it, at its first frame.
    pub(super) fn warm_masks<D: Device + ?Sized>(&mut self, device: &mut D) {
        if self.masked || self.graph.raster.samples > 1 {
            return;
        }
        self.masked = true;
        for (plain, masked) in self.skinned.masks(device, &self.graph.materials, &self.graph.effects) {
            // The plain one is a pipeline's own (both faces) or one of its two by faces.
            let place = self.variants.iter().enumerate().find_map(|(at, (_, choices))| {
                choices[..3].iter().position(|choice| *choice == plain).map(|faces| (at, faces))
            });
            match place {
                Some((at, faces)) => self.variants[at].1[3 + faces] = masked,
                None => self.variants.push((plain, [plain, plain, plain, masked, plain, plain])),
            }
        }
    }
}
