//! `Spin`: a thing that turns at a steady rate says so once, and the engine turns it a
//! step at a time, after the scripts, in 2D and 3D alike.
//!
//! `Spin = { rate = 90 }` turns a thing 90 degrees a second about its own z (in 2D, its
//! `Rotation.angle` grows by `rate` a second); `axis_x`, `axis_y` and `axis_z` name another
//! axis of its own. It turns from whatever its turn is, so a script may set the turn once
//! (a pooled thing on reuse) and leave the rest to it, and what is under it (`Parent`)
//! rides round with it. Its turn is in the world like any field: in the checksum, kept by a
//! snapshot, rewound and blamed on the stage that wrote it. A script reads it as the last
//! step left it. A body's turn is the physics': a `Spin` on a thing with a `Body` is
//! refused by the game, and passed over here.

use crate::quat::{self, Quat};
use crate::{Entity, Schema, Value, World};

/// The component's name.
pub const SPIN: &str = "Spin";

/// The `Spin` component: declared in every game.
pub fn spin_schema() -> Schema {
    Schema::new(SPIN)
        .field("rate", Value::F32(0.0))
        .field("axis_x", Value::F32(0.0))
        .field("axis_y", Value::F32(0.0))
        .field("axis_z", Value::F32(1.0))
}

/// The turn of `degrees` about `axis` (any length; none is no turn).
fn about(axis: [f64; 3], degrees: f64) -> Quat {
    let length = f64::sqrt(axis.iter().map(|n| n * n).sum());
    if !(length > 0.0 && length.is_finite()) {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let half = degrees.to_radians() / 2.0;
    let (sin, cos) = (libm::sin(half), libm::cos(half));
    [axis[0] / length * sin, axis[1] / length * sin, axis[2] / length * sin, cos]
}

/// Turns every thing with a `Spin` by `seconds` of it, in the order of their slots: in a
/// 3D game its `Transform`'s quaternion, about the axis of its own the `Spin` names, worked
/// in 64 bits with `libm` and rounded to the field's 32; in a 2D one its `Rotation.angle`,
/// about z whatever the axis (given a `Rotation` first when it has none). A thing with a `Body` is passed over.
pub fn spin(world: &mut World, seconds: f32) {
    let Some(spin) = world.component(SPIN).filter(|spin| world.len(*spin) > 0) else { return };
    let Some(transform) = world.component("Transform") else { return };
    let body = world.component("Body");
    let number =
        |world: &World, entity: Entity, component, field: &str| match world.get(entity, component, field) {
            Ok(Value::F32(n)) => f64::from(n),
            _ => 0.0,
        };
    let mut spun: Vec<Entity> = world.entities(spin).filter(|entity| world.has(*entity, transform)).collect();
    spun.retain(|entity| body.is_none_or(|body| !world.has(*entity, body)));
    spun.sort_unstable_by_key(|entity| entity.index());
    let turns = ["qx", "qy", "qz", "qw"].map(|name| world.field(transform, name));
    for entity in spun {
        let degrees = number(world, entity, spin, "rate") * f64::from(seconds);
        if degrees == 0.0 {
            continue;
        }
        if let [Some(qx), Some(qy), Some(qz), Some(qw)] = turns {
            let axis = ["axis_x", "axis_y", "axis_z"].map(|name| number(world, entity, spin, name));
            let now = ["qx", "qy", "qz", "qw"].map(|name| number(world, entity, transform, name));
            let turned = quat::unit(quat::mul(quat::unit(now), about(axis, degrees)));
            for (handle, value) in [qx, qy, qz, qw].into_iter().zip(turned) {
                world.put(entity, handle, &Value::F32(value as f32));
            }
            continue;
        }
        let Some(rotation) = world.component("Rotation") else { continue };
        if !world.has(entity, rotation) && world.insert(entity, rotation).is_err() {
            continue;
        }
        // Kept from 0 to 360, so an hour of turning loses nothing of the angle's 32 bits.
        let angle = (number(world, entity, rotation, "angle") + degrees).rem_euclid(360.0);
        let _ = world.set(entity, rotation, "angle", Value::F32(angle as f32));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(space: crate::Space) -> World {
        let mut world = World::new();
        world.declare(space.transform()).unwrap();
        world.declare(Schema::new("Rotation").field("angle", Value::F32(0.0))).unwrap();
        world.declare(Schema::new("Body")).unwrap();
        world.declare(spin_schema()).unwrap();
        world
    }

    fn spinning(world: &mut World, fields: &[(&str, f32)]) -> Entity {
        let entity = world.spawn();
        for name in ["Transform", SPIN] {
            let part = world.component(name).unwrap();
            world.insert(entity, part).unwrap();
        }
        let spin = world.component(SPIN).unwrap();
        for (field, value) in fields {
            world.set(entity, spin, field, Value::F32(*value)).unwrap();
        }
        entity
    }

    #[test]
    fn a_2d_thing_turns_by_its_rate_from_where_it_is_and_a_body_does_not() {
        let mut world = world(crate::Space::Two);
        let wheel = spinning(&mut world, &[("rate", 90.0)]);
        let body = spinning(&mut world, &[("rate", 90.0)]);
        let part = world.component("Body").unwrap();
        world.insert(body, part).unwrap();
        for _ in 0..30 {
            spin(&mut world, 1.0 / 60.0);
        }
        let rotation = world.component("Rotation").unwrap();
        let angle = |world: &World, entity| world.get(entity, rotation, "angle").ok();
        let Some(Value::F32(half)) = angle(&world, wheel) else { panic!() };
        assert!((half - 45.0).abs() < 1e-4, "half a second at 90 a second: {half}");
        assert_eq!(angle(&world, body), None, "a body is the physics' to turn");
        // From whatever its turn is: set, it goes on from there, and round past 360.
        world.set(wheel, rotation, "angle", Value::F32(350.0)).unwrap();
        for _ in 0..12 {
            spin(&mut world, 1.0 / 60.0);
        }
        let Some(Value::F32(after)) = angle(&world, wheel) else { panic!() };
        assert!((after - 8.0).abs() < 1e-3, "{after}");
    }

    #[test]
    fn a_3d_thing_turns_about_its_own_axis_the_same_bits_each_time() {
        let run = || {
            let mut world = world(crate::Space::Three);
            let hoop = spinning(&mut world, &[("rate", 60.0), ("axis_y", 1.0), ("axis_z", 0.0)]);
            let transform = world.component("Transform").unwrap();
            // Tipped a quarter about x first: its own y is the world's z.
            let tipped = quat::turn(0.0, 90.0, 0.0);
            for (field, value) in ["qx", "qy", "qz", "qw"].into_iter().zip(tipped) {
                world.set(hoop, transform, field, Value::F32(value as f32)).unwrap();
            }
            for _ in 0..90 {
                spin(&mut world, 1.0 / 60.0);
            }
            ["qx", "qy", "qz", "qw"].map(|field| match world.get(hoop, transform, field) {
                Ok(Value::F32(n)) => n,
                _ => f32::NAN,
            })
        };
        let turned = run();
        assert_eq!(turned.map(f32::to_bits), run().map(f32::to_bits));
        // A second and a half at 60 a second is a quarter turn about its own y: the tip,
        // then a quarter yaw in its own frame. Where its own +x points shows it.
        let q = turned.map(f64::from);
        let x = quat::rotate(q, [1.0, 0.0, 0.0]);
        let expected =
            quat::rotate(quat::mul(quat::turn(0.0, 90.0, 0.0), quat::turn(90.0, 0.0, 0.0)), [1.0, 0.0, 0.0]);
        assert!(x.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-5), "{x:?} {expected:?}");
    }
}
