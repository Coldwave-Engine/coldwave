//! Shadow squares kept from one frame to the next. A square of a shadow map (the sun's map
//! or one of its cascades, the one spot's map, a face of the atlas) is drawn again only when
//! what it would be drawn from is not what it was drawn from: it was not drawn by this
//! runner's last frame that cast shadows, or with another face (matrix, lift, bias, corner
//! or side, bit for bit), or a draw that moved meets its view, where it was or where it is.
//!
//! A draw moved, against the last frame that cast shadows, when its instance changed (its
//! slot's [`Slots::dirty`]), it came or went, its passes ([`Batch::visibility`]), mesh,
//! material or ground tile changed, it is posed and the frame's joints changed, or its
//! material bends its corners (a `vertex` function) and the clock or the materials' numbers
//! changed. A mesh made or written over on the device forgets everything ([`Kept::forget`]),
//! as does a frame that casts no shadow and one that was not shown for a pipeline not built.
//!
//! What is compared is the frame's batch against a record of what each map holds, kept
//! beside the maps: nothing is read from the world, so a frame casts the same shadows
//! however the world came to be as it is (a seek, a put-back, a frame drawn aside, an eye).

use super::super::slots::Slots;
use crate::graph::MaterialSpec;
use crate::{Batch, ShadowFace};

/// The maps whose squares are kept: the sun's, the spot's and the atlas.
pub(crate) const MAPS: usize = 3;
/// The atlas among [`MAPS`]; the sun's is 0 and the spot's 1, as the runner numbers them.
pub(crate) const ATLAS: usize = 2;

/// A draw's ball where the bounds do not say it: one that meets every view.
const UNKNOWN: [f32; 4] = [0.0, 0.0, 0.0, -1.0];

/// What a draw was cast from, besides its instance: its ball's bits, passes, mesh, material
/// and ground tile.
type Held = ([u32; 4], u32, u32, u32, Option<(u32, u32, bool)>);

#[derive(Debug, Default)]
pub(crate) struct Kept {
    /// By slot, what its draw was in the last frame that cast shadows, and its ball.
    slots: Vec<Option<(Held, [f32; 4])>>,
    seen: Vec<bool>,
    /// The joints, the materials' numbers and the clock that frame, as bits.
    joints: Vec<[f32; 4]>,
    numbers: Vec<[f32; 16]>,
    clock: Option<u32>,
    /// The balls of the draws that moved this frame, where they were and where they are.
    moved: Vec<[f32; 4]>,
    /// The squares each map holds.
    maps: [Vec<ShadowFace>; MAPS],
}

impl Kept {
    /// Forgets every square: the next frame draws each it asks for.
    pub(crate) fn forget(&mut self) {
        self.slots.clear();
        self.maps.iter_mut().for_each(Vec::clear);
        self.joints.clear();
        self.numbers.clear();
        self.clock = None;
    }

