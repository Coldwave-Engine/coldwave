//! Joint sampling shared by scripts, attachments, the picture and its shadows.
use std::collections::HashSet;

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

/// Each thing with `part` and what its text `field` says, read where it is kept and never copied.
fn texts<'a>(
    world: &'a World,
    part: frost_core::ComponentId,
    field: &str,
) -> impl Iterator<Item = (Entity, &'a str)> + 'a {
    let texts = world.column_str(part, field).unwrap_or_default();
    world.entities(part).filter_map(move |e| Some((e, texts.get(world.row(e, part)?)?.as_str())))
}

/// The things with `part` whose text `field` is `name`: a posed thing asks this of every layer
/// and override each picture, so a crowd of N with a layer each asks it N times N.
#[cfg(feature = "render")]
fn naming<'a>(
    world: &'a World,
    part: frost_core::ComponentId,
    field: &str,
    name: &'a str,
) -> impl Iterator<Item = Entity> + 'a {
    texts(world, part, field).filter(move |(_, text)| *text == name).map(|(e, _)| e)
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

/// The things whose pose something goes by, joint by joint, so that it is never a far crowd's: what
/// has a `Gaze`, what a `Bone`, a `Hand` or a `Gaze` is `of`, and what a thing hangs from by a
/// joint. Found by those parts, once for all things: a crowd of N asked each by itself was N looks
/// at every one of them.
pub(crate) struct Exact<'a> {
    named: HashSet<&'a str>,
    things: HashSet<Entity>,
}

impl<'a> Exact<'a> {
    pub(crate) fn of(world: &'a World) -> Self {
        let gaze = frost_core::gaze(world);
        let bent = [world.component("Bone"), frost_core::hand(world), gaze];
        let named = bent.into_iter().flatten().flat_map(|part| texts(world, part, "of"));
        let joints = world.component("Parent").into_iter().flat_map(|part| texts(world, part, "joint"));
        let held = joints.filter(|(_, joint)| !joint.is_empty()).filter_map(|(e, _)| world.parent(e));
        Self {
            named: named.map(|(_, name)| name).collect(),
            things: gaze.into_iter().flat_map(|gaze| world.entities(gaze)).chain(held).collect(),
        }
    }

    /// Whether there is none.
    pub(crate) fn is_empty(&self) -> bool {
        self.named.is_empty() && self.things.is_empty()
    }

    /// Whether `entity` is one.
    pub(crate) fn has(&self, world: &World, entity: Entity) -> bool {
        let named = || world.name_of(entity).is_some_and(|name| self.named.contains(name));
        self.things.contains(&entity) || (!self.named.is_empty() && named())
    }
}

/// Samples the same nodes every consumer uses: the thing's pose (a clip or a blend of
/// `blends`, faded from the one before), each `Layer` over it in the order of their
/// slots, then its `Bone` overrides, then its head turned to what its `Gaze` says, its legs
/// bent to where its `Foot`s were put and its arms to what its `Hand`s hold (`bones_fit.rs`).
/// A value of a `Pose` in `written` is read in place of its column (a step's queued write,
/// [`frost_core::Written`]).
#[cfg(feature = "render")]
pub(crate) fn nodes(
    rig: &Rig,
    blends: &[frost_core::Blend],
    world: &World,
    entity: Entity,
    written: &[frost_core::Written],
) -> frost_assets::rig::Posed {
    let of = kept::Of::the(world, entity);
    let mut locals = std::sync::Arc::new(laid(rig, blends, world, entity, &of, written));
    fit::fit(rig, world, (entity, &of), written, (Fitted::Hands, None), &mut locals);
    rig.posed(&locals)
}

#[cfg(feature = "render")]
#[path = "bones_fit.rs"]
mod fit;
#[cfg(feature = "render")]
#[cfg_attr(not(feature = "3d"), allow(dead_code))]
#[path = "bones_kept.rs"]
pub(crate) mod kept;

/// The clips one name plays, each at its moment and by its weight; None for a name nothing has.
#[cfg(feature = "render")]
type Played<'a> = Option<Vec<(&'a frost_assets::rig::Clip, f32, f32)>>;

