//! A joint override is an ordinary component, so every client writes the same state.
use crate::{Entity, Place, Schema, Value, World, Written};

/// One joint's absolute local rotation and optional absolute local translation.
/// Removing the component returns that joint to the clip (or rest).
pub fn bone_schema() -> Schema {
    Schema::new("Bone")
        .entity("of", "")
        .field("joint", Value::Str(String::new()))
        .field("qx", Value::F32(0.0))
        .field("qy", Value::F32(0.0))
        .field("qz", Value::F32(0.0))
        .field("qw", Value::F32(1.0))
        .field("translation", Value::Bool(false))
        .field("x", Value::F32(0.0))
        .field("y", Value::F32(0.0))
        .field("z", Value::F32(0.0))
}

/// How far a pose is worked out when a joint of it is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fitted {
    /// As the clips, blends, layers and `Bone`s place it: what a `Foot`'s step reads.
    Clips,
    /// With the head turned to what it looks at and the feet put on the ground too: what a
    /// `Hand` reads of another body, so two that hold each other end.
    Feet,
    /// With the hands on what they hold: all of it.
    Hands,
}

/// Immutable model data supplied by the loader, shared by snapshots. All mutable pose
/// data stays in components; the core knows neither an asset format nor a renderer.
pub trait Skeleton: std::fmt::Debug + Send + Sync {
    /// A named node's current pose in the model, before its entity's world placement,
    /// with the values of `written` read in place of their columns ([`Written`]).
    fn joint(&self, world: &World, entity: Entity, name: &str, written: &[Written]) -> Result<Place, String>;

    /// [`Skeleton::joint`] of a pose worked out only as far as `fitted`.
    fn joint_fitted(
        &self,
        world: &World,
        entity: Entity,
        name: &str,
        written: &[Written],
        fitted: Fitted,
    ) -> Result<Place, String> {
        let _ = fitted;
        self.joint(world, entity, name, written)
    }

    /// Whether the model's joint `end` has the two above it that a reach bends, and `mark`
    /// (unless empty) under it, and else what is wrong: nothing is posed.
    fn limb(&self, end: &str, mark: &str) -> Result<(), String> {
        let _ = (end, mark);
        Ok(())
    }

    /// Where the eyes of its head are in the model and which way it points, before any `Gaze`
    /// turns it ([`Fitted::Clips`]); or what is wrong.
    fn sight(&self, world: &World, entity: Entity) -> Result<crate::Sight, String> {
        let _ = (world, entity);
        Err("E0574: this model has no head".to_owned())
    }

    /// Whether the model has the one node `name`, and else what is wrong, as
    /// [`Skeleton::joint`] says it: nothing is posed, so a step can ask of every joint named.
    fn named(&self, name: &str) -> Result<(), String> {
        let _ = name;
        Ok(())
    }

    /// What is wrong with the `Bone`s of `entity` that can turn no joint of it, a line each:
    /// a pose leaves them out. Nothing is posed.
    fn turned(&self, world: &World, entity: Entity) -> Vec<String> {
        let _ = (world, entity);
        Vec::new()
    }

    /// How far the model's clip `clip` has carried its root over the ground `time` seconds
    /// into it, in the model (root motion, `[poses]` `root`): None for a clip that carries
    /// nothing.
    fn travelled(&self, clip: &str, time: f32) -> Option<[f32; 3]> {
        let _ = (clip, time);
        None
    }

    /// How much more ground a round of the model's clip `clip` covers than `[poses]` says
    /// of that clip: other than 1 for a clip fitted to this model from a body with legs of
    /// another length (a model's rig file), whose feet keep to the ground at that much more
    /// speed.
    fn pace(&self, clip: &str) -> f32 {
        let _ = clip;
        1.0
    }

    /// Whether any clip's [`Skeleton::pace`] is other than 1: a world with no such model
    /// never asks for one.
    fn paced(&self) -> bool {
        false
    }
}

/// The loaded models' skeletons by file, and whether any of them has a clip of a pace of
/// its own ([`Skeleton::paced`]): a world with none asks no clip for its pace.
#[derive(Clone, Debug, Default)]
pub(crate) struct Skeletons {
    of: std::collections::BTreeMap<String, std::sync::Arc<dyn Skeleton>>,
    pub(crate) paced: bool,
    /// Another whenever a model is loaded, or loaded again.
    version: u64,
}

