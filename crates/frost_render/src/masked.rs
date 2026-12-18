//! `Mask`: a thing whose own rectangle and sprite are not shown but cut, where their
//! picture has half its alpha or more, the part of the frame the things under it
//! (`Parent`) are drawn in. A mask gathers what is under it as a group does (`order.rs`),
//! so its things follow one another in each layer; a mask in a mask shows what is in both.
//! The batch says, for each run of its quads, the masks it is in (`frost_gfx::Masks`),
//! and the device cuts each mask's quads into a stencil before the run.

use frost_core::{ComponentId, Entity, World};
use frost_gfx::{Masks, Quad};

/// A frame's masks, built with its batch and kept with it.
#[derive(Debug, Default)]
pub(crate) struct Masked {
    /// Each mask's own quads as they were made: its slot, the order made, the quad.
    made: Vec<(u32, u32, Quad)>,
    quads: Vec<Quad>,
    /// Each mask's slot, and its quads in `quads`.
    slots: Vec<u32>,
    cuts: Vec<[u32; 2]>,
    chains: Vec<u32>,
    runs: Vec<[u32; 4]>,
    /// One thing's masks, outermost first, as places in `cuts`.
    chain: Vec<u32>,
}

impl Masked {
    /// Starts a frame's masks.
    pub(crate) fn cleared(&mut self) -> &mut Self {
        self.clear();
        self
    }

    fn clear(&mut self) {
        self.made.clear();
        self.quads.clear();
        self.slots.clear();
        self.cuts.clear();
        self.chains.clear();
        self.runs.clear();
    }

    /// Keeps a quad a mask in `slot` made, the `made`th of the frame, as its cut.
    pub(crate) fn take(&mut self, slot: u32, made: u32, quad: Quad) {
        self.made.push((slot, made, quad));
    }

    /// The runs of the batch's quads, drawn by the things in `slots` in drawing order, that
    /// are under a `Mask` (`mask`), with each mask's quads.
    pub(crate) fn finish(&mut self, world: &World, mask: ComponentId, slots: impl Iterator<Item = u32>) {
        self.made.sort_by_key(|(slot, made, _)| (*slot, *made));
        for (slot, _, quad) in &self.made {
            let at = self.quads.len() as u32;
            match (self.slots.last(), self.cuts.last_mut()) {
                (Some(last), Some([_, end])) if last == slot => *end = at + 1,
                _ => {
                    self.slots.push(*slot);
                    self.cuts.push([at, at + 1]);
                }
            }
            self.quads.push(*quad);
        }
        let mut last: Option<u32> = None;
        for (at, slot) in slots.enumerate() {
            let at = at as u32;
            if last != Some(slot) {
                last = Some(slot);
                self.chain_of(world, mask, slot);
            }
            if self.chain.is_empty() {
                continue;
            }
            let start = self.chains.len() as u32;
            let same = self.runs.last().is_some_and(|[_, end, from, to]| {
                *end == at && self.chains[*from as usize..*to as usize] == self.chain[..]
            });
            match self.runs.last_mut() {
                Some([_, end, ..]) if same => *end = at + 1,
                _ => {
                    self.chains.extend_from_slice(&self.chain);
                    self.runs.push([at, at + 1, start, self.chains.len() as u32]);
                }
            }
        }
    }

    /// Puts the masks the thing in `slot` is under into `chain`, outermost first.
    fn chain_of(&mut self, world: &World, mask: ComponentId, slot: u32) {
        self.chain.clear();
        let Some(entity) = world.entity_at(slot) else { return };
        let mut up: Option<Entity> = world.parent(entity);
        let mut seen = 0;
        while let Some(above) = up.filter(|_| seen < frost_core::DEEPEST) {
            if world.row(above, mask).is_some() {
                let slot = above.index();
                let cut = match self.slots.iter().position(|of| *of == slot) {
                    Some(cut) => cut,
                    // A mask that drew nothing cuts nothing: what is under it is not drawn.
                    None => {
                        let at = self.quads.len() as u32;
                        self.slots.push(slot);
                        self.cuts.push([at, at]);
                        self.cuts.len() - 1
                    }
                };
                self.chain.push(cut as u32);
            }
            up = world.parent(above);
            seen += 1;
        }
        self.chain.reverse();
    }

    /// Whether every mask the quad at `at` is in shows where `cuts` says one of its quads cuts: a mask in a
    /// mask shows what is in both, one that drew nothing shows nothing, and a quad in no mask is shown.
    #[cfg(feature = "asks")]
    pub(crate) fn shows(&self, at: usize, cuts: impl Fn(&Quad) -> bool) -> bool {
        self.masks().chain(at).iter().all(|mask| {
            let [from, to] = self.cuts[*mask as usize];
            self.quads[from as usize..to as usize].iter().any(&cuts)
        })
    }

    /// The masks as the device takes them.
    pub(crate) fn masks(&self) -> Masks<'_> {
        Masks { quads: &self.quads, cuts: &self.cuts, chains: &self.chains, runs: &self.runs }
    }
}
