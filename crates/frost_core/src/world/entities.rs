//! Entity lifetime and names.
use super::{next_version, ComponentId, Entity, Handle, World, WorldError};
use crate::schema::Value;
use std::collections::btree_map::Entry;
use std::sync::Arc;

impl World {
    /// Creates an entity with no components.
    pub fn spawn(&mut self) -> Entity {
        let entity = match self.free.pop() {
            Some(index) => {
                self.alive[index as usize] = true;
                Entity { index, generation: self.generations[index as usize] }
            }
            None => {
                self.generations.push(0);
                self.alive.push(true);
                Entity { index: self.generations.len() as u32 - 1, generation: 0 }
            }
        };
        if let Some(tracker) = &mut self.tracker {
            tracker.made(entity);
        }
        self.reshaped = next_version();
        entity
    }

    /// Adds a component with some of its fields set: what [`World::insert`] and then a
    /// [`World::put`] of each value come to, in one pass over the columns, the values
    /// moved in where those would copy each twice. For what a system makes many of a
    /// step (a tween). A value of another type than its field leaves the field's
    /// default, as `put` leaves it.
    pub fn insert_holding<const N: usize>(
        &mut self,
        entity: Entity,
        component: ComponentId,
        values: [(Handle, Value); N],
    ) -> Result<(), WorldError> {
        // Who writes each field is kept by `put`, a parent is found by it, and an entity
        // that has the component has no row to make.
        if self.tracker.is_some() || self.parents.component == Some(component) || self.has(entity, component)
        {
            self.insert(entity, component)?;
            for (field, value) in &values {
                self.put(entity, *field, value);
            }
            return Ok(());
        }
        if !self.is_alive(entity) {
            return Err(WorldError::DeadEntity);
        }
        let store = &mut self.stores[component.place()];
        let slot = entity.index as usize;
        if store.row_of.len() <= slot {
            store.row_of.resize(slot + 1, super::NO_ROW);
        }
        store.row_of[slot] = store.rows.len() as u32;
        store.rows.push(entity.index);
        store.changed.push(self.change_tick);
        store.shape = next_version();
        self.reshaped = store.shape;
        store.stamps.push(store.shape);
        store.writes.push(store.shape, entity.index);
        let rows = store.rows.len();
        if store.room(&mut self.arena, rows, rows - 1) && self.arena.sparse() {
            self.pack();
        }
        let store = &mut self.stores[component.place()];
        let mut values = values.map(Some);
        for at in 0..store.columns.len() {
            let kind = store.columns[at].field_type();
            // The last of two values for one field is the one a `put` of each would leave.
            let given = values.iter_mut().rev().find(|value| {
                value.as_ref().is_some_and(|(handle, value)| {
                    handle.component == component
                        && handle.column as usize == at
                        && value.field_type() == kind
                })
            });
            let value = match given.and_then(Option::take) {
                Some((_, value)) => value,
                None => store.schema.fields()[at].default.clone(),
            };
            store.push(&mut self.arena, at, value);
        }
        Ok(())
    }

    /// Removes an entity and all its components, and what is under it (`Parent`), and what
    /// is under that. Returns false if it was already gone.
    pub fn despawn(&mut self, entity: Entity) -> bool {
        self.remove_with(entity, false)
    }

    /// [`World::despawn`] as a game's author asks for it (a script's `despawn`, the
    /// protocol's `world.despawn`): a UI node takes the nodes in it too (`Node.parent`), and
    /// the nodes in those, whichever of the things that go they are in. The engine's own
    /// despawns of every thing (a scene that starts) use [`World::despawn`], which frees
    /// the slots in the order it always did.
    pub fn despawn_with_nodes(&mut self, entity: Entity) -> bool {
        self.remove_with(entity, true)
    }

