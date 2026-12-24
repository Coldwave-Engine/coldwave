//! Feet that stand on the ground: `Foot = { of = "knight", joint = "foot_l" }`, one thing a
//! foot (two for a person, four for a dog), says where that foot of the thing named `of`
//! is put after its clips, blends and layers, and the pose bends the leg there (the two
//! joints above `joint`, by two-bone reach, and the body lowered so the leg reaches:
//! `frost_remote`'s `bones::fit`).
//!
//! Each step, after the poses went on, [`feet`] reads each foot as the clips place it and
//! puts it on the ground under it as high over it as the clips hold it over the thing's
//! own floor: on a slope, a step or a hill the clip was not made for. A foot in contact (its
//! joint lower than `contact` over the floor) that the clips hold still on the ground (it
//! goes slower than `still`) is planted: it stays where it touched down until the clips lift
//! it, or the body leaves it `hold` metres behind (a turn on the spot, a jump cut); let go,
//! it eases back to where the clips put it, each step closing the step's share of `ease`
//! seconds of what it is still off by. So feet that a blend or a
//! speed it was not made for would slide hold the ground. A foot the body leaves behind
//! while the clips still hold it down (a turn on the spot) steps after it: it comes back
//! lifted, as high at most as a quarter of `hold`, and stands again once it is there, so it
//! is not dragged along the ground `hold` behind. For feet to stand in a turn at all,
//! `still` is over the speed the turn carries them at (the turn in radians a second times
//! how far out they stand: 3.7 m/s at 420 degrees a second, half a metre out).
//!
//! Everything a foot is lies in the world, as a pose does: where it is put, whether it is
//! planted and where the clips put it last step, so a snapshot keeps it, a recording plays
//! it back and the checksum covers it, in a game with feet. The ground is asked of the
//! physics (a ray down, colliders and grounds alike) or else the grounds' heights; with
//! neither, the thing's own floor. Only `+ - * /` and square roots.

use crate::{ComponentId, Entity, Grounds, Queries, Schema, Value, World};

/// The component's name.
pub const FOOT: &str = "Foot";

/// The `Foot` component, declared in every 3D game.
pub fn foot_schema() -> Schema {
    Schema::new(FOOT)
        .entity("of", "")
        .field("joint", Value::Str(String::new()))
        .field("weight", Value::F32(1.0))
        .field("lock", Value::Bool(true))
        .field("contact", Value::F32(0.12))
        .field("still", Value::F32(0.6))
        .field("hold", Value::F32(0.3))
        .field("ease", Value::F32(0.15))
        .field("drop", Value::F32(0.3))
        // Written by the engine: where the foot is put, the ground's up there, where the
        // clips put it on the ground last step, whether it is planted, and whether it has
        // been seen a step yet.
        .field("x", Value::F32(0.0))
        .field("y", Value::F32(0.0))
        .field("z", Value::F32(0.0))
        .field("nx", Value::F32(0.0))
        .field("ny", Value::F32(1.0))
        .field("nz", Value::F32(0.0))
        .field("cx", Value::F32(0.0))
        .field("cy", Value::F32(0.0))
        .field("cz", Value::F32(0.0))
        .field("planted", Value::Bool(false))
        .field("seen", Value::Bool(false))
        // Whether it is stepping after a body that left it behind.
        .field("stepping", Value::Bool(false))
        .added("stepping")
}

/// A step after the body ends, and the foot stands again, within this part of `hold` of
/// where the clips put it.
const ARRIVED: f32 = 0.1;

/// The ground's height and up under `x`, `z`, looked for from `top` down to `bottom`:
/// the physics' first collider the ray meets (never `owner`'s own), else the grounds'.
pub fn ground_under(
    world: &World,
    (x, z): (f32, f32),
    (top, bottom): (f32, f32),
    owner: Entity,
    queries: Option<&dyn Queries>,
    grounds: Option<&dyn Grounds>,
) -> Option<(f32, [f32; 3])> {
    if let Some(hit) = queries.and_then(|q| q.ray3d([x, top, z], [x, bottom, z], u32::MAX, Some(owner))) {
        return Some((hit.at[1], hit.normal));
    }
    let at = grounds?.at(world, f64::from(x), f64::from(z))?;
    Some((at.height as f32, at.normal))
}

/// The engine's `Foot` of a 3D game (its `Transform` turns); in a 2D game a part of that
/// name is the game's own, which the engine leaves alone.
pub fn foot(world: &World) -> Option<ComponentId> {
    spatial(world, FOOT)
}

