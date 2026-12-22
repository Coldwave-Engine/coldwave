//! What a pass of lit meshes draws with: whether it reads ambient occlusion, a flat
//! mirror and screen-space reflections, and whether it draws a mirror ([`Lit`]).

#[cfg(feature = "mirror")]
use super::{Format, Graph, PassSpec, PipelineKind, Work, GROUND, GROUND_PLAIN, OCCLUSION};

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
}

/// In a program without a flat mirror, whether a pipeline of lit meshes reads ambient
/// occlusion: the flag it was before there was a mirror, so such a program is the one it was.
#[cfg(not(feature = "mirror"))]
pub type Lit = bool;

#[cfg(feature = "mirror")]
impl Work {
    /// Whether it draws a flat mirror ([`Work::Mirror`]).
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
            ssr: self.raster.ssr && pass.work == Work::Meshes,
        };
        let depth = pass.depth.is_some();
        // Each material's pipeline beside the plain one. A material with pictures of its
        // own binds them where the reflections are bound (group 3), so it reads none: WebGL2
        // gives a draw sixteen pictures, and the lit pass's groups hold fourteen with baked
        // light (`gfx/slots.rs`).
        for (material, spec) in (1..).zip(&self.materials) {
            let plain = spec.pictures.is_empty();
            let (mirror, ssr) = (lit.mirror && plain, lit.ssr && plain);
            pipeline_of(PipelineKind::Meshes(written, depth, material, Lit { mirror, ssr, ..lit }));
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
