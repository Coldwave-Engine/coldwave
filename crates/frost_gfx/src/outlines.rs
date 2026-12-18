//! Outlines: a thing whose [`crate::MeshDraw::outline`] has a width is drawn again, right
//! after it in the same meshes pass and with the same instances, as its hull: the faces
//! turned away from the eye, each corner pushed out on the frame along its smoothed normal
//! by the width in units of the frame, in one colour (`shaders/outline.wgsl`). Where the
//! thing is in front of the hull it hides it, so what shows is a line round its edge and
//! where one part of it stands before another; nearer things hide it as they hide the
//! thing. The width is in the frame's units (`[window] size`), so a line is as wide near and
//! far, and the same share of a picture of any size, at any render scale. The smoothed normals are the cook's
//! (`frost_assets::hull`), put on the device the first time a thing drawn with that mesh is
//! outlined (`Gfx::hull`), so a hard edge does not part the line.
//!
//! The hull's pipelines are the twins of the lit ones a run is drawn with (plain, posed,
//! through a screen door, under a physical sky), with the same material's `vertex`, so the
//! line follows what moves the thing: made as the game loads when its warm list names an
//! outline (`run/warm.rs`: a scene or a script of it names `Outline`), so a game with no
//! outline builds none, draws what it drew and uploads nothing more. Each lit pipeline has
//! two, for a thing's faces winding either way (a mirrored thing's the other). A
//! see-through, faded or masked part, and a ground, has none.

use crate::raster::Mode;

/// Each lit pipeline's outline twins, by the lit one's number: for faces wound as made,
/// and for a mirrored thing's; each drawn before its thing and after it.
#[derive(Debug, Default)]
pub(crate) struct Outlines {
    twins: Vec<(u32, [[u32; 2]; 2])>,
    /// Every pipeline made for them, by what it was made for: twins of lit pipelines that
    /// differ only in what an outline does not do (culling, a mask) share one.
    made: Vec<(crate::graph::PipelineKind, Mode, u32)>,
    /// How many pipelines there were to make twins of when they were last made; None
    /// until they are first wanted.
    seen: Option<usize>,
}

impl Outlines {
    /// Makes the twins of every lit pipeline (plain, skinned, through a screen door, and
    /// each one's physical-sky twin) that has none yet, once they are `wanted` (the warm
    /// list, or a frame that outlines a thing). One the device refuses is not drawn.
    pub(crate) fn ready<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        wanted: bool,
        (skinned, physical): (&crate::skin::Skinned, &crate::physical::Physical),
        materials: &[crate::graph::MaterialSpec],
        effects: &[crate::graph::EffectSpec],
    ) {
        if self.seen.is_none() && !wanted {
            return;
        }
        let known = skinned.made_count() + physical.count();
        if self.seen.replace(known) == Some(known) {
            return;
        }
        use crate::graph::PipelineKind;
        use crate::stage::{GROUND, GROUND_PLAIN};
        for (plain, kind, mode) in skinned.lit() {
            if matches!(kind, PipelineKind::Meshes(_, _, material, _) if [GROUND, GROUND_PLAIN].contains(material))
            {
                continue;
            }
            let lit = (physical.of(plain), Mode { physical: true, ..mode });
            for (from, mode) in [(plain, mode), lit] {
                if self.twins.iter().any(|(known, _)| *known == from) {
                    continue;
                }
                let hull = |faces, after| Mode {
                    outline: true,
                    after,
                    faces,
                    coverage: false,
                    mask: false,
                    over: false,
                    side: 0,
                    ..mode
                };
                let mut sides = [[u32::MAX; 2]; 2];
                for (side, faces) in sides.iter_mut().zip([1, 2]) {
                    for (twin, after) in side.iter_mut().zip([false, true]) {
                        let wanted = hull(faces, after);
                        *twin = match self.made.iter().find(|(k, m, _)| k == kind && *m == wanted) {
                            Some((_, _, id)) => *id,
                            None => {
                                let id =
                                    device.pipeline(kind, materials, effects, wanted).unwrap_or(u32::MAX);
                                self.made.push((kind.clone(), wanted, id));
                                id
                            }
                        };
                    }
                }
                self.twins.push((from, sides));
            }
        }
    }

    /// The hull's pipelines of lit pipeline `lit`, drawn before its thing and after it, for
    /// faces wound as made or, `mirrored`, the other way; None where it has none.
    pub(crate) fn of(&self, lit: u32, mirrored: bool) -> Option<[u32; 2]> {
        let (_, sides) = self.twins.iter().find(|(known, _)| *known == lit)?;
        Some(sides[usize::from(mirrored)]).filter(|twins| !twins.contains(&u32::MAX))
    }
}