    fn remove_with(&mut self, entity: Entity, nodes: bool) -> bool {
        if !self.is_alive(entity) {
            return false;
        }
        // What is under it goes with it, once it is gone, so a loop of parents ends.
        if self.name_of(entity).is_some()
            && self.parents.component.is_some_and(|parent| !self.is_empty(parent))
        {
            self.parents_by_name();
        }
        let mut under = self.under(entity);
        if nodes {
            under.extend(self.nodes_in(entity));
        }
        for store in &mut self.stores {
            store.remove(&mut self.arena, entity.index);
        }
        self.parents.under.put(entity.index, None);
        let slot = entity.index as usize;
        if let Some(tracker) = &mut self.tracker {
            tracker.gone(entity, self.name_of.get(slot).and_then(Option::as_deref));
        }
        if self.name_of.get(slot).is_some_and(Option::is_some) {
            if let Some(name) = Arc::make_mut(&mut self.name_of)[slot].take() {
                Arc::make_mut(&mut self.names).remove(&name);
            }
            self.renamed = next_version();
        }
        if let Some(parent) = self.parents.slots.get_mut(slot) {
            *parent = None;
        }
        self.alive[slot] = false;
        self.reshaped = next_version();
        self.generations[slot] = self.generations[slot].wrapping_add(1);
        self.free.push(entity.index);
        for child in under {
            self.remove_with(child, nodes);
        }
        true
    }

    /// Gives a living entity a name, by which [`World::named`] finds it until it is
    /// despawned. A name is part of the world: a clone carries it and the checksum covers
    /// it. An entity has one name at most, so naming it again renames it. Fails with
    /// [`WorldError::DuplicateName`] when another living entity has the name, and with
    /// [`WorldError::DeadEntity`].
    pub fn name(&mut self, entity: Entity, name: &str) -> Result<(), WorldError> {
        if !self.is_alive(entity) {
            return Err(WorldError::DeadEntity);
        }
        // One search of the map: the name is taken by another, is this thing's already, or
        // goes in. A load names a million things.
        let names = Arc::make_mut(&mut self.names);
        match names.entry(name.to_owned()) {
            Entry::Occupied(held) if *held.get() == entity => return Ok(()),
            Entry::Occupied(_) => return Err(WorldError::DuplicateName(name.to_owned())),
            Entry::Vacant(place) => drop(place.insert(entity)),
        }
        let slot = entity.index as usize;
        let name_of = Arc::make_mut(&mut self.name_of);
        if name_of.len() <= slot {
            name_of.resize(slot + 1, None);
        }
        // A rename: the old name, which is not the new one, goes.
        let old = name_of[slot].replace(name.to_owned());
        if let Some(old) = &old {
            names.remove(old);
        }
        self.resolve_named_parents(old.as_deref(), name);
        self.renamed = next_version();
        self.reshaped = self.renamed;
        Ok(())
    }

    /// The living entity that has this name.
    pub fn named(&self, name: &str) -> Option<Entity> {
        self.names.get(name).copied()
    }

    /// An entity's name, when it is alive and has one.
    pub fn name_of(&self, entity: Entity) -> Option<&str> {
        let name = self.name_of.get(entity.index as usize)?.as_deref()?;
        self.is_alive(entity).then_some(name)
    }

    /// Every name with its entity, in name order.
    pub fn names(&self) -> impl Iterator<Item = (&str, Entity)> {
        self.names.iter().map(|(name, entity)| (name.as_str(), *entity))
    }

    /// Whether this handle still names a living entity.
    #[inline]
    pub fn is_alive(&self, entity: Entity) -> bool {
        let slot = entity.index as usize;
        slot < self.alive.len() && self.alive[slot] && self.generations[slot] == entity.generation
    }

    /// The living entity in slot `index`, if there is one: how a slot and a generation
    /// kept as two numbers in a component become an entity again.
    #[inline]
    pub fn entity_at(&self, index: u32) -> Option<Entity> {
        let alive = self.alive.get(index as usize).copied().unwrap_or(false);
        alive.then(|| Entity { index, generation: self.generations[index as usize] })
    }

    /// Every living entity, in slot order.
    pub fn living(&self) -> impl Iterator<Item = Entity> + '_ {
        self.alive
            .iter()
            .zip(&self.generations)
            .enumerate()
            .filter(|(_, (alive, _))| **alive)
            .map(|(index, (_, generation))| Entity { index: index as u32, generation: *generation })
    }

    /// How many entities are alive.
    pub fn entity_count(&self) -> usize {
        self.generations.len() - self.free.len()
    }
}
