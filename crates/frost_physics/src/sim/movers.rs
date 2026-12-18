//! The movers' part of a step: each is moved by hand through the world as the bodies
//! left it, before the bodies move.

use super::*;

impl Sim {
    pub(super) fn move_movers(&mut self, world: &mut World, dt: f32) {
        let (ids, unit) = (self.ids, self.settings.unit);
        self.grounds.clear();
        for slot in 0..self.slots.len() {
            let Some((entity, body, made)) =
                self.slots[slot].as_ref().and_then(|record| match &record.from {
                    From::Collider(made, _) if made.role == Role::Mover => {
                        Some((record.entity, record.body, *made))
                    }
                    _ => None,
                })
            else {
                continue;
            };
            let (radius, half) = (made.w / unit / 2.0, (made.h - made.w) / unit / 2.0);
            let (layer, mask) = (u64::from(made.layer), u64::from(made.mask));
            let slope = num(world, entity, ids.mover, "slope").clamp(0.0, 89.0);
            let push = num(world, entity, ids.mover, "push").max(0.0);
            // As heavy as its own capsule at a density of `mass`, under the world's gravity.
            let weight =
                num(world, entity, ids.mover, "mass").max(0.0) * (PI * radius * radius + 4.0 * radius * half);
            let gravity = (self.settings.gravity.0 / unit, self.settings.gravity.1 / unit);
            let mover = Mover {
                half,
                radius,
                solid: Filter { category: layer, mask },
                with_one_way: Filter { category: layer, mask: mask | mask << PLATFORM },
                one_way: Filter { category: layer, mask: mask << PLATFORM },
                ground: ffi::cos_sin(slope / DEGREES).0,
                stood: flag(world, entity, ids.mover, "grounded"),
                step: match num(world, entity, ids.mover, "step") / unit {
                    step if step.is_finite() => step.max(0.0),
                    _ => 0.0,
                },
                // As heavy as its own capsule at a density of 1, times `push`.
                mass: push * (PI * radius * radius + 4.0 * radius * half),
                drop: flag(world, entity, ids.mover, "drop"),
                weight: (weight * gravity.0, weight * gravity.1),
            };
            let at = (
                num(world, entity, ids.transform, "x") / unit,
                num(world, entity, ids.transform, "y") / unit,
            );
            let asked =
                (num(world, entity, ids.mover, "vx") / unit, num(world, entity, ids.mover, "vy") / unit);
            if ![at.0, at.1, asked.0, asked.1].iter().all(|value| value.is_finite()) {
                continue;
            }
            let slots = &self.slots;
            let dynamic = |tag: u32| {
                let record = slots.get((tag & !ONE_WAY) as usize)?.as_ref()?;
                (record.role() == Role::Dynamic).then_some(record.body)
            };
            let space = &self.space;
            // How far a body that moves takes a point of itself in this step: along with
            // its velocity, and round its centre with its spin. A kinematic body does
            // just that in the step to come; a dynamic one is on its way to. The turn is the one
            // Box2D makes of an angle that small (the direction of (1, angle), which
            // needs a square root and no sine, so it is the same on every machine).
            let carrier = |tag: u32, point: (f32, f32)| {
                let record = slots.get((tag & !ONE_WAY) as usize)?.as_ref()?;
                let moves = matches!(record.role(), Role::Kinematic | Role::Dynamic);
                let motion = moves.then(|| space.motion(record.body))?;
                let (rx, ry) = (point.0 - motion.x, point.1 - motion.y);
                let turn = motion.spin * dt;
                let (cos, sin) = (1.0 / (1.0 + turn * turn).sqrt(), turn / (1.0 + turn * turn).sqrt());
                let turned = (cos * rx - sin * ry - rx, sin * rx + cos * ry - ry);
                let along = (motion.vx * dt + turned.0, motion.vy * dt + turned.1);
                // A dynamic body at rest is never quite still: below the speed Box2D
                // lets a body sleep at, it carries nothing, or a mover standing on a
                // plank would creep along it.
                let rests = record.role() == Role::Dynamic
                    && along.0 * along.0 + along.1 * along.1 < (RESTING * dt) * (RESTING * dt);
                Some(if rests { (0.0, 0.0) } else { along })
            };
            // How fast the surface of what it stands on runs: a belt.
            let belt = |tag: u32| match slots.get((tag & !ONE_WAY) as usize).and_then(Option::as_ref) {
                Some(Record { from: From::Collider(made, _), .. }) => made.surface / unit,
                _ => 0.0,
            };
            let moved = mover::step(space, &mover, at, asked, dt, &dynamic, &carrier, &belt);
            let put = |world: &mut World, component, field: &str, value: f32| {
                if num(world, entity, component, field).to_bits() != value.to_bits() {
                    let _ = world.set(entity, component, field, Value::F32(value));
                }
            };
            // While the world keeps who writes, what a mover stands on signs with physics:
            // its slot, and its generation above the system's own number.
            let ground = moved.ground.and_then(|tag| self.entity(tag));
            let signed = world.writer();
            if let Some(ground) = ground {
                let a = signed.a & 0xff | (ground.generation() & 0x00ff_ffff) << 8;
                world.writing(Writer { a, b: ground.index() + 1, ..signed });
            }
            if moved.at != at {
                put(world, ids.transform, "x", moved.at.0 * unit);
                put(world, ids.transform, "y", moved.at.1 * unit);
            }
            // A speed the world took nothing from stays exactly as the script wrote it.
            if moved.velocity.0 != asked.0 {
                put(world, ids.mover, "vx", moved.velocity.0 * unit);
            }
            if moved.velocity.1 != asked.1 {
                put(world, ids.mover, "vy", moved.velocity.1 * unit);
            }
            // How long it has been off the ground, for a jump that forgives a late press.
            let air = if moved.grounded { 0.0 } else { num(world, entity, ids.mover, "air") + dt };
            put(world, ids.mover, "air", air);
            if flag(world, entity, ids.mover, "grounded") != moved.grounded {
                let _ = world.set(entity, ids.mover, "grounded", Value::Bool(moved.grounded));
            }
            if flag(world, entity, ids.mover, "crushed") != moved.crushed {
                let _ = world.set(entity, ids.mover, "crushed", Value::Bool(moved.crushed));
            }
            world.writing(signed);
            if let Some(ground) = ground {
                self.grounds.push((entity, ground));
            }
            self.space.set_pose(body, moved.at.0, moved.at.1, 0.0);
            let pose = self.pose(world, entity);
            let record = self.slots[slot].as_mut().expect("found above");
            record.wrote = pose;
        }
    }
}
