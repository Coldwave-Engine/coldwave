//! The twin of every lit meshes pipeline that tests depth and writes none (`Mode::over`):
//! what a see-through thing is drawn with ([`crate::MeshDraw::over`]), so that it hides
//! nothing from the see-through things drawn after it (two beams of light that cross cut
//! no notch into each other) while what is whole and nearer still hides it. Made as the
//! game loads when its warm list names them (`run/warm.rs`: a see-through mesh put on the
//! device, a game whose scenes or scripts blend a thing), so a game with none builds none,
//! and again when skinned, screen-door or physical-sky pipelines are made after it.
//!
//! A thing blended over what is behind it has two more where both its sides are drawn: one
//! that draws only the faces turned away and one only those turned to the eye. Writing no
//! depth, a closed thing drawn in one pass would show its far side over its near side
//! wherever its triangles come in that order (a ball of glass, a leaf card whose alpha is
//! 1); drawn far side first, then near side, it is as it was when it wrote depth. A thing
//! whose light is added needs no order, and is drawn once.

use crate::raster::Mode;

/// Each lit pipeline's twin that writes no depth, by the plain one's number.
#[derive(Debug, Default)]
pub(crate) struct Over {
    twins: Vec<(u32, [u32; 3])>,
    /// How many pipelines there were to make twins of when they were last made; None
    /// until a frame first draws a see-through thing.
    seen: Option<usize>,
}

impl Over {
    /// Makes the twin of every lit pipeline (plain, skinned, through a screen door, and
    /// each one's physical-sky twin) that has none yet, once they are `wanted` (the warm
    /// list, or a frame that draws a see-through thing). One drawn by coverage has none (it
    /// is not blended), and one the device refuses is drawn by the plain one, writing depth.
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
        for (plain, kind, mode) in skinned.lit() {
            if mode.coverage {
                continue;
            }
            let lit = (physical.of(plain), Mode { physical: true, ..mode });
            for (from, mode) in [(plain, mode), lit] {
                if self.twins.iter().any(|(known, _)| *known == from) {
                    continue;
                }
                let over = Mode { over: true, ..mode };
                let mut made = |mode| device.pipeline(kind, materials, effects, mode).ok();
                let both = made(over).unwrap_or(from);
                // One that draws one side already is drawn once.
                let sides = (mode.faces == 0)
                    .then(|| Some([both, made(Mode { side: 1, ..over })?, made(Mode { side: 2, ..over })?]))
                    .flatten();
                self.twins.push((from, sides.unwrap_or([both; 3])));
            }
        }
    }

    /// How many twins were made: it grows, so the many-lights twins (`many.rs`) know to
    /// look again.
    #[cfg(feature = "3d")]
    pub(crate) fn count(&self) -> usize {
        self.twins.len()
    }

    /// The twins of `plain`: the one that draws both its sides, the one that draws its far
    /// side and the one that draws its near side (all the first where it has one side, and
    /// `plain` itself where there is none).
    pub(crate) fn of(&self, plain: u32) -> [u32; 3] {
        self.twins.iter().find(|(known, _)| *known == plain).map_or([plain; 3], |(_, twins)| *twins)
    }
}
