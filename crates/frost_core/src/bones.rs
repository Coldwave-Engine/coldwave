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

/// Immutable model data supplied by the loader, shared by snapshots. All mutable pose
/// data stays in components; the core knows neither an asset format nor a renderer.
pub trait Skeleton: std::fmt::Debug + Send + Sync {
    /// A named node's current pose in the model, before its entity's world placement,
    /// with the values of `written` read in place of their columns ([`Written`]).
    fn joint(&self, world: &World, entity: Entity, name: &str, written: &[Written]) -> Result<Place, String>;

    /// [`Skeleton::joint`] as the clips, blends, layers and `Bone`s place it, before the
    /// feet are fitted to the ground (`Foot`): what a foot step reads.
    fn joint_unfitted(&self, world: &World, entity: Entity, name: &str) -> Result<Place, String> {
        self.joint(world, entity, name, &[])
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
}

impl World {
    /// Installs the immutable skeleton of a loaded model. This is file data, not state.
    pub fn set_skeleton(&mut self, file: &str, skeleton: std::sync::Arc<dyn Skeleton>) {
        self.skeletons.of.insert(file.to_owned(), skeleton);
        self.skeletons.paced = self.skeletons.of.values().any(|skeleton| skeleton.paced());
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
        let bad = || "E0574: a joint needs a loaded skinned Mesh; give the thing one".to_owned();
        let mesh = self.component("Mesh").ok_or_else(bad)?;
        let Value::Str(file) = self.get(entity, mesh, "file").map_err(|_| bad())? else {
            return Err(bad());
        };
        self.skeletons.of.get(&file).ok_or_else(bad)?.joint(self, entity, name, written)
    }

    /// [`World::joint`] before the feet are fitted ([`Skeleton::joint_unfitted`]).
    pub fn joint_unfitted(&self, entity: Entity, name: &str) -> Result<Place, String> {
        let bad = || "E0574: a joint needs a loaded skinned Mesh; give the thing one".to_owned();
        let mesh = self.component("Mesh").ok_or_else(bad)?;
        let Value::Str(file) = self.get(entity, mesh, "file").map_err(|_| bad())? else {
            return Err(bad());
        };
        let joint = self.skeletons.of.get(&file).ok_or_else(bad)?.joint_unfitted(self, entity, name)?;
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
