//! The physical sky's twin of every lit meshes pipeline (`Mode::physical`, `const PHYSICAL`
//! in the module): made as the game loads when its warm list names a physical sky
//! (`run/warm.rs`), so a game with none builds none and every pipeline it draws with is
//! the same compiled code, bit for bit, as before the sky existed; a frame with one draws
//! with the twins.

/// Each lit pipeline's twin lit by a physical sky, by the plain one's number.
#[derive(Debug, Default)]
pub(crate) struct Physical {
    twins: Vec<(u32, u32)>,
    /// How many pipelines `skinned` had made when the twins were last made: none are
    /// looked for again until it has made more.
    seen: usize,
}

impl Physical {
    /// Makes the twin of every lit pipeline in `skinned` that has none yet: as the game
    /// loads, and again when skinned or screen-door pipelines are made after it. One the
    /// device refuses is drawn by the plain one.
    pub(crate) fn ready<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        skinned: &crate::skin::Skinned,
        materials: &[crate::graph::MaterialSpec],
        effects: &[crate::graph::EffectSpec],
    ) {
        if std::mem::replace(&mut self.seen, skinned.made_count()) == skinned.made_count() {
            return;
        }
        for (plain, kind, mode) in skinned.lit() {
            if self.twins.iter().any(|(known, _)| *known == plain) {
                continue;
            }
            let lit = crate::raster::Mode { physical: true, ..mode };
            let twin = device.pipeline(kind, materials, effects, lit).unwrap_or(plain);
            self.twins.push((plain, twin));
        }
    }

    /// How many twins were made: it grows, so another's twins (`over.rs`) know to look again.
    pub(crate) fn count(&self) -> usize {
        self.twins.len()
    }

    /// The twin of `plain`, or it where there is none.
    pub(crate) fn of(&self, plain: u32) -> u32 {
        self.twins.iter().find(|(known, _)| *known == plain).map_or(plain, |(_, twin)| *twin)
    }
}
