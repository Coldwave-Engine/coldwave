//! Joint sampling shared by scripts, attachments, the picture and its shadows.
#[cfg(feature = "render")]
use frost_assets::rig::{Local, Rig};
use frost_core::{Entity, Value, World};
#[cfg(feature = "render")]
use frost_core::{Mat4, Place};

#[cfg(feature = "render")]
#[cfg_attr(not(feature = "3d"), allow(dead_code))]
#[derive(Debug)]
/// A model's rig as the world reads its joints: the copy its `Rigged` holds, shared, and
/// the project's blends, which a pose may name.
pub(crate) struct Skeleton(pub(crate) std::sync::Arc<Rig>, pub(crate) std::sync::Arc<[frost_core::Blend]>);

fn text(world: &World, entity: Entity, part: &str, field: &str) -> String {
    world
        .component(part)
        .and_then(|c| world.get(entity, c, field).ok())
        .and_then(|v| if let Value::Str(s) = v { Some(s) } else { None })
        .unwrap_or_default()
}

/// The things with `part` whose text `field` is `name`, each text read where it is kept
/// and never copied: a posed thing asks this of every layer and override each picture,
/// so a crowd of N with a layer each asks it N times N.
fn naming<'a>(
    world: &'a World,
    part: frost_core::ComponentId,
    field: &str,
    name: &'a str,
) -> impl Iterator<Item = Entity> + 'a {
    let texts = world.column_str(part, field).unwrap_or_default();
    world
        .entities(part)
        .filter(move |&e| world.row(e, part).and_then(|row| texts.get(row)).is_some_and(|text| text == name))
}

#[cfg(feature = "render")]
fn number(world: &World, entity: Entity, part: &str, field: &str, default: f32) -> f32 {
    world
        .component(part)
        .and_then(|c| world.get(entity, c, field).ok())
        .and_then(|v| if let Value::F32(n) = v { Some(n) } else { None })
        .unwrap_or(default)
}

/// The thing a layer is laid over: its `Layer.of`, by name.
pub(crate) fn over(world: &World, entity: Entity) -> Option<Entity> {
    let layer = world.component(frost_core::LAYER)?;
    world.has(entity, layer).then(|| world.named(&text(world, entity, frost_core::LAYER, "of")))?
}

/// Whether exact posing is needed: overrides and attachments must never use crowd LOD.
pub(crate) fn exact(world: &World, entity: Entity) -> bool {
    let Some(name) = world.name_of(entity) else { return false };
    world.component("Bone").is_some_and(|c| naming(world, c, "of", name).next().is_some())
        || world.component("Parent").is_some_and(|c| {
            world.entities(c).any(|e| world.parent(e) == Some(entity) && !world.parent_joint(e).is_empty())
        })
}

/// Samples the same nodes every consumer uses: the thing's pose (a clip or a blend of
/// `blends`, faded from the one before), each `Layer` over it in the order of their
/// slots, then its `Bone` overrides, then its legs bent to where its `Foot`s were put
/// (`bones_fit.rs`). A value of a `Pose` in `written` is read in place of its column (a
/// step's queued write, [`frost_core::Written`]).
#[cfg(feature = "render")]
pub(crate) fn nodes(
    rig: &Rig,
    blends: &[frost_core::Blend],
    world: &World,
    entity: Entity,
    written: &[frost_core::Written],
) -> Result<Vec<[f32; 16]>, String> {
    posed(rig, blends, world, entity, written, true)
}

#[cfg(feature = "render")]
#[path = "bones_fit.rs"]
mod fit;