/// Each node's own place in the pose of [`nodes`] before the limbs are bent: what is `of`
/// the thing is what lies over it and turns its joints. A layer from a joint the model has not
/// is left out ([`check_layers`] tells it).
#[cfg(feature = "render")]
fn laid(
    rig: &Rig,
    blends: &[frost_core::Blend],
    world: &World,
    entity: Entity,
    of: &kept::Of,
    written: &[frost_core::Written],
) -> Vec<Local> {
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
    // The clips `name` (a pose's clip, or one it fades from) plays at `time`, each with its
    // weight: one clip at the moment of it the time shows (round and round for a clip that
    // ends where it began, as the picture poses it, not held at its last key), or a
    // blend's clips by where its point is, each at the same part of its own length. None
    // for a name that is neither.
    let parts = |entity, name: &str, time: f32| -> Option<Vec<(&frost_assets::rig::Clip, f32, f32)>> {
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
    let now = |entity| parts(entity, &pose_text(entity, "clip"), pose_number(entity, "time", 0.0));
    // What a pose fades from, each clip of it as `posed` has it: the clip it was on, over what
    // the fades that one cut short left showing (`frost_core::fades_under`).
    let before = |entity, posed: &dyn Fn(Played<'_>) -> Vec<Local>| -> Vec<Local> {
        let (from, under) = (pose_text(entity, "from"), pose_text(entity, "under"));
        let time = pose_number(entity, "from_time", 0.0);
        let mut shown = Vec::new();
        let mut covered = 1.0;
        for (covers, past, clip) in frost_core::fades_under(&under).chain([(1.0, 0.0, from.as_str())]) {
            let older = std::mem::replace(&mut shown, posed(parts(entity, clip, time + past)));
            if !older.is_empty() {
                fade(&mut shown, &older, covered);
            }
            covered = covers;
        }
        shown
    };
    let whole = |played: Played<'_>| rig.locals_mixed(&played.unwrap_or_default());
    let mut locals = whole(now(entity));
    let blend = pose_number(entity, "blend", 1.0);
    if blend < 1.0 {
        fade(&mut locals, &before(entity, &whole), blend.max(0.0));
    }
    if let Some(part) = world.component(frost_core::LAYER) {
        for &e in &of.layers {
            let joint = text(world, e, frost_core::LAYER, "from");
            let from = if joint.is_empty() { Ok(None) } else { node(rig, &joint).map(Some) };
            let Ok(from) = from else { continue };
            let mask = from.map_or_else(|| vec![true; locals.len()], |from| rig.below(from));
            let weight = number(world, e, frost_core::LAYER, "weight", 1.0);
            let faded = pose_number(e, "blend", 1.0);
            if matches!(world.get(e, part, "additive"), Ok(Value::Bool(true))) {
                // Nothing is no change; a clip, its change from its own first moment.
                let changed = |played: Played<'_>| match played {
                    Some(played) => {
                        let mut moved = rig.locals_mixed(&played);
                        let first: Vec<_> = played.iter().map(|(clip, _, w)| (*clip, 0.0, *w)).collect();
                        change(&mut moved, &rig.locals_mixed(&first));
                        moved
                    }
                    None => rig.unchanged(),
                };
                let mut moved = changed(now(e));
                if faded < 1.0 {
                    fade(&mut moved, &before(e, &changed), faded.max(0.0));
                }
                add(&mut locals, &moved, &mask, weight);
            } else {
                // Nothing is the pose it is laid over.
                let posed = |played: Played<'_>| match played {
                    Some(played) => rig.locals_mixed(&played),
                    None => locals.clone(),
                };
                let mut laid = posed(now(e));
                if faded < 1.0 {
                    fade(&mut laid, &before(e, &posed), faded.max(0.0));
                }
                lay(&mut locals, &laid, &mask, weight);
            }
        }
    }
    for Turned { at, r, t } in turned(rig, world, entity, &of.bones, &mut |_| ()) {
        if let Local::Parts { t: at_t, r: at_r, .. } = &mut locals[at] {
            *at_r = frost_core::quat::unit(r.map(f64::from)).map(|n| n as f32);
            if let Some(translation) = t {
                *at_t = translation;
            }
        }
    }
    locals
}

/// A node a `Bone` turns, as it is written there, and moves.
#[cfg(feature = "render")]
struct Turned {
    at: usize,
    r: [f32; 4],
    t: Option<[f32; 3]>,
}

