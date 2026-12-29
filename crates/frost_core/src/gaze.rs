//! A head and eyes that look at something: `Gaze = { to = "player" }` on a person, or on a
//! thing of its own that names one (`of`). The eyes go first and at once, the head comes
//! after them and takes its share of the way, neither goes past what a neck can, and what is
//! behind is let go. With nothing to look at it still lives: the eyes wander a little, and it
//! blinks, by a chance of its own: a hash of which thing it is and the step, so a run played
//! again blinks at the same steps, two people do not blink together, and the world's random
//! source is left to the rules, which roll the same numbers with it and without.
//!
//! [`gazes`] works out, each step, two angles from where the pose holds the head: where the
//! eyes point and how far the head has come, with what the next step needs of them. How the
//! joints, the shapes and the lids make that is a model's (`frost_remote`'s `bones_gaze.rs`),
//! each time the pose is worked out.

use crate::time::hashed;
use crate::{quat, ComponentId, Entity, Place, Schema, Value, World};

/// The component's name.
pub const GAZE: &str = "Gaze";

/// How far the eyes turn from the way the head points, in degrees: to a side, and up or down.
pub const EYES: [f64; 2] = [28.0, 20.0];

/// How fast the eyes go to what they look at, in degrees a second.
const DART: f64 = 500.0;
/// Past this many degrees to a side the thing is behind, and let go over the next ones.
const BEHIND: [f64; 2] = [105.0, 150.0];
/// A turn of the eyes this wide often comes with a blink.
const WIDE: f64 = 25.0;
/// How long the lids take to close, and a whole blink, in seconds.
const BLINK: [f64; 2] = [0.07, 0.26];

/// Where a model's eyes are in it and which way its head points, before a [`GAZE`] turns it.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    /// Between the eyes, turned as the head is: its front is +z.
    pub place: Place,
    /// Whether the model has eyes that turn; else the head goes all the way itself.
    pub eyes: bool,
}

/// The `Gaze` component, declared in a 3D game whose texts name it.
pub fn gaze_schema() -> Schema {
    let number = |schema: Schema, (name, value)| schema.field(name, Value::F32(value));
    let schema = Schema::new(GAZE).entity("of", "").entity("to", "").field("on", Value::Str(String::new()));
    let said = [
        ("x", 0.0),
        ("y", 0.0),
        ("z", 0.0),
        ("most", 65.0),
        ("turn", 0.6),
        ("ease", 0.4),
        ("weight", 1.0),
        ("blink", 4.0),
    ];
    // Written by the engine.
    let kept = [
        "yaw",
        "pitch",
        "head_yaw",
        "head_pitch",
        "yaw_speed",
        "pitch_speed",
        "off_yaw",
        "off_pitch",
        "off_for",
        "blinked",
    ];
    let schema = said.into_iter().fold(schema, number);
    let schema = kept.into_iter().map(|name| (name, 0.0)).fold(schema, number);
    schema.field("seen", Value::Bool(false)).field("aimed", Value::Bool(false))
}

/// The engine's `Gaze` of a 3D game, as [`crate::foot`] is its `Foot`.
pub fn gaze(world: &World) -> Option<ComponentId> {
    crate::feet::spatial(world, GAZE)
}

/// How far the lids are shut `blinked` seconds into a blink: 0 open, 1 closed. Below 0 it is
/// still to come.
pub fn lids(blinked: f32) -> f32 {
    let into = f64::from(blinked);
    let part = if into < BLINK[0] { into / BLINK[0] } else { (BLINK[1] - into) / (BLINK[1] - BLINK[0]) };
    let part = part.clamp(0.0, 1.0);
    (part * part * (3.0 - 2.0 * part)) as f32
}

