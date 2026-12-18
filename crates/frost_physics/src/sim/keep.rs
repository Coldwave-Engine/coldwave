//! The simulation kept and put back: what a snapshot of a game holds of its physics.
//!
//! The world's components say where every body is and how it moves, and that is not all
//! of it: Box2D remembers which contacts it has warmed up, which bodies sleep and in what
//! order it solves them, and the next step depends on each. So a snapshot keeps Box2D's
//! own image of itself beside this crate's bookkeeping, and putting both back gives the
//! very bits a game that was never interrupted would go on to.

use std::collections::BTreeMap;

use frost_core::Entity;

use super::{From, Pose, Record, Sim, Tiles, PLATFORM};
use crate::joints::Joints;
use crate::mover::ONE_WAY;

/// One moment of a [`Sim`]: see the top of this file.
#[derive(Clone, Debug)]
pub(crate) struct Kept {
    image: Vec<u8>,
    slots: Vec<Option<Record>>,
    joints: Joints,
    warnings: Vec<String>,
    touching: BTreeMap<(u32, u32), u32>,
    inside: BTreeMap<(u32, u32), u32>,
    waiting: Vec<(u8, Entity, Entity)>,
    grounds: Vec<(Entity, Entity)>,
}

impl Kept {
    /// About how many bytes it takes to keep.
    pub(crate) fn bytes(&self) -> usize {
        let pairs = self.touching.len() + self.inside.len();
        self.image.len() + self.slots.len() * size_of::<Option<Record>>() + pairs * 12
    }
}

impl Sim {
    /// How many bodies Box2D moves in its next step: those that do not sleep.
    pub(crate) fn awake(&self) -> usize {
        self.space.awake()
    }

    /// The simulation as it stands between two steps.
    pub(crate) fn keep(&self) -> Kept {
        Kept {
            image: self.space.image(),
            slots: self.slots.clone(),
            joints: self.joints.clone(),
            warnings: self.warnings.clone(),
            touching: self.touching.clone(),
            inside: self.inside.clone(),
            waiting: self.waiting.clone(),
            grounds: self.grounds.clone(),
        }
    }

    /// Makes the simulation what it was when `kept` was taken from it: from this
    /// simulation, or from another of the same game (another session, a game loaded
    /// again). The world's components must be put back to that moment too: this crate
    /// reads them again in the next step, and they are what it compares its bodies with.
    pub(crate) fn put_back(&mut self, kept: &Kept) {
        let put = self.try_put_back(kept);
        assert!(put.is_ok(), "E1115: {}", put.err().unwrap_or_default());
    }

    /// [`Sim::put_back`] of a moment that may not be one this program took (bytes from
    /// another machine): Box2D's refusal of the image, or bodies that are not the
    /// image's, is an error and not a panic. After an error the simulation is no longer
    /// whole: the caller drops it.
    pub(crate) fn try_put_back(&mut self, kept: &Kept) -> Result<(), String> {
        if !self.space.try_put_back(&kept.image) {
            return Err("Box2D refused the image of a snapshot".to_owned());
        }
        // The handles kept beside the image named the space it was taken from: they are
        // made this one's, and each is checked to name a body the image made before
        // anything asks Box2D of it.
        let space = &self.space;
        let own = |record: &Record| Record { body: space.own(record.body), ..record.clone() };
        self.slots = kept.slots.iter().map(|slot| slot.as_ref().map(own)).collect();
        self.stood += 1;
        self.joints.clone_from(&kept.joints);
        let held =
            self.joints.own(&self.space) && self.slots.iter().flatten().all(|one| self.space.holds(one.body));
        if !held {
            return Err("a snapshot's bodies are not those of Box2D's image kept with them".to_owned());
        }
        self.warnings.clone_from(&kept.warnings);
        self.touching.clone_from(&kept.touching);
        self.inside.clone_from(&kept.inside);
        self.waiting.clone_from(&kept.waiting);
        self.grounds.clone_from(&kept.grounds);
        // Box2D's image leaves the shapes' tags out: each is its entity's slot, with
        // one bit on a one-way platform, which the shape's own category says.
        for (slot, record) in self.slots.iter().enumerate() {
            if let Some(record) = record {
                self.space.tag(record.body, slot as u32, ONE_WAY, 0xffff << PLATFORM);
            }
        }
        Ok(())
    }
}

// The byte form of a moment of the simulation, for a moment sent to a player who joins
// late: Box2D's image as it is, and this crate's records beside it.

frost_core::bytes_struct!(Pose { x, y, angle, vx, vy, spin });
frost_core::bytes_struct!(Tiles { rows, solid, one_way, tile, at, scale, layer, mask, friction, bounce });
frost_core::bytes_struct!(Record { entity, body, from, wrote, seen });
frost_core::bytes_struct!(Kept { image, slots, joints, warnings, touching, inside, waiting, grounds });

impl frost_core::bytes::Bytes for From {
    fn put(&self, w: &mut frost_core::bytes::Writer) {
        match self {
            From::Collider(made, form) => {
                w.put(&0_u8);
                w.put(made);
                w.put(form);
            }
            From::Tiles(tiles, closed, lines) => {
                w.put(&1_u8);
                w.put(tiles);
                w.put(closed);
                w.put(lines);
            }
        }
    }
    fn take(r: &mut frost_core::bytes::Reader<'_>) -> Result<Self, frost_core::bytes::BytesError> {
        Ok(match r.take::<u8>()? {
            0 => From::Collider(r.take()?, r.take()?),
            1 => From::Tiles(r.take()?, r.take()?, r.take()?),
            n => return Err(frost_core::bytes::BytesError(format!("{n} is not what a body is made from"))),
        })
    }
}
