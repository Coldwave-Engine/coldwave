//! What draws with an engine's shader of its own: twins of the lit pipelines, in its material
//! number. A painted ground's are of every lit pipeline of a ground's tiles in their layers: its
//! own (`stage::PAINTED`, `shaders/painted.wgsl`), the same corners and instances with its
//! own fragment; and its grass's (`stage::GRASS`, `shaders/grass.wgsl`), a mesh's corners
//! with a vertex and fragment of their own, both faces drawn. Both read its layers' atlases
//! bound as a material's own pictures (`stage::Owned`), so as such a material's they read
//! no reflections (`Lit::of`): every lit pass has them, one that reads a flat mirror or
//! traces the screen and the mirror's own alike. Each is made as the game loads when its
//! warm list names it (`run/warm.rs`), so a game with none builds none; a frame draws a
//! painted ground's tiles and its grass with them. A painted ground's shadow and how far
//! ahead it is are a ground's own pipelines'; grass is drawn in neither. A thing's fur
//! (`stage::FUR`, `shaders/fur.wgsl`) is drawn by twins of a mesh's plain and posed ones,
//! made in the same way.

/// The twins of the lit pipelines of one material in another, by the first one's number,
/// under a plain sky and a physical one.
#[derive(Debug, Default)]
pub(crate) struct Twins {
    twins: Vec<(u32, u32)>,
    /// How many pipelines `skinned` and `physical` had made when the twins were last made.
    seen: Option<usize>,
}

/// A painted ground's twins ([`Twins`]): its own, and its grass's; and fur's.
#[derive(Debug, Default)]
pub(crate) struct Painted {
    pub(crate) ground: Twins,
    pub(crate) grass: Twins,
    pub(crate) fur: Twins,
}

impl Painted {
    /// Makes the twins `wanted` names (a painted ground, its grass, fur: the warm list, or a
    /// frame that draws them) of every lit pipeline they are of that has none yet.
    pub(crate) fn ready<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        wanted: crate::Warm,
        lit: (&crate::skin::Skinned, &crate::physical::Physical),
        specs: (&[crate::graph::MaterialSpec], &[crate::graph::EffectSpec]),
    ) {
        use crate::raster::Mode;
        let same = |mode| Some(mode);
        self.ground.ready(device, (crate::stage::PAINTED, wanted.painted), same, lit, specs);
        // Grass is thin: both faces of a blade are drawn.
        let both = |mode| Some(Mode { faces: 0, ..mode });
        self.grass.ready(device, (crate::stage::GRASS, wanted.grass), both, lit, specs);
        // Fur too, blended by how much of a pixel its hairs cover. It has no mask and fades by
        // itself, so it is a twin of the plain and the posed ones alone.
        let through = |mode: Mode| {
            let plain = mode.faces == 0 && !mode.mask && !mode.coverage && !mode.dither;
            plain.then_some(Mode { over: true, ..mode })
        };
        self.fur.ready(device, (crate::stage::FUR, wanted.fur), through, lit, specs);
    }
}

impl Twins {
    /// Makes the twin in `material` of every lit pipeline of what it stands in for (a mesh's
    /// for fur, else a ground's) that has none yet, once they are `wanted`, in the mode `as_so`
    /// makes of the first one's (none: it has no twin). One the device refuses is not drawn
    /// by (`of` says none).
    fn ready<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        (material, wanted): (u32, bool),
        as_so: impl Fn(crate::raster::Mode) -> Option<crate::raster::Mode>,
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
        let of = if material == crate::stage::PAINTED || material == crate::stage::GRASS {
            crate::stage::GROUND
        } else {
            0
        };
        for (plain, kind, mode) in skinned.every() {
            let (known, twin) = match *kind {
                // A flat mirror shows a thing's body and not its fur, at half its cost.
                #[cfg(feature = "mirror")]
                PipelineKind::Meshes(.., lit) if material == crate::stage::FUR && lit.mirrored => continue,
                PipelineKind::Meshes(format, depth, known, lit) => {
                    // A ground's layers are pictures of its own, and a hair is too fine to: it
                    // reads no reflections.
                    #[cfg(feature = "mirror")]
                    let lit = lit.of(material, materials);
                    (known, PipelineKind::Meshes(format, depth, material, lit))
                }
                // A pass of how far ahead draws a ground as it is, and fur by its twin.
                PipelineKind::Distance(format, depth, known) if material == crate::stage::FUR => {
                    (known, PipelineKind::Distance(format, depth, material))
                }
                _ => continue,
            };
            let Some(mode) = as_so(mode).filter(|_| known == of) else { continue };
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

    /// The twin of the lit pipeline `plain`, where it has one.
    pub(crate) fn of(&self, plain: u32) -> Option<u32> {
        self.twins
            .iter()
            .find(|(known, _)| *known == plain)
            .map(|(_, twin)| *twin)
            .filter(|twin| *twin != u32::MAX)
    }
}
