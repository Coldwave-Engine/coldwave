//! Stable GPU addresses, indexed by entity slot with a flat chain for its parts.
//! No hashing or per-entity allocation in a steady frame. Retired addresses are reused.
use crate::{split, MeshDraw};

#[derive(Debug, Default)]
pub(super) struct Slots {
    heads: Vec<Option<usize>>,
    identities: Vec<(u32, u32)>,
    implicit: usize,
    next: Vec<Option<usize>>,
    owners: Vec<(u32, u32)>,
    free: Vec<usize>,
    pub(super) draws: Vec<MeshDraw>,
    pub(super) dirty: Vec<bool>,
    pub(super) order: Vec<usize>,
    alive: Vec<bool>,
    /// Of each draw, whether its slot holds something else.
    touched: Vec<bool>,
    /// Whether two draws have one identity, and so one slot.
    shared: bool,
    /// Of each thing with many draws ([`MANY`]), the slot of each by its number.
    many: Vec<(u32, Vec<usize>)>,
}

/// A part's number from this up (below the tiles' and the specks') names one of a thing's
/// many draws, a scatter's placements, by its place among them: found by that number, not
/// by walking the thing's chain, so ten thousand under one thing cost what ten do.
pub const MANY: u32 = 0x2000_0000;

/// A part's place among its thing's many draws, when it is one.
fn many_of(part: u32) -> Option<usize> {
    (part >> 29 == 1).then_some((part & !MANY) as usize)
}

impl Slots {
    fn find(&self, (entity, part): (u32, u32)) -> Option<usize> {
        if let Some(at) = many_of(part) {
            let (_, slots) = self.many.iter().find(|(owner, _)| *owner == entity)?;
            return slots.get(at).copied().filter(|slot| *slot != usize::MAX);
        }
        let mut at = self.heads.get(entity as usize).copied().flatten();
        while let Some(slot) = at {
            if self.owners[slot].1 == part {
                return Some(slot);
            }
            at = self.next[slot];
        }
        None
    }

    pub(super) fn keep(&mut self, draws: &[MeshDraw], ids: &[(u32, u32)]) {
        let _span = frost_profile::span("render.slots");
        let count = draws.len();
        let same_order = self.order.len() == count
            && self.identities == ids
            && self.implicit == count.saturating_sub(ids.len());
        if !same_order {
            self.place(count, ids);
        }
        self.dirty.resize(self.draws.len(), false);
        self.dirty.fill(false);
        // What a draw's slot holds is compared in ranges, then written in order: most of a
        // big scene is as it was. A draw with no slot yet is new.
        let size = split::size(count, split::parts(count, super::survey::LEAST));
        self.touched.resize(count, false);
        let (kept, order) = (&self.draws, &self.order);
        let work = draws.chunks(size).zip(order.chunks(size)).zip(self.touched.chunks_mut(size));
        split::each(work, |((draws, order), touched)| {
            for ((draw, slot), touched) in draws.iter().zip(order).zip(touched) {
                *touched = kept.get(*slot).is_none_or(|kept| !super::instances::same(kept, draw));
            }
        });
        for (at, draw) in draws.iter().enumerate() {
            // A slot two draws share holds the last of them, so each is compared as it comes.
            if !self.touched[at] && !self.shared {
                continue;
            }
            let mut slot = self.order[at];
            if slot == usize::MAX {
                slot = self.new_slot(ids.get(at).copied().unwrap_or((at as u32, u32::MAX)), draw);
                self.order[at] = slot;
            }
            if !super::instances::same(&self.draws[slot], draw) {
                self.dirty[slot] = true;
                self.draws[slot] = *draw;
            }
        }
    }