/// What the `bones` of `entity` say of the nodes of its `rig`, each node once. What is wrong
/// with one is told to `wrong`, and that one is left out.
#[cfg(feature = "render")]
fn turned(
    rig: &Rig,
    world: &World,
    entity: Entity,
    bones: &[Entity],
    wrong: &mut dyn FnMut(String),
) -> Vec<Turned> {
    let mut all: Vec<Turned> = Vec::new();
    let Some(part) = world.component("Bone").filter(|_| !bones.is_empty()) else { return all };
    const DECLARED: &str = "Bone declared these fields";
    let numbers = |field| world.column_f32(part, field).expect(DECLARED);
    let (joints, moved) = (
        world.column_str(part, "joint").expect(DECLARED),
        world.column_bool(part, "translation").expect(DECLARED),
    );
    let (turns, places) = (["qx", "qy", "qz", "qw"].map(numbers), ["x", "y", "z"].map(numbers));
    for row in bones.iter().filter_map(|&e| world.row(e, part)) {
        let name = joints[row].as_str();
        let one = || -> Result<Turned, String> {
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
            Ok(Turned { at, r, t })
        };
        match one() {
            Ok(turned) => all.push(turned),
            Err(said) => wrong(said),
        }
    }
    all
}

/// The nodes of the limb a `Hand` holds by, its two bones and its end, and of its mark: the
/// joint `end`, which has two joints above it, and `mark` under that (unless empty).
#[cfg(feature = "render")]
fn limb(rig: &Rig, end: &str, mark: &str) -> Result<([usize; 3], usize), String> {
    let above = |node: usize| rig.nodes[node].parent;
    let joint = node(rig, end)?;
    let Some((middle, top)) = above(joint).and_then(|middle| Some((middle, above(middle)?))) else {
        return Err(format!("E0574: joint `{end}` has no two joints above it to bend; name the end of a limb, such as a hand under a forearm under an arm"));
    };
    let mark_at = if mark.is_empty() { joint } else { node(rig, mark)? };
    let mut at = mark_at;
    while at != joint {
        at = above(at).ok_or_else(|| {
            format!("E0574: Hand.mark `{mark}` is not under the joint `{end}`; name a node the hand carries, or leave it out for the joint itself")
        })?;
    }
    Ok(([top, middle, joint], mark_at))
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
        let (of, mut posed) = self.2.laid((&self.0, &self.1), world, entity, written);
        fit::fit(&self.0, world, (entity, &of), written, (fitted, Some(at)), &mut posed);
        Ok(Mat4(self.0.place_one(&posed, at)).place())
    }

    fn limb(&self, end: &str, mark: &str) -> Result<(), String> {
        limb(&self.0, end, mark).map(|_| ())
    }

    fn sight(&self, world: &World, entity: Entity) -> Result<frost_core::Sight, String> {
        let (_, posed) = self.2.laid((&self.0, &self.1), world, entity, &[]);
        fit::sight(&self.0, &posed)
    }

    fn named(&self, name: &str) -> Result<(), String> {
        node(&self.0, name).map(|_| ())
    }

    fn turned(&self, world: &World, entity: Entity) -> Vec<String> {
        let mut said = Vec::new();
        turned(&self.0, world, entity, &kept::Of::the(world, entity).bones, &mut |wrong| said.push(wrong));
        said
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

/// What is wrong with the joints and the things a world's parts name, a line each
/// (`E0574: ...`).
///
/// One rule for them all. As a project loads, and where a client changes a game, it is
/// refused. While a game runs a pose leaves out by itself the one that is wrong, for as long as
/// it is, and [`Watch`] tells it: the player's game goes on.
type Wrong = Vec<String>;

/// Looks at every thing with one part, and adds what is wrong.
type Check = fn(&World, &mut Wrong);

/// The parts that name a joint, or a thing whose joints they use, each with its check: before
/// a step can leave an undrawable pose behind.
const CHECKS: [(&str, Check); 7] = [
    (frost_core::LAYER, check_layers),
    ("Bone", check_overrides),
    (frost_core::FOOT, check_feet),
    (frost_core::SWING, check_swings),
    (frost_core::HAND, check_hands),
    (frost_core::GAZE, check_gazes),
    ("Parent", check_jointed),
];

/// Adds what `one` finds wrong with each thing that has `part`.
fn each(
    world: &World,
    part: Option<frost_core::ComponentId>,
    wrong: &mut Wrong,
    one: impl FnMut(Entity) -> Result<(), String>,
) {
    let things = part.into_iter().flat_map(|part| world.entities(part));
    wrong.extend(things.map(one).filter_map(Result::err));
}

/// The thing the `part` of `e` is of. A `Swing` and a `Gaze` that name none are of `e` itself.
fn whose(world: &World, e: Entity, part: &str) -> Result<Entity, String> {
    let of = text(world, e, part, "of");
    let own = [frost_core::SWING, frost_core::GAZE].contains(&part);
    if own && of.is_empty() {
        return Ok(e);
    }
    world.named(&of).ok_or_else(|| {
        let or = if own { ", or leave it out for the thing itself" } else { "" };
        format!("E0574: {part}.of `{of}` names no thing; name a skinned thing{or}")
    })
}

/// Whether the model of `thing` has the joint `name`.
fn has(world: &World, thing: Entity, name: &str) -> Result<(), String> {
    world.skeleton_of(thing)?.named(name)
}

/// Whether what the `part` of `e`, a hand or a head, goes `to` is there, with a place in the
/// world and the joint `on`; one let go may name what is gone.
fn reached(world: &World, e: Entity, part: &str) -> Result<(), String> {
    let [to, on] = ["to", "on"].map(|field| text(world, e, part, field));
    let let_go = world.component(part).is_some_and(|c| world.get(e, c, "weight") == Ok(Value::F32(0.0)));
    if (to.is_empty() && on.is_empty()) || let_go {
        return Ok(());
    }
    let thing = world.named(&to).filter(|thing| world.own_place(*thing).is_some()).ok_or_else(|| {
        let what = if part == frost_core::HAND { "holds" } else { "looks at" };
        format!("E0574: {part}.to `{to}` names no thing with a Transform; name what it {what}, leave `to` and `on` out for a point of the world, or write `weight = 0` once it is gone")
    })?;
    if on.is_empty() {
        Ok(())
    } else {
        has(world, thing, &on)
    }
}

/// Each `Layer` is over a thing, from a joint its model has.
fn check_layers(world: &World, wrong: &mut Wrong) {
    each(world, frost_core::spatial(world, frost_core::LAYER), wrong, |e| {
        let entity = whose(world, e, frost_core::LAYER)?;
        let from = text(world, e, frost_core::LAYER, "from");
        if from.is_empty() {
            Ok(())
        } else {
            has(world, entity, &from)
        }
    });
}

/// Each `Bone` is of a thing and turns a joint its model has, which no other one does.
fn check_overrides(world: &World, wrong: &mut Wrong) {
    // Whose `Bone`s were looked at, all of them at the first.
    let mut looked: Vec<Entity> = Vec::new();
    for e in world.component("Bone").into_iter().flat_map(|c| world.entities(c)) {
        match whose(world, e, "Bone") {
            Err(said) => wrong.push(said),
            Ok(entity) if looked.contains(&entity) => {}
            Ok(entity) => {
                looked.push(entity);
                match world.skeleton_of(entity) {
                    Err(said) => wrong.push(said),
                    Ok(model) => wrong.extend(model.turned(world, entity)),
                }
            }
        }
    }
}

/// Each `Foot` is of a thing, at a joint its model has.
fn check_feet(world: &World, wrong: &mut Wrong) {
    each(world, frost_core::foot(world), wrong, |e| {
        has(world, whose(world, e, frost_core::FOOT)?, &text(world, e, frost_core::FOOT, "joint"))
    });
}

/// Each `Hand` is of a thing, at the end of a limb its model has, and holds on to something
/// that is there.
fn check_hands(world: &World, wrong: &mut Wrong) {
    each(world, frost_core::hand(world), wrong, |e| {
        let [joint, mark] = ["joint", "mark"].map(|field| text(world, e, frost_core::HAND, field));
        world.skeleton_of(whose(world, e, frost_core::HAND)?)?.limb(&joint, &mark)?;
        reached(world, e, frost_core::HAND)
    });
}

/// Each `Gaze` is of a thing whose model has a head, no head turned by two, and looks at
/// something that is there.
fn check_gazes(world: &World, wrong: &mut Wrong) {
    let mut turned = std::collections::HashSet::new();
    each(world, frost_core::gaze(world), wrong, |e| {
        let entity = whose(world, e, frost_core::GAZE)?;
        if !turned.insert(entity) {
            let owner = world.name_of(entity).unwrap_or("one thing");
            return Err(format!("E0574: two Gazes turn {owner}'s head; keep one"));
        }
        world.skeleton_of(entity)?.sight(world, entity)?;
        reached(world, e, frost_core::GAZE)
    });
}

/// Each `Swing` is of a thing, begins its chains at joints its model has, no joint begun by
/// two, and holds joints by a radius each: its own, or those of what it hangs from.
fn check_swings(world: &World, wrong: &mut Wrong) {
    let mut begun: Vec<(Entity, String)> = Vec::new();
    for e in frost_core::spatial(world, frost_core::SWING).into_iter().flat_map(|c| world.entities(c)) {
        let entity = match whose(world, e, frost_core::SWING) {
            Ok(entity) => entity,
            Err(said) => {
                wrong.push(said);
                continue;
            }
        };
        let [joints, hold] = ["joints", "hold"].map(|field| text(world, e, frost_core::SWING, field));
        if frost_core::swing_joints(&joints).next().is_none() {
            wrong.push("E0574: a Swing names no joint; write the joints its chains begin at, as `joints = \"ear.l, ear.r\"`".to_owned());
        }
        for joint in frost_core::swing_joints(&joints) {
            if let Err(said) = has(world, entity, joint) {
                wrong.push(said);
            } else if begun.iter().any(|(known, name)| *known == entity && name == joint) {
                wrong.push(format!("E0574: joint `{joint}` begins two chains; name it in one Swing, once"));
            } else {
                begun.push((entity, joint.to_owned()));
            }
        }
        wrong.extend(frost_core::swing_holds(&hold).filter_map(|held| check_hold(world, entity, held).err()));
    }
}

/// A joint `entity` holds is one of its model or of what it hangs from. What hangs from
/// nothing (hair taken off, a cape on a peg) has only its own to keep out of, and may name the
/// joints of whom it is worn by at times ([`loose`]).
fn check_hold(world: &World, entity: Entity, held: Result<(&str, f32), &str>) -> Result<(), String> {
    let (joint, _) = held.map_err(|entry| {
        format!("E0574: Swing.hold `{entry}` is not a joint and its radius in metres; write it as `head 0.2`")
    })?;
    let Err(own) = has(world, entity, joint) else { return Ok(()) };
    let wearers = world.parents(entity).0;
    match wearers.is_empty() || wearers.iter().any(|up| has(world, *up, joint).is_ok()) {
        true => Ok(()),
        false => Err(format!("{own}, and nothing it hangs from has it")),
    }
}

/// `W0474` for each joint a `Swing` of the world holds that its model has not, where it hangs
/// from nothing that could have it: right for what is worn later, a slip for anything else.
#[cfg(feature = "protocol")]
pub(crate) fn loose(world: &World) -> Vec<String> {
    let mut found = Vec::new();
    for e in frost_core::spatial(world, frost_core::SWING).into_iter().flat_map(|c| world.entities(c)) {
        let entity = whose(world, e, frost_core::SWING).ok();
        let Some(entity) = entity.filter(|entity| world.parent(*entity).is_none()) else { continue };
        let Ok(model) = world.skeleton_of(entity) else { continue };
        let hold = text(world, e, frost_core::SWING, "hold");
        for (joint, _) in frost_core::swing_holds(&hold).flatten() {
            if let Err(own) = model.named(joint) {
                let own = own.trim_start_matches("E0574: ");
                found.push(format!("W0474 Swing.hold: {own}. It hangs from nothing yet, so this one is left out until it hangs from a thing whose model has it."));
            }
        }
    }
    found
}

/// Each `Parent` that names a joint names a thing whose model has it.
fn check_jointed(world: &World, wrong: &mut Wrong) {
    // Few do, of a great many: their column is read, in the order of their rows.
    let part = world.component("Parent");
    let joints = part.and_then(|part| world.column_str(part, "joint")).unwrap_or_default();
    let mut joints = joints.iter();
    each(world, part, wrong, |e| {
        let Some(joint) = joints.next().filter(|joint| !joint.is_empty()) else { return Ok(()) };
        let up = world.parent(e).ok_or("E0574: Parent.joint needs Parent.of to name a skinned thing")?;
        has(world, up, joint)
    });
}

/// What is wrong with the joints of a world as it was last looked at, by the checks of
/// [`CHECKS`]. Each is done again only once something it is up to changed ([`Good`]), so a
/// thing put right, or gone with its scene, is told no more, and a thing's colour written each
/// step looks for no joint. No check poses a model but that of a head that looks, which the step
/// posed already: a fight of two dozen things that swing posed each a dozen times a step to
/// learn nothing.
#[derive(Clone, Debug, Default)]
pub(crate) struct Watch([std::cell::RefCell<Seen>; CHECKS.len()]);

/// What one check found, and the versions it found it at.
#[derive(Clone, Debug, Default)]
struct Seen {
    at: Option<Good>,
    wrong: Wrong,
}

/// The versions of all a check is up to: the values of its part, which things have a place
/// (for a hand and a head, which go to one that has), and, the same for every check, the
/// world's lineage, the names of things, the models there are, which of them each `Mesh` is,
/// and what hangs from what.
type Good = (u64, u64, [u64; 5]);

/// The most a game tells of what it leaves out: the first of them say what is wrong with it.
const MOST: usize = 16;

impl Watch {
    /// Looks at the world of a game that runs, after a step and before a picture.
    pub(crate) fn look(&self, world: &World) {
        // Layers and joints are a 3D world's: a program without 3D has none ([`frost_gfx::Three`]).
        if frost_gfx::Three::new().is_none() {
            return;
        }
        let models = world.component("Mesh").and_then(|mesh| world.version(mesh, "file"));
        let hung = world.component("Parent").map(|parent| world.component_version(parent));
        let shared = [
            world.lineage(),
            world.names_version(),
            world.skeletons_version(),
            models.unwrap_or(0),
            hung.unwrap_or(0),
        ];
        let placed = || world.component("Transform").map_or(0, |placed| world.rows_version(placed));
        for ((name, check), seen) in CHECKS.iter().zip(&self.0) {
            let Some(part) = world.component(name) else { continue };
            let reaches = [frost_core::HAND, frost_core::GAZE].contains(name);
            let placed = if reaches { placed() } else { 0 };
            let now = Some((world.component_version(part), placed, shared));
            let mut seen = seen.borrow_mut();
            if seen.at != now {
                seen.wrong.clear();
                check(world, &mut seen.wrong);
                seen.at = now;
            }
        }
    }

    /// All that is wrong, in the order of the checks.
    fn wrong(&self) -> Wrong {
        self.0.iter().flat_map(|seen| seen.borrow().wrong.clone()).collect()
    }

    /// `E0574` for what a client's change to the world last looked at makes wrong: never for
    /// what was before.
    #[cfg(feature = "protocol")]
    pub(crate) fn changed(&self, world: &World, path: &std::path::Path) -> Result<(), crate::RemoteError> {
        let after = self.clone();
        after.look(world);
        let mut before = self.wrong();
        let made = after.wrong().into_iter().find(|said| {
            let known = before.iter().position(|known| known == said);
            known.map(|at| before.swap_remove(at)).is_none()
        });
        refused(made, path)
    }

    /// `E0574` for the first thing that is wrong: a project that is loaded has none, nor one
    /// `frost check` plays the first second of.
    pub(crate) fn whole(&self, path: &std::path::Path) -> Result<(), crate::RemoteError> {
        refused(self.wrong().into_iter().next(), path)
    }

    /// `W0474` for each thing left out now ([`crate::Session::warnings`]).
    pub(crate) fn warnings(&self) -> Vec<String> {
        let mut told = Vec::new();
        for said in self.wrong() {
            let said = said.trim_start_matches("E0574: ");
            let said = format!("W0474 {said}. It is left out, and the game goes on.");
            if told.len() < MOST && !told.contains(&said) {
                told.push(said);
            }
        }
        told
    }
}

/// Versions invalidate cached geometry even when a held step is edited or restored.
/// They never enter the simulation or decide the sampled numbers.
#[cfg(feature = "render")]
pub(crate) fn stamp(world: &World) -> u64 {
    // A thing with feet is fitted to the ground where it stands, one with hands to what they
    // hold: either moved, it is fitted again.
    let limbs = [frost_core::foot(world), frost_core::hand(world), frost_core::gaze(world)];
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

/// The check of a scene as it is loaded: anything wrong is refused.
pub(crate) fn checked(world: &World, path: &std::path::Path) -> Result<(), crate::RemoteError> {
    let seen = Watch::default();
    seen.look(world);
    seen.whole(path)
}

fn refused(wrong: Option<String>, path: &std::path::Path) -> Result<(), crate::RemoteError> {
    let refused = |said: String| crate::RemoteError::Material {
        code: "E0574",
        path: path.to_owned(),
        reason: said.trim_start_matches("E0574: ").to_owned(),
    };
    wrong.map_or(Ok(()), |said| Err(refused(said)))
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
