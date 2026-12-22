//! A painted ground's twins of every lit pipeline of a ground's tiles in their layers: its
//! own (`stage::PAINTED`, `shaders/painted.wgsl`), the same corners and instances with its
//! own fragment; and its grass's (`stage::GRASS`, `shaders/grass.wgsl`), a mesh's corners
//! with a vertex and fragment of their own, both faces drawn. Both read its layers' atlases
//! bound as a material's own pictures (`stage::Owned`), so as such a material's they read
//! no reflections (`Lit::of`): every lit pass has them, one that reads a flat mirror or
//! traces the screen and the mirror's own alike. Each is made as the game loads when its
//! warm list names it (`run/warm.rs`), so a game with none builds none; a frame draws a
//! painted ground's tiles and its grass with them. A painted ground's shadow and how far
//! ahead it is are a ground's own pipelines'; grass is drawn in neither.

/// The twins of the lit ground pipelines for one material, by the ground one's number,
/// under a plain sky and a physical one.
#[derive(Debug, Default)]
pub(crate) struct Twins {
    twins: Vec<(u32, u32)>,
    /// How many pipelines `skinned` and `physical` had made when the twins were last made.
    seen: Option<usize>,
}

/// A painted ground's twins ([`Twins`]): its own, and its grass's.
#[derive(Debug, Default)]
pub(crate) struct Painted {
    pub(crate) ground: Twins,
    pub(crate) grass: Twins,
}

impl Painted {
    /// Makes the twins `wanted` names (a painted ground, its grass: the warm list, or a
    /// frame that draws them) of every lit ground pipeline that has none yet.
    pub(crate) fn ready<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        (ground, grass): (bool, bool),
        lit: (&crate::skin::Skinned, &crate::physical::Physical),
        specs: (&[crate::graph::MaterialSpec], &[crate::graph::EffectSpec]),
    ) {
        self.ground.ready(device, (crate::stage::PAINTED, ground), lit, specs);
        self.grass.ready(device, (crate::stage::GRASS, grass), lit, specs);
    }
}

impl Twins {
    /// Makes the twin in `material` of every lit ground pipeline that has none yet, once
    /// they are `wanted`. One the device refuses is not drawn by (`of` says none).
    fn ready<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        (material, wanted): (u32, bool),
        (skinned, physical): (&crate::skin::Skinned, &crate::physical::Physical),
        (materials, effects): (&[crate::graph::MaterialSpec], &[crate::graph::EffectSpec]),
    ) {
        if self.seen.is_none() && !wanted {
            return;
        }
        let known = skinned.made_count() + physical.count();
        if self.seen.replace(known) == Some(known) {
            return;
        }
        use crate::graph::PipelineKind;
        for (plain, kind, mode) in skinned.lit() {
            let PipelineKind::Meshes(format, depth, crate::stage::GROUND, lit) = *kind else {
                continue;
            };
            // Its layers are pictures of its own, so it reads no reflections.
            #[cfg(feature = "mirror")]
            let lit = lit.of(material, materials);
            let twin = PipelineKind::Meshes(format, depth, material, lit);
            // Grass is thin: both faces of a blade are drawn.
            let mode =
                if material == crate::stage::GRASS { crate::raster::Mode { faces: 0, ..mode } } else { mode };
            let lit = (physical.of(plain), crate::raster::Mode { physical: true, ..mode });
            for (from, mode) in [(plain, mode), lit] {
                if self.twins.iter().any(|(known, _)| *known == from) {
                    continue;
                }
                let made = device.pipeline(&twin, materials, effects, mode).unwrap_or(u32::MAX);
                self.twins.push((from, made));
            }
        }
    }

    /// The twin of the lit ground pipeline `ground`, where it has one.
    pub(crate) fn of(&self, ground: u32) -> Option<u32> {
        self.twins
            .iter()
            .find(|(known, _)| *known == ground)
            .map(|(_, twin)| *twin)
            .filter(|twin| *twin != u32::MAX)
    }
}
