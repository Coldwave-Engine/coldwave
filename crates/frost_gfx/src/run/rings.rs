//! An outline pass (`Work::Outline`): the alpha of its layers drawn into a target of its
//! own, `pad` pixels wider than the one written on every side and seen by the camera
//! widened as much, so a shape just past the edge keeps its ring; then the ring
//! (`effects/outline.wgsl`) laid over the target written, in the pass's own commands. At
//! strength 0, or with nothing on its layers, it draws nothing and makes nothing.

use super::draws::{draw_quads, Bound};
use super::{BufferUse, Command, Dest, Device, EFFECT_BYTES};
use crate::batch::{Batch, Camera};
use crate::graph::Ring;

/// What one outline pass keeps on the device: the target its layers' alpha is drawn into
/// and its size, its effect's bind group and uniform buffer, and the widened camera's
/// buffer and bind group.
#[derive(Debug)]
struct Kept {
    mask: u32,
    size: (u32, u32),
    group: u32,
    numbers: u32,
    camera: u32,
    uniforms: u32,
}

/// Each outline pass's [`Kept`], by its step, made the first frame it draws.
#[derive(Debug, Default)]
pub(crate) struct Rings {
    kept: Vec<Option<Kept>>,
    /// The commands of the alpha's pass, kept between frames so a frame does not allocate.
    alpha: Vec<Command>,
}

/// The place of an outline's pipeline of quads in the graph's, and the masks' stencils and
/// pipelines (`stencil.rs`): a masked thing's alpha is cut as it is drawn, so its outline
/// is of what is seen of it. Nothing in a program without masks.
#[cfg(feature = "masks")]
pub(super) type Masked<'m> = (usize, &'m mut super::stencil::Masking);
#[cfg(not(feature = "masks"))]
pub(super) type Masked<'m> = std::marker::PhantomData<&'m ()>;

/// One outline pass as a frame draws it.
pub(super) struct Drawn {
    pub(super) at: usize,
    pub(super) from: i32,
    pub(super) to: i32,
    pub(super) ring: Ring,
    /// The threshold and strength this frame.
    pub(super) numbers: [f32; 2],
    /// The size of the target written, and its pixels to a point.
    pub(super) written: (u32, u32),
    pub(super) points: f32,
    /// The quads' pipeline into an 8-bit target and its shapes', and the ring's.
    pub(super) quads: (u32, super::draws::Beside),
    pub(super) pipeline: u32,
}

impl Rings {
    /// Draws the pass's layers' alpha into its own target and adds the ring's commands to
    /// `commands`; returns the draws. Nothing at all when the ring is off or has nothing
    /// to ring.
    pub(super) fn draw<D: Device + ?Sized>(
        &mut self,
        device: &mut D,
        pass: Drawn,
        masked: Masked<'_>,
        (batch, images, meshes): (&Batch<'_>, &[D::Image], &[D::Mesh]),
        (commands, runs, bound): (&mut Vec<Command>, &mut Vec<[u32; 2]>, &Bound),
    ) -> u64 {
        let (start, end) = batch.layers_of(pass.from, pass.to);
        let [threshold, strength] = pass.numbers;
        if start == end || strength.is_nan() || strength <= 0.0 {
            return 0;
        }
        // In the target's pixels, never wider than the ring's arithmetic counts.
        let [ink, rim] = pass.ring.widths.map(|width| (width * pass.points).min(64.0));
        let pad = ink.max(rim).ceil() as u32 + 1;
        let size = (pass.written.0 + 2 * pad, pass.written.1 + 2 * pad);
        if self.kept.len() <= pass.at {
            self.kept.resize_with(pass.at + 1, || None);
        }
        let kept = match self.kept[pass.at].take() {
            Some(kept) if kept.size == size => kept,
            old => {
                if let Some(old) = old {
                    free(device, old);
                }
                let mask = device.target(crate::graph::Format::Rgba8, size.0, size.1, 1, false);
                let numbers = device.buffer(EFFECT_BYTES, BufferUse::Uniform);
                let camera = device.buffer(16, BufferUse::Uniform);
                let uniforms = device.uniforms(camera);
                Kept {
                    mask,
                    size,
                    group: device.effect([mask, mask, mask], numbers),
                    numbers,
                    camera,
                    uniforms,
                }
            }
        };
        // The camera widened by the pad: as many units a pixel, on every side.
        let seen = batch.camera;
        let across = (seen.right - seen.left) / pass.written.0 as f32 * pad as f32;
        let up = (seen.top - seen.bottom) / pass.written.1 as f32 * pad as f32;
        let wide = Camera {
            left: seen.left - across,
            right: seen.right + across,
            bottom: seen.bottom - up,
            top: seen.top + up,
        };
        device.write(kept.camera, &wide.uniform());
        self.alpha.clear();
        let widened = Bound { uniforms: kept.uniforms, camera: wide, size, ..*bound };
        let (quads, mut stencil) = (pass.quads, None);
        #[cfg(feature = "masks")]
        let (widened, quads) = {
            let (at, masking) = masked;
            let plain = (at, crate::graph::Format::Rgba8, quads);
            let drawn = (start..end, batch.quads.len() as u32);
            masking.stencilled(device, (widened, &batch.masks), plain, drawn, &mut stencil)
        };
        let mut seen = crate::shelf::Seen::default();
        seen.see(images.iter().map(D::placed));
        let calls = draw_quads(&mut self.alpha, runs, &widened, &seen, batch.quads, start..end, quads);
        let alpha = (Dest::Target(kept.mask), Some([0.0; 4]));
        #[cfg(not(feature = "masks"))]
        let _ = masked;
        device.pass(
            "outline.alpha",
            alpha.0,
            stencil.take(),
            alpha.1,
            &self.alpha,
            (images, meshes, &seen.sets),
            None,
        );
        let colour = |rgb: u32| rgb as f32;
        let numbers = [
            pass.written.0 as f32,
            pass.written.1 as f32,
            threshold,
            strength,
            ink,
            rim,
            colour(pass.ring.ink),
            colour(pass.ring.rim),
        ];
        let mut bytes = [0; EFFECT_BYTES as usize];
        for (chunk, value) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(numbers) {
            *chunk = value.to_le_bytes();
        }
        device.write(kept.numbers, &bytes);
        commands.push(Command::Pipeline(pass.pipeline));
        commands.push(Command::Effect(kept.group));
        commands.push(Command::Draw { vertices: 3, first: 0, count: 1 });
        self.kept[pass.at] = Some(kept);
        calls + 1
    }

    /// Lets go of everything the passes made.
    pub(super) fn free<D: Device + ?Sized>(self, device: &mut D) {
        for kept in self.kept.into_iter().flatten() {
            free(device, kept);
        }
    }
}

fn free<D: Device + ?Sized>(device: &mut D, kept: Kept) {
    device.free_group(kept.group);
    device.free_group(kept.uniforms);
    device.free_buffer(kept.numbers);
    device.free_buffer(kept.camera);
    device.free_target(kept.mask);
}
