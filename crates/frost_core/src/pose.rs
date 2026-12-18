//! `Pose`: a 3D thing whose `Mesh` names a model with clips plays one, and the engine moves
//! it on a step at a time, after the scripts. `Pose = { clip = "walk" }` plays the model's
//! clip `walk` from its start; `speed` 2 twice as fast, 0 held. A script plays another by
//! setting `clip` (and `time` to 0 to start it from its beginning; left as it is, it goes
//! on from the same moment, as a 2D `Clip` does); with `fade` more than 0 the pose it was
//! in is mixed into the new one over that many seconds.
//!
//! Everything a pose is lies in the world, so the checksum covers it, a snapshot keeps it
//! and a recording plays it back: the clip, its time, and while a fade runs the clip faded
//! from, its time and how far the fade has gone. The renderer works the posed corners out
//! of these when it draws (`frost_assets::rig`, the same bits on every machine); nothing here
//! reads a model. `time` grows for as long as the clip plays: a clip that ends where it
//! began is drawn round and round, any other held at its end.

use crate::{Blend, Entity, Schema, Value, World};

/// The component's name.
pub const POSE: &str = "Pose";

/// The name of `Gait`: a thing whose `Pose` follows how fast it goes.
pub const GAIT: &str = "Gait";

/// The `Gait` component, declared beside `Pose`: `Gait = {}` beside a `Pose` plays `idle`
/// while the thing goes slower than `walk_at` metres a second over the ground (x and z, as
/// its place in the world moved since the last step), `walk` from there, `run` from
/// `run_at`, each changed to with a fade of `fade` seconds; while it walks or runs, the
/// clip plays at the speed the thing goes over the speed the clip was made at (`walk_speed`,
/// `run_speed`), from half to twice, so its feet keep to the ground. Whoever moves it (a
/// `Mover`, a body, a script) moves it as before: a gait reads its place, never writes it.
pub fn gait_schema() -> Schema {
    Schema::new(GAIT)
        .field("idle", Value::Str("idle".to_owned()))
        .field("walk", Value::Str("walk".to_owned()))
        .field("run", Value::Str("run".to_owned()))
        .field("walk_at", Value::F32(0.3))
        .field("run_at", Value::F32(3.0))
        .field("walk_speed", Value::F32(1.4))
        .field("run_speed", Value::F32(4.0))
        .field("fade", Value::F32(0.2))
        // Written by the engine: where it was on the ground last step, once it has been.
        .field("x", Value::F32(0.0))
        .field("z", Value::F32(0.0))
        .field("seen", Value::Bool(false))
        .field("speed", Value::F32(0.0))
}

/// Sets the `Pose` of every thing with a `Gait` from how fast it went this step, in the
/// order of their slots: its clip, fade and speed.
fn follow(
    world: &mut World,
    pose: crate::ComponentId,
    seconds: f32,
    selected: &std::collections::BTreeSet<Entity>,
) {
    let Some(gait) = world.component(GAIT).filter(|gait| world.len(*gait) > 0) else { return };
    let mut walkers: Vec<Entity> =
        world.entities(gait).filter(|entity| world.has(*entity, pose) && selected.contains(entity)).collect();
    walkers.sort_unstable_by_key(|entity| entity.index());
    // Beside `Acts` a gait measures how fast the thing goes and leaves the pose to them.
    let acted = world.component(crate::ACTS);
    for entity in walkers {
        let Some(place) = world.place(entity) else { continue };
        let text = |field: &str| match world.get(entity, gait, field) {
            Ok(Value::Str(text)) => text,
            _ => String::new(),
        };
        let number = |field: &str| match world.get(entity, gait, field) {
            Ok(Value::F32(n)) => n,
            _ => 0.0,
        };
        let (x, z) = (place.at[0] as f32, place.at[2] as f32);
        let seen = matches!(world.get(entity, gait, "seen"), Ok(Value::Bool(true)));
        let speed = match seen && seconds > 0.0 {
            true => {
                let (dx, dz) = (x - number("x"), z - number("z"));
                (dx * dx + dz * dz).sqrt() / seconds
            }
            false => 0.0,
        };
        let (clip, rate) = if speed >= number("run_at") {
            (text("run"), speed / number("run_speed").max(f32::MIN_POSITIVE))
        } else if speed >= number("walk_at") {
            (text("walk"), speed / number("walk_speed").max(f32::MIN_POSITIVE))
        } else {
            (text("idle"), 1.0)
        };
        let fade = number("fade");
        for (field, value) in [
            ("x", Value::F32(x)),
            ("z", Value::F32(z)),
            ("seen", Value::Bool(true)),
            ("speed", Value::F32(speed)),
        ] {
            let _ = world.set(entity, gait, field, value);
        }
        if acted.is_some_and(|acts| world.has(entity, acts)) {
            continue;
        }
        let now = match world.get(entity, pose, "clip") {
            Ok(Value::Str(now)) => now,
            _ => String::new(),
        };
        if now != clip {
            let _ = world.set(entity, pose, "clip", Value::Str(clip));
            let _ = world.set(entity, pose, "fade", Value::F32(fade));
        }
        let _ = world.set(entity, pose, "speed", Value::F32(rate.clamp(0.5, 2.0)));
    }
}