    /// Finds each draw's slot by its identity, `usize::MAX` for one that has none, and
    /// retires the slots no draw has.
    fn place(&mut self, count: usize, ids: &[(u32, u32)]) {
        self.identities.clear();
        self.identities.extend_from_slice(ids);
        self.implicit = count.saturating_sub(ids.len());
        let mut order = std::mem::take(&mut self.order);
        order.resize(count, usize::MAX);
        let size = split::size(count, split::parts(count, super::survey::LEAST));
        let slots = &*self;
        split::each(order.chunks_mut(size).enumerate(), |(chunk, order)| {
            for (at, slot) in (chunk * size..).zip(order) {
                let id = ids.get(at).copied().unwrap_or((at as u32, u32::MAX));
                *slot = slots.find(id).unwrap_or(usize::MAX);
            }
        });
        self.order = order;
        self.alive.clear();
        self.alive.resize(self.draws.len(), false);
        self.shared = false;
        for &slot in self.order.iter().filter(|slot| **slot != usize::MAX) {
            self.shared |= std::mem::replace(&mut self.alive[slot], true);
        }
        // Retire missing parts before allocating any new ones, even on a full churn.
        for slot in 0..self.draws.len() {
            if self.alive[slot] || self.owners[slot].0 == u32::MAX {
                continue;
            }
            let (owner, part) = self.owners[slot];
            self.owners[slot].0 = u32::MAX;
            self.free.push(slot);
            if let Some(at) = many_of(part) {
                if let Some((_, slots)) = self.many.iter_mut().find(|(known, _)| *known == owner) {
                    slots[at] = usize::MAX;
                }
                continue;
            }
            let owner = owner as usize;
            let mut at = self.heads[owner];
            let mut previous = None;
            while let Some(current) = at {
                if current == slot {
                    if let Some(previous) = previous {
                        self.next[previous] = self.next[slot];
                    } else {
                        self.heads[owner] = self.next[slot];
                    }
                    break;
                }
                previous = at;
                at = self.next[current];
            }
        }
    }

