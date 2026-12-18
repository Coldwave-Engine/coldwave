//! `Follow`: a thing that follows another from behind and looks at it, in a 3D game: the
//! third-person camera, said once in the scene and kept by the engine each step after the
//! scripts and the animation, with no line of script.
//!
//! `Follow = { of = "hero" }` on the camera puts it `back` metres behind the thing named
//! `of` (behind its front, its own +z, along the ground), `up` metres above it, and turns it
//! to look at the point `aim` metres above the thing's place. It closes the gap to there
//! by `speed` of the way a second (0: at once). With `walls` (collider layers, all of them
//! when left out) it is kept in front of a solid collider between the point it looks at and
//! where it would be, at once and not eased: a ray from that point, past the thing it
//! follows. Its place and turn are written into its `Transform`, so they are in the
//! checksum, kept by a snapshot, blamed on the animation stage and read by a script as the
//! last step left them. Worked in 64 bits with `libm` and rounded to the fields' 32: the
//! same bits on every machine and in a browser.
//!
//! A follower under a thing with a `Transform`, one with a `Body` (the physics places a
//! body), and one whose `of` names nothing are passed over.

mod flat;

use crate::quat;
use crate::{Entity, Queries, Schema, Value, World};

/// The component's name.
pub const FOLLOW: &str = "Follow";

/// How far in front of a wall a follower is kept, in metres.
const CLEAR: f64 = 0.2;

/// The `Follow` component: declared in every 3D game.
pub fn follow_schema() -> Schema {
    Schema::new(FOLLOW)
        .entity("of", "")
        .field("back", Value::F32(6.0))
        .field("up", Value::F32(3.0))
        .field("aim", Value::F32(1.0))
        .field("speed", Value::F32(5.0))
        .field("walls", Value::I32(0xffff))
}

/// The `Follow` component of a 2D game: the camera (or any thing) eased towards the thing
/// named `of`, `x` and `y` units off it, by `speed` of the way a second (0: at once), and
/// framed as `flat.rs` says: dead and soft zones, look-ahead, a frame held within an
/// outline, a tag fitted.
pub fn follow_schema_2d() -> Schema {
    let schema = Schema::new(FOLLOW)
        .entity("of", "")
        .field("speed", Value::F32(5.0))
        .field("x", Value::F32(0.0))
        .field("y", Value::F32(0.0))
        .field("speed_y", Value::F32(-1.0));
    let schema = ["dead_w", "dead_h", "soft_w", "soft_h", "ahead", "lead_x", "lead_y", "was_x", "was_y"]
        .into_iter()
        .fold(schema, |schema, name| schema.field(name, Value::F32(0.0)))
        .field("seen", Value::Bool(false))
        .entity("within", "")
        .field("tag", Value::Str(String::new()))
        .field("fit", Value::F32(0.0))
        .field("fit_most", Value::F32(1.0));
    flat::ADDED.into_iter().chain(["within"]).fold(schema, Schema::added)
}

