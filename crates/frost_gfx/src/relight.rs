//! Live light on the card (`[render.baked] live`): what a frame hands the device so it traces
//! the grid's probes again itself (`relight.wgsl`), where the backend has compute (wgpu off
//! WebGL2, `gfx/relight.rs`; the browser's WebGPU, `browser_relight.h`). The words are made by
//! `frost_render`'s `bake/card.rs` from the bake's own tree, light tree and grid, and laid
//! out here, the one place the shader's numbers are written in Rust.
//!
//! The device keeps the grid as twenty floats a probe (red, green, blue `[a, bx, by, bz]`,
//! then its eight shares of the sky) beside the texture: it starts from [`Relit::first`],
//! again whenever [`Relit::start`] changes (the world went back), and each step of the job
//! is traced against the grid as that step began, then settled into both.

use std::sync::Arc;

use crate::{Baked, Probe};

/// The shader every backend with compute runs, as a program carries it.
pub const SHADER: &str =
    crate::shipped::shipped!(concat!(include_str!("relight.wgsl"), include_str!("relight_land.wgsl")));

/// Words of the scene's head: where each part starts (`S_` in the shader).
pub mod scene {
    /// The still meshes' tree: nodes, eight words each (low corner, high corner, first
    /// child or triangle, how many triangles).
    pub const NODES: usize = 0;
    /// Its triangles in the tree's order, ten words each (three corners, the triangle).
    pub const TRIS: usize = 1;
    /// Each still triangle's record, [`INFO`] words: normal, surface, leaf, corners.
    pub const INFO_AT: usize = 2;
    /// The surfaces, seven words each: colour, glow, both sides lit.
    pub const SURFACES: usize = 3;
    /// The light tree's nodes, sixteen words each.
    pub const GLOW: usize = 4;
    /// How many nodes the light tree has: 0, nothing glows.
    pub const GLOWS: usize = 5;
    /// The light tree's leaves: triangle and area, two words each.
    pub const GLOW_TRIS: usize = 6;
    /// Each probe's round of the closed fill: 0 open, 1 to 4 filled in that round, 5 never.
    pub const LEVELS: usize = 7;
    /// The closed probes the fill reaches, by round.
    pub const CLOSED: usize = 8;
    /// Where each round's closed probes start in that list, and where the last ends: five.
    pub const LEVEL_AT: usize = 9;
    /// Where every probe's faces start ([`crate::Faces`], four floats a way, in the
    /// order of the probes), 0 for a bake without visibility.
    pub const FACES: usize = 14;
    /// Where the four words about the ground and what stands on it are (`relight_land.wgsl`):
    /// where the ground starts (0 for none), the tree of what stands, its places, how many.
    /// 0 in a scene with neither.
    pub const OUTDOORS: usize = 15;
    /// Words of the head.
    pub const HEAD: usize = 16;
    /// Words of a still triangle's record.
    pub const INFO: usize = 14;
}

/// Words of the frame's head (`F_` in the shader).
pub mod frame {
    /// The light that is everywhere.
    pub const AMBIENT: usize = 0;
    /// The way the sun shines.
    pub const SUN: usize = 3;
    /// The sun's colour times its energy.
    pub const SUN_COLOR: usize = 6;
    /// How many point and spot lights.
    pub const LIGHTS: usize = 9;
    /// How many rays a probe sends.
    pub const RAYS: usize = 10;
    /// How many points a probe draws on the glowing surfaces.
    pub const GLOWS: usize = 11;
    /// How many grids.
    pub const GRIDS: usize = 12;
    /// How many moving things.
    pub const INSTANCES: usize = 13;
    /// Texels a slab of the texture is tall.
    pub const SLAB: usize = 14;
    /// 1 where there is a sky, whose blended harmonics are at [`SH`].
    pub const SKY: usize = 15;
    /// What the sky and the light that is everywhere give each way with nothing in the way:
    /// what a probe's shares are of.
    pub const WHOLE: usize = 16;
    /// The sky's nine harmonics, red, green and blue each.
    pub const SH: usize = 22;
    /// Where the lights start, [`LIGHT`] words each.
    pub const LIGHTS_AT: usize = 49;
    /// The rays: a way and the light the sky gives along it, six words each.
    pub const RAYS_AT: usize = 50;
    /// The points of the sequence drawn on the glowing surfaces, three words each.
    pub const GLOWS_AT: usize = 51;
    /// Where the moving things start, [`INSTANCE`] words each.
    pub const INSTANCES_AT: usize = 52;
    /// Where each ray's depth in leaves starts, a word a ray; 0 in a scene with no ground.
    pub const STOPS_AT: usize = 53;
    /// Where the eye is that the grids stand round, three words; 0 for grids that stand still.
    pub const EYE_AT: usize = 54;
    /// Each grid's head, [`HEAD`] words: corner, spacing, counts, first probe, depth, and how
    /// far along each way the probe at its corner is kept among its own.
    pub const HEADS: usize = 56;
    /// Words of a grid's head.
    pub const HEAD: usize = 12;
    /// Words of the head and the grids' heads.
    pub const START: usize = HEADS + HEAD * (1 + crate::BAKED_BOXES);
    /// A point or spot light: place, range, colour, cone or not, aim, inner, outer, and how
    /// far short of it a ray towards it stops.
    pub const LIGHT: usize = 14;
    /// A moving thing: its world-to-own and own-to-world rows, its shape's tree (nodes,
    /// triangles), its surface.
    pub const INSTANCE: usize = 33;
}