/// Turns the eyes and the head of every `Gaze` for this step, in the order of their slots; all
/// the way for 0 seconds, as a scene starts, and for one that was not there before. `at` is how
/// many steps the game has run: what the eyes do by chance is of it.
pub fn gazes(world: &mut World, at: u64, seconds: f32) {
    let Some(gaze) = gaze(world).filter(|gaze| world.len(*gaze) > 0) else { return };
    let mut all: Vec<Entity> = world.entities(gaze).collect();
    all.sort_unstable_by_key(|entity| entity.index());
    for entity in all {
        let row = (gaze, entity);
        let of = text(world, row, "of");
        let thing = if of.is_empty() { Some(entity) } else { world.named(&of) };
        let Some((place, sight)) = thing.and_then(|thing| sight(world, thing)) else { continue };
        let point = ["x", "y", "z"].map(|field| number(world, row, field));
        // A point that moves may go through the world's own middle, where all three are 0 as
        // they are for no point at all: for one step the eyes stay where they are.
        let alone = text(world, row, "to").is_empty();
        let pointed = alone && point != [0.0; 3];
        let aim = match alone && !pointed && world.get(entity, gaze, "aimed") == Ok(Value::Bool(true)) {
            true => Some(
                ["yaw", "pitch"].map(|c| number(world, row, c) - number(world, row, &format!("off_{c}"))),
            ),
            false => aim(world, row, point, (&place, &sight.place)),
        };
        let _ = world.set(entity, gaze, "aimed", Value::Bool(pointed));
        step(world, row, &sight, aim, (at, f64::from(seconds)));
    }
}

fn number(world: &World, (part, entity): (ComponentId, Entity), field: &str) -> f64 {
    match world.get(entity, part, field) {
        Ok(Value::F32(n)) => f64::from(n),
        _ => 0.0,
    }
}

fn text(world: &World, (part, entity): (ComponentId, Entity), field: &str) -> String {
    match world.get(entity, part, field) {
        Ok(Value::Str(text)) => text,
        _ => String::new(),
    }
}

/// Where `thing` is in the world, and its eyes in it.
fn sight(world: &World, thing: Entity) -> Option<(Place, Sight)> {
    let own = world.skeleton_of(thing).ok()?.sight(world, thing).ok()?;
    Some((world.place(thing)?, own))
}

/// Where a `Gaze` is to point from the eyes at `eyes` in the thing at `thing`, in degrees to
/// its left and up, if at anything: at `point` of the world, or of what it names, whose own
/// eyes that is where it has some and no joint is named. A thing that is gone is let go.
fn aim(
    world: &World,
    row: (ComponentId, Entity),
    point: [f64; 3],
    (thing, eyes): (&Place, &Place),
) -> Option<[f64; 2]> {
    let to = text(world, row, "to");
    let place = match to.is_empty() {
        true if point == [0.0; 3] => return None,
        true => Place::ORIGIN,
        false => {
            let thing = world.named(&to)?;
            let on = text(world, row, "on");
            match on.is_empty() {
                true => match sight(world, thing) {
                    Some((place, own)) => place.compose(&own.place),
                    None => world.place(thing)?,
                },
                false => world.joint_unfitted(thing, &on).ok()?,
            }
        }
    };
    // In the model's own frame, which a scale below 0 mirrors: there the head is turned.
    let at = thing.local(&place.compose(&Place { at: point, ..Place::ORIGIN })).at;
    let [x, y, z, w] = eyes.turn;
    let way = quat::rotate([-x, -y, -z, w], std::array::from_fn(|c| at[c] - eyes.at[c]));
    let flat = (way[0] * way[0] + way[2] * way[2]).sqrt();
    if flat.max(way[1].abs()) < 1e-6 {
        return None;
    }
    let yaw = quat::angle(way[0], way[2]).to_degrees();
    let pitch = quat::angle(way[1], flat).to_degrees();
    // What is behind is let go, so a thing that walks round has no head spun after it.
    let kept = ((BEHIND[1] - yaw.abs()) / (BEHIND[1] - BEHIND[0])).clamp(0.0, 1.0);
    Some([yaw * kept, pitch * kept])
}

