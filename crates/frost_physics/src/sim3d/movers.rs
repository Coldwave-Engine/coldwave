//! Movers in 3D: characters a script walks, as Jolt's virtual characters.
//!
//! Each step, before the bodies are moved, every mover (in the order of its entity's slot)
//! is walked by the velocity its script left in `Mover.vx`, `vy` and `vz`, carried at the
//! speed of what it stands on (which then moves as far), as far as what is in the way lets it: up slopes no steeper than `slope`,
//! up and down steps of `step`, pushing dynamic bodies. Where it got to and what was left
//! of its own velocity are written back, with whether it stands, for how long it has not,
//! and whether a kinematic body is pressed into it. Gravity and jumping are the script's,
//! as for a 2D mover. Two movers pass through each other, as in 2D. Its body inside it is
//! how sensors and other bodies meet it; it sends no `contact`, as in 2D.

use frost_core::{quat, Value, World};

use super::read::Role;
use super::Sim;
use crate::read::{flag, num};

impl Sim {
    /// Walks every mover by one step of `dt` seconds.
    pub(super) fn move_movers(&mut self, world: &mut World, dt: f32) {
        let (mover, transform, unit) = (self.ids.mover, self.ids.transform, self.settings.unit);
        for slot in 0..self.slots.len() {
            let Some(record) = self.slots[slot].as_ref().filter(|record| record.made.role == Role::Mover)
            else {
                continue;
            };
            let (entity, number, fell) = (record.entity, record.number, record.fell);
            let wanted = ["vx", "vy", "vz"].map(|field| match num(world, entity, mover, field) {
                speed if speed.is_finite() => speed / unit,
                _ => 0.0,
            });
            let step = num(world, entity, mover, "step").max(0.0) / unit;
            let Some(walked) = self.space.walk(number, wanted, dt, step, fell) else { continue };
            let [x, y, z] = walked.at.map(|metres| metres * unit);
            // What was left of what it asked for, side by side: from 0 to what it asked, never
            // more and never the other way (a lift's start or stop is not its own speed).
            let kept = |at: usize| {
                let (asked, got) = (wanted[at], walked.left[at]);
                let left = if asked >= 0.0 { got.clamp(0.0, asked) } else { got.clamp(asked, 0.0) };
                left * unit
            };
            let [vx, vy, vz] = [kept(0), kept(1), kept(2)];
            let air = if walked.grounded { 0.0 } else { num(world, entity, mover, "air") + dt };
            let numbers = [
                (transform, "x", x),
                (transform, "y", y),
                (transform, "z", z),
                (mover, "vx", vx),
                (mover, "vy", vy),
                (mover, "vz", vz),
                (mover, "air", air),
            ];
            // Each written only where the value moved.
            for (component, field, value) in numbers {
                if num(world, entity, component, field).to_bits() != value.to_bits() {
                    let _ = world.set(entity, component, field, Value::F32(value));
                }
            }
            for (field, now) in [("grounded", walked.grounded), ("crushed", walked.pressed)] {
                if flag(world, entity, mover, field) != now {
                    let _ = world.set(entity, mover, field, Value::Bool(now));
                }
            }
            let wrote = self.pose(world, entity);
            let seen = self.space.motion(number);
            if let Some(record) = self.slots[slot].as_mut() {
                (record.wrote, record.seen, record.ground, record.fell) =
                    (wrote, seen, walked.ground, walked.fell);
            }
        }
    }

    /// Carries every mover with what it stood on at its last walk, where that has been
    /// moved since the physics last put it or read it: by a script, by its clip (a collider
    /// hung on a joint), by its parents (a collider under a thing a script moves, or under
    /// a body this step solved). The move is rigid: the mover is moved and turned about
    /// the up axis as the spot it stands on was, with the last place of a `Gait` on it or under it, so it stands
    /// on that spot in the picture of this step and walks from there in the next. A ground
    /// moved by its own speed is carried by the walk, and is where the physics left it.
    pub(crate) fn carry(&mut self, world: &mut World) {
        let transform = self.ids.transform;
        let mut carried = Vec::new();
        for record in self.slots.iter().flatten().filter(|record| record.made.role == Role::Mover) {
            let under = record.ground.and_then(|number| self.owners.get(number as usize));
            let Some(under) = under.and_then(|slot| self.slots.get(*slot as usize)?.as_ref()) else {
                continue;
            };
            if !world.is_alive(under.entity) || !world.is_alive(record.entity) {
                continue;
            }
            let now = self.pose(world, under.entity);
            if !super::same(&now[..7], &under.wrote[..7]) {
                carried.push((record.entity, under.wrote, now));
            }
        }
        let gait = world.component(frost_core::GAIT);
        for (entity, then, now) in carried {
            let facing_of = |pose: &super::Pose| quat::unit([3, 4, 5, 6].map(|at| f64::from(pose[at])));
            let (q0, q1) = (facing_of(&then), facing_of(&now));
            let turn = quat::unit(quat::mul(q1, [-q0[0], -q0[1], -q0[2], q0[3]]));
            // A spot on the ground at `p` before is here now.
            let moved = |p: [f64; 3]| {
                let off = std::array::from_fn(|c| p[c] - f64::from(then[c]));
                let turned = quat::rotate(turn, off);
                std::array::from_fn::<f64, 3, _>(|c| turned[c] + f64::from(now[c]))
            };
            // The part of the turn about the up axis: the capsule stays upright.
            let up = (turn[1] * turn[1] + turn[3] * turn[3]).sqrt();
            let yaw = if up > 0.0 { [0.0, turn[1] / up, 0.0, turn[3] / up] } else { [0.0, 0.0, 0.0, 1.0] };
            let own = ["x", "y", "z", "qx", "qy", "qz", "qw"]
                .map(|field| f64::from(num(world, entity, transform, field)));
            let at = moved([own[0], own[1], own[2]]);
            let facing = quat::fields(quat::unit(quat::mul(yaw, [own[3], own[4], own[5], own[6]])));
            let values =
                [at[0] as f32, at[1] as f32, at[2] as f32, facing[0], facing[1], facing[2], facing[3]];
            for (field, value) in ["x", "y", "z", "qx", "qy", "qz", "qw"].into_iter().zip(values) {
                if num(world, entity, transform, field).to_bits() != value.to_bits() {
                    let _ = world.set(entity, transform, field, Value::F32(value));
                }
            }
            // A gait on it or under it measures its own walk, not the ride.
            let Some(gait) = gait else { continue };
            let riding: Vec<_> = world
                .entities(gait)
                .filter(|&e| e == entity || world.parents(e).0.contains(&entity))
                .filter(|&e| flag(world, e, gait, "seen"))
                .collect();
            for e in riding {
                let height = world.place(e).map_or(at[1], |place| place.at[1]) - (at[1] - own[1]);
                let was =
                    moved([f64::from(num(world, e, gait, "x")), height, f64::from(num(world, e, gait, "z"))]);
                let _ = world.set(e, gait, "x", Value::F32(was[0] as f32));
                let _ = world.set(e, gait, "z", Value::F32(was[2] as f32));
            }
        }
    }

    /// The entity mover `entity`'s mover stood on after its last walk.
    pub(crate) fn ground(&self, entity: frost_core::Entity) -> Option<frost_core::Entity> {
        let record = self.slots.get(entity.index() as usize)?.as_ref()?;
        if record.entity != entity || record.made.role != Role::Mover {
            return None;
        }
        let slot = *self.owners.get(record.ground? as usize)?;
        Some(self.slots.get(slot as usize)?.as_ref()?.entity)
    }
}