/// The part `name` of a 3D game, whose `Transform` turns: in a 2D game it is the game's own.
pub fn spatial(world: &World, name: &str) -> Option<ComponentId> {
    let three = world.component("Transform").is_some_and(|t| world.schema(t).field_index("qw").is_some());
    world.component(name).filter(|_| three)
}

/// Puts every `Foot` on the ground for this step, in the order of their slots.
pub fn feet(world: &mut World, seconds: f32, queries: Option<&dyn Queries>, grounds: Option<&dyn Grounds>) {
    let Some(foot) = foot(world).filter(|foot| world.len(*foot) > 0) else { return };
    let mut all: Vec<Entity> = world.entities(foot).collect();
    all.sort_unstable_by_key(|entity| entity.index());
    for entity in all {
        let number = |world: &World, field: &str| match world.get(entity, foot, field) {
            Ok(Value::F32(n)) => n,
            _ => 0.0,
        };
        let flag =
            |world: &World, field: &str| matches!(world.get(entity, foot, field), Ok(Value::Bool(true)));
        let Ok(Value::Str(of)) = world.get(entity, foot, "of") else { continue };
        let Ok(Value::Str(joint)) = world.get(entity, foot, "joint") else { continue };
        let Some(owner) = world.named(&of) else { continue };
        let (Some(place), Ok(clipped)) = (world.place(owner), world.joint_unfitted(owner, &joint)) else {
            continue;
        };
        let p = clipped.at.map(|n| n as f32);
        let floor = place.at[1] as f32;
        let over = p[1] - floor;
        let (height, normal) =
            ground_under(world, (p[0], p[2]), (p[1] + 1.0, p[1] - 2.0 - over.abs()), owner, queries, grounds)
                .unwrap_or((floor, [0.0, 1.0, 0.0]));
        // Where the clips put it, on this ground.
        let on = [p[0], height + over, p[2]];
        let seen = flag(world, "seen");
        let last = [number(world, "cx"), number(world, "cy"), number(world, "cz")];
        let put = [number(world, "x"), number(world, "y"), number(world, "z")];
        let across = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
        let pace = if seen && seconds > 0.0 { across(on, last) / seconds } else { 0.0 };
        // Let go, it goes back to the clips' place: what it was off by last step, less.
        let left = (1.0 - seconds / number(world, "ease").max(f32::MIN_POSITIVE)).max(0.0);
        let free: [f32; 3] = match seen {
            true => std::array::from_fn(|c| on[c] + (put[c] - last[c]) * left),
            false => on,
        };
        let stands = flag(world, "lock") && over < number(world, "contact") && pace < number(world, "still");
        let was = flag(world, "planted") && seen;
        let hold = number(world, "hold");
        let held = was && stands && across(put, on) <= hold;
        // Left behind with the clips still holding it down, it steps after the body until it
        // is nearly where they put it: over the ground under it, lifted most half way.
        let off = across(free, on);
        let stepping = stands && !held && (was || (flag(world, "stepping") && seen)) && off > hold * ARRIVED;
        let stepped = stepping.then(|| {
            let (under, normal) = ground_under(
                world,
                (free[0], free[2]),
                (p[1] + 1.0, p[1] - 2.0 - over.abs()),
                owner,
                queries,
                grounds,
            )
            .unwrap_or((height, normal));
            let lift = (off * (1.0 - off / hold.max(f32::MIN_POSITIVE))).max(0.0);
            ([free[0], under + over + lift, free[2]], normal)
        });
        let (planted, at, normal) = match (held, stands && !was) {
            _ if stepped.is_some() => {
                let (at, normal) = stepped.expect("it steps");
                (false, at, normal)
            }
            // Where it stood, at the clips' height over the ground there.
            (true, _) => {
                let (under, normal) = ground_under(
                    world,
                    (put[0], put[2]),
                    (p[1] + 1.0, p[1] - 2.0 - over.abs()),
                    owner,
                    queries,
                    grounds,
                )
                .unwrap_or((height, normal));
                (true, [put[0], under + over, put[2]], normal)
            }
            (false, true) => (true, free, normal),
            (false, false) => (false, free, normal),
        };
        let written = [
            ("x", Value::F32(at[0])),
            ("y", Value::F32(at[1])),
            ("z", Value::F32(at[2])),
            ("nx", Value::F32(normal[0])),
            ("ny", Value::F32(normal[1])),
            ("nz", Value::F32(normal[2])),
            ("cx", Value::F32(on[0])),
            ("cy", Value::F32(on[1])),
            ("cz", Value::F32(on[2])),
            ("planted", Value::Bool(planted)),
            ("seen", Value::Bool(true)),
            ("stepping", Value::Bool(stepping)),
        ];
        for (field, value) in written {
            let _ = world.set(entity, foot, field, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GroundAt, Place, Written};

    /// A model whose one joint, `foot`, is where the thing's `Clip` component says.
    #[derive(Debug)]
    struct Leg;

    impl crate::Skeleton for Leg {
        fn joint(&self, world: &World, entity: Entity, _: &str, _: &[Written]) -> Result<Place, String> {
            let clip = world.component("Clip").unwrap();
            let read = |field| match world.get(entity, clip, field) {
                Ok(Value::F32(n)) => f64::from(n),
                _ => 0.0,
            };
            Ok(Place { at: [read("x"), read("y"), read("z")], ..Place::ORIGIN })
        }
    }

    /// A slope rising a metre for every two along x.
    struct Slope;

    impl Grounds for Slope {
        fn at(&self, world: &World, x: f64, _: f64) -> Option<GroundAt> {
            let entity = world.entity_at(0)?;
            Some(GroundAt { entity, height: x / 2.0, normal: [-0.447, 0.894, 0.0], layers: Vec::new() })
        }
    }

    struct Walker {
        world: World,
        thing: Entity,
        foot: Entity,
        clip: crate::ComponentId,
        transform: crate::ComponentId,
        part: crate::ComponentId,
    }

    fn walker() -> Walker {
        let mut world = World::new();
        let transform = world.declare(crate::Space::Three.transform()).unwrap();
        let mesh = world.declare(Schema::new("Mesh").field("file", Value::Str("leg".into()))).unwrap();
        let clip = world
            .declare(
                Schema::new("Clip")
                    .field("x", Value::F32(0.0))
                    .field("y", Value::F32(0.1))
                    .field("z", Value::F32(0.0)),
            )
            .unwrap();
        let part = world.declare(foot_schema()).unwrap();
        world.set_skeleton("leg", std::sync::Arc::new(Leg));
        let thing = world.spawn();
        world.name(thing, "walker").unwrap();
        for component in [transform, mesh, clip] {
            world.insert(thing, component).unwrap();
        }
        let foot = world.spawn();
        world.insert(foot, part).unwrap();
        world.set(foot, part, "of", Value::Str("walker".into())).unwrap();
        world.set(foot, part, "joint", Value::Str("foot".into())).unwrap();
        Walker { world, thing, foot, clip, transform, part }
    }

    impl Walker {
        fn put(&self) -> ([f32; 3], bool) {
            let read = |field| match self.world.get(self.foot, self.part, field).unwrap() {
                Value::F32(n) => n,
                _ => panic!(),
            };
            let planted = self.world.get(self.foot, self.part, "planted").unwrap() == Value::Bool(true);
            ([read("x"), read("y"), read("z")], planted)
        }

        /// The thing at `x` with its foot `dx` from it and `lift` over its floor.
        fn step(&mut self, x: f32, dx: f32, lift: f32) {
            self.world.set(self.thing, self.transform, "x", Value::F32(x)).unwrap();
            self.world.set(self.thing, self.clip, "x", Value::F32(dx)).unwrap();
            self.world.set(self.thing, self.clip, "y", Value::F32(lift)).unwrap();
            feet(&mut self.world, 0.1, None, Some(&Slope));
        }
    }

    #[test]
    fn a_foot_goes_on_the_ground_under_it_as_high_as_the_clips_hold_it_over_the_floor() {
        let mut w = walker();
        // Off the ground, swinging: two metres along, the slope is a metre up.
        w.step(0.0, 2.0, 0.3);
        let (at, planted) = w.put();
        assert!(!planted);
        assert!((at[0] - 2.0).abs() < 1e-6 && (at[1] - 1.3).abs() < 1e-6, "{at:?}");
    }

    #[test]
    fn a_planted_foot_holds_its_ground_while_the_clips_slide_it_then_lets_go_and_eases_back() {
        let mut w = walker();
        w.step(0.0, 0.0, 0.05);
        assert!(w.put().1, "in contact and still: planted");
        // The body goes on 4 cm a step and the clip's foot slides 2 cm forward with it,
        // slower than `still`: the foot holds where it touched down.
        for k in 1..=5 {
            w.step(0.04 * k as f32, 0.02 * k as f32 - 0.04 * k as f32, 0.05);
            let (at, planted) = w.put();
            assert!(planted && at[0].abs() < 1e-6, "{k}: {at:?}");
            assert!(
                (at[1] - 0.05).abs() < 1e-6,
                "at the clips' height over the ground where it stands: {at:?}"
            );
        }
        // Lifted: let go, it eases back toward where the clips put it.
        w.step(0.24, -0.1, 0.3);
        let (at, planted) = w.put();
        assert!(!planted);
        let clips = 0.14;
        assert!(at[0] > 0.0 && at[0] < clips, "between where it stood and the clips: {at:?}");
        for _ in 0..6 {
            w.step(0.24, -0.1, 0.3);
        }
        assert!((w.put().0[0] - clips).abs() < 1e-4, "back on the clips' place, a third left a step");
    }

    /// A body that turns on the spot at 420 degrees a second, 60 steps a second, its foot
    /// half a metre out: the clip steps it on the spot, down for 14 steps of 24 and lifted
    /// 10 cm between. How far the foot went across the ground while it was down, in metres
    /// for each metre the turn carried the clip's foot while the clip held it down.
    fn slid_in_a_turn(still: f32) -> f32 {
        let mut w = walker();
        w.world.set(w.foot, w.part, "still", Value::F32(still)).unwrap();
        // Where it was put last step, and where the clips had it across the ground.
        let mut last: Option<([f32; 3], [f32; 2])> = None;
        let (mut slid, mut carried) = (0.0f32, 0.0f32);
        for step in 0..240 {
            let half = (7.0f32 * step as f32).to_radians() / 2.0;
            w.world.set(w.thing, w.transform, "qy", Value::F32(half.sin())).unwrap();
            w.world.set(w.thing, w.transform, "qw", Value::F32(half.cos())).unwrap();
            let part = step % 24;
            let lift =
                if part < 14 { 0.0 } else { 0.1 * (std::f32::consts::PI * (part - 14) as f32 / 10.0).sin() };
            w.world.set(w.thing, w.clip, "x", Value::F32(0.5)).unwrap();
            w.world.set(w.thing, w.clip, "y", Value::F32(0.05 + lift)).unwrap();
            feet(&mut w.world, 1.0 / 60.0, None, None);
            let (at, _) = w.put();
            let clips = [0.5 * (2.0 * half).cos(), -0.5 * (2.0 * half).sin()];
            if let Some((was, clips_were)) = last.filter(|(was, _)| was[1] < 0.07 && at[1] < 0.07) {
                slid += ((at[0] - was[0]).powi(2) + (at[2] - was[2]).powi(2)).sqrt();
                if part < 14 && part > 0 {
                    carried +=
                        ((clips[0] - clips_were[0]).powi(2) + (clips[1] - clips_were[1]).powi(2)).sqrt();
                }
            }
            last = Some((at, clips));
        }
        slid / carried
    }

    #[test]
    fn a_foot_the_turn_leaves_behind_steps_after_the_body_and_does_not_slide() {
        // As slow as the clips must hold a foot by default, a turn this fast never lets it
        // stand: it goes round with the body, every metre of it across the ground.
        let plain = slid_in_a_turn(0.6);
        // Told that a foot down may be carried at up to 5 m/s (3.7 here), it stands, is
        // left 0.3 m behind, and steps after the body, lifted.
        let stepping = slid_in_a_turn(5.0);
        println!("slid a metre the turn carried it: {plain:.3} as it was, {stepping:.3} told to stand");
        assert!(plain > 0.95, "{plain}");
        assert!(stepping < 0.1, "{stepping}");
    }

    #[test]
    fn a_foot_left_too_far_behind_lets_go() {
        let mut w = walker();
        w.step(0.0, 0.0, 0.05);
        // The clip holds the foot to the body (a turn in place): still in contact, slow.
        for k in 1..=10 {
            w.step(0.05 * k as f32, 0.0, 0.05);
        }
        let (at, planted) = w.put();
        assert!(planted && (0.0..=0.55).contains(&at[0]), "{at:?}");
        assert!((at[0] - 0.0).abs() > 1e-3, "it let go once 0.3 behind and stood again: {at:?}");
    }
}