/// Step `at` of a `Gaze` that is to point at `aim`, so many seconds long.
fn step(
    world: &mut World,
    row: (ComponentId, Entity),
    sight: &Sight,
    aim: Option<[f64; 2]>,
    (at, seconds): (u64, f64),
) {
    let one = u64::from(row.1.generation()) << 32 | u64::from(row.1.index());
    let chance = |which| hashed(one, at, which);
    let read = |field| number(world, row, field);
    let (most, ease) = (read("most").max(0.0), read("ease"));
    let (blink, weight) = (read("blink"), read("weight"));
    let turn = if sight.eyes { read("turn").clamp(0.0, 1.0) } else { 1.0 };
    let mut eyes = [read("yaw"), read("pitch")];
    let mut head = [read("head_yaw"), read("head_pitch")];
    let mut speed = [read("yaw_speed"), read("pitch_speed")];
    let mut off = [read("off_yaw"), read("off_pitch")];
    let (mut off_for, mut blinked) = (read("off_for") - seconds, read("blinked"));
    let fresh = seconds <= 0.0 || world.get(row.1, row.0, "seen") != Ok(Value::Bool(true));

    // The eyes never rest: they go over what they look at, and with nothing to look at about.
    let wander = if aim.is_some() { [1.3, 0.8] } else { [9.0, 3.5] };
    if fresh || off_for <= 0.0 {
        // Two throws: mostly near the middle.
        let thrown = [chance(1) + chance(2), chance(3) + chance(4)];
        off = std::array::from_fn(|c| wander[c] * (thrown[c] - 1.0));
        let long = if aim.is_some() { 0.5 } else { 1.1 };
        off_for = long * (0.6 + 1.8 * chance(5));
    }
    // Less at once when something has come to be looked at.
    off = std::array::from_fn(|c| off[c].clamp(-wander[c], wander[c]));
    let reach = [most, most * 0.6];
    let aimed = aim.unwrap_or_default();
    let to: [f64; 2] = std::array::from_fn(|c| (aimed[c] + off[c]).clamp(-reach[c], reach[c]));

    let far = ((to[0] - eyes[0]).powi(2) + (to[1] - eyes[1]).powi(2)).sqrt();
    for c in 0..2 {
        let goal = to[c] * turn;
        if fresh {
            (eyes[c], head[c], speed[c]) = (to[c], goal, 0.0);
            continue;
        }
        // Straight there, both ways at once.
        eyes[c] += (to[c] - eyes[c]) * (DART * seconds / far.max(1e-9)).min(1.0);
        // A spring that never swings past, whatever the step is: nine tenths of the way in
        // about `ease` seconds.
        let stiff = 4.0 / ease.max(1e-3);
        speed[c] = (speed[c] + stiff * stiff * seconds * (goal - head[c])) / (1.0 + stiff * seconds).powi(2);
        head[c] += speed[c] * seconds;
    }
    // Seconds since the last blink began, below 0 until the next does: a clock, as a clip's.
    if blink > 0.0 && weight > 0.0 {
        let chance = chance(6);
        if fresh {
            blinked = -blink * (0.1 + chance);
        } else {
            let waited = blinked < 0.0;
            blinked += seconds;
            if blinked >= BLINK[1] {
                // Now and then two in a row.
                blinked = if chance < 0.12 { -0.1 } else { -blink * (0.3 + 1.2 * chance) };
            } else if waited && far > WIDE && chance < 0.6 {
                blinked = 0.0;
            }
        }
    } else {
        // None begins, and one that has begun ends: no lid stays half shut.
        let over = fresh || blinked < 0.0 || blinked + seconds >= BLINK[1];
        blinked = if over { -1.0 } else { blinked + seconds };
    }

    let written = [
        ("yaw", eyes[0]),
        ("pitch", eyes[1]),
        ("head_yaw", head[0]),
        ("head_pitch", head[1]),
        ("yaw_speed", speed[0]),
        ("pitch_speed", speed[1]),
        ("off_yaw", off[0]),
        ("off_pitch", off[1]),
        ("off_for", off_for),
        ("blinked", blinked),
    ];
    for (field, value) in written {
        let _ = world.set(row.1, row.0, field, Value::F32(value as f32));
    }
    let _ = world.set(row.1, row.0, "seen", Value::Bool(true));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Written;

    /// A head at the thing's own place, looking along its front.
    #[derive(Debug)]
    struct Head(bool);

    impl crate::Skeleton for Head {
        fn joint(&self, _: &World, _: Entity, _: &str, _: &[Written]) -> Result<Place, String> {
            Ok(Place::ORIGIN)
        }

        fn sight(&self, _: &World, _: Entity) -> Result<Sight, String> {
            Ok(Sight { place: Place::ORIGIN, eyes: self.0 })
        }
    }

    fn person(eyes: bool, fields: &[(&str, f32)]) -> (World, (ComponentId, Entity)) {
        let mut world = World::new();
        let transform = world.declare(crate::Space::Three.transform()).unwrap();
        let mesh = world.declare(Schema::new("Mesh").field("file", Value::Str("head".into()))).unwrap();
        let gaze = world.declare(gaze_schema()).unwrap();
        world.set_skeleton("head", std::sync::Arc::new(Head(eyes)));
        let e = world.spawn();
        for part in [transform, mesh, gaze] {
            world.insert(e, part).unwrap();
        }
        for (field, value) in fields {
            world.set(e, gaze, field, Value::F32(*value)).unwrap();
        }
        (world, (gaze, e))
    }

    const STEP: f32 = 1.0 / 60.0;

    #[test]
    fn the_eyes_go_first_and_the_head_comes_after_and_neither_goes_past() {
        // First at nothing, then at a point 45 degrees to its left.
        let (mut world, row) = person(true, &[]);
        gazes(&mut world, 0, 0.0);
        for field in ["x", "z"] {
            world.set(row.1, row.0, field, Value::F32(10.0)).unwrap();
        }
        let mut last = [number(&world, row, "yaw"), number(&world, row, "head_yaw")];
        let mut arrived = [None; 2];
        for at in 0..90 {
            gazes(&mut world, at, STEP);
            let now = [number(&world, row, "yaw"), number(&world, row, "head_yaw")];
            assert!((now[0] - last[0]).abs() <= DART / 60.0 + 1e-3, "no jump of the eyes: {last:?} {now:?}");
            assert!((now[1] - last[1]).abs() < 5.0, "none of the head: {last:?} {now:?}");
            assert!(now[0] < 47.0 && now[1] < 0.6 * 47.0, "{now:?}");
            for (part, goal) in [45.0, 27.0].into_iter().enumerate() {
                if now[part] > goal * 0.9 && arrived[part].is_none() {
                    arrived[part] = Some(at);
                }
            }
            last = now;
        }
        let [eyes, head] = arrived.map(|at| at.expect("it gets there"));
        assert!(eyes <= 7 && (15..=32).contains(&head), "eyes in {eyes} steps, head in {head}");
    }

    #[test]
    fn what_is_past_its_reach_is_looked_toward_and_what_is_behind_is_let_go() {
        let at = |x: f32, z: f32| {
            let (mut world, row) = person(true, &[("x", x), ("z", z)]);
            gazes(&mut world, 0, 0.0);
            number(&world, row, "yaw")
        };
        assert_eq!(at(10.0, 0.0), 65.0, "a quarter to its left: as far as it goes");
        assert_eq!(at(-10.0, 0.0), -65.0);
        assert!(at(0.01, -10.0).abs() < 2.0 && at(-0.01, -10.0).abs() < 2.0, "behind, on either side");
    }

    /// A mirrored model's own left is the other way in the world: what it looks at is where it
    /// is in the model, and what is before its front is not behind it.
    #[test]
    fn a_mirrored_thing_looks_at_what_it_looks_at() {
        let yaw = |axis: &str, scale: f32, to: [f32; 2]| {
            let (mut world, row) = person(true, &[("x", to[0]), ("z", to[1])]);
            let transform = world.component("Transform").unwrap();
            world.set(row.1, transform, axis, Value::F32(scale)).unwrap();
            gazes(&mut world, 0, 0.0);
            number(&world, row, "yaw")
        };
        let near = |yaw: f64, wanted: f64| assert!((yaw - wanted).abs() <= 1.4, "{yaw} for {wanted}");
        near(yaw("sx", 1.0, [10.0, 10.0]), 45.0);
        near(yaw("sx", -1.0, [10.0, 10.0]), -45.0);
        // Its front is to -z then.
        near(yaw("sz", -1.0, [10.0, -10.0]), 45.0);
        near(yaw("sz", 2.0, [10.0, 20.0]), 45.0);
        assert!(yaw("sx", 0.0, [10.0, 10.0]).is_finite());
    }

    #[test]
    fn what_is_gone_is_let_go_and_a_point_that_goes_through_the_middle_is_not() {
        let (mut world, row) = person(true, &[("blink", 0.0)]);
        let transform = world.component("Transform").unwrap();
        let ball = world.spawn();
        world.insert(ball, transform).unwrap();
        world.name(ball, "ball").unwrap();
        for field in ["x", "z"] {
            world.set(ball, transform, field, Value::F32(10.0)).unwrap();
        }
        world.set(row.1, row.0, "to", Value::Str("ball".into())).unwrap();
        gazes(&mut world, 0, 0.0);
        assert!(number(&world, row, "yaw") > 43.0);
        assert!(world.despawn(ball));
        for at in 0..120 {
            gazes(&mut world, at, STEP);
        }
        assert!(number(&world, row, "yaw").abs() <= 9.0, "nothing is there");

        // A point at the height of its eyes, 5 to its front, that goes by the world's middle.
        world.set(row.1, row.0, "to", Value::Str(String::new())).unwrap();
        world.set(row.1, transform, "x", Value::F32(-5.0)).unwrap();
        world.set(row.1, transform, "z", Value::F32(-5.0)).unwrap();
        world.set(row.1, row.0, "z", Value::F32(0.01)).unwrap();
        gazes(&mut world, 0, 0.0);
        for at in 0..30 {
            gazes(&mut world, at, STEP);
        }
        let before = number(&world, row, "yaw");
        assert!((before - 45.0).abs() < 2.0, "{before}");
        world.set(row.1, row.0, "z", Value::F32(0.0)).unwrap();
        gazes(&mut world, 30, STEP);
        assert!((number(&world, row, "yaw") - 45.0).abs() < 2.0, "the one step it is there");
        for at in 0..120 {
            gazes(&mut world, at, STEP);
        }
        assert!(number(&world, row, "yaw").abs() <= 9.0, "all three left at 0 are no point");
    }

    #[test]
    fn a_blink_that_has_begun_ends_whatever_the_weight_is() {
        let (mut world, row) = person(true, &[]);
        gazes(&mut world, 0, 0.0);
        for field in ["weight", "blink"] {
            world.set(row.1, row.0, "blinked", Value::F32(0.05)).unwrap();
            world.set(row.1, row.0, field, Value::F32(0.0)).unwrap();
            let shut: Vec<f32> = (0..15)
                .map(|at| {
                    gazes(&mut world, at, STEP);
                    lids(number(&world, row, "blinked") as f32)
                })
                .collect();
            assert!(shut[0] > 0.9 && shut[14] == 0.0, "{field}: {shut:?}");
            assert_eq!(number(&world, row, "blinked"), -1.0);
            world.set(row.1, row.0, field, Value::F32(1.0)).unwrap();
        }
    }

    #[test]
    fn a_model_whose_eyes_do_not_turn_turns_its_head_all_the_way() {
        let (mut world, row) = person(false, &[("x", 10.0), ("z", 10.0)]);
        gazes(&mut world, 0, 0.0);
        assert_eq!(number(&world, row, "yaw"), number(&world, row, "head_yaw"));
    }

    #[test]
    fn it_blinks_about_as_often_as_it_says_and_the_same_in_each_run() {
        let shut = |blink: f32| -> Vec<bool> {
            let (mut world, row) = person(true, &[("blink", blink)]);
            (0..60 * 120)
                .map(|at| {
                    gazes(&mut world, at, STEP);
                    lids(number(&world, row, "blinked") as f32) > 0.5
                })
                .collect()
        };
        let times = |shut: &[bool]| shut.windows(2).filter(|pair| !pair[0] && pair[1]).count();
        let four = shut(4.0);
        assert!((22..=50).contains(&times(&four)), "{} blinks in two minutes", times(&four));
        assert_eq!(four, shut(4.0));
        assert_eq!(times(&shut(0.0)), 0);
        let longest = four.split(|shut| !shut).map(<[bool]>::len).max().unwrap();
        assert!(longest <= 12, "a blink, not a nap: {longest} steps");
    }

    /// Neither the same place at one step, nor the same places a few steps after.
    #[test]
    fn two_who_look_about_do_not_do_it_in_step_and_leave_the_world_s_dice_alone() {
        let (mut world, one) = person(true, &[]);
        let two = world.spawn();
        for part in ["Transform", "Mesh", GAZE].map(|part| world.component(part).unwrap()) {
            world.insert(two, part).unwrap();
        }
        let dice = world.rng_state();
        let mut went = [const { Vec::new() }; 2];
        let mut blinks = [const { Vec::new() }; 2];
        gazes(&mut world, 0, 0.0);
        for at in 0..60 * 60 {
            gazes(&mut world, at, STEP);
            for (who, row) in [one, (one.0, two)].into_iter().enumerate() {
                let off = number(&world, row, "off_yaw");
                if went[who].last() != Some(&off) {
                    went[who].push(off);
                }
                if (0.0..1.0 / 60.0).contains(&number(&world, row, "blinked")) {
                    blinks[who].push(at);
                }
            }
        }
        assert_eq!(world.rng_state(), dice);
        assert!(went.iter().all(|went| went.len() > 30), "they look about");
        assert!(went[0].iter().all(|off| !went[1].contains(off)));
        assert!(blinks[0] != blinks[1], "{blinks:?}");
    }

    #[test]
    fn the_lids_close_faster_than_they_open() {
        assert_eq!([-1.0, 0.0, 0.07, 0.27, 1.0].map(lids), [0.0, 0.0, 1.0, 0.0, 0.0]);
        assert!(lids(0.035) > 0.4 && lids(0.1) > 0.8);
    }
}