/// The `Pose` component: declared in every 3D game.
pub fn pose_schema() -> Schema {
    Schema::new(POSE)
        .field("clip", Value::Str(String::new()))
        .field("time", Value::F32(0.0))
        .field("speed", Value::F32(1.0))
        .field("fade", Value::F32(0.0))
        // Written by the engine: the clip and time a fade is from, how far it has gone
        // (1: done), and the clip and time it played last step.
        .field("from", Value::Str(String::new()))
        .field("from_time", Value::F32(0.0))
        .field("blend", Value::F32(1.0))
        .field("was", Value::Str(String::new()))
        .field("then", Value::F32(0.0))
        // Where in its blend it is: the fields the blend's `by` names, copied each step.
        .field("x", Value::F32(0.0))
        .field("y", Value::F32(0.0))
        .added("x")
        .added("y")
}

/// The name of `Layer`: a pose laid over another thing's joints.
pub const LAYER: &str = "Layer";

/// The `Layer` component, declared in every 3D game: a thing with a `Pose` of its own and
/// `Layer = { of = "knight", from = "Torso" }` lays that pose over the joints of the thing
/// named `of`, from the joint `from` down (all of them when empty), `weight` of the way,
/// after that thing's own pose and fade and before its `Bone` overrides; layers of one
/// thing go in the order of their slots. `additive` adds the clip's change from its first
/// moment (a breath, a recoil) in place of taking its pose. A layer's pose fades in from
/// nothing and out to nothing (an empty clip).
pub fn layer_schema() -> Schema {
    Schema::new(LAYER)
        .entity("of", "")
        .field("from", Value::Str(String::new()))
        .field("weight", Value::F32(1.0))
        .field("additive", Value::Bool(false))
}

/// Starts the pose of `entity` on its clip `clip` (already written): with `fade` more than
/// 0, from the one it was on, at the time it ended the last step at; with none, at once.
/// A layer's pose fades from nothing and to nothing too. What it plays now is what a
/// change is seen against next.
pub(crate) fn begin(world: &mut World, entity: Entity, pose: crate::ComponentId, clip: String, fade: f32) {
    let was = match world.get(entity, pose, "was") {
        Ok(Value::Str(was)) => was,
        _ => String::new(),
    };
    let layer = world.component(LAYER).is_some_and(|layer| world.has(entity, layer));
    let then = match world.get(entity, pose, "then") {
        Ok(Value::F32(then)) => then,
        _ => 0.0,
    };
    let fades = (layer || (!was.is_empty() && !clip.is_empty())) && fade > 0.0;
    let written = match fades {
        true => vec![("from", Value::Str(was)), ("from_time", Value::F32(then)), ("blend", Value::F32(0.0))],
        false => vec![("from", Value::Str(String::new())), ("blend", Value::F32(1.0))],
    };
    for (field, value) in written {
        let _ = world.set(entity, pose, field, value);
    }
    let _ = world.set(entity, pose, "was", Value::Str(clip));
}

