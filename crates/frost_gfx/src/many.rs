//! The many-lights twin of every lit meshes pipeline (`Mode::many`, `shaders/many.wgsl`):
//! the plain module and, after the strongest lights' loop, one over the lights past them
//! ([`crate::View3::more`]) that each pixel adds by its cell (`grid.rs`). A frame with more
//! lights reaching its view than the strongest draws with the twins; any other frame with
//! the pipelines as they were, so a game that never has more builds none and draws the
//! same compiled code as before they existed. Made as the game loads when its warm list
//! says it can have more (`run/warm.rs`), else when a frame first has more, and again when
//! skinned, screen-door, physical-sky or see-through pipelines are made after it.

use crate::raster::Mode;

/// Each lit pipeline's many-lights twin, by the plain one's number.
#[derive(Debug, Default)]
pub(crate) struct Many {
    twins: Vec<(u32, u32)>,
    /// How many pipelines there were to make twins of when they were last made; None
    /// until they are first wanted.
    seen: Option<usize>,
}

impl Many {
    /// Makes the twin of every lit pipeline that has none yet, once they are `wanted`: each
    /// plain, skinned and screen-door one, its physical-sky twin and each one's see-through
    /// twins, where those were made. One the device refuses is drawn by the plain one,
    /// which lights the strongest alone.
    pub(crate) fn ready<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        wanted: bool,
        (skinned, physical, over): (&crate::skin::Skinned, &crate::physical::Physical, &crate::over::Over),
        materials: &[crate::graph::MaterialSpec],
        effects: &[crate::graph::EffectSpec],
    ) {
        if self.seen.is_none() && !wanted {
            return;
        }
        let known = skinned.made_count() + physical.count() + over.count();
        if self.seen.replace(known) == Some(known) {
            return;
        }
        for (plain, kind, mode) in skinned.lit() {
            let lit = (physical.of(plain), Mode { physical: true, ..mode });
            let lit = Some(lit).filter(|(twin, _)| *twin != plain);
            for (from, mode) in std::iter::once((plain, mode)).chain(lit) {
                // Its see-through twins, where it has them: both sides, the far, the near.
                let [both, far, near] = over.of(from);
                let over = Mode { over: true, ..mode };
                let sides = [(both, over), (far, Mode { side: 1, ..over }), (near, Mode { side: 2, ..over })];
                let seen_through = sides.into_iter().filter(|(twin, _)| *twin != from);
                for (pipeline, mode) in std::iter::once((from, mode)).chain(seen_through) {
                    if self.twins.iter().any(|(known, _)| *known == pipeline) {
                        continue;
                    }
                    let many = Mode { many: true, ..mode };
                    let twin = device.pipeline(kind, materials, effects, many).unwrap_or(pipeline);
                    self.twins.push((pipeline, twin));
                }
            }
        }
    }

    /// The twin of `plain`, or it where there is none.
    pub(crate) fn of(&self, plain: u32) -> u32 {
        self.twins.iter().find(|(known, _)| *known == plain).map_or(plain, |(_, twin)| *twin)
    }
}
