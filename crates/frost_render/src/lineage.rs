//! What a thing takes from the things it is under (`Parent`): their `Opacity`, multiplied,
//! and their `Tint`, multiplied, so a whole rig fades or flashes with one write on its
//! root. Worked out once a frame for the things under such a parent; a game where nothing
//! is pays one look. The interface's `Inherit` is its own and is not this.

use frost_core::{ComponentId, Entity, World, PARENT};

const DECLARED: &str = "Renderer::new declared this field with this type";

/// What each thing under a faded or tinted parent takes from above it.
#[derive(Debug)]
pub(crate) struct Lineage {
    /// By slot: the alpha and the tint (red, green, blue, 0 to 1) of everything above it.
    taken: Vec<Option<(f32, [f32; 3])>>,
}

impl Lineage {
    /// The lineage of `world`'s things, or None when no thing is under a parent that has
    /// an `Opacity` or a `Tint`.
    pub(crate) fn of(world: &World, opacity: ComponentId, tint: ComponentId) -> Option<Self> {
        let parent = world.component(PARENT).filter(|parent| world.len(*parent) > 0)?;
        if world.len(opacity) == 0 && world.len(tint) == 0 {
            return None;
        }
        let alphas = world.column_f32(opacity, "alpha").expect(DECLARED);
        let colours = world.column_i32(tint, "color").expect(DECLARED);
        let mut taken: Vec<Option<(f32, [f32; 3])>> = Vec::new();
        for entity in world.entities(parent) {
            let (chain, _) = world.parents(entity);
            let mut alpha = 1.0;
            let mut tinted = [1.0f32; 3];
            let mut any = false;
            for up in chain {
                if let Some(row) = world.row(up, opacity) {
                    alpha *= alphas.at(row).clamp(0.0, 1.0);
                    any = true;
                }
                if let Some(row) = world.row(up, tint) {
                    let rgb = colours.at(row) as u32;
                    for (c, shift) in [16, 8, 0].into_iter().enumerate() {
                        tinted[c] *= f32::from(((rgb >> shift) & 0xff) as u8) / 255.0;
                    }
                    any = true;
                }
            }
            if any {
                let slot = entity.index() as usize;
                if taken.len() <= slot {
                    taken.resize(slot + 1, None);
                }
                taken[slot] = Some((alpha, tinted));
            }
        }
        Some(Self { taken })
    }

    /// What `entity` takes from above it: its parents' alpha and tint.
    pub(crate) fn of_entity(&self, entity: Entity) -> Option<(f32, [f32; 3])> {
        self.taken.get(entity.index() as usize).copied().flatten()
    }
}

/// Inherited colour and opacity only change when their columns or the hierarchy do.
#[derive(Debug, Default)]
pub(crate) struct Cached {
    key: [u64; 5],
    value: Option<Lineage>,
}
impl Cached {
    pub(crate) fn keep(&mut self, world: &World, opacity: ComponentId, tint: ComponentId) {
        let key = [
            world.lineage(),
            world.names_version(),
            world.component("Parent").map_or(0, |c| world.component_version(c)),
            world.component_version(opacity),
            world.component_version(tint),
        ];
        if self.key != key {
            self.value = Lineage::of(world, opacity, tint);
            self.key = key;
        }
    }
    pub(crate) fn as_ref(&self) -> Option<&Lineage> {
        self.value.as_ref()
    }
}
