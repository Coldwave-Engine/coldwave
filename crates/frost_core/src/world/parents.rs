//! Resolve text only on a Parent write, a rename or a snapshot read. Hot reads index
//! generation-bearing handles. This is derived data, outside snapshots and checksums.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::{ComponentId, Entity, World};

#[derive(Clone, Debug, Default)]
pub(crate) struct Parents {
    pub(crate) component: Option<ComponentId>,
    pub(crate) slots: Vec<Option<Entity>>,
    pub(crate) under: Under,
}

/// Which slots give each name as their parent, so that naming or despawning one entity of
/// many does not read every `Parent`. Derived like the rest, and made only when it
/// pays: the first question after a world is made, cloned or read is answered by reading
/// the column, as it always was; the second makes this, and every `Parent` write keeps it
/// from then on. A clone starts without it, so a clone costs no more.
#[derive(Debug, Default)]
pub(crate) struct Under {
    asked: bool,
    made: bool,
    slots: BTreeMap<Arc<str>, BTreeSet<u32>>,
    of: Vec<Option<Arc<str>>>,
    /// How many rows were read to answer or to make this: what the tests count.
    #[cfg(test)]
    pub(crate) read: std::sync::atomic::AtomicUsize,
}

impl Clone for Under {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl Under {
    #[cfg(test)]
    pub(crate) fn reading(&self, rows: usize) {
        self.read.fetch_add(rows, std::sync::atomic::Ordering::Relaxed);
    }

    /// The slots whose `Parent` gives `name`, in slot order; None until this is made.
    pub(crate) fn of(&self, name: &str) -> Option<impl Iterator<Item = u32> + '_> {
        self.made.then(|| self.slots.get(name).into_iter().flatten().copied())
    }

    /// Keeps what a slot's `Parent` gives now: None for a slot with no `Parent`.
    pub(crate) fn put(&mut self, slot: u32, name: Option<&str>) {
        let at = slot as usize;
        if !self.made || self.of.get(at).map_or(name.is_none(), |old| old.as_deref() == name) {
            return;
        }
        if self.of.len() <= at {
            self.of.resize(at + 1, None);
        }
        if let Some(old) = self.of[at].take() {
            let emptied = self.slots.get_mut(&*old).is_some_and(|slots| {
                slots.remove(&slot);
                slots.is_empty()
            });
            if emptied {
                self.slots.remove(&*old);
            }
        }
        if let Some(name) = name {
            let key = self.slots.get_key_value(name).map_or_else(|| Arc::from(name), |(key, _)| key.clone());
            self.slots.entry(key.clone()).or_default().insert(slot);
            self.of[at] = Some(key);
        }
    }
}

impl World {
    /// Called by every write of a field: only a write to `Parent` has work here.
    #[inline]
    pub(super) fn resolve_parent(&mut self, entity: Entity, component: ComponentId) {
        if self.parents.component == Some(component) {
            self.resolve_parent_of(entity, component);
        }
    }

    fn resolve_parent_of(&mut self, entity: Entity, component: ComponentId) {
        let parent = match self.parent_name(entity) {
            "" => None,
            name => self.named(name),
        };
        let slot = entity.index() as usize;
        self.parents.slots.resize(self.parents.slots.len().max(slot + 1), None);
        self.parents.slots[slot] = parent;
        if self.parents.under.made {
            let mut under = std::mem::take(&mut self.parents.under);
            under.put(entity.index(), self.row(entity, component).map(|_| self.parent_name(entity)));
            self.parents.under = under;
        }
    }

    /// Whether [`Under`] can answer: it is made at the second asking.
    pub(super) fn parents_by_name(&mut self) -> bool {
        let Some(component) = self.parents.component else { return false };
        if self.parents.under.made || !std::mem::replace(&mut self.parents.under.asked, true) {
            return self.parents.under.made;
        }
        let mut under = std::mem::take(&mut self.parents.under);
        under.made = true;
        let names = self.column_str(component, "of").unwrap_or_default();
        for (entity, of) in self.entities(component).zip(names) {
            under.put(entity.index(), Some(of));
        }
        #[cfg(test)]
        under.reading(names.len());
        self.parents.under = under;
        true
    }

    pub(super) fn resolve_named_parents(&mut self, old: Option<&str>, name: &str) {
        let Some(component) = self.parents.component else { return };
        if self.is_empty(component) {
            return;
        }
        // Renaming breaks references to the old spelling, as before. Forward
        // references to the new spelling become live, including scene-load order.
        let changed: Vec<_> = if self.parents_by_name() {
            let under = &self.parents.under;
            let slots = [old, Some(name)].into_iter().flatten().filter_map(|name| under.of(name)).flatten();
            slots.filter_map(|slot| self.entity_at(slot)).collect()
        } else {
            #[cfg(test)]
            self.parents.under.reading(self.len(component));
            let Some(names) = self.column_str(component, "of") else { return };
            self.entities(component)
                .zip(names)
                .filter_map(|(entity, of)| (Some(of.as_str()) == old || of == name).then_some(entity))
                .collect()
        };
        for entity in changed {
            self.resolve_parent(entity, component);
        }
    }

