//! What reading a joint need not work out again. A script asks for a dozen joints of one thing
//! in a step, and each is read off the whole pose: the clips, the layers and the `Bone`s,
//! which are the same until one of them is written. So a model keeps the pose of each thing
//! last asked for, before its limbs are bent, beside the versions of the rows it was worked out
//! from ([`World::row_version`]): equal versions are equal rows, in a copy of the world and
//! after going back to one too, so the joint has the same bits as one worked out anew.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use frost_assets::rig::{Local, Rig};
use frost_core::{Blend, ComponentId, Entity, Value, World, Written};

/// The most things a model keeps a pose of: past it all are let go.
const MOST: usize = 64;

/// The things that name one posed thing: the `Layer`s over it, its `Bone`s, what puts its
/// feet and hands, and its `Gaze`s. The `Bone`s are in the order of their rows, the others in
/// that of their slots.
#[derive(Clone, Debug, Default)]
pub(crate) struct Of {
    pub(super) layers: Vec<Entity>,
    pub(super) bones: Vec<Entity>,
    pub(super) feet: Vec<Entity>,
    pub(super) hands: Vec<Entity>,
    pub(super) gazes: Vec<Entity>,
}

/// The components whose `of` names a posed thing, in the order of [`Of`].
fn parts(world: &World) -> [Option<ComponentId>; 5] {
    [
        world.component(frost_core::LAYER),
        world.component("Bone"),
        frost_core::foot(world),
        frost_core::hand(world),
        frost_core::gaze(world),
    ]
}

impl Of {
    /// Those of `entity`.
    pub(super) fn the(world: &World, entity: Entity) -> Self {
        // A gaze with no `of` is its own thing's.
        let own = parts(world)[4].filter(|gaze| {
            world.has(entity, *gaze) && world.get(entity, *gaze, "of") == Ok(Value::Str(String::new()))
        });
        let own: Vec<Entity> = own.map(|_| entity).into_iter().collect();
        let Some(owner) = world.name_of(entity) else { return Self { gazes: own, ..Self::default() } };
        let [layers, bones, feet, hands, gazes] = parts(world).map(|part| -> Vec<Entity> {
            part.into_iter().flat_map(|part| super::naming(world, part, "of", owner)).collect()
        });
        let mut of = Self { layers, bones, feet, hands, gazes: [own, gazes].concat() };
        let pose = world.component("Pose");
        of.layers.retain(|&e| pose.is_some_and(|pose| world.has(e, pose)));
        for list in [&mut of.layers, &mut of.feet, &mut of.hands, &mut of.gazes] {
            list.sort_unstable_by_key(|e| e.index());
        }
        of
    }

    /// The versions of all that says who is in the lists: what is named what, whose `of` is
    /// what, and which things have a `Pose`.
    fn versions(world: &World) -> [u64; 7] {
        let [layers, bones, feet, hands, gazes] =
            parts(world).map(|part| part.and_then(|part| world.version(part, "of")).unwrap_or(0));
        let posed = world.component("Pose").map_or(0, |pose| world.rows_version(pose));
        [world.names_version(), posed, layers, bones, feet, hands, gazes]
    }

    /// The versions of the rows a pose of `entity` is worked out from, before its limbs are.
    fn rows<'a>(&'a self, world: &'a World, entity: Entity) -> impl Iterator<Item = u64> + 'a {
        let [pose, layer, bone] = ["Pose", frost_core::LAYER, "Bone"].map(|part| world.component(part));
        let version = |e, part: Option<ComponentId>| part.map_or(0, |part| world.row_version(e, part));
        let over = self.layers.iter().flat_map(move |&e| [version(e, layer), version(e, pose)]);
        std::iter::once(version(entity, pose))
            .chain(over)
            .chain(self.bones.iter().map(move |&e| version(e, bone)))
    }
}

/// The pose of one thing as it was last worked out, and what from.
#[derive(Debug, Default)]
struct Kept {
    entity: Option<Entity>,
    named: [u64; 7],
    of: Arc<Of>,
    rows: Vec<u64>,
    laid: Arc<Vec<Local>>,
}

/// The poses a model keeps, by the slot of the thing.
#[derive(Debug, Default)]
pub(crate) struct Poses(Mutex<BTreeMap<u32, Kept>>);

impl Poses {
    /// What names `entity` and its pose before its limbs are bent, as it was last worked out
    /// where nothing it is worked out from was written since.
    pub(super) fn laid(
        &self,
        (rig, blends): (&Rig, &[Blend]),
        world: &World,
        entity: Entity,
        written: &[Written],
    ) -> (Arc<Of>, Arc<Vec<Local>>) {
        // Taken out and put back, so that nothing waits while a pose is worked out.
        let mut kept = self.lock().remove(&entity.index()).unwrap_or_default();
        let named = Of::versions(world);
        if kept.entity != Some(entity) || kept.named != named {
            kept =
                Kept { entity: Some(entity), named, of: Arc::new(Of::the(world, entity)), ..Kept::default() };
        }
        let of = kept.of.clone();
        // What a step has queued has no version.
        let laid = match written.is_empty() {
            true if of.rows(world, entity).eq(kept.rows.iter().copied()) => kept.laid.clone(),
            true => {
                kept.laid = Arc::new(super::laid(rig, blends, world, entity, &of, written));
                kept.rows.clear();
                kept.rows.extend(of.rows(world, entity));
                kept.laid.clone()
            }
            false => Arc::new(super::laid(rig, blends, world, entity, &of, written)),
        };
        let mut poses = self.lock();
        if poses.len() >= MOST {
            poses.clear();
        }
        poses.insert(entity.index(), kept);
        (of, laid)
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<u32, Kept>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