/// [`nodes`], with its feet fitted or not.
#[cfg(feature = "render")]
fn posed(
    rig: &Rig,
    blends: &[frost_core::Blend],
    world: &World,
    entity: Entity,
    written: &[frost_core::Written],
    fitted: bool,
) -> Result<Vec<[f32; 16]>, String> {
    use frost_assets::rig::{add, change, fade, lay};
    let pose = |entity: Entity, field: &str| {
        if written.is_empty() {
            return None;
        }
        let handle = world.component("Pose").and_then(|c| world.field(c, field));
        let over = written.iter().rev().find(|(e, at, _)| *e == entity && Some(*at) == handle);
        over.map(|(_, _, value)| value.clone())
    };
    let pose_text = |entity, field: &str| match pose(entity, field) {
        Some(Value::Str(s)) => s,
        _ => text(world, entity, "Pose", field),
    };
    let pose_number = |entity, field: &str, default: f32| match pose(entity, field) {
        Some(Value::F32(n)) => n,
        _ => number(world, entity, "Pose", field, default),
    };
    // The clips a pose's clip (or the one it fades from) plays at its time, each with its
    // weight: one clip at the moment of it the time shows (round and round for a clip that
    // ends where it began, as the picture poses it, not held at its last key), or a
    // blend's clips by where its point is, each at the same part of its own length. None
    // for a name that is neither.
    let parts = |entity, field: &str, time: &str| -> Option<Vec<(&frost_assets::rig::Clip, f32, f32)>> {
        let name = pose_text(entity, field);
        let time = pose_number(entity, time, 0.0);
        let Some(blend) = blends.iter().find(|blend| blend.name == name) else {
            let clip = rig.clips.iter().find(|c| c.name == name)?;
            return Some(vec![(clip, clip.moment(time), 1.0)]);
        };
        let weights = blend.weights(pose_number(entity, "x", 0.0), pose_number(entity, "y", 0.0));
        let mixed: Vec<_> = blend
            .clips
            .iter()
            .zip(weights)
            .filter(|(_, weight)| *weight > 0.0)
            .filter_map(|((name, _), weight)| {
                let clip = rig.clips.iter().find(|c| c.name == *name)?;
                Some((clip, clip.moment(time * clip.seconds), weight))
            })
            .collect();
        (!mixed.is_empty()).then_some(mixed)
    };
    let mut locals = rig.locals_mixed(&parts(entity, "clip", "time").unwrap_or_default());
    let blend = pose_number(entity, "blend", 1.0);
    if blend < 1.0 {
        fade(
            &mut locals,
            &rig.locals_mixed(&parts(entity, "from", "from_time").unwrap_or_default()),
            blend.max(0.0),
        );
    }
    let owner = world.name_of(entity);
    if let (Some(part), Some(pose), Some(owner)) =
        (world.component(frost_core::LAYER), world.component("Pose"), owner)
    {
        let mut layers: Vec<Entity> =
            naming(world, part, "of", owner).filter(|&e| world.has(e, pose)).collect();
        layers.sort_unstable_by_key(|e| e.index());
        for e in layers {
            let joint = text(world, e, frost_core::LAYER, "from");
            let mask = match joint.is_empty() {
                true => vec![true; rig.nodes.len()],
                false => rig.below(node(rig, &joint)?),
            };
            let weight = number(world, e, frost_core::LAYER, "weight", 1.0);
            let (now, from) = (parts(e, "clip", "time"), parts(e, "from", "from_time"));
            let faded = pose_number(e, "blend", 1.0);
            if matches!(world.get(e, part, "additive"), Ok(Value::Bool(true))) {
                // Nothing is no change; a clip, its change from its own first moment.
                let changed = |played: Option<Vec<(&frost_assets::rig::Clip, f32, f32)>>| match played {
                    Some(played) => {
                        let mut moved = rig.locals_mixed(&played);
                        let first: Vec<_> = played.iter().map(|(clip, _, w)| (*clip, 0.0, *w)).collect();
                        change(&mut moved, &rig.locals_mixed(&first));
                        moved
                    }
                    None => rig.unchanged(),
                };
                let mut moved = changed(now);
                if faded < 1.0 {
                    fade(&mut moved, &changed(from), faded.max(0.0));
                }
                add(&mut locals, &moved, &mask, weight);
            } else {
                // Nothing is the pose it is laid over.
                let posed = |played: Option<Vec<(&frost_assets::rig::Clip, f32, f32)>>| match played {
                    Some(played) => rig.locals_mixed(&played),
                    None => locals.clone(),
                };
                let mut laid = posed(now);
                if faded < 1.0 {
                    fade(&mut laid, &posed(from), faded.max(0.0));
                }
                lay(&mut locals, &laid, &mask, weight);
            }
        }
    }
    if let (Some(part), Some(owner)) = (world.component("Bone"), owner) {
        let mut overrides = Vec::new();
        for e in naming(world, part, "of", owner) {
            let name = text(world, e, "Bone", "joint");
            let at = node(rig, &name)?;
            if overrides.contains(&at) {
                return Err(format!("E0574: two Bone overrides name {owner}'s joint `{name}`; keep one"));
            }
            let r = ["qx", "qy", "qz", "qw"].map(|f| number(world, e, "Bone", f, 0.0));
            let t = matches!(world.get(e, part, "translation"), Ok(Value::Bool(true)))
                .then(|| ["x", "y", "z"].map(|f| number(world, e, "Bone", f, 0.0)));
            if !r.iter().chain(t.as_ref().into_iter().flatten()).all(|n| n.is_finite())
                || r.iter().all(|n| *n == 0.0)
            {
                return Err(format!("E0574: joint `{name}` needs finite numbers and a nonzero quaternion; write qw = 1 for no turn"));
            }
            let Local::Parts { t: at_t, r: at_r, .. } = &mut locals[at] else {
                return Err(format!("E0574: joint `{name}` uses a matrix; export its local translation, rotation and scale to pose it"));
            };
            *at_r = frost_core::quat::unit(r.map(f64::from)).map(|n| n as f32);
            if let Some(translation) = t {
                *at_t = translation;
            }
            overrides.push(at);
        }
    }
    if fitted {
        fit::fit(rig, world, entity, written, &mut locals);
    }
    Ok(rig.place(&locals))
}