/// Moves every thing with a `Follow` towards its place behind the thing it follows by
/// `seconds` of its speed (all the way for 0 seconds: as a scene starts), in the order of
/// their slots, and turns it to look at that thing. `walls` answers the rays that keep it
/// in front of a wall; with none it is kept from nothing. `frame` is the frame's width
/// and height in world units at a zoom of 1, which a 2D follower keeps `within` its
/// outline and fits its things in.
pub fn follow(world: &mut World, seconds: f32, walls: Option<&dyn Queries>, frame: [f64; 2]) {
    let Some(follow) = world.component(FOLLOW).filter(|follow| world.len(*follow) > 0) else { return };
    let Some(transform) = world.component("Transform") else { return };
    let body = world.component("Body");
    let mut followers: Vec<Entity> =
        world.entities(follow).filter(|entity| world.has(*entity, transform)).collect();
    followers.retain(|entity| body.is_none_or(|body| !world.has(*entity, body)));
    followers.retain(|entity| world.parents(*entity).0.iter().all(|up| world.own_place(*up).is_none()));
    followers.sort_unstable_by_key(|entity| entity.index());
    if world.field(transform, "z").is_none() {
        return flat::follow_2d(world, seconds, follow, &followers, frame);
    }
    let fields = ["x", "y", "z", "qx", "qy", "qz", "qw"].map(|name| world.field(transform, name));
    let number = |world: &World, entity: Entity, field: &str| match world.get(entity, follow, field) {
        Ok(Value::F32(n)) => f64::from(n),
        Ok(Value::I32(n)) => f64::from(n),
        _ => 0.0,
    };
    for entity in followers {
        let of = match world.get(entity, follow, "of") {
            Ok(Value::Str(name)) => world.named(&name),
            _ => None,
        };
        let (Some(of), Some(now)) = (of, world.own_place(entity)) else { continue };
        let Some(target) = world.place(of) else { continue };
        let [back, up, aim, speed] = ["back", "up", "aim", "speed"].map(|field| number(world, entity, field));
        let mask = match world.get(entity, follow, "walls") {
            Ok(Value::I32(n)) => n as u32,
            _ => 0,
        };
        // Its front along the ground; straight up or down, +z.
        let [fx, _, fz] = quat::rotate(target.turn, [0.0, 0.0, 1.0]);
        let flat = f64::sqrt(fx * fx + fz * fz);
        let (fx, fz) = if flat > 1e-9 { (fx / flat, fz / flat) } else { (0.0, 1.0) };
        let at = target.at;
        let looked = [at[0], at[1] + aim, at[2]];
        let mut wanted = [at[0] - fx * back, at[1] + up, at[2] - fz * back];
        let mut snap = seconds <= 0.0 || speed <= 0.0;
        if let Some(walls) = walls.filter(|_| mask != 0) {
            let from = looked.map(|n| n as f32);
            let to = wanted.map(|n| n as f32);
            if let Some(hit) = walls.ray3d(from, to, mask, Some(of)) {
                let way = [0, 1, 2].map(|axis| wanted[axis] - looked[axis]);
                let long = f64::sqrt(way.iter().map(|n| n * n).sum());
                let share = if long > 0.0 { (f64::from(hit.fraction) - CLEAR / long).max(0.0) } else { 0.0 };
                wanted = [0, 1, 2].map(|axis| looked[axis] + way[axis] * share);
                snap = true;
            }
        }
        let k = if snap { 1.0 } else { (speed * f64::from(seconds)).min(1.0) };
        let place = [0, 1, 2].map(|axis| now.at[axis] + (wanted[axis] - now.at[axis]) * k);
        let turn = quat::look(place[0] - looked[0], place[1] - looked[1], place[2] - looked[2]);
        let values = [place[0], place[1], place[2], turn[0], turn[1], turn[2], turn[3]];
        for (field, value) in fields.iter().zip(values) {
            if let Some(field) = field {
                world.put(entity, *field, &Value::F32(value as f32));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Mass, RayHit, RayHit3d};

    fn world() -> World {
        let mut world = World::new();
        world.declare(crate::Space::Three.transform()).unwrap();
        world.declare(Schema::new("Body")).unwrap();
        world.declare(crate::parent_schema()).unwrap();
        world.declare(follow_schema()).unwrap();
        world
    }

    fn thing(world: &mut World, name: &str, parts: &[&str], at: [f32; 3], turn: quat::Quat) -> Entity {
        let entity = world.spawn();
        world.name(entity, name).unwrap();
        for part in parts {
            let part = world.component(part).unwrap();
            world.insert(entity, part).unwrap();
        }
        let transform = world.component("Transform").unwrap();
        let turn = quat::fields(turn);
        for (field, value) in ["x", "y", "z", "qx", "qy", "qz", "qw"]
            .into_iter()
            .zip([at[0], at[1], at[2], turn[0], turn[1], turn[2], turn[3]])
        {
            world.set(entity, transform, field, Value::F32(value)).unwrap();
        }
        entity
    }

    fn read(world: &World, entity: Entity) -> [f32; 7] {
        let transform = world.component("Transform").unwrap();
        ["x", "y", "z", "qx", "qy", "qz", "qw"].map(|field| match world.get(entity, transform, field) {
            Ok(Value::F32(n)) => n,
            _ => f32::NAN,
        })
    }

    /// One wall: the plane z = `at`, met by any ray that crosses it.
    struct Wall {
        at: f32,
        entity: Entity,
    }

    impl Queries for Wall {
        fn ray(&self, _: (f32, f32), _: (f32, f32), _: u32, _: Option<Entity>) -> Option<RayHit> {
            None
        }
        fn cast(
            &self,
            _: (f32, f32),
            _: (f32, f32),
            _: (f32, f32),
            _: u32,
            _: Option<Entity>,
        ) -> Option<RayHit> {
            None
        }
        fn overlap(&self, _: (f32, f32), _: (f32, f32), _: u32, _: Option<Entity>) -> Vec<Entity> {
            Vec::new()
        }
        fn ground(&self, _: Entity) -> Option<Entity> {
            None
        }
        fn mass(&self, _: Entity) -> Option<Mass> {
            None
        }
        fn ray3d(&self, from: [f32; 3], to: [f32; 3], _: u32, _: Option<Entity>) -> Option<RayHit3d> {
            let crosses = (from[2] - self.at) * (to[2] - self.at) < 0.0;
            crosses.then(|| {
                let fraction = (self.at - from[2]) / (to[2] - from[2]);
                RayHit3d { entity: self.entity, at: [0.0; 3], normal: [0.0, 0.0, 1.0], fraction }
            })
        }
    }

    #[test]
    fn a_camera_goes_behind_and_above_what_it_follows_and_looks_at_it() {
        let mut world = world();
        // The hero faces -z (turned half round): behind it is +z.
        thing(&mut world, "hero", &["Transform"], [2.0, 1.0, 0.0], quat::turn(180.0, 0.0, 0.0));
        let camera = thing(&mut world, "camera", &["Transform", FOLLOW], [0.0; 3], quat::turn(0.0, 0.0, 0.0));
        let follow_part = world.component(FOLLOW).unwrap();
        world.set(camera, follow_part, "of", Value::Str("hero".to_owned())).unwrap();
        follow(&mut world, 0.0, None, [0.0; 2]);
        let [x, y, z, qx, qy, qz, qw] = read(&world, camera);
        assert!((x - 2.0).abs() < 1e-5 && (y - 4.0).abs() < 1e-5 && (z - 6.0).abs() < 1e-5, "{x} {y} {z}");
        // It looks along its -z at the point a metre above the hero: down by atan(2 / 6).
        let ahead = quat::rotate([qx, qy, qz, qw].map(f64::from), [0.0, 0.0, -1.0]);
        let toward = [0.0, -2.0 / 40f64.sqrt(), -6.0 / 40f64.sqrt()];
        assert!(ahead.iter().zip(toward).all(|(a, b)| (a - b).abs() < 1e-5), "{ahead:?}");
    }

    #[test]
    fn it_catches_up_by_its_speed_and_is_the_same_bits_each_time() {
        let run = || {
            let mut world = world();
            thing(&mut world, "hero", &["Transform"], [0.0, 0.0, 0.0], quat::turn(0.0, 0.0, 0.0));
            let camera =
                thing(&mut world, "camera", &["Transform", FOLLOW], [0.0, 3.0, -6.0], [0.0, 0.0, 0.0, 1.0]);
            let part = world.component(FOLLOW).unwrap();
            world.set(camera, part, "of", Value::Str("hero".to_owned())).unwrap();
            // The hero is moved 6 metres along +x; the camera follows at 5 of the way a second.
            let transform = world.component("Transform").unwrap();
            let hero = world.named("hero").unwrap();
            world.set(hero, transform, "x", Value::F32(6.0)).unwrap();
            follow(&mut world, 0.1, None, [0.0; 2]);
            read(&world, camera)
        };
        let once = run();
        assert!((once[0] - 3.0).abs() < 1e-5, "half of the way in a tenth of a second: {}", once[0]);
        assert_eq!(once.map(f32::to_bits), run().map(f32::to_bits));
    }

    #[test]
    fn a_wall_between_brings_it_in_at_once_and_a_body_or_a_placed_parent_is_passed_over() {
        let mut world = world();
        thing(&mut world, "hero", &["Transform"], [0.0, 0.0, 0.0], quat::turn(0.0, 0.0, 0.0));
        let camera =
            thing(&mut world, "camera", &["Transform", FOLLOW], [0.0, 3.0, -2.0], [0.0, 0.0, 0.0, 1.0]);
        let part = world.component(FOLLOW).unwrap();
        world.set(camera, part, "of", Value::Str("hero".to_owned())).unwrap();
        // It would be at z = -6; a wall at z = -3 stands between, and it stops 0.2 short.
        let wall = Wall { at: -3.0, entity: camera };
        follow(&mut world, 1.0 / 60.0, Some(&wall), [0.0; 2]);
        let [_, y, z, ..] = read(&world, camera);
        let way = (2f64 * 2.0 + 6.0 * 6.0).sqrt();
        let share = 0.5 - 0.2 / way;
        assert!((f64::from(z) + 6.0 * share).abs() < 1e-5, "{z}");
        assert!((f64::from(y) - (1.0 + 2.0 * share)).abs() < 1e-5, "{y}");
        // No walls asked for: it eases from there, and the wall is not looked for.
        world.set(camera, part, "walls", Value::I32(0)).unwrap();
        follow(&mut world, 1.0 / 60.0, Some(&wall), [0.0; 2]);
        assert!(read(&world, camera)[2] < z, "it goes on back");

        let held = thing(&mut world, "held", &["Transform", FOLLOW, "Body"], [9.0; 3], [0.0, 0.0, 0.0, 1.0]);
        world.set(held, part, "of", Value::Str("hero".to_owned())).unwrap();
        let rig = thing(&mut world, "rig", &["Transform"], [0.0; 3], [0.0, 0.0, 0.0, 1.0]);
        let under =
            thing(&mut world, "under", &["Transform", FOLLOW, crate::PARENT], [9.0; 3], [0.0, 0.0, 0.0, 1.0]);
        let parent = world.component(crate::PARENT).unwrap();
        world.set(under, parent, "of", Value::Str("rig".to_owned())).unwrap();
        world.set(under, part, "of", Value::Str("hero".to_owned())).unwrap();
        let _ = rig;
        follow(&mut world, 0.0, None, [0.0; 2]);
        assert_eq!(read(&world, held)[0], 9.0, "a body is the physics' to place");
        assert_eq!(read(&world, under)[0], 9.0, "under a placed thing, its fields are not the world's");
    }
}
