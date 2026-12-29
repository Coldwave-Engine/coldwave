//! A head and its eyes turned to what a `Gaze` says (`frost_core::gaze`, which works out the
//! angles each step): over the clips, the layers and the `Bone`s, before the legs and hands.
//!
//! The head is the joint the model's rig file says (`head = "JOINT"`), or the first whose name
//! ends in "head"; a neck right under it takes its share. The eyes are the joints under the head
//! whose last word is eye (`frost_assets::rig::is_eye`); a model with none has the faces
//! `lookLeft`, `lookRight`, `lookUp` and `lookDown` for them where it has shapes for that
//! (`frost_assets`' `rig/faces.rs`), and else its head goes all the way. The lids are the face
//! `blink`.

use std::sync::Arc;

use frost_assets::rig::{is_eye, Local, Rig};
use frost_core::{quat, Entity, Mat4, Place, Sight, Value, World};

use super::{add, at, conj, mul, turn, wide, Q};

/// How much of the head's turn a neck takes.
const NECK: f64 = 0.4;

/// The joints that look: the neck where the head has one, the head and the eyes.
struct Joints {
    neck: Option<usize>,
    head: usize,
    eyes: Vec<usize>,
}

fn says(name: &str, word: &str) -> bool {
    name.as_bytes().windows(word.len()).any(|part| part.eq_ignore_ascii_case(word.as_bytes()))
}

impl Joints {
    fn of(rig: &Rig) -> Result<Self, String> {
        let ends = |name: &str| {
            let short = name.len().saturating_sub(4);
            name.get(short..).is_some_and(|end| end.eq_ignore_ascii_case("head")) && !says(name, "forehead")
        };
        let found = || rig.nodes.iter().position(|node| ends(&node.name));
        let head = rig.head.or_else(found).ok_or_else(|| {
            let names: Vec<&str> = rig.nodes.iter().map(|node| node.name.as_str()).collect();
            format!(
                "E0574: no joint's name ends in `head`; say which it is in the model's rig file, NAME.rig.toml beside it, as `head = \"JOINT\"` ({})",
                names.join(", ")
            )
        })?;
        let eye = |node: usize| is_eye(&rig.nodes[node].name);
        // The first of each side's: what is under an eye goes with it.
        let first = |node: usize| {
            let above = std::iter::successors(rig.nodes[node].parent, |&up| rig.nodes[up].parent);
            let mut above = above.take(rig.nodes.len());
            above.find(|&up| up == head || eye(up)) == Some(head)
        };
        let eyes = (0..rig.nodes.len()).filter(|&node| eye(node) && first(node)).collect();
        let neck = rig.nodes[head].parent.filter(|&up| says(&rig.nodes[up].name, "neck"));
        Ok(Self { neck, head, eyes })
    }
}

/// The turn in the model of `node`, each node placed by `local`.
fn turned<'a>(rig: &Rig, node: usize, local: impl Fn(usize) -> &'a Local) -> Q {
    let up = std::iter::successors(Some(node), |&node| rig.nodes[node].parent).take(rig.nodes.len());
    let one = |node| match local(node) {
        Local::Parts { r, .. } => r.map(f64::from),
        Local::Matrix(m) => Mat4(*m).place().turn,
    };
    quat::unit(up.fold([0.0, 0.0, 0.0, 1.0], |below, node| mul(one(node), below)))
}

/// How the head is turned in the model from how it is at rest, where its front is +z.
fn facing(rig: &Rig, head: usize, locals: &[Local]) -> Q {
    let rest = turned(rig, head, |node| &rig.nodes[node].rest);
    quat::unit(mul(turned(rig, head, |node| &locals[node]), conj(rest)))
}

/// The eyes of `rig` posed as `locals` say, in the model: [`frost_core::Skeleton::sight`].
#[cfg_attr(not(feature = "3d"), allow(dead_code))]
pub(in crate::bones) fn sight(rig: &Rig, locals: &[Local]) -> Result<Sight, String> {
    let joints = Joints::of(rig)?;
    let place = |node: usize| at(&wide(&rig.place_one(locals, node)));
    let middle = match joints.eyes.len() {
        0 => place(joints.head),
        many => joints.eyes.iter().fold([0.0; 3], |sum, eye| add(sum, place(*eye), 1.0 / many as f64)),
    };
    let place = Place { at: middle, turn: facing(rig, joints.head, locals), scale: [1.0; 3] };
    let shaped = rig.clips.iter().any(|clip| clip.name == "face.lookLeft");
    Ok(Sight { place, eyes: !joints.eyes.is_empty() || shaped })
}

/// Turns the head and the eyes in `locals` as the first of the thing's `gazes` has them, and
/// shuts its lids.
pub(super) fn look(rig: &Rig, world: &World, gazes: &[Entity], locals: &mut Arc<Vec<Local>>) {
    let (Some(part), Some(&entity)) = (frost_core::gaze(world), gazes.first()) else { return };
    let number = |field| match world.get(entity, part, field) {
        Ok(Value::F32(n)) => f64::from(n),
        _ => 0.0,
    };
    // A lid shuts all the way or not at all, however much of the turning is done: with no
    // weight no blink begins (`frost_core::gazes`).
    let weight = Some(number("weight").clamp(0.0, 1.0)).filter(|weight| !weight.is_nan()).unwrap_or(0.0);
    let shut = frost_core::lids(number("blinked") as f32);
    let head = [number("head_yaw"), number("head_pitch")].map(|angle| angle * weight);
    let aim = [number("yaw"), number("pitch")].map(|angle| angle * weight);
    let eyes: [f64; 2] =
        std::array::from_fn(|c| (aim[c] - head[c]).clamp(-frost_core::EYES[c], frost_core::EYES[c]));
    if shut == 0.0 && head == [0.0; 2] && eyes == [0.0; 2] {
        return;
    }
    let Ok(joints) = Joints::of(rig) else { return };
    let locals = Arc::make_mut(locals);
    let front = facing(rig, joints.head, locals);
    // A turn to the head's left and up, about the axes `front` has, in the model.
    let about = |front: Q, [yaw, pitch]: [f64; 2]| mul(mul(front, quat::turn(yaw, -pitch, 0.0)), conj(front));
    let mut placed = rig.place(locals);
    let whole = about(front, head);
    let mut left = whole;
    if let Some(neck) = joints.neck {
        let share = about(front, head.map(|angle| angle * NECK));
        turn(rig, locals, &placed, neck, share);
        rig.place_again(locals, neck, &mut placed);
        left = mul(whole, conj(share));
    }
    turn(rig, locals, &placed, joints.head, left);
    if !joints.eyes.is_empty() {
        rig.place_again(locals, joints.head, &mut placed);
        let own = about(mul(whole, front), eyes);
        for eye in &joints.eyes {
            turn(rig, locals, &placed, *eye, own);
        }
    }
    let mut toward = |face: &str, much: f32| {
        if let Some(clip) = rig.clips.iter().find(|clip| clip.name == face).filter(|_| much > 0.0) {
            rig.toward(locals, clip, much);
        }
    };
    if joints.eyes.is_empty() {
        let parts = eyes.map(|angle| angle as f32);
        let sides = [("face.lookLeft", "face.lookRight"), ("face.lookUp", "face.lookDown")];
        for (c, (more, less)) in sides.into_iter().enumerate() {
            let part = parts[c] / frost_core::EYES[c] as f32;
            toward(if part > 0.0 { more } else { less }, part.abs());
        }
    }
    toward("face.blink", shut);
}

#[cfg(test)]
#[path = "bones_gaze_tests.rs"]
mod tests;