    /// Works out which of the frame's draws moved since the last frame that cast shadows,
    /// right after `slots` took the frame's draws; forgets everything in a frame that casts
    /// none. `materials` are the graph's, by which a draw's corners may be bent.
    pub(crate) fn follow(&mut self, batch: &Batch<'_>, slots: &Slots, materials: &[MaterialSpec]) {
        self.moved.clear();
        let view = &batch.view;
        if view.shadow.is_none() && view.spot_shadow.is_none() && view.faces.iter().all(Option::is_none) {
            self.forget();
            return;
        }
        let _span = frost_profile::span("render.kept_shadows");
        let joints = changed(&mut self.joints, batch.joints);
        let clock = self.clock.replace(view.clock.to_bits()) != Some(view.clock.to_bits());
        let numbers = changed(&mut self.numbers, &view.materials) || clock;
        let bends = |material: u32| {
            let material = (material as usize).checked_sub(1).and_then(|at| materials.get(at));
            material.is_some_and(|material| material.vertex.is_some())
        };
        self.seen.clear();
        self.seen.resize(self.slots.len(), false);
        // A speck casts no shadow.
        let end = batch.meshes.len() - (batch.specks as usize).min(batch.meshes.len());
        for (at, draw) in batch.meshes[..end].iter().enumerate() {
            let Some(&slot) = slots.order.get(at).filter(|slot| **slot != usize::MAX) else { continue };
            let ball = batch.bounds.get(at).copied().unwrap_or(UNKNOWN);
            let mask = batch.visibility.get(at).copied().unwrap_or(u32::MAX);
            let tile = draw.tile.map(|tile| (tile.level, tile.at, tile.casts));
            let held = (ball.map(f32::to_bits), mask, draw.mesh, draw.material, tile);
            if self.slots.len() <= slot {
                self.slots.resize(slot + 1, None);
                self.seen.resize(slot + 1, false);
            }
            self.seen[slot] = true;
            let was = self.slots[slot];
            let moved = was.is_none_or(|(was, _)| was != held)
                || slots.dirty.get(slot) != Some(&false)
                || (draw.skin != 0 && joints)
                || (numbers && bends(draw.material));
            if moved {
                // Where it was, when that is not where it is (a posed thing bent in place).
                self.moved.extend(
                    was.map(|(_, ball)| ball).filter(|was| was.map(f32::to_bits) != ball.map(f32::to_bits)),
                );
                self.moved.push(ball);
                self.slots[slot] = Some((held, ball));
            }
        }
        for (slot, seen) in self.slots.iter_mut().zip(&self.seen) {
            if !seen {
                self.moved.extend(slot.take().map(|(_, ball)| ball));
            }
        }
        // A square that a moved draw meets holds it no longer, whether or not this frame asks
        // for it: one left out of a frame (its light not shadowed then, a map not drawn) and
        // asked for again later is drawn again.
        let moved = &self.moved;
        if !moved.is_empty() {
            for held in &mut self.maps {
                held.retain(|square| {
                    let planes = crate::cull::planes(&square.shadow.clip);
                    !moved.iter().any(|ball| crate::cull::visible(*ball, &planes))
                });
            }
        }
    }

    /// Whether map `map` holds `face` as this frame would draw it.
    pub(crate) fn holds(&self, map: usize, face: &ShadowFace) -> bool {
        self.maps[map].iter().any(|held| same(held, face))
    }

    /// Notes that `face` was drawn into map `map`, which was cleared whole first when
    /// `cleared`: what it covered of the squares there is theirs no longer.
    pub(crate) fn drew(&mut self, map: usize, face: ShadowFace, cleared: bool) {
        let held = &mut self.maps[map];
        if cleared {
            held.clear();
        }
        let meets = |a: &ShadowFace| {
            (0..2).all(|k| a.at[k] < face.at[k] + face.side && face.at[k] < a.at[k] + a.side)
        };
        held.retain(|square| !meets(square));
        held.push(face);
    }
}

/// Whether two faces are the same bit for bit.
fn same(a: &ShadowFace, b: &ShadowFace) -> bool {
    let bits = |face: &ShadowFace| {
        let shadow = face.shadow;
        (shadow.clip.map(f32::to_bits), shadow.lift.to_bits(), shadow.bias.to_bits(), face.at, face.side)
    };
    bits(a) == bits(b)
}

/// Whether `now`'s bits differ from `kept`'s, which then holds them. A frame of posed things
/// has thousands of joints: the compare stops at the first that differs and the copy is
/// whole, so a frame whose joints all moved costs a copy and not a compare.
fn changed<const N: usize>(kept: &mut Vec<[f32; N]>, now: &[[f32; N]]) -> bool {
    let bits = |row: &[f32; N]| row.map(f32::to_bits);
    let same = kept.len() == now.len() && kept.iter().zip(now).all(|(a, b)| bits(a) == bits(b));
    if !same {
        kept.clear();
        kept.extend_from_slice(now);
    }
    !same
}
