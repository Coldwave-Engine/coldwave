//! What a pass of lit meshes draws with: whether it reads ambient occlusion, a flat
//! mirror and screen-space reflections, and whether it draws a mirror ([`Lit`]).

use super::Work;
#[cfg(feature = "mirror")]
use super::{Format, Graph, MaterialSpec, PassSpec, PipelineKind, GROUND, GROUND_PLAIN, OCCLUSION};

/// What a pipeline of lit meshes reads besides the frame's light, and what it is drawn for:
/// in a program with a flat mirror (the `mirror` feature), whether it reads ambient
/// occlusion, whether it reads a mirror or traces reflections, and whether it draws a mirror.
#[cfg(feature = "mirror")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Lit {
    /// It reads ambient occlusion ([`Graph::occluded`]).
    pub occlusion: bool,
    /// It reads a mirror's target ([`Graph::mirrored`]) as group 3: the parts painted with
    /// the mirror's materials add what the mirror shows to their light
    /// (`shaders/mirror.wgsl`). Never a material with pictures of its own, which are group 3.
    pub mirror: bool,
    /// It draws into a mirror's target ([`Work::Mirror`]): with one sample, whatever the
    /// frame's.
    pub mirrored: bool,
    /// It traces screen-space reflections in what `taa` kept (`[render] ssr`, `ssr.rs`),
    /// bound beside the mirror's target in group 3. Never a material with pictures of its own.
    pub ssr: bool,
}

#[cfg(feature = "mirror")]
impl Lit {
    /// Whether it binds group 3 for its reflections (a mirror's target, `taa`'s kept
    /// picture, or both: `stage::Owned`) in the place of a material's own pictures.
    pub(crate) const fn reflects(&self) -> bool {
        self.mirror || self.ssr
    }

    /// What the pipeline of material `number` is drawn with in a pass drawn with this: the
    /// same, but one with pictures of its own (`stage::own_row`: a material's, a painted
    /// ground's layers, its grass) reads no reflections, which the pass binds where those
    /// go (group 3): WebGL2 gives a draw sixteen pictures, and the lit pass's groups hold
    /// fourteen with baked light (`gfx/slots.rs`). Fur reads none either: a hair is too
    /// fine to show one. Whoever names such a pipeline's kind asks here: the graph that makes
    /// it, the runner that finds it, a painted ground's twins and fur's.
    pub(crate) fn of(self, number: u32, materials: &[MaterialSpec]) -> Self {
        match crate::stage::own_row(number, materials) {
            None if !crate::stage::fur(number) => self,
            _ => Self { mirror: false, ssr: false, ..self },
        }
    }
}

/// In a program without a flat mirror, whether a pipeline of lit meshes reads ambient
/// occlusion: the flag it was before there was a mirror, so such a program is the one it was.
#[cfg(not(feature = "mirror"))]
pub type Lit = bool;

impl Work {
    /// Whether a pass that does this can rest ([`crate::Batch::resting`]): it draws things of
    /// its own, whose place is as well empty. What an effect reads would not reach the next.
    pub fn rests(&self) -> bool {
        #[cfg(feature = "mirror")]
        if self.mirrors() {
            return true;
        }
        matches!(self, Work::Meshes | Work::Layers { .. })
    }

    /// Whether it draws a flat mirror ([`Work::Mirror`]).
    #[cfg(feature = "mirror")]
    pub(crate) const fn mirrors(&self) -> bool {
        matches!(self, Work::Mirror { .. })
    }
}

#[cfg(feature = "mirror")]
impl Graph {
    /// The pipelines a pass of lit meshes, or a mirror's (`pass`, drawn into `written`),
    /// draws with, each given to `pipeline_of`; the plain one returned. `passes` are the
    /// graph's, of which a mirror's target may be read.
    pub(super) fn lit_mesh_pipelines(
        &self,
        pass: &PassSpec,
        passes: &[&PassSpec],
        written: Format,
        pipeline_of: &mut impl FnMut(PipelineKind) -> usize,
    ) -> PipelineKind {
        let mirrored = pass.work.mirrors();
        let lit = Lit {
            occlusion: pass.read.iter().any(|read| read == OCCLUSION),
            mirror: pass
                .read
                .iter()
                .any(|read| passes.iter().any(|other| other.into == *read && other.work.mirrors())),
            mirrored,
            // What `taa` kept is what it traces in: a frame that leaves `taa` out has none.
            ssr: self.raster.ssr
                && pass.work == Work::Meshes
                && passes.iter().any(|other| crate::steady::steadies(&other.work)),
        };
        let depth = pass.depth.is_some();
        // Each material's pipeline beside the plain one: one with pictures of its own reads
        // no reflections (`Lit::of`).
        for material in 1..=self.materials.len() as u32 {
            pipeline_of(PipelineKind::Meshes(written, depth, material, lit.of(material, &self.materials)));
        }
        // And a ground's, in its picture layers, and one in its colour.
        pipeline_of(PipelineKind::Meshes(written, depth, GROUND, lit));
        pipeline_of(PipelineKind::Meshes(written, depth, GROUND_PLAIN, lit));
        // A mirror draws no specks.
        if !mirrored {
            pipeline_of(PipelineKind::Specks(written, depth));
        }
        PipelineKind::Meshes(written, depth, 0, lit)
    }
}