    pub(super) fn resolve_parents(&mut self) {
        self.parents.slots.clear();
        self.parents.under = Under::default();
        let Some(component) = self.parents.component else { return };
        let entities: Vec<_> = self.entities(component).collect();
        for entity in entities {
            self.resolve_parent(entity, component);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parent_schema, Value};

    #[test]
    fn links_follow_writes_forward_names_renames_removal_and_generation_reuse() {
        let mut world = World::new();
        let parent = world.declare(parent_schema()).unwrap();
        let of = world.field(parent, "of").unwrap();
        let child = world.spawn();
        world.insert(child, parent).unwrap();
        world.set(child, parent, "of", Value::Str("later".into())).unwrap();
        assert_eq!(world.parent(child), None);
        let owner = world.spawn();
        world.name(owner, "later").unwrap();
        assert_eq!(world.parent(child), Some(owner));
        let sum = world.checksum();
        for _ in 0..10 {
            assert_eq!(world.parents(child), (vec![owner], true));
        }
        assert_eq!(world.checksum(), sum);
        let snapshot = world.clone();
        world.name(owner, "renamed").unwrap();
        assert_eq!(world.parent(child), None);
        assert!(world.put(child, of, &Value::Str("renamed".into())));
        assert_eq!(world.parent(child), Some(owner));
        assert!(world.remove(child, parent));
        assert_eq!(world.parent(child), None);
        world.insert(child, parent).unwrap();
        assert_eq!(world.parent(child), None);
        world = snapshot.clone();
        assert_eq!(world.parent(child), Some(owner));
        // Binary restoration reads a different set of names and Parent columns than
        // the template world's derived links. Resolve only after validating the bytes.
        let mut bytes = crate::bytes::Writer::new();
        snapshot.write_into(&mut bytes);
        world.name(owner, "other").unwrap();
        let bytes = bytes.into_bytes();
        let mut read = crate::bytes::Reader::new(&bytes);
        world = World::read_from(&mut read, &world).unwrap();
        assert_eq!(world.parent(child), Some(owner));
        assert_eq!(world.checksum(), sum);
        world.despawn(owner);
        assert!(!world.is_alive(child));
        let replacement = world.spawn();
        assert_eq!(replacement.index(), child.index());
        assert_ne!(replacement.generation(), child.generation());
        assert_eq!(world.parent(replacement), None);
        assert_eq!(world.parent(child), None);
    }

    fn read(world: &World) -> usize {
        world.parents.under.read.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// What a scene of things under one thing does: each is made, named and put
    /// under the first, and then, as a failed load or a scene left does, each is despawned.
    /// Reading every `Parent` at each name and each despawn is the square of the count;
    /// what is counted here is the rows read, so no clock is asked.
    #[test]
    fn naming_and_despawning_many_under_one_reads_each_parent_a_few_times() {
        const MANY: usize = 2_000;
        let mut world = World::new();
        let parent = world.declare(parent_schema()).unwrap();
        let mut made = Vec::new();
        for at in 0..MANY {
            let entity = world.spawn();
            world.name(entity, &format!("thing{at}")).unwrap();
            world.insert(entity, parent).unwrap();
            world.set(entity, parent, "of", Value::Str(if at == 0 { "" } else { "thing0" }.into())).unwrap();
            made.push(entity);
        }
        assert!(read(&world) <= 4, "{} rows read to name {MANY}", read(&world));
        assert_eq!(world.children(made[0]).len(), MANY - 1);
        assert_eq!(world.parent(made[MANY - 1]), Some(made[0]));
        // A clone has yet to make its own: one reading to answer, one to make, no more.
        let mut world = world.clone();
        for entity in made.iter().skip(1).rev() {
            assert!(world.despawn(*entity));
        }
        assert!(read(&world) <= 2 * MANY, "{} rows read to despawn {MANY}", read(&world));
        assert_eq!(world.children(made[0]), Vec::new());
        assert_eq!(world.entity_count(), 1);
    }

    /// The links and the children are what reading the columns says, whatever was written
    /// since: after each of many writes, names, removals and despawns, the world that kept
    /// which slot names which parent agrees with a clone of it, which reads.
    #[test]
    fn what_is_kept_by_name_is_what_reading_the_column_says() {
        let mut world = World::new();
        let parent = world.declare(parent_schema()).unwrap();
        let mut rng = crate::time::Rng::new(314);
        let names = ["", "a", "b", "c", "d"];
        let mut entities: Vec<Entity> = Vec::new();
        for step in 0..3_000 {
            let pick = |rng: &mut crate::time::Rng, len: usize| (rng.next_u64() % len as u64) as usize;
            let entity = match entities.is_empty() {
                true => None,
                false => Some(entities[pick(&mut rng, entities.len())]),
            };
            let name = names[pick(&mut rng, names.len())];
            match (pick(&mut rng, 7), entity) {
                (0, _) | (_, None) => entities.push(world.spawn()),
                (1, Some(entity)) => drop(world.name(entity, name)),
                (2, Some(entity)) => drop(world.insert(entity, parent)),
                (3 | 4, Some(entity)) => drop(world.set(entity, parent, "of", Value::Str(name.into()))),
                (5, Some(entity)) => drop(world.remove(entity, parent)),
                (_, Some(entity)) => {
                    world.despawn(entity);
                    entities.retain(|kept| world.is_alive(*kept));
                }
            }
            let reads = world.clone();
            let mut whole = reads.clone();
            whole.resolve_parents();
            for entity in &entities {
                assert_eq!(world.children(*entity), reads.children(*entity), "step {step}");
                assert_eq!(world.parent(*entity), whole.parent(*entity), "step {step}");
            }
        }
        assert!(world.parents.under.made);
    }
}