impl World {
    /// Installs the immutable skeleton of a loaded model. This is file data, not state.
    pub fn set_skeleton(&mut self, file: &str, skeleton: std::sync::Arc<dyn Skeleton>) {
        self.skeletons.of.insert(file.to_owned(), skeleton);
        self.skeletons.paced = self.skeletons.of.values().any(|skeleton| skeleton.paced());
        self.skeletons.version = self.mark();
    }

    /// The version of the models' skeletons, as [`World::names_version`] is of the names.
    pub fn skeletons_version(&self) -> u64 {
        self.skeletons.version
    }

    /// The [`Skeleton::pace`] of `clip` in the model `entity` is drawn as: 1 for a thing
    /// with no such model.
    pub(crate) fn pace_of(&self, entity: Entity, clip: &str) -> f32 {
        let file = self.component("Mesh").and_then(|mesh| self.get(entity, mesh, "file").ok());
        match file {
            Some(Value::Str(file)) => {
                self.skeletons.of.get(&file).map_or(1.0, |skeleton| skeleton.pace(clip))
            }
            _ => 1.0,
        }
    }

    /// The joint in its model's coordinates, sampled from the live components.
    pub fn joint_local(&self, entity: Entity, name: &str) -> Result<Place, String> {
        self.joint_local_with(entity, name, &[])
    }

    /// [`World::joint_local`] with values not yet in their columns ([`Written`]), which
    /// the skeleton reads. The model's file is read from its column.
    pub fn joint_local_with(&self, entity: Entity, name: &str, written: &[Written]) -> Result<Place, String> {
        self.skeleton_of(entity)?.joint(self, entity, name, written)
    }

    /// The skeleton of the model the thing's `Mesh` names.
    pub fn skeleton_of(&self, entity: Entity) -> Result<&dyn Skeleton, String> {
        let mesh = self.component("Mesh");
        let file = mesh.and_then(|mesh| self.column_str(mesh, "file")?.get(self.row(entity, mesh)?));
        file.and_then(|file| self.skeletons.of.get(file))
            .map(|skeleton| &**skeleton)
            .ok_or_else(|| "E0574: a joint needs a loaded skinned Mesh; give the thing one".to_owned())
    }

    /// [`World::joint`] before the feet and hands are fitted ([`Fitted::Clips`]).
    pub fn joint_unfitted(&self, entity: Entity, name: &str) -> Result<Place, String> {
        let joint = self.skeleton_of(entity)?.joint_fitted(self, entity, name, &[], Fitted::Clips)?;
        let owner = self.place(entity).ok_or("E0574: a joint's thing needs a Transform; give it one")?;
        Ok(owner.compose(&joint))
    }

    /// [`Skeleton::travelled`] of the model the thing's `Mesh` names.
    pub fn travelled(&self, entity: Entity, clip: &str, time: f32) -> Option<[f32; 3]> {
        let mesh = self.component("Mesh")?;
        let Ok(Value::Str(file)) = self.get(entity, mesh, "file") else { return None };
        self.skeletons.of.get(&file)?.travelled(clip, time)
    }

    /// A named joint's position, rotation and scale in the world, without drawing.
    pub fn joint(&self, entity: Entity, name: &str) -> Result<Place, String> {
        self.joint_with(entity, name, &[])
    }

    /// [`World::joint`] with values not yet in their columns ([`Written`]).
    pub fn joint_with(&self, entity: Entity, name: &str, written: &[Written]) -> Result<Place, String> {
        let joint = self.joint_local_with(entity, name, written)?;
        let owner = self
            .place_with(entity, written)
            .ok_or("E0574: a joint's thing needs a Transform; give it one")?;
        Ok(owner.compose(&joint))
    }

    /// The joint named by an entity's Parent, or empty for ordinary parenting.
    pub fn parent_joint(&self, entity: Entity) -> &str {
        let Some(part) = self.component("Parent") else { return "" };
        self.row(entity, part)
            .and_then(|row| self.column_str(part, "joint").map(|v| v[row].as_str()))
            .unwrap_or("")
    }
}
