//! Render-only invalidation from ECS writes. Ancestor dependencies are built when the
//! hierarchy changes, so moving a parent dirties its children without walking every
//! child's ancestry every frame. Versions never enter the world or its checksum.
use frost_core::{ComponentId, Entity, World};

#[derive(Debug, Default)]
pub(crate) struct Changes {
    key: (u64, u64, u64),
    mark: u64,
    versions: Vec<(ComponentId, u64)>,
    descendants: Vec<(u32, u32)>,
    below: Vec<std::ops::Range<usize>>,
    joints: Vec<u32>,
    pub(crate) dirty: Vec<u32>,
    marked: Vec<bool>,
    pub(crate) all: bool,
}

impl Changes {
    pub(crate) fn read(&mut self, world: &World, names: &[&str]) {
        let parent = world.component("Parent");
        let key = (world.lineage(), world.names_version(), parent.map_or(0, |c| world.component_version(c)));
        self.all = self.key != key;
        for &slot in &self.dirty {
            self.marked[slot as usize] = false;
        }
        self.dirty.clear();
        if self.all {
            self.descendants.clear();
            self.joints.clear();
            if let Some(parent) = parent {
                for entity in world.entities(parent) {
                    let (chain, _) = world.parents(entity);
                    for above in chain {
                        self.descendants.push((above.index(), entity.index()));
                    }
                    if !world.parent_joint(entity).is_empty() {
                        self.joints.push(entity.index());
                    }
                }
            }
            self.descendants.sort_unstable();
            self.below.clear();
            let mut first = 0;
            while first < self.descendants.len() {
                let slot = self.descendants[first].0;
                let end = first + self.descendants[first..].partition_point(|(above, _)| *above == slot);
                self.below.resize(slot as usize + 1, 0..0);
                self.below[slot as usize] = first..end;
                first = end;
            }
            self.key = key;
        }
        for name in names {
            let Some(c) = world.component(name) else { continue };
            let version = world.component_version(c);
            let old = self.versions.iter_mut().find(|(known, _)| *known == c);
            if let Some((_, old)) = old {
                if *old == version {
                    continue;
                }
                *old = version;
            } else {
                self.versions.push((c, version));
                self.all = true;
            }
            self.all |= world.lost_since(c, self.mark);
            if !self.all {
                world.visit_written_since(c, self.mark, |entity| self.add(entity.index()));
            }
        }
        // A joint's pose may depend on the clock and a loader-supplied Skeleton. Keep
        // these attachments live even when no Transform was written this step.
        for at in 0..self.joints.len() {
            self.add(self.joints[at]);
        }
        let count = self.dirty.len();
        for at in 0..count {
            let slot = self.dirty[at];
            let range = self.below.get(slot as usize).cloned().unwrap_or(0..0);
            for at in range {
                self.add(self.descendants[at].1);
            }
        }

        self.mark = world.mark();
    }

    fn add(&mut self, slot: u32) {
        let at = slot as usize;
        self.marked.resize(self.marked.len().max(at + 1), false);
        if !self.marked[at] {
            self.marked[at] = true;
            self.dirty.push(slot);
        }
    }

    pub(crate) fn any(&self) -> bool {
        self.all || !self.dirty.is_empty()
    }

    pub(crate) fn has(&self, entity: Entity) -> bool {
        self.has_slot(entity.index())
    }

    pub(crate) fn has_slot(&self, slot: u32) -> bool {
        self.all || self.marked.get(slot as usize).copied().unwrap_or(false)
    }
}