/// The target an outline's own `distance` pass draws into, when the graph has none of
/// ambient occlusion's to share.
const AHEAD: &str = "outline_distance";

impl crate::graph::Graph {
    /// This graph for a game that outlines: its passes that draw meshes also read how far
    /// ahead of the eye each whole surface is, which an outline's hull is drawn by
    /// (`outline.wgsl`). That is ambient occlusion's `distance` pass where the graph has
    /// one ([`Self::occluded`], applied first), so the two share it; else one of its own,
    /// `outline_seen`, drawn before the first pass that draws meshes, into `outline_distance`
    /// (tested against `outline_depth`), both the frame's size. A graph that draws no
    /// meshes is as it was, and so is one already outlined.
    pub fn outlined(mut self) -> Self {
        use crate::graph::{Format, PassSpec, Size, TargetSpec, Work};
        let Some(first) = self.passes.iter().position(|pass| pass.work == Work::Meshes) else {
            return self;
        };
        let shared = self.passes[..first].iter().find(|pass| pass.work == Work::Distance);
        let ahead = match shared {
            Some(pass) => pass.into.clone(),
            None => {
                let depth = "outline_depth";
                for (name, format) in [(AHEAD, Format::Rgba8), (depth, Format::Depth)] {
                    self.targets.push(TargetSpec { name: name.to_owned(), format, size: Size::Frame });
                }
                let seen = PassSpec {
                    name: "outline_seen".to_owned(),
                    work: Work::Distance,
                    into: AHEAD.to_owned(),
                    read: Vec::new(),
                    depth: Some(depth.to_owned()),
                };
                self.passes.insert(first, seen);
                AHEAD.to_owned()
            }
        };
        for pass in self.passes.iter_mut().filter(|pass| pass.work == Work::Meshes) {
            if !pass.read.contains(&ahead) {
                pass.read.push(ahead.clone());
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use crate::graph::{Graph, Work};

    #[test]
    fn an_outlined_graph_reads_how_far_ahead_each_surface_is_and_shares_ambient_occlusions() {
        let graph = Graph::implicit_3d().outlined();
        let seen = graph.passes.iter().position(|pass| pass.name == "outline_seen").unwrap();
        let meshes = graph.passes.iter().position(|pass| pass.work == Work::Meshes).unwrap();
        assert!(seen < meshes);
        assert_eq!(graph.passes[meshes].read, ["outline_distance"]);
        let compiled = graph.compile().unwrap();
        assert!(compiled.culled.is_empty(), "{:?}", compiled.culled);
        // Outlined again, it is as it was.
        assert_eq!(graph.clone().outlined(), graph);
        // With ambient occlusion, its distance pass is the outline's too: no other is made.
        let both = Graph::implicit_3d().occluded(1.0, 1.0).outlined();
        assert!(both.passes.iter().all(|pass| pass.name != "outline_seen"));
        let meshes = both.passes.iter().find(|pass| pass.work == Work::Meshes).unwrap();
        assert_eq!(meshes.read, ["ao", "ao_distance"]);
        both.compile().unwrap();
        // A graph of quads alone has nothing to outline.
        assert_eq!(Graph::implicit().outlined(), Graph::implicit());
    }
}