/// What a model's clip sends as it plays: the project's `[poses]`, by the clip's name. Its
/// length and whether it goes round are said there too, so the step needs no model.
#[derive(Clone, Debug, PartialEq)]
pub struct PoseEvents {
    /// The clip, by its name in the model.
    pub clip: String,
    /// How long it lasts, in seconds.
    pub seconds: f32,
    /// Whether it goes round (else it holds its end, and sends nothing after it).
    pub looped: bool,
    /// Each event: the moment of the clip it is sent at, and its name.
    pub events: Vec<(f32, String)>,
}

/// Moves every `Pose` on by `seconds`, in the order of their slots, its `Gait` first where
/// it has one (`follow`): a clip changed since
/// the last step starts a fade from the one before when `fade` is more than 0 (from where
/// that one was), then the clip's time and the fade's go on.
///
/// As its time passes a moment `events` names for its clip (once a round, for a clip that
/// goes round), the event is sent about the thing, its value the moment: read by scripts in
/// the next step, as a 2D clip's are.
pub fn pose(world: &mut World, seconds: f32, events: &[PoseEvents], blends: &[Blend]) {
    let Some(pose) = world.component(POSE).filter(|pose| world.len(*pose) > 0) else { return };
    let entities: Vec<_> = world.entities(pose).collect();
    if !events.is_empty() {
        world.keep_events();
    }
    pose_entities(world, seconds, events, blends, &entities);
}

/// Advances only these entities' model clips, allowing code-driven joints to sample
/// this step's clip before scripts run. Other clips retain their usual stage.
/// A caller running after scripts calls World::keep_events first, as pose does.
pub fn pose_entities(
    world: &mut World,
    seconds: f32,
    events: &[PoseEvents],
    blends: &[Blend],
    selected: &[Entity],
) {
    if selected.is_empty() {
        return;
    }
    let Some(pose) = world.component(POSE) else { return };
    let selected: std::collections::BTreeSet<_> = selected.iter().copied().collect();
    follow(world, pose, seconds, &selected);
    let mut posed: Vec<Entity> = selected.iter().copied().filter(|e| world.has(*e, pose)).collect();
    posed.sort_unstable_by_key(|entity| entity.index());
    let text = |world: &World, entity, field: &str| match world.get(entity, pose, field) {
        Ok(Value::Str(text)) => text,
        _ => String::new(),
    };
    let number = |world: &World, entity, field: &str| match world.get(entity, pose, field) {
        Ok(Value::F32(n)) => n,
        _ => 0.0,
    };
    let layer = world.component(LAYER);
    for entity in posed {
        let (clip, was) = (text(world, entity, "clip"), text(world, entity, "was"));
        let speed = number(world, entity, "speed").max(0.0);
        let fade = number(world, entity, "fade");
        let set = |world: &mut World, field: &str, value: Value| {
            let _ = world.set(entity, pose, field, value);
        };
        if clip != was {
            begin(world, entity, pose, clip.clone(), fade);
        }
        // A blend's point: the fields its `by` names, of the thing (a layer's: of the
        // thing it is over), as they are now.
        let from = text(world, entity, "from");
        let blended = |name: &str| blends.iter().find(|blend| blend.name == name);
        if let Some(by) =
            blended(&clip).or_else(|| blended(&from)).map(|blend| &blend.by).filter(|by| !by.is_empty())
        {
            for ((component, field), axis) in by.iter().zip(["x", "y"]) {
                let value = crate::blend::number(world, entity, component, field).unwrap_or(0.0);
                set(world, axis, Value::F32(value));
            }
        }
        let point = (number(world, entity, "x"), number(world, entity, "y"));
        // How fast a pose's time goes, a second a second for a clip; a blend's counts its
        // rounds, each as long as its clips' seconds weighted.
        let rate = |name: &str| match blended(name) {
            Some(blend) => {
                1.0 / blend.seconds(&blend.weights(point.0, point.1), events).max(f32::MIN_POSITIVE)
            }
            None => 1.0,
        };
        let before = number(world, entity, "time");
        let time = before + seconds * speed * rate(&clip);
        set(world, "time", Value::F32(time));
        // A blend sends the events of its heaviest clip, at their moments of it.
        let (sending, length) = match blended(&clip) {
            Some(blend) => {
                let heaviest = &blend.clips[blend.heaviest(&blend.weights(point.0, point.1))].0;
                let length =
                    events.iter().find(|sent| sent.clip == *heaviest).map_or(0.0, |sent| sent.seconds);
                (heaviest.as_str(), length)
            }
            None => (clip.as_str(), 1.0),
        };
        if let Some(sent) = events.iter().find(|sent| sent.clip == sending) {
            for (at, name) in crossed(sent, before * length, time * length) {
                let id = world.declare_event(&name);
                world.send(id, Some(entity), Some(Value::F32(at)));
            }
        }
        set(world, "then", Value::F32(time));
        // A layer's fade may be from nothing: its `blend` says it runs.
        let fading = !from.is_empty()
            || (layer.is_some_and(|layer| world.has(entity, layer)) && number(world, entity, "blend") < 1.0);
        if fading {
            let from_time = number(world, entity, "from_time") + seconds * speed * rate(&from);
            let blend = number(world, entity, "blend") + seconds / fade.max(f32::MIN_POSITIVE);
            set(world, "from_time", Value::F32(from_time));
            match blend >= 1.0 {
                true => {
                    set(world, "from", Value::Str(String::new()));
                    set(world, "blend", Value::F32(1.0));
                }
                false => set(world, "blend", Value::F32(blend)),
            }
        }
    }
}