/// Words of a step: how many probes, then four words each (the probe, the shift of its
/// points on the glowing surfaces). A step of light round the eye says in its head what is done
/// with its probes, of which grid, and how many there are, and has eight words a probe: where
/// it sees from too (`frost_render`'s `bake/round.rs`).
pub const STEP_HEAD: usize = 4;
/// Floats a probe in the grid the device keeps.
pub const PROBE: usize = 20;

/// One frame's live light for the card: the scene (the same `Arc` frame after frame, made
/// again only when a moving thing brings a new shape), the frame's light and moving things,
/// and the probes of each step since the last frame, in order.
#[derive(Clone, Debug)]
pub struct Relit {
    /// The scene's words ([`scene`]): its trees, triangles, surfaces, light tree and fill.
    pub scene: Arc<Vec<u32>>,
    /// The frame's words ([`frame`]): its light, rays, grids and moving things.
    pub frame: Vec<u32>,
    /// Each step's words, in order: [`STEP_HEAD`], then four a probe.
    pub steps: Vec<Vec<u32>>,
    /// The bake the grid starts from.
    pub first: Arc<Baked>,
    /// How many times it started from it: another number, the device starts again.
    pub start: u32,
    /// The reflection probes traced again whole on the processor since the last job: the
    /// depth of each one's slice of the texture and its texels ([`Baked::reflection_slice`]).
    pub mirrors: Vec<(u32, Vec<u8>)>,
}

impl Relit {
    /// The grid as the device starts it: every grid's probes, twenty floats each.
    pub fn first_grid(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.first.probes() * PROBE);
        for probe in self.first.grids.iter().flat_map(|grid| grid.probes.iter()) {
            probe.sh.iter().for_each(|c| out.extend(c));
            out.extend(probe.sky);
        }
        out
    }
}

/// The grid of `first` as a device that traces it has it now: `floats` ([`Relit::first_grid`]'s
/// order, what `Gfx::relit_grid` reads back) in place of each probe's numbers, held as the
/// texture the lit pass reads holds them.
pub fn traced(first: &Baked, floats: &[f32]) -> Baked {
    let mut baked = first.clone();
    let places =
        first.grids.iter().enumerate().flat_map(|(g, grid)| (0..grid.probes.len()).map(move |i| (g, i)));
    let probes: Vec<(usize, usize, Probe)> = places
        .zip(floats.as_chunks::<PROBE>().0)
        .map(|((g, i), f)| {
            let sh = std::array::from_fn(|c| std::array::from_fn(|k| f[4 * c + k]));
            (g, i, Probe { sh, sky: std::array::from_fn(|k| f[12 + k]), open: true })
        })
        .collect();
    baked.set_probes(&probes);
    baked
}

/// The scene a device holds for live light, and the start its grid was made at.
#[cfg(not(feature = "wgpu"))]
pub(crate) type Holding = Option<(Arc<Vec<u32>>, u32)>;

/// `words` as the device's bytes.
pub(crate) fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// The steps of a job one after another, each at an offset of `align` bytes (where the
/// device can bind a buffer from): the bytes, and each step's offset, size and probes.
pub(crate) fn laid(steps: &[Vec<u32>], align: u64) -> (Vec<u8>, Vec<(u64, u64, u32)>) {
    let mut all = Vec::new();
    let mut at = Vec::with_capacity(steps.len());
    for step in steps {
        let offset = (all.len() as u64).div_ceil(align) * align;
        all.resize(offset as usize, 0u8);
        at.push((offset, (step.len() as u64 * 4).max(16), step.first().copied().unwrap_or(0)));
        all.extend(bytes(step));
    }
    // The last step's binding is at least 16 bytes long.
    all.resize(all.len() + 16, 0);
    (all, at)
}

#[cfg(all(test, feature = "wgpu"))]
mod tests {
    #[test]
    fn the_shader_is_valid_wgsl() {
        let module = naga::front::wgsl::parse_str(super::SHADER).expect("parses");
        let mut validator = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        );
        validator.validate(&module).expect("validates");
    }

    /// Chrome's compiler refuses two constants naga takes: a decimal number past `f32::MAX`
    /// that naga rounds down (`3.4028235e38`), and a NaN (`bitcast<f32>(NONE)`); each left the
    /// page drawing the bake with no live light. The web test `live` compiles the whole shader
    /// there; this holds the two cases where no browser is.
    #[test]
    fn every_number_in_the_shader_is_one_chrome_takes() {
        let numbers =
            super::SHADER.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '+'));
        for number in
            numbers.filter(|word| word.contains('e') && word.starts_with(|c: char| c.is_ascii_digit()))
        {
            if let Ok(value) = number.trim_end_matches('f').parse::<f64>() {
                assert!(value.abs() <= f64::from(f32::MAX), "{number} is past what an f32 holds");
            }
        }
        assert!(!super::SHADER.contains("bitcast<f32>(NONE)"), "a constant NaN");
    }
}
