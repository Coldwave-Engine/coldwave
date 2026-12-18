//! A pass of layers that draws a run of quads in a mask (`masks.rs`): its stencil, and the
//! pipelines that test and cut it, made the first time a frame has one.

use super::draws::{Beside, Bound};
use super::{Device, Format, PipelineKind};
use crate::masks::{Cutting, Masks};

/// What masks have made on the device: each pipeline of quads' twins that meet a stencil
/// (quads, shapes, pixel, cut, take away, and the last two at the frame's pixels), by the
/// place of the pipeline; and the stencils,
/// each with its size: the frame's, and an outline pass's wider one (`rings.rs`).
#[derive(Debug, Default)]
pub(crate) struct Masking {
    twins: Vec<Option<[Option<u32>; 8]>>,
    stencils: Vec<(u32, (u32, u32))>,
}

/// Stencils kept at once: a frame's passes draw at two sizes at most (the frame's, an
/// outline's padded one); one of a third size takes the place of the oldest.
const KEPT: usize = 2;

impl Masking {
    pub(crate) fn free<D: Device + ?Sized>(&mut self, device: &mut D) {
        for (target, _) in self.stencils.drain(..) {
            device.free_target(target);
        }
    }

    /// For a pass that draws `range` of the quads with the pipelines `plain` (of the format
    /// and at the place `at`) into a target of `size`: the pipelines it draws them with,
    /// the bound with its masks when a run of them is in one; and that pass's stencil, in
    /// `stencil`.
    /// Without a mask, the pass as ever.
    pub(super) fn stencilled<'a, D: Device + ?Sized>(
        &mut self,
        device: &mut D,
        (bound, masks): (Bound<'a>, &'a Masks<'a>),
        (at, format, plain): (usize, Format, (u32, Beside)),
        (range, first): (std::ops::Range<usize>, u32),
        stencil: &mut Option<(u32, bool)>,
    ) -> (Bound<'a>, (u32, Beside)) {
        if !masks.any_in(&range) {
            return (bound, plain);
        }
        if self.twins.len() <= at {
            self.twins.resize(at + 1, None);
        }
        let pixel = plain.1.get(1).is_some_and(Option::is_some);
        let mixing = plain.1[super::draws::MIXING].is_some();
        let wanted = [true, plain.1[0].is_some(), pixel, true, true, pixel, pixel, mixing];
        let twins = *self.twins[at].get_or_insert_with(|| {
            let mut made = [None; 8];
            for (which, slot) in made.iter_mut().enumerate().filter(|(which, _)| wanted[*which]) {
                let kind = PipelineKind::Masked(format, which as u32);
                *slot = device.pipeline(&kind, &[], &[], crate::raster::Mode::default()).ok();
            }
            made
        });
        let [Some(quads), shapes, pixel, Some(cut), Some(uncut), pixel_cut, pixel_uncut, mixed] = twins
        else {
            return (bound, plain);
        };
        let (cut, uncut) = ([cut, pixel_cut.unwrap_or(cut)], [uncut, pixel_uncut.unwrap_or(uncut)]);
        let size = bound.size;
        let target = match self.stencils.iter().find(|(_, made)| *made == size) {
            Some((target, _)) => *target,
            None => {
                if self.stencils.len() == KEPT {
                    device.free_target(self.stencils.remove(0).0);
                }
                let target = device.target(Format::Stencil, size.0, size.1, 1, false);
                self.stencils.push((target, size));
                target
            }
        };
        let cutting = Some(Cutting { masks, cut, uncut, first });
        *stencil = Some((target, true));
        #[cfg(feature = "pixel")]
        let beside = [shapes, pixel, mixed];
        #[cfg(not(feature = "pixel"))]
        let beside = {
            let _ = pixel;
            [shapes, mixed]
        };
        #[cfg(feature = "lights2d")]
        let beside = crate::lights::unlit(beside);
        (Bound { cutting, ..bound }, (quads, beside))
    }
}