/// The events of `sent` whose moments the clip's time passes going from `before` (left
/// out) to `after` (taken in), in the order passed.
fn crossed(sent: &PoseEvents, before: f32, after: f32) -> Vec<(f32, String)> {
    let mut out = Vec::new();
    if after <= before || sent.seconds <= 0.0 {
        return out;
    }
    let length = sent.seconds;
    // The rounds the stretch touches: the first and the last whole one.
    let (first, last) = match sent.looped {
        true => ((before / length).floor() as i64, (after / length).floor() as i64),
        false => (0, 0),
    };
    for round in first..=last.min(first + 1024) {
        for (at, name) in &sent.events {
            let when = round as f32 * length + at;
            if when > before && when <= after && (sent.looped || *at <= length) {
                out.push((when, name.clone()));
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter()
        .map(|(when, name)| (if sent.looped { when.rem_euclid(length) } else { when }, name))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pose_goes_on_and_a_changed_clip_fades_from_where_the_last_one_was() {
        let mut world = World::new();
        let pose = world.declare(pose_schema()).unwrap();
        let thing = world.spawn();
        world.insert(thing, pose).unwrap();
        world.set(thing, pose, "clip", Value::Str("wave".into())).unwrap();
        let get = |world: &World, field| world.get(thing, pose, field).unwrap();
        for _ in 0..30 {
            super::pose(&mut world, 1.0 / 60.0, &[], &[]);
        }
        assert_eq!(get(&world, "was"), Value::Str("wave".into()));
        assert_eq!(get(&world, "blend"), Value::F32(1.0), "the first clip starts with no fade");
        let Value::F32(waved) = get(&world, "time") else { panic!() };
        assert!((waved - 0.5).abs() < 1e-5, "{waved}");
        // Told to lift from its start over a quarter second.
        world.set(thing, pose, "clip", Value::Str("lift".into())).unwrap();
        world.set(thing, pose, "time", Value::F32(0.0)).unwrap();
        world.set(thing, pose, "fade", Value::F32(0.25)).unwrap();
        super::pose(&mut world, 1.0 / 60.0, &[], &[]);
        assert_eq!(get(&world, "from"), Value::Str("wave".into()));
        let Value::F32(blend) = get(&world, "blend") else { panic!() };
        assert!((blend - 1.0 / 15.0).abs() < 1e-5, "{blend}");
        let Value::F32(from) = get(&world, "from_time") else { panic!() };
        assert!((from - waved - 1.0 / 60.0).abs() < 1e-5, "the wave goes on under the fade: {from}");
        for _ in 0..15 {
            super::pose(&mut world, 1.0 / 60.0, &[], &[]);
        }
        assert_eq!((get(&world, "from"), get(&world, "blend")), (Value::Str(String::new()), Value::F32(1.0)));
        world.set(thing, pose, "speed", Value::F32(0.0)).unwrap();
        let held = get(&world, "time");
        super::pose(&mut world, 1.0 / 60.0, &[], &[]);
        assert_eq!(get(&world, "time"), held, "speed 0 holds it");
    }

    #[test]
    fn a_gait_walks_runs_and_stands_as_fast_as_its_thing_goes() {
        let mut world = World::new();
        let transform = world.declare(crate::Space::Three.transform()).unwrap();
        let pose = world.declare(pose_schema()).unwrap();
        let gait = world.declare(gait_schema()).unwrap();
        let thing = world.spawn();
        for component in [transform, pose, gait] {
            world.insert(thing, component).unwrap();
        }
        let clip = |world: &World| world.get(thing, pose, "clip").unwrap();
        let dt = 1.0 / 60.0;
        let mut x = 0.0f32;
        let mut go = |world: &mut World, speed: f32, steps: usize| {
            for _ in 0..steps {
                x += speed * dt;
                world.set(thing, transform, "x", Value::F32(x)).unwrap();
                super::pose(world, dt, &[], &[]);
            }
        };
        go(&mut world, 0.0, 3);
        assert_eq!(clip(&world), Value::Str("idle".into()));
        go(&mut world, 1.4, 3);
        assert_eq!(clip(&world), Value::Str("walk".into()));
        let Value::F32(rate) = world.get(thing, pose, "speed").unwrap() else { panic!() };
        assert!((rate - 1.0).abs() < 0.02, "a walk at its own speed plays at 1: {rate}");
        assert_eq!(world.get(thing, pose, "from").unwrap(), Value::Str("idle".into()), "faded from idle");
        go(&mut world, 5.0, 3);
        assert_eq!(clip(&world), Value::Str("run".into()));
        go(&mut world, 0.0, 2);
        assert_eq!(clip(&world), Value::Str("idle".into()));
    }

    #[test]
    fn an_early_joint_clip_event_is_not_heard_again_next_step() {
        let mut world = World::new();
        let pose = world.declare(pose_schema()).unwrap();
        let thing = world.spawn();
        world.insert(thing, pose).unwrap();
        world.set(thing, pose, "clip", Value::Str("walk".into())).unwrap();
        let walk = PoseEvents {
            clip: "walk".into(),
            seconds: 1.0,
            looped: false,
            events: vec![(0.01, "step".into())],
        };
        super::pose_entities(&mut world, 1.0 / 60.0, &[walk], &[], &[thing]);
        assert_eq!(world.events().len(), 1, "scripts hear this step's joint clip");
        world.keep_events(); // The later animation stage keeps only later events.
        world.clear_events();
        assert!(world.events().is_empty(), "scripts must not hear it twice");
    }

    #[test]
    fn a_clip_sends_its_events_as_its_time_passes_them_once_a_round() {
        let walk = PoseEvents {
            clip: "walk".into(),
            seconds: 1.0,
            looped: true,
            events: vec![(0.25, "step".into()), (0.75, "step".into())],
        };
        assert_eq!(crossed(&walk, 0.2, 0.3), [(0.25, "step".to_owned())]);
        assert_eq!(crossed(&walk, 0.25, 0.3), [], "a moment already passed is not sent again");
        assert_eq!(crossed(&walk, 1.7, 2.3).len(), 2, "round the end: 1.75 and 2.25");
        let sit = PoseEvents {
            clip: "sit".into(),
            seconds: 0.8,
            looped: false,
            events: vec![(0.8, "seated".into())],
        };
        assert_eq!(crossed(&sit, 0.75, 0.8), [(0.8, "seated".to_owned())]);
        assert_eq!(crossed(&sit, 1.75, 1.85), [], "held at its end, it sends nothing more");

        let mut world = World::new();
        let pose = world.declare(pose_schema()).unwrap();
        let thing = world.spawn();
        world.insert(thing, pose).unwrap();
        world.set(thing, pose, "clip", Value::Str("walk".into())).unwrap();
        let mut heard = 0;
        for _ in 0..120 {
            world.clear_events();
            super::pose(&mut world, 1.0 / 60.0, std::slice::from_ref(&walk), &[]);
            heard += world.new_events().len();
        }
        assert_eq!(heard, 4, "two steps a second, for two seconds");
    }
}
