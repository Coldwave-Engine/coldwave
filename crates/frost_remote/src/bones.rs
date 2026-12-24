//! Joint sampling shared by scripts, attachments, the picture and its shadows.
#[cfg(feature = "render")]
use frost_assets::rig::{Local, Rig};
use frost_core::{Entity, Value, World};
#[cfg(feature = "render")]
use frost_core::{Fitted, Mat4, Place};

#[cfg(feature = "render")]
#[cfg_attr(not(feature = "3d"), allow(dead_code))]
#[derive(Debug)]
/// A model's rig as the world reads its joints: the copy its `Rigged` holds, shared, and
/// the project's blends, which a pose may name. With the poses last read ([`kept`]).
pub(crate) struct Skeleton(
    pub(crate) std::sync::Arc<Rig>,
    pub(crate) std::sync::Arc<[frost_core::Blend]>,
    pub(crate) kept::Poses,
);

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
    let bent = |part: Option<frost_core::ComponentId>| {
        part.is_some_and(|c| naming(world, c, "of", name).next().is_some())
    };
    bent(world.component("Bone"))
        || bent(frost_core::hand(world))
        || world.component("Parent").is_some_and(|c| {
            world.entities(c).any(|e| world.parent(e) == Some(entity) && !world.parent_joint(e).is_empty())
        })
}

/// Samples the same nodes every consumer uses: the thing's pose (a clip or a blend of
/// `blends`, faded from the one before), each `Layer` over it in the order of their
/// slots, then its `Bone` overrides, then its legs bent to where its `Foot`s were put and
/// its arms to what its `Hand`s hold (`bones_fit.rs`). A value of a `Pose` in `written` is read
/// in place of its column (a step's queued write, [`frost_core::Written`]).
#[cfg(feature = "render")]
pub(crate) fn nodes(
    rig: &Rig,
    blends: &[frost_core::Blend],
    world: &World,
    entity: Entity,
    written: &[frost_core::Written],
) -> Result<Vec<[f32; 16]>, String> {
    let of = kept::Of::the(world, entity);
    let mut locals = std::sync::Arc::new(laid(rig, blends, world, entity, &of, written)?);
    fit::fit(rig, world, (entity, &of), written, (Fitted::Hands, None), &mut locals);
    Ok(rig.place(&locals))
}

#[cfg(feature = "render")]
#[path = "bones_fit.rs"]
mod fit;
#[cfg(feature = "render")]
#[cfg_attr(not(feature = "3d"), allow(dead_code))]
#[path = "bones_kept.rs"]
pub(crate) mod kept;

