//! The models a 3D collider of shape "mesh" or "hull" is made from: those of the model
//! files a game loads, given once ([`crate::Physics3d::set_model`]), and those of the
//! meshes its scripts build, read from the world as a collider asks for one.
//!
//! A body names its model by a key, the hash of the model's corners and triangles, never
//! by a place in a list: so a mesh rewritten is another model and its colliders are made
//! again; a snapshot's body finds the model it was made of, which the snapshot keeps with
//! it while it holds such a body; and a model of a script's mesh that no body is made of
//! any more is let go.

use std::sync::Arc;

use frost_core::{Built, World};

use super::Sim;
use crate::jolt::{Form, Model};

impl Sim {
    /// See [`crate::Physics3d::set_model`].
    pub(crate) fn set_model(&mut self, name: &str, points: &[[f32; 3]], triangles: &[[u32; 3]]) {
        let model = self.model_of(name, Built::shape_hash(points, triangles), false, points, triangles);
        let known = |known: &Arc<Model>| known.name == name && !known.built;
        match self.space.models.iter_mut().find(|kept| known(kept)) {
            Some(kept) => *kept = Arc::new(model),
            None => self.space.models.push(Arc::new(model)),
        }
    }

    /// See [`crate::Physics3d::take_model`].
    pub(crate) fn take_model(&mut self, name: &str, before: &Self) -> bool {
        let known = |known: &&Arc<Model>| known.name == name && !known.built;
        let model = before.space.models.iter().find(known);
        let Some(model) = model.filter(|_| self.settings.unit == before.settings.unit) else { return false };
        self.space.models.retain(|kept| !known(&kept));
        self.space.models.push(Arc::clone(model));
        true
    }

    /// A model of `points` and `triangles` (in world units) kept in metres, corners at the
    /// same place made one (a model drawn with a corner a face, as a flat-shaded one is, is
    /// joined at its edges, so what slides over it does not catch on them), with only the
    /// triangles whose three corners are among its corners and are three places.
    fn model_of(
        &self,
        name: &str,
        key: u64,
        built: bool,
        points: &[[f32; 3]],
        triangles: &[[u32; 3]],
    ) -> Model {
        let unit = self.settings.unit;
        let mut kept: Vec<[f32; 3]> = Vec::new();
        let mut known = std::collections::HashMap::new();
        let one: Vec<u32> = points
            .iter()
            .map(|at| {
                let at = at.map(|side| side / unit);
                *known.entry(at.map(f32::to_bits)).or_insert_with(|| {
                    kept.push(at);
                    kept.len() as u32 - 1
                })
            })
            .collect();
        let triangles = triangles.iter().filter_map(|three| {
            let [a, b, c] = three.map(|at| one.get(at as usize).copied());
            let three = [a?, b?, c?];
            (three[0] != three[1] && three[1] != three[2] && three[0] != three[2]).then_some(three)
        });
        Model { name: name.to_owned(), key, built, points: kept, triangles: triangles.collect() }
    }

    /// Makes the mesh a script built as `file` a model, when it is not one yet: what a
    /// collider of shape "mesh" or "hull" on a thing whose `Mesh` names it is made of.
    pub(super) fn take_mesh(&mut self, world: &World, file: &str) {
        if let (Some(key), Some(mesh)) = (world.mesh_hash(file), world.mesh(file)) {
            if self.space.model(key).is_none() {
                let model = self.model_of(file, key, true, &mesh.points, &mesh.triangles);
                self.space.models.push(Arc::new(model));
            }
        }
    }

    /// The key of the model `Mesh.file` names as `file`: the mesh a script built under that
    /// name, once [`Sim::take_mesh`] made it one, else the model file of that name the game
    /// loaded. None when it is neither.
    pub(super) fn model_key(&self, world: &World, file: &str) -> Option<u64> {
        match world.mesh_hash(file) {
            Some(key) => self.space.model(key).map(|model| model.key),
            None => self
                .space
                .models
                .iter()
                .find(|model| model.name == file && !model.built)
                .map(|model| model.key),
        }
    }

    /// The models of scripts' meshes that a body here is made of: what a snapshot keeps.
    pub(super) fn built_models(&self) -> Vec<Arc<Model>> {
        let used = self.used_keys();
        self.space.models.iter().filter(|model| model.built && used.contains(&model.key)).cloned().collect()
    }

    /// Gives back a snapshot's models of scripts' meshes this space has let go of.
    pub(super) fn take_models(&mut self, models: &[Arc<Model>]) {
        for model in models {
            if self.space.model(model.key).is_none() {
                self.space.models.push(Arc::clone(model));
            }
        }
    }

    /// Lets go of the models of scripts' meshes no body is made of.
    pub(super) fn let_go_of_models(&mut self) {
        if !self.space.models.iter().any(|model| model.built) {
            return;
        }
        let used = self.used_keys();
        self.space.models.retain(|model| !model.built || used.contains(&model.key));
    }

    /// The keys of the models the bodies are made of, in order, each once.
    fn used_keys(&self) -> Vec<u64> {
        let mut used: Vec<u64> = self
            .slots
            .iter()
            .flatten()
            .filter_map(|record| match record.made.form {
                Form::Mesh(key, _) | Form::Hull(key, _) => Some(key),
                _ => None,
            })
            .collect();
        used.sort_unstable();
        used.dedup();
        used
    }

    /// The colliders made of a script's mesh: looked at again when a mesh is written.
    pub(super) fn of_meshes(&self, into: &mut Vec<frost_core::Entity>) {
        if !self.space.models.iter().any(|model| model.built) {
            return;
        }
        let built = |key: u64| self.space.model(key).is_some_and(|model| model.built);
        into.extend(self.slots.iter().flatten().filter_map(|record| match record.made.form {
            Form::Mesh(key, _) | Form::Hull(key, _) if built(key) => Some(record.entity),
            _ => None,
        }));
    }
}
