//! Whether every `Mesh` still names a model handed over, without reading each of them:
//! after a look at all that found none missing, only what was written since is read. Any
//! doubt is answered "no", and the caller looks at all again ([`Renderer::missing_model`]),
//! so what is reported, and which first, is what a look at all says.

use frost_core::World;

use crate::meshes::DECLARED;
use crate::Renderer;

/// A look at every `Mesh` of a world that found each model handed over.
#[derive(Clone, Copy, Debug)]
pub struct ModelsKnown {
    /// The world looked at: one put back, or made by a load, is another.
    lineage: u64,
    mark: u64,
    /// How many models there were. Models are only ever added, or kept anew by their name.
    models: usize,
    /// The world's meshes as they were ([`World::meshes_written`]): one a script took away
    /// may still be named.
    meshes: u64,
}

impl Renderer {
    /// What to ask [`Renderer::still_known`] with, once nothing was missing from `world`.
    pub fn models_known(&self, world: &World) -> ModelsKnown {
        ModelsKnown {
            lineage: world.lineage(),
            mark: world.mark(),
            models: self.meshes.len(),
            meshes: world.meshes_written(),
        }
    }

    /// Whether every `Mesh` written since `then` names a model handed over, in the world
    /// and with the models there were then. False is no answer but "look at all again".
    /// (A journal that lost writes answers with every row written since, by its stamp.)
    pub fn still_known(&self, world: &World, then: ModelsKnown) -> bool {
        if then.lineage != world.lineage()
            || then.models != self.meshes.len()
            || then.meshes != world.meshes_written()
        {
            return false;
        }
        let Some(solid) = &self.solid else { return true };
        let files = world.column_str(solid.mesh, "file").expect(DECLARED);
        let mut known = true;
        world.visit_written_since(solid.mesh, then.mark, |entity| {
            let row = world.row(entity, solid.mesh);
            known = known && row.is_none_or(|row| self.knows(world, &files[row]));
        });
        known
    }

    /// Whether `file` is a model handed over, a mesh a script built, or the empty name,
    /// which is no model.
    pub(crate) fn knows(&self, world: &World, file: &str) -> bool {
        file.is_empty() || world.mesh_version(file) != 0 || self.meshes.iter().any(|(known, _)| known == file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use frost_core::{Entity, Space, Value};

    /// A world of `count` things, each a `Mesh` of the model `a`, and what draws it.
    fn made(count: usize) -> (World, Renderer, Vec<Entity>) {
        let mut world = World::new();
        let mut renderer = Renderer::in_space(&mut world, false, Space::Three).unwrap();
        renderer.set_model("a", Vec::new());
        let mesh = world.component("Mesh").unwrap();
        let things: Vec<_> = (0..count).map(|_| world.spawn()).collect();
        for &thing in &things {
            world.insert(thing, mesh).unwrap();
            name(&mut world, thing, "a");
        }
        (world, renderer, things)
    }

    fn name(world: &mut World, thing: Entity, file: &str) {
        let mesh = world.component("Mesh").unwrap();
        world.set(thing, mesh, "file", Value::Str(file.to_owned())).unwrap();
    }

    #[test]
    fn a_write_is_seen_and_only_one_that_names_no_model_is_doubted() {
        let (mut world, renderer, things) = made(9);
        assert!(renderer.missing_model(&world).is_none());
        let then = renderer.models_known(&world);
        assert!(renderer.still_known(&world, then));
        name(&mut world, things[3], "");
        name(&mut world, things[4], "a");
        assert!(renderer.still_known(&world, then));
        name(&mut world, things[4], "lost");
        assert!(!renderer.still_known(&world, then));
        // Gone with the thing that named it.
        world.despawn(things[4]);
        assert!(renderer.still_known(&world, then) && renderer.missing_model(&world).is_none());
        // A thing made since, in the slot of the one that went.
        let mesh = world.component("Mesh").unwrap();
        let made = world.spawn();
        world.insert(made, mesh).unwrap();
        name(&mut world, made, "lost");
        assert!(!renderer.still_known(&world, then));
    }

    #[test]
    fn a_lost_journal_does_not_lose_the_write() {
        let (mut world, renderer, things) = made(9);
        let then = renderer.models_known(&world);
        name(&mut world, things[7], "lost");
        // Many more writes than the journal keeps, every one of them of a known model.
        for at in 0..10_000 {
            name(&mut world, things[at % 7], "a");
        }
        assert!(!renderer.still_known(&world, then));
        name(&mut world, things[7], "a");
        assert!(renderer.still_known(&world, then));
    }

    #[test]
    fn a_world_put_back_is_looked_at_whole() {
        let (mut world, renderer, things) = made(9);
        name(&mut world, things[2], "lost");
        let kept = world.clone();
        name(&mut world, things[2], "a");
        assert!(renderer.missing_model(&world).is_none());
        let then = renderer.models_known(&world);
        // The write that names no model is older than the mark: only the lineage tells.
        world.clone_from(&kept);
        assert!(!renderer.still_known(&world, then));
        assert_eq!(renderer.missing_model(&world), Some((things[2], "lost")));
    }

    #[test]
    fn another_list_of_models_is_looked_at_whole() {
        let (world, mut renderer, _) = made(9);
        let then = renderer.models_known(&world);
        renderer.set_model("b", Vec::new());
        assert!(!renderer.still_known(&world, then));
        assert!(renderer.still_known(&world, renderer.models_known(&world)));
        // Another renderer, as a load makes, was handed none.
        let (_, other, _) = made(0);
        let none = Renderer { meshes: Vec::new(), ..other };
        assert!(!none.still_known(&world, then));
    }
}
