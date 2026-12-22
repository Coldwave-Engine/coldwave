//! `Reach`: two-bone IK on a 2D skeleton. A thing with `Reach` is the end of an arm (a hand
//! under the lower bone, under the upper one), and each step, after the clips have posed
//! the bones, the two bones' `Rotation`s are turned so that it lands on its target, as far
//! as the arm reaches (`frost_core::reach::two_bone`, which a 3D limb can use too). Its
//! `weight` mixes the pose the clips gave with the one that reaches, so a reach fades in and
//! out; its `bend` says which way the elbow goes. The bones' lengths are where their
//! children are: the lower bone's place under the upper, and the end's under the lower, as
//! each bone's `Scale` stretches them.

use frost_core::{ComponentId, Entity, Place, Schema, Value, World};

use crate::AnimError;

/// The `Reach` part.
pub(crate) fn schema() -> Schema {
    Schema::new("Reach")
        .field("target", Value::Str(String::new()))
        .field("bend", Value::F32(1.0))
        .field("weight", Value::F32(1.0))
}

/// One arm: its end, its two bones, and its target.
struct Arm {
    end: Entity,
    lower: Entity,
    upper: Entity,
    target: Entity,
}

/// The arm of the `Reach` on `end`, or why it has none.
fn arm(
    world: &World,
    (rotation, transform): (ComponentId, ComponentId),
    end: Entity,
    target: &str,
) -> Result<Arm, AnimError> {
    let refused =
        |problem: &str| AnimError::NoReach { entity: crate::called(world, end), problem: problem.to_owned() };
    let lower = world.parent(end).ok_or_else(|| refused("and it is under no bone"))?;
    let upper = world.parent(lower).ok_or_else(|| refused("and the bone it is under is under no bone"))?;
    let posed = |bone: Entity| world.has(bone, rotation) && world.has(bone, transform);
    if !posed(lower) || !posed(upper) || !world.has(end, transform) {
        return Err(refused("and a thing of its arm has no `Transform` or no `Rotation`"));
    }
    let target = world
        .bone(end, target)
        .filter(|target| world.has(*target, transform))
        .ok_or_else(|| refused(&format!("and its target \"{target}\" is no thing with a `Transform`")))?;
    Ok(Arm { end, lower, upper, target })
}

/// A thing's own `Transform.x` and `y`.
fn own(world: &World, transform: ComponentId, thing: Entity) -> [f64; 2] {
    let number = |field| match world.get(thing, transform, field) {
        Ok(Value::F32(n)) => f64::from(n),
        _ => 0.0,
    };
    [number("x"), number("y")]
}

/// Why a `Reach` cannot be stepped, found as the game loads.
pub(crate) fn check(world: &World) -> Result<(), AnimError> {
    let (Some(reach), Some(rotation), Some(transform)) =
        (world.component("Reach"), world.component("Rotation"), world.component("Transform"))
    else {
        return Ok(());
    };
    let targets = world.column_str(reach, "target").unwrap_or_default();
    for (end, target) in world.entities(reach).zip(targets) {
        arm(world, (rotation, transform), end, target)?;
    }
    Ok(())
}

/// Turns the bones of every `Reach`'s arm toward its target, in the order the world keeps
/// them: every turn worked out first, into `turns` (kept by the caller, so a step asks no
/// memory once it has grown), then written.
pub(crate) fn step(world: &mut World, turns: &mut Vec<(Entity, f32)>) {
    let (Some(reach), Some(rotation), Some(transform)) =
        (world.component("Reach"), world.component("Rotation"), world.component("Transform"))
    else {
        return;
    };
    turns.clear();
    let world_now = &*world;
    let column = |field| world_now.column_f32(reach, field).unwrap_or_default();
    let (targets, bends, weights) =
        (world_now.column_str(reach, "target").unwrap_or_default(), column("bend"), column("weight"));
    for (row, end) in world_now.entities(reach).enumerate() {
        let Ok(Arm { end, lower, upper, target }) = arm(world_now, (rotation, transform), end, &targets[row])
        else {
            continue;
        };
        // The target, and the bones, in the frame of the thing the upper bone is under.
        let above = world_now.parent(upper).and_then(|above| world_now.place(above)).unwrap_or(Place::ORIGIN);
        let Some(at) = world_now.place(target).map(|place| above.local(&place).at) else { continue };
        let [shoulder, elbow, hand] = [upper, lower, end].map(|thing| own(world_now, transform, thing));
        // A bone's own `Scale` stretches what is under it: the elbow as the upper bone scales
        // it, the hand as the lower one does, and the whole lower bone again as the upper
        // one does (exactly when that scales evenly).
        let [upper_scale, lower_scale] =
            [upper, lower].map(|bone| world_now.own_place(bone).map_or([1.0; 3], |place| place.scale));
        let scaled = |[x, y]: [f64; 2], [sx, sy, _]: [f64; 3]| [x * sx, y * sy];
        let (elbow, hand) = (scaled(elbow, upper_scale), scaled(hand, lower_scale));
        let even = (upper_scale[0].abs() + upper_scale[1].abs()) / 2.0;
        let length = |[x, y]: [f64; 2]| (x * x + y * y).sqrt();
        let along = |[x, y]: [f64; 2]| frost_core::math::atan2(y, x);
        let to = [at[0] - shoulder[0], at[1] - shoulder[1]];
        let bend = f64::from(bends.at(row));
        let [first, second] = frost_core::reach::two_bone(length(elbow), length(hand) * even, to, bend);
        // Each bone's turn puts the child it reaches through on that line.
        let wanted = [(upper, first - along(elbow)), (lower, second + along(elbow) - along(hand))];
        let weight = f64::from(weights.at(row)).clamp(0.0, 1.0);
        for (bone, turn) in wanted {
            let now = match world_now.get(bone, rotation, "angle") {
                Ok(Value::F32(angle)) => f64::from(angle),
                _ => 0.0,
            };
            // The shorter way round from the clips' pose to the reach's, `weight` of it.
            let apart = (turn.to_degrees() - now + 180.0).rem_euclid(360.0) - 180.0;
            turns.push((bone, (now + apart * weight) as f32));
        }
    }
    let Some(field) = world.field(rotation, "angle") else { return };
    for &(bone, angle) in turns.iter() {
        crate::put(world, bone, field, Value::F32(angle));
    }
}
