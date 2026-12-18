//! What a pass of lit meshes draws with: whether it reads ambient occlusion and a flat
//! mirror, and whether it draws one ([`Lit`]).

#[cfg(feature = "mirror")]
use super::{Format, Graph, PassSpec, PipelineKind, Work, GROUND, GROUND_PLAIN, OCCLUSION};

/// What a pipeline of lit meshes reads besides the frame's light, and what it is drawn for:
/// in a program with a flat mirror (the `mirror` feature), whether it reads ambient
/// occlusion, whether it reads a mirror and whether it draws one.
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
        };
        let depth = pass.depth.is_some();
        // Each material's pipeline beside the plain one. A material with pictures of its
        // own binds them where the mirror is bound (group 3), so it reads none: WebGL2
        // gives a draw sixteen pictures, and the lit pass's groups hold fourteen.
        for (material, spec) in (1..).zip(&self.materials) {
            let mirror = lit.mirror && spec.pictures.is_empty();
            pipeline_of(PipelineKind::Meshes(written, depth, material, Lit { mirror, ..lit }));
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