    /// The slot of a draw that had none: a repeated identity's is the one just made for it,
    /// as the original map's was; else a retired one or a new one, holding `draw`, dirty.
    fn new_slot(&mut self, owner: (u32, u32), draw: &MeshDraw) -> usize {
        if let Some(slot) = self.find(owner) {
            self.shared = true;
            return slot;
        }
        let entity = owner.0 as usize;
        self.heads.resize(self.heads.len().max(entity + 1), None);
        let slot = if let Some(slot) = self.free.pop() {
            slot
        } else {
            self.draws.push(*draw);
            self.dirty.push(false);
            self.owners.push((u32::MAX, 0));
            self.next.push(None);
            self.draws.len() - 1
        };
        self.owners[slot] = owner;
        if let Some(at) = many_of(owner.1) {
            let known = self.many.iter().position(|(known, _)| *known == owner.0);
            let known = known.unwrap_or_else(|| {
                self.many.push((owner.0, Vec::new()));
                self.many.len() - 1
            });
            let slots = &mut self.many[known].1;
            slots.resize(slots.len().max(at + 1), usize::MAX);
            slots[at] = slot;
        } else {
            self.next[slot] = self.heads[entity];
            self.heads[entity] = Some(slot);
        }
        self.dirty[slot] = true;
        self.draws[slot] = *draw;
        slot
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn draw(x: f32) -> MeshDraw {
        MeshDraw {
            mesh: 0,
            rows: [[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]],
            color: crate::Color::rgb(0xffffff),
            material: 0,
            own: [0.0; 4],
            look: MeshDraw::MODEL_S,
            emission: [0.0; 4],
            tile: None,
            skin: 0,
            dither: 0.0,
            outline: crate::MeshDraw::NO_OUTLINE,
            uv: [0.0; 2],
            solid: false,
        }
    }
    #[test]
    fn lod_reorder_and_despawn_leave_survivors_in_place_and_reuse_holes() {
        let mut slots = Slots::default();
        let mut draws = [draw(1.0), draw(2.0), draw(3.0)];
        slots.keep(&draws, &[(1, 0), (2, 0), (3, 0)]);
        assert_eq!(slots.order, [0, 1, 2]);
        draws[2].mesh = 42; // Another LOD: same instance bytes.
        draws[2].material = 2;
        slots.keep(&[draws[2], draws[0]], &[(3, 0), (1, 0)]);
        assert_eq!(slots.order, [2, 0]);
        assert!(slots.dirty.iter().all(|dirty| !dirty));
        slots.keep(&[draws[0], draw(4.0), draws[2]], &[(1, 0), (4, 0), (3, 0)]);
        assert_eq!(slots.order, [0, 1, 2]);
        assert_eq!(slots.dirty, [false, true, false]);
        assert_eq!(slots.draws.len(), 3);
        slots.keep(&[], &[]);
        slots.keep(&[draw(5.0)], &[(1, 0)]);
        assert_eq!(slots.draws.len(), 3);
        assert!(slots.dirty[slots.order[0]], "a reused entity never inherits stale bytes");
    }
    #[test]
    fn a_thing_s_many_draws_keep_their_slots_by_number_as_some_go_and_come() {
        let mut slots = Slots::default();
        let draws: Vec<MeshDraw> = (0..10_000).map(|at| draw(at as f32)).collect();
        let ids: Vec<(u32, u32)> = (0..10_000).map(|at| (7, MANY | at)).collect();
        slots.keep(&draws, &ids);
        let first = slots.order.clone();
        // Every other one goes: the rest keep their slots and nothing is written again.
        let (kept, kept_ids): (Vec<MeshDraw>, Vec<(u32, u32)>) =
            draws.iter().zip(&ids).step_by(2).map(|(draw, id)| (*draw, *id)).unzip();
        slots.keep(&kept, &kept_ids);
        assert_eq!(slots.order, first.iter().step_by(2).copied().collect::<Vec<_>>());
        assert!(slots.dirty.iter().all(|dirty| !dirty));
        assert!(!slots.shared);
        // They come back: into the freed slots, each written once.
        slots.keep(&draws, &ids);
        assert_eq!(slots.draws.len(), 10_000);
        assert_eq!(slots.dirty.iter().filter(|dirty| **dirty).count(), 5_000);
        for (at, slot) in slots.order.iter().enumerate() {
            assert_eq!(slots.draws[*slot].rows[0][3], at as f32);
        }
    }

    #[test]
    fn dirty_uploads_and_visible_gather_reconstruct_every_packed_byte() {
        let mut slots = Slots::default();
        let mut gpu = Vec::new();
        let mut draws = vec![draw(0.0), draw(1.0), draw(2.0)];
        let mut ids = vec![(1, 0), (2, 0), (3, 0)];
        for step in 0..8 {
            match step {
                1 => {
                    draws[1].own[0] = -0.0;
                    draws[2].skin = 12;
                }
                2 => {
                    draws.swap(0, 2);
                    ids.swap(0, 2);
                }
                3 => {
                    draws.remove(1);
                    ids.remove(1);
                }
                4 => {
                    draws.push(draw(4.0));
                    ids.push((4, 0));
                }
                5 => {
                    draws.extend([draw(5.0); 300]);
                    ids.extend((5..305).map(|id| (id, 0)));
                }
                6 => {
                    draws.clear();
                    ids.clear();
                }
                7 => {
                    draws.push(draw(7.0));
                    ids.push((1, 0));
                }
                _ => {}
            }
            slots.keep(&draws, &ids);
            let stride = crate::batch::MESH_INSTANCE_BYTES;
            let replaced = gpu.len() < slots.draws.len() * stride;
            if replaced {
                gpu.resize(slots.draws.len() * stride, 0);
                gpu.fill(0);
            }
            for (slot, &dirty) in slots.dirty.iter().enumerate() {
                if dirty || replaced {
                    let mut packed = Vec::new();
                    crate::batch::pack_meshes(&slots.draws[slot..slot + 1], &mut packed);
                    gpu[slot * stride..(slot + 1) * stride].copy_from_slice(&packed);
                }
            }
            let visible: Vec<u8> = slots
                .order
                .iter()
                .flat_map(|slot| gpu[slot * stride..(slot + 1) * stride].iter().copied())
                .collect();
            let mut expected = Vec::new();
            crate::batch::pack_meshes(&draws, &mut expected);
            assert_eq!(visible, expected, "step {step}");
        }
    }
}