#[cfg(feature = "render")]
fn node(rig: &Rig, name: &str) -> Result<usize, String> {
    // Named nodes include sockets (such as the arm fixture's hand), not only weighted joints.
    let mut matches = rig.nodes.iter().enumerate().filter(|(_, n)| n.name == name);
    match (matches.next(), matches.next()) {
        (Some((at, _)), None) if !name.is_empty() => Ok(at),
        _ => Err(format!(
            "E0574: joint `{name}` is missing or ambiguous; use a unique model node name ({})",
            rig.nodes.iter().map(|n| n.name.as_str()).collect::<Vec<_>>().join(", ")
        )),
    }
}

#[cfg(feature = "render")]
impl frost_core::Skeleton for Skeleton {
    fn joint(
        &self,
        world: &World,
        entity: Entity,
        name: &str,
        written: &[frost_core::Written],
    ) -> Result<Place, String> {
        let at = node(&self.0, name)?;
        let posed = nodes(&self.0, &self.1, world, entity, written)?;
        Ok(Mat4(posed[at]).place())
    }

    fn joint_unfitted(&self, world: &World, entity: Entity, name: &str) -> Result<Place, String> {
        let at = node(&self.0, name)?;
        let posed = posed(&self.0, &self.1, world, entity, &[], false)?;
        Ok(Mat4(posed[at]).place())
    }

    fn travelled(&self, clip: &str, time: f32) -> Option<[f32; 3]> {
        self.0.clips.iter().find(|c| c.name == clip)?.travelled(time)
    }

    fn pace(&self, clip: &str) -> f32 {
        self.0.clips.iter().find(|c| c.name == clip).map_or(1.0, |c| c.pace)
    }

    fn paced(&self) -> bool {
        self.0.paced()
    }
}

/// Validate author-facing references before a step can leave an undrawable pose behind.
pub(crate) fn check(world: &World) -> Result<(), String> {
    check_layers(world)?;
    check_overrides(world)?;
    check_feet(world)?;
    jointed(world).try_for_each(|entity| check_jointed(world, entity))
}

/// Each `Layer` is over a thing, from a joint its model has.
fn check_layers(world: &World) -> Result<(), String> {
    if let Some(c) = world.component(frost_core::LAYER) {
        for e in world.entities(c) {
            let owner = text(world, e, frost_core::LAYER, "of");
            let entity = world
                .named(&owner)
                .ok_or_else(|| format!("E0574: Layer.of `{owner}` names no thing; name a skinned thing"))?;
            let joint = text(world, e, frost_core::LAYER, "from");
            if !joint.is_empty() {
                world.joint_local(entity, &joint)?;
            }
        }
    }
    Ok(())
}

/// Each `Foot` is of a thing, at a joint its model has.
fn check_feet(world: &World) -> Result<(), String> {
    if let Some(c) = frost_core::foot(world) {
        for e in world.entities(c) {
            let owner = text(world, e, frost_core::FOOT, "of");
            let entity = world
                .named(&owner)
                .ok_or_else(|| format!("E0574: Foot.of `{owner}` names no thing; name a skinned thing"))?;
            world.joint_local(entity, &text(world, e, frost_core::FOOT, "joint"))?;
        }
    }
    Ok(())
}

fn check_overrides(world: &World) -> Result<(), String> {
    if let Some(c) = world.component("Bone") {
        for e in world.entities(c) {
            let owner = text(world, e, "Bone", "of");
            let entity = world
                .named(&owner)
                .ok_or_else(|| format!("E0574: Bone.of `{owner}` names no thing; name a skinned thing"))?;
            world.joint_local(entity, &text(world, e, "Bone", "joint"))?;
        }
    }
    Ok(())
}

/// The things whose `Parent` names a joint, in the order their parts are held.
fn jointed(world: &World) -> impl Iterator<Item = Entity> + '_ {
    let parent = world.component("Parent");
    parent
        .into_iter()
        .flat_map(move |c| world.entities(c))
        .filter(move |&e| !world.parent_joint(e).is_empty())
}

