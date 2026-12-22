//! What a quad of a lit layer is to the runs of quads (`batch.rs`, `run/draws.rs`): its
//! run's flag, its instance's word and the pipelines a lit run is drawn by. Only in a
//! program with `lights2d`: without it, not one item here exists and the quads' code is
//! what it was, to the byte (a function never called still moved how a crate compiled).

use crate::batch::{Quad, INSTANCE_BYTES, PIXEL, SHAPES};
use crate::graph::{Format, PipelineKind};

/// Set in a run's image number when its quads are lit ([`Quad::lights`]): the lit quads'
/// pipeline, or with `batch::PIXEL` its pixel-perfect twin.
pub(crate) const LIT: u32 = 1 << 26;

/// [`LIT`] for a lit quad, else 0.
#[inline]
pub(crate) fn lit(quad: &Quad) -> u32 {
    if quad.lights.is_some() {
        LIT
    } else {
        0
    }
}

/// Puts a lit quad's lights in its instance's word after its picture's part, where an unlit
/// quad has how much it is added (`lit.wgsl` reads it as a whole number; a lit quad is never
/// added).
#[inline]
pub(crate) fn word(quad: &Quad, instance: &mut [u8; INSTANCE_BYTES]) {
    // A material's quad is drawn unlit, and keeps how much it is added.
    if let Some(lights) = quad.lights.filter(|_| quad.material == 0) {
        instance[40..44].copy_from_slice(&lights.to_le_bytes());
    }
}

/// How many pixel-perfect twins a kind of quads has beside it: one in a program with `pixel`.
const PIXELS: usize = if cfg!(feature = "pixel") { 1 } else { 0 };
/// Where the lit quads' pipeline is beside one of quads, its pixel-perfect twin after it.
const LITS: usize = 1 + PIXELS;
/// How many pipelines are beside one of quads: the shapes', the pixel one with `pixel`, the
/// lit ones, and last the twin that mixes shelves (`run/draws.rs`'s `Beside`).
pub(crate) const BESIDE: usize = LITS + 1 + PIXELS + 1;
/// What is beside a pipeline of quads (`run/draws.rs`'s `Beside`).
type Beside = [Option<u32>; BESIDE];

/// What is beside the quads' pipeline of `format`: the shapes', the pixel one, the lit ones and
/// the mixing one, by `at` (each kind's pipeline, when the graph made one).
pub(crate) fn beside(format: Format, at: &impl Fn(PipelineKind) -> Option<u32>) -> Beside {
    let mut beside = [None; BESIDE];
    beside[0] = at(PipelineKind::Shapes(format));
    #[cfg(feature = "pixel")]
    {
        beside[1] = at(PipelineKind::Pixel(format));
    }
    for pixel in 0..1 + PIXELS {
        beside[LITS + pixel] = at(PipelineKind::Lit(format, pixel == 1));
    }
    beside[BESIDE - 1] = at(PipelineKind::Mixed(format));
    beside
}

/// What is beside a pipeline of quads that has no lit twins (a mask's stencilled ones): its
/// shapes', pixel and mixing pipelines, in their places.
#[cfg(feature = "masks")]
pub(crate) fn unlit(beside: [Option<u32>; 2 + PIXELS]) -> Beside {
    let mut all = [None; BESIDE];
    all[..1 + PIXELS].copy_from_slice(&beside[..1 + PIXELS]);
    all[BESIDE - 1] = beside[1 + PIXELS];
    all
}

/// A run as `run/draws.rs` draws it: a lit one (`LIT` in its image number) without its lit and
/// pixel flags and with the lit quads' pipeline (their pixel-perfect twin for a `PIXEL` one) for
/// `pipeline`; any other as it is (the shapes' run, `SHAPES`, has every bit).
#[inline]
pub(crate) fn run(image: u32, pipeline: u32, beside: &Beside) -> (u32, u32) {
    if image == SHAPES || image & LIT == 0 {
        return (image, pipeline);
    }
    let pixel = usize::from(image & PIXEL != 0);
    (image & !(LIT | PIXEL), beside[LITS + pixel].unwrap_or(pipeline))
}
