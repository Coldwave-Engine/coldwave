//! Masks (`Mask` in `frost_render`): runs of a batch's quads drawn only where other quads,
//! the masks', cut the stencil. Before a run, each of its masks not cut already is cut in:
//! where the stencil is as deep as the masks above it and the mask's picture has half its
//! alpha or more (`mask.wgsl`), it is made one deeper. The run is drawn where the stencil
//! is as deep as its masks; and a mask the next run is not in is taken out again, one less
//! where it is that deep. So between runs the stencil is all 0, every other quad is drawn
//! where it is 0 (everywhere), and a mask in a mask shows what is in both. A pass of layers
//! draws with a stencil, and with pipelines that test it, only when a run of its quads is
//! in a mask: a game with none makes no stencil and no such pipeline.

use crate::batch::Quad;
#[cfg(feature = "masks")]
use crate::{batch::INSTANCE_BYTES, run::Command};

/// A frame's masks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Masks<'a> {
    /// The quads that cut, each mask's one after another. They are never drawn as quads.
    pub quads: &'a [Quad],
    /// Each mask's quads in `quads`: from and to.
    pub cuts: &'a [[u32; 2]],
    /// The masks of each run, outermost first, as places in `cuts`, one run's after another.
    pub chains: &'a [u32],
    /// The runs of the batch's quads drawn in masks: from and to, and their masks' places in
    /// `chains`, from and to. In drawing order, apart, and never empty.
    pub runs: &'a [[u32; 4]],
}

#[cfg(feature = "masks")]
impl Masks<'_> {
    /// Whether a run of the quads in `range` is in a mask.
    pub(crate) fn any_in(&self, range: &std::ops::Range<usize>) -> bool {
        self.runs.iter().any(|[from, to, ..]| (*to as usize) > range.start && (*from as usize) < range.end)
    }

    /// The masks the quad at `at` is in, outermost first.
    pub fn chain(&self, at: usize) -> &[u32] {
        let run = self.runs.iter().find(|[from, to, ..]| (*from as usize) <= at && at < *to as usize);
        run.map_or(&[], |[_, _, start, end]| &self.chains[*start as usize..*end as usize])
    }

    /// Where the quads after `at` go into another set of masks, up to `end`.
    pub(crate) fn next_change(&self, at: usize, end: usize) -> usize {
        let edges = self.runs.iter().flat_map(|[from, to, ..]| [*from as usize, *to as usize]);
        edges.filter(|edge| *edge > at).min().unwrap_or(end).min(end)
    }
}

/// What a pass draws masks with: the frame's masks, the pipelines that cut and take a cut
/// away (each a pixel-perfect game's world's beside it, `pixel_mask.wgsl`, or the same
/// again), and where the masks' quads begin in the instance buffer (after the batch's).
#[cfg(feature = "masks")]
#[derive(Clone, Copy)]
pub(crate) struct Cutting<'a> {
    pub(crate) masks: &'a Masks<'a>,
    pub(crate) cut: [u32; 2],
    pub(crate) uncut: [u32; 2],
    pub(crate) first: u32,
}

#[cfg(feature = "masks")]
impl Cutting<'_> {
    /// Adds to `commands` those that take the stencil from the masks `from` to the masks
    /// `to`: the masks of `from` not in `to` taken out, the deepest first, then those of `to`
    /// cut in, and the reference set to how deep `to` is. Returns the draws.
    pub(crate) fn go(&self, commands: &mut Vec<Command>, from: &[u32], to: &[u32], images: &[u32]) -> u64 {
        let common = from.iter().zip(to).take_while(|(a, b)| a == b).count();
        let mut calls = 0;
        for level in (common..from.len()).rev() {
            calls += self.draw(commands, self.uncut, level as u32 + 1, from[level], images);
        }
        for (level, mask) in to.iter().enumerate().skip(common) {
            calls += self.draw(commands, self.cut, level as u32, *mask, images);
        }
        commands.push(Command::Stencil(to.len() as u32));
        calls
    }

    /// The quads of the mask at `mask` in `cuts`, drawn with `pipelines` (the plain one,
    /// and the pixel one for a quad drawn as at the frame's pixels) where the stencil is
    /// `level`.
    fn draw(
        &self,
        commands: &mut Vec<Command>,
        pipelines: [u32; 2],
        level: u32,
        mask: u32,
        images: &[u32],
    ) -> u64 {
        commands.push(Command::Stencil(level));
        let [from, to] = self.masks.cuts[mask as usize];
        let (mut calls, mut at, mut bound) = (0, from, None);
        while at < to {
            #[cfg(feature = "pixel")]
            let pixel = |quad: &Quad| usize::from(quad.pixel);
            #[cfg(not(feature = "pixel"))]
            let pixel = |_: &Quad| 0;
            let image = |quad: &Quad| {
                let first = quad.image.and_then(|at| images.get(at as usize)).copied();
                first.filter(|at| *at != crate::shelf::NONE).map_or(0, |at| at + 1)
            };
            let way = |quad: &Quad| (image(quad), pixel(quad));
            let first = way(&self.masks.quads[at as usize]);
            let count =
                self.masks.quads[at as usize..to as usize].iter().take_while(|q| way(q) == first).count();
            if bound != Some(pipelines[first.1]) {
                bound = Some(pipelines[first.1]);
                commands.push(Command::Pipeline(pipelines[first.1]));
            }
            let first = first.0;
            commands.push(Command::Image(first));
            commands.push(Command::Draw { vertices: 4, first: self.first + at, count: count as u32 });
            at += count as u32;
            calls += 1;
        }
        calls
    }
}

/// Appends the masks' quads to the instance buffer's bytes `out`, after the batch's.
#[cfg(feature = "masks")]
pub(crate) fn pack(masks: &Masks, words: &[u32], out: &mut Vec<u8>) {
    out.reserve(masks.quads.len() * INSTANCE_BYTES);
    for quad in masks.quads {
        crate::batch::packed(quad, 0.0, words, out);
    }
}

/// The depth and stencil of a quads' pipeline that meets a mask's stencil (`stencil` 1
/// tests it, 2 cuts, 3 takes a cut away; 0: none), as `browser_mask.h` makes it.
#[cfg(all(feature = "wgpu", feature = "masks"))]
pub(crate) fn state(stencil: u32) -> Option<wgpu::DepthStencilState> {
    let pass_op = match stencil {
        0 => return None,
        2 => wgpu::StencilOperation::IncrementClamp,
        3 => wgpu::StencilOperation::DecrementClamp,
        _ => wgpu::StencilOperation::Keep,
    };
    let face = wgpu::StencilFaceState {
        compare: wgpu::CompareFunction::Equal,
        fail_op: wgpu::StencilOperation::Keep,
        depth_fail_op: wgpu::StencilOperation::Keep,
        pass_op,
    };
    Some(wgpu::DepthStencilState {
        format: wgpu::TextureFormat::Depth24PlusStencil8,
        depth_write_enabled: Some(false),
        depth_compare: Some(wgpu::CompareFunction::Always),
        stencil: wgpu::StencilState { front: face, back: face, read_mask: 0xff, write_mask: 0xff },
        bias: wgpu::DepthBiasState::default(),
    })
}

/// Whether a target's format is a mask's stencil: never in a program without masks.
#[cfg(feature = "masks")]
pub(crate) fn stencil(format: crate::graph::Format) -> bool {
    format == crate::graph::Format::Stencil
}
#[cfg(not(feature = "masks"))]
pub(crate) fn stencil(_: crate::graph::Format) -> bool {
    false
}