fn check_jointed(world: &World, entity: Entity) -> Result<(), String> {
    let parent = world.parent(entity).ok_or("E0574: Parent.joint needs Parent.of to name a skinned thing")?;
    world.joint_local(parent, world.parent_joint(entity)).map(|_| ())
}

/// [`check`] of a game each step, which does not read every `Parent` to find the few that
/// name a joint: which do is kept while no `Parent` is written, gained or lost and the
/// world is the same one. Each of them is checked every time, since whether its joint can
/// be posed is also up to its model, its pose and the names of things.
#[derive(Debug, Default)]
pub(crate) struct Watch {
    /// The world's lineage and its `Parent`s' version when `jointed` was read.
    at: std::cell::Cell<Option<(u64, u64)>>,
    jointed: std::cell::RefCell<Vec<Entity>>,
    /// The world's lineage, its `Layer`s' and its `Mesh`es' versions when the layers were
    /// last found good: a layer's joint is looked for again only once one changed.
    layers: std::cell::Cell<Option<(u64, u64, u64)>>,
}

impl Watch {
    fn check(&self, world: &World) -> Result<(), String> {
        if let Some(layer) = world.component(frost_core::LAYER) {
            let meshes = world.component("Mesh").map_or(0, |mesh| world.component_version(mesh));
            let now = Some((world.lineage(), world.component_version(layer), meshes));
            if self.layers.get() != now {
                check_layers(world)?;
                self.layers.set(now);
            }
        }
        check_overrides(world)?;
        check_feet(world)?;
        let Some(parent) = world.component("Parent") else { return Ok(()) };
        let now = Some((world.lineage(), world.component_version(parent)));
        if self.at.get() != now {
            let mut kept = self.jointed.borrow_mut();
            kept.clear();
            kept.extend(jointed(world));
            self.at.set(now);
        }
        self.jointed.borrow().iter().try_for_each(|&entity| check_jointed(world, entity))
    }

    /// [`checked`], asked of the game's own world each step and each picture.
    pub(crate) fn checked(&self, world: &World, path: &std::path::Path) -> Result<(), crate::RemoteError> {
        if frost_gfx::Three::new().is_none() {
            return Ok(());
        }
        told(self.check(world), path)
    }
}

/// Versions invalidate cached geometry even when a held step is edited or restored.
/// They never enter the simulation or decide the sampled numbers.
#[cfg(feature = "render")]
pub(crate) fn stamp(world: &World) -> u64 {
    // A thing with feet is fitted to the ground where it stands: moved, it is fitted again.
    let feet = frost_core::foot(world).is_some_and(|foot| world.len(foot) > 0);
    ["Bone", "Pose", "Parent", frost_core::LAYER]
        .into_iter()
        .filter_map(|n| world.component(n))
        .chain(frost_core::foot(world))
        .chain(world.component("Transform").filter(|_| feet))
        .flat_map(|c| world.schema(c).fields().iter().filter_map(move |f| world.version(c, &f.name)))
        .max()
        .unwrap_or(0)
}

pub(crate) fn checked(world: &World, path: &std::path::Path) -> Result<(), crate::RemoteError> {
    // Layers and joints are a 3D world's: a program without 3D has none ([`frost_gfx::Three`]).
    if frost_gfx::Three::new().is_none() {
        return Ok(());
    }
    told(check(world), path)
}

fn told(found: Result<(), String>, path: &std::path::Path) -> Result<(), crate::RemoteError> {
    found.map_err(|reason| crate::RemoteError::Material {
        code: "E0574",
        path: path.to_owned(),
        reason: reason.trim_start_matches("E0574: ").to_owned(),
    })
}

#[cfg(feature = "protocol")]
pub(crate) fn read(
    session: &mut crate::Session,
    args: &crate::catalogue::Args,
) -> Result<serde_json::Value, crate::RemoteError> {
    let entity = crate::commands::entity(session, args.text("entity"))?;
    let p =
        session.world().joint(entity, args.text("joint")).map_err(|reason| crate::RemoteError::Material {
            code: "E0574",
            path: "world.bone".into(),
            reason: reason.trim_start_matches("E0574: ").to_owned(),
        })?;
    let short = |n: f64| f64::from(n as f32);
    Ok(serde_json::json!({"at":p.at.map(short),"turn":p.turn.map(short),"scale":p.scale.map(short)}))
}

#[cfg(test)]
#[path = "bones_tests.rs"]
mod tests;