/// Each node's own place in the pose of [`nodes`] before the limbs are bent: what is `of`
/// the thing is what lies over it and turns its joints.
#[cfg(feature = "render")]
fn laid(
    rig: &Rig,
    blends: &[frost_core::Blend],
    world: &World,
    entity: Entity,
    of: &kept::Of,
    written: &[frost_core::Written],
) -> Result<Vec<Local>, String> {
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
    if let Some(part) = world.component(frost_core::LAYER) {
        for &e in &of.layers {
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
    for Turned { at, r, t } in turned(rig, world, entity, &of.bones)? {
        if let Local::Parts { t: at_t, r: at_r, .. } = &mut locals[at] {
            *at_r = frost_core::quat::unit(r.map(f64::from)).map(|n| n as f32);
            if let Some(translation) = t {
                *at_t = translation;
            }
        }
    }
    Ok(locals)
}

/// A node a `Bone` turns, as it is written there, and moves.
#[cfg(feature = "render")]
struct Turned {
    at: usize,
    r: [f32; 4],
    t: Option<[f32; 3]>,
}

/// What the `bones` of `entity` say of the nodes of its `rig`, each once.
#[cfg(feature = "render")]
fn turned(rig: &Rig, world: &World, entity: Entity, bones: &[Entity]) -> Result<Vec<Turned>, String> {
    let mut all: Vec<Turned> = Vec::new();
    let Some(part) = world.component("Bone").filter(|_| !bones.is_empty()) else { return Ok(all) };
    const DECLARED: &str = "Bone declared these fields";
    let numbers = |field| world.column_f32(part, field).expect(DECLARED);
    let (joints, moved) = (
        world.column_str(part, "joint").expect(DECLARED),
        world.column_bool(part, "translation").expect(DECLARED),
    );
    let (turns, places) = (["qx", "qy", "qz", "qw"].map(numbers), ["x", "y", "z"].map(numbers));
    for row in bones.iter().filter_map(|&e| world.row(e, part)) {
        let name = joints[row].as_str();
        let at = node(rig, name)?;
        if all.iter().any(|turned| turned.at == at) {
            let owner = world.name_of(entity).unwrap_or_default();
            return Err(format!("E0574: two Bone overrides name {owner}'s joint `{name}`; keep one"));
        }
        let r = turns.map(|column| column.at(row));
        let t = moved.at(row).then(|| places.map(|column| column.at(row)));
        if !r.iter().chain(t.as_ref().into_iter().flatten()).all(|n| n.is_finite())
            || r.iter().all(|n| *n == 0.0)
        {
            return Err(format!("E0574: joint `{name}` needs finite numbers and a nonzero quaternion; write qw = 1 for no turn"));
        }
        // No clip and no layer makes a matrix anything else.
        if matches!(rig.nodes[at].rest, Local::Matrix(_)) {
            return Err(format!("E0574: joint `{name}` uses a matrix; export its local translation, rotation and scale to pose it"));
        }
        all.push(Turned { at, r, t });
    }
    Ok(all)
}

#[cfg(feature = "render")]
pub(crate) fn node(rig: &Rig, name: &str) -> Result<usize, String> {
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
        self.joint_fitted(world, entity, name, written, Fitted::Hands)
    }

    fn joint_fitted(
        &self,
        world: &World,
        entity: Entity,
        name: &str,
        written: &[frost_core::Written],
        fitted: Fitted,
    ) -> Result<Place, String> {
        let at = node(&self.0, name)?;
        let (of, mut posed) = self.2.laid((&self.0, &self.1), world, entity, written)?;
        fit::fit(&self.0, world, (entity, &of), written, (fitted, Some(at)), &mut posed);
        Ok(Mat4(self.0.place_one(&posed, at)).place())
    }

    fn limb(&self, end: &str, mark: &str) -> Result<(), String> {
        let rig = &self.0;
        let above = |node: usize| rig.nodes[node].parent;
        let joint = node(rig, end)?;
        if above(joint).and_then(above).is_none() {
            return Err(format!("E0574: joint `{end}` has no two joints above it to bend; name the end of a limb, such as a hand under a forearm under an arm"));
        }
        let mut at = if mark.is_empty() { joint } else { node(rig, mark)? };
        while at != joint {
            at = above(at).ok_or_else(|| {
                format!("E0574: Hand.mark `{mark}` is not under the joint `{end}`; name a node the hand carries, or leave it out for the joint itself")
            })?;
        }
        Ok(())
    }

    fn named(&self, name: &str) -> Result<(), String> {
        node(&self.0, name).map(|_| ())
    }

    fn turned(&self, world: &World, entity: Entity) -> Result<(), String> {
        turned(&self.0, world, entity, &kept::Of::the(world, entity).bones).map(|_| ())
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
    check_swings(world)?;
    check_hands(world)?;
    jointed(world).try_for_each(|entity| check_jointed(world, entity))
}

/// Each `Layer` is over a thing, from a joint its model has.
fn check_layers(world: &World) -> Result<(), String> {
    if let Some(c) = frost_core::spatial(world, frost_core::LAYER) {
        for e in world.entities(c) {
            let owner = text(world, e, frost_core::LAYER, "of");
            let entity = world
                .named(&owner)
                .ok_or_else(|| format!("E0574: Layer.of `{owner}` names no thing; name a skinned thing"))?;
            let joint = text(world, e, frost_core::LAYER, "from");
            if !joint.is_empty() {
                world.skeleton_of(entity)?.named(&joint)?;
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
            world.skeleton_of(entity)?.named(&text(world, e, frost_core::FOOT, "joint"))?;
        }
    }
    Ok(())
}

/// Each `Hand` is of a thing, at the end of a limb its model has, and holds on to something
/// that is there; one let go may name what is gone.
fn check_hands(world: &World) -> Result<(), String> {
    let Some(c) = frost_core::hand(world) else { return Ok(()) };
    for e in world.entities(c) {
        let [of, joint, mark, to, on] =
            ["of", "joint", "mark", "to", "on"].map(|field| text(world, e, frost_core::HAND, field));
        let entity = world
            .named(&of)
            .ok_or_else(|| format!("E0574: Hand.of `{of}` names no thing; name a skinned thing"))?;
        world.skeleton_of(entity)?.limb(&joint, &mark)?;
        let let_go = world.get(e, c, "weight") == Ok(Value::F32(0.0));
        if (to.is_empty() && on.is_empty()) || let_go {
            continue;
        }
        let thing = world.named(&to).filter(|thing| world.own_place(*thing).is_some()).ok_or_else(|| {
            format!("E0574: Hand.to `{to}` names no thing with a Transform; name what it holds, leave `to` and `on` out for a point of the world, or write `weight = 0` once it is gone")
        })?;
        if !on.is_empty() {
            world.skeleton_of(thing)?.named(&on)?;
        }
    }
    Ok(())
}

/// Each `Swing` is of a thing, begins its chains at joints its model has, no joint begun by
/// two, and holds joints it has by a radius each.
fn check_swings(world: &World) -> Result<(), String> {
    let Some(c) = frost_core::spatial(world, frost_core::SWING) else { return Ok(()) };
    let mut begun: Vec<(Entity, String)> = Vec::new();
    for e in world.entities(c) {
        let [of, joints, hold] =
            ["of", "joints", "hold"].map(|field| text(world, e, frost_core::SWING, field));
        let entity = match of.is_empty() {
            true => e,
            false => world.named(&of).ok_or_else(|| {
                format!("E0574: Swing.of `{of}` names no thing; name a skinned thing, or leave it out for the thing itself")
            })?,
        };
        if frost_core::swing_joints(&joints).next().is_none() {
            return Err("E0574: a Swing names no joint; write the joints its chains begin at, as `joints = \"ear.l, ear.r\"`".to_owned());
        }
        for joint in frost_core::swing_joints(&joints) {
            world.skeleton_of(entity)?.named(joint)?;
            if begun.iter().any(|(known, name)| *known == entity && name == joint) {
                return Err(format!("E0574: joint `{joint}` begins two chains; name it in one Swing, once"));
            }
            begun.push((entity, joint.to_owned()));
        }
        for held in frost_core::swing_holds(&hold) {
            let (joint, _) = held.map_err(|entry| {
                format!("E0574: Swing.hold `{entry}` is not a joint and its radius in metres; write it as `head 0.2`")
            })?;
            world.skeleton_of(entity)?.named(joint)?;
        }
    }
    Ok(())
}

fn check_overrides(world: &World) -> Result<(), String> {
    if let Some(c) = world.component("Bone") {
        // Whose `Bone`s were looked at, all of them at the first.
        let mut turned: Vec<Entity> = Vec::new();
        for e in world.entities(c) {
            let owner = text(world, e, "Bone", "of");
            let entity = world
                .named(&owner)
                .ok_or_else(|| format!("E0574: Bone.of `{owner}` names no thing; name a skinned thing"))?;
            let model = world.skeleton_of(entity)?;
            model.named(&text(world, e, "Bone", "joint"))?;
            if !turned.contains(&entity) {
                model.turned(world, entity)?;
                turned.push(entity);
            }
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
    world.skeleton_of(parent)?.named(world.parent_joint(entity))
}

/// [`check`] of a game each step, which does not read every `Parent` to find the few that
/// name a joint: which do is kept while no `Parent` is written, gained or lost and the
/// world is the same one. Each of them is checked every time, since whether its joint is
/// there is also up to its model and the names of things. No check poses a model: a fight
/// of two dozen things that swing posed each a dozen times a step to learn nothing.
#[derive(Debug, Default)]
pub(crate) struct Watch {
    /// The world's lineage and its `Parent`s' version when `jointed` was read.
    at: std::cell::Cell<Option<(u64, u64)>>,
    jointed: std::cell::RefCell<Vec<Entity>>,
    /// The versions its `Layer`s were last found good at ([`Good`]).
    layers: std::cell::Cell<Option<Good>>,
    /// The same of its `Swing`s and its `Hand`s.
    swings: std::cell::Cell<Option<Good>>,
    hands: std::cell::Cell<Option<Good>>,
}

/// The versions of all a joint named by a part is up to: the world's lineage, the part's
/// values, which model each `Mesh` is and the names of things. Its joints are looked for
/// again only once one of them changed, not when a thing's colour did.
type Good = [u64; 4];

impl Watch {
    fn check(&self, world: &World) -> Result<(), String> {
        let looked: [(_, _, fn(&World) -> _); 3] = [
            (frost_core::LAYER, &self.layers, check_layers),
            (frost_core::SWING, &self.swings, check_swings),
            (frost_core::HAND, &self.hands, check_hands),
        ];
        for (part, last, check) in looked {
            let Some(part) = world.component(part) else { continue };
            let models = world.component("Mesh").and_then(|mesh| world.version(mesh, "file"));
            let written = world.component_version(part);
            let now = Some([world.lineage(), written, models.unwrap_or(0), world.names_version()]);
            if last.get() != now {
                check(world)?;
                last.set(now);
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
    // A thing with feet is fitted to the ground where it stands, one with hands to what they
    // hold: either moved, it is fitted again.
    let limbs = [frost_core::foot(world), frost_core::hand(world)];
    let fitted = limbs.iter().flatten().any(|part| world.len(*part) > 0);
    ["Bone", "Pose", "Parent", frost_core::LAYER]
        .into_iter()
        .filter_map(|n| world.component(n))
        .chain(limbs.into_iter().flatten())
        .chain(world.component("Transform").filter(|_| fitted))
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
