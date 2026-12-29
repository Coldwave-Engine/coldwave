//! `Pose`: a 3D thing whose `Mesh` names a model with clips plays one, and the engine moves
//! it on a step at a time, after the scripts. `Pose = { clip = "walk" }` plays the model's
//! clip `walk` from its start; `speed` 2 twice as fast, 0 held. A script plays another by
//! setting `clip` (and `time` to 0 to start it from its beginning; left as it is, it goes
//! on from the same moment, as a 2D `Clip` does); with `fade` more than 0 the pose it was
//! in is mixed into the new one over that many seconds, in the middle of a fade too (`fades.rs`).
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

/// The pace of what `entity` plays as `name` ([`crate::Skeleton::pace`]): a clip's, or
/// that of the first of a blend's clips that has one of its own.
fn own_pace(world: &World, entity: Entity, name: &str, blends: &[Blend]) -> f32 {
    let pace = match blends.iter().find(|blend| blend.name == name) {
        Some(blend) => {
            let mut paces = blend.clips.iter().map(|(clip, _)| world.pace_of(entity, clip));
            paces.find(|pace| *pace != 1.0).unwrap_or(1.0)
        }
        None => world.pace_of(entity, name),
    };
    pace.max(f32::MIN_POSITIVE)
}

/// Sets the `Pose` of every thing with a `Gait` from how fast it went this step, in the
/// order of their slots: its clip, fade and speed.
fn follow(
    world: &mut World,
    pose: crate::ComponentId,
    seconds: f32,
    selected: &std::collections::BTreeSet<Entity>,
    blends: &[Blend],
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
        // A body whose clips were fitted to longer legs goes as much faster at each gait:
        // its speed is told from as its walk's pace has it.
        let speed_was = speed;
        let speed = if world.skeletons.paced {
            speed / own_pace(world, entity, &text("walk"), blends)
        } else {
            speed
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
            ("speed", Value::F32(speed_was)),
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
        // A blend by the ground keeps its feet to it already: its time is not hurried too.
        let paced = blends.iter().any(|blend| blend.name == clip && blend.phase_by.is_some());
        if now != clip {
            let _ = world.set(entity, pose, "clip", Value::Str(clip));
            let _ = world.set(entity, pose, "fade", Value::F32(fade));
        }
        let rate = if paced { 1.0 } else { rate.clamp(0.5, 2.0) };
        let _ = world.set(entity, pose, "speed", Value::F32(rate));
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
        // Written by the engine for a blend by the ground: the metres a round covers.
        .field("stride", Value::F32(0.0))
        // Written by the engine: what a fade cut short leaves under this one (`fades.rs`).
        .field("under", Value::Str(String::new()))
        .added("x")
        .added("y")
        .added("stride")
        .added("under")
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
    for (field, value) in beginning(world, entity, pose, &clip, fade) {
        let _ = world.set(entity, pose, field, value);
    }
    let _ = world.set(entity, pose, "was", Value::Str(clip));
}

/// What a `Pose` holds of its fade as it begins `clip` ([`begin`]).
fn beginning(
    world: &World,
    entity: Entity,
    pose: crate::ComponentId,
    clip: &str,
    fade: f32,
) -> Vec<(&'static str, Value)> {
    let text = |field| match world.get(entity, pose, field) {
        Ok(Value::Str(text)) => text,
        _ => String::new(),
    };
    let number = |field, or| match world.get(entity, pose, field) {
        Ok(Value::F32(n)) => n,
        _ => or,
    };
    let was = text("was");
    let layer = world.component(LAYER).is_some_and(|layer| world.has(entity, layer));
    if !(layer || (!was.is_empty() && !clip.is_empty())) || fade <= 0.0 {
        let none = || Value::Str(String::new());
        return vec![("from", none()), ("blend", Value::F32(1.0)), ("under", none())];
    }
    // In the middle of a fade it is from what that one shows, not from its clip alone.
    let (then, blend, from) = (number("then", 0.0), number("blend", 1.0), text("from"));
    let under = match blend < 1.0 && (layer || !from.is_empty()) {
        true => crate::fades::cut(&text("under"), (blend, number("from_time", then) - then, &from)),
        false => String::new(),
    };
    vec![
        ("from", Value::Str(was)),
        ("from_time", Value::F32(then)),
        ("blend", Value::F32(0.0)),
        ("under", Value::Str(under)),
    ]
}

/// Those of `early`, posed before the scripts, that a script has since set to another
/// clip: they begin it in the next step ([`World::drawn_begun`]).
pub fn unbegun(world: &World, early: &[Entity]) -> Vec<Entity> {
    let Some(pose) = world.component(POSE) else { return Vec::new() };
    early.iter().copied().filter(|entity| waits(world, *entity, pose).is_some()).collect()
}

/// The clip a `Pose` was set to since it last went on, and its fade.
fn waits(world: &World, entity: Entity, pose: crate::ComponentId) -> Option<(String, f32)> {
    let row = world.row(entity, pose)?;
    let text = |field| world.column_str(pose, field).map(|texts| &texts[row]);
    let (clip, was, fade) = (text("clip")?, text("was")?, world.column_f32(pose, "fade")?.at(row));
    (clip != was).then(|| (clip.clone(), fade))
}

impl World {
    /// Lends the world to `draw` with the clip begun that each pose of `begun` waits for
    /// ([`unbegun`]): a picture of the step a script asked for a fade in shows the clip
    /// before, and not the new one whole for that picture alone. Then every value is put
    /// back, as [`World::drawn_between`] does it, and the checksum never sees one.
    pub fn drawn_begun<R>(&mut self, begun: &[Entity], draw: impl FnOnce(&mut World) -> R) -> R {
        let mut back = Vec::new();
        if let Some(pose) = self.component(POSE).filter(|_| !begun.is_empty()) {
            for &entity in begun {
                let Some((clip, fade)) = waits(self, entity, pose) else { continue };
                for (field, value) in beginning(self, entity, pose, &clip, fade) {
                    back.extend(self.lend(entity, pose, field, &value).map(|was| (entity, pose, field, was)));
                }
            }
        }
        let drawn = draw(self);
        for (entity, pose, field, was) in back {
            self.lend(entity, pose, field, &was);
        }
        drawn
    }
}

/// What a model's clip sends as it plays: the project's `[poses]`, by the clip's name. Its
/// length and whether it goes round are said there too, so the step needs no model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PoseEvents {
    /// The clip, by its name in the model.
    pub clip: String,
    /// How long it lasts, in seconds.
    pub seconds: f32,
    /// Whether it goes round (else it holds its end, and sends nothing after it).
    pub looped: bool,
    /// Each event: the moment of the clip it is sent at, and its name.
    pub events: Vec<(f32, String)>,
    /// The metres a second over the ground its feet stand still at, as it was made: a
    /// round covers `speed * seconds` of ground (its stride). 0 when not said: a clip that
    /// does not go anywhere (an idle).
    pub speed: f32,
    /// The joint whose way over the ground moves the thing playing it (root motion): the
    /// clip is drawn in place and the thing carried as far. Empty: none.
    pub root: String,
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
    follow(world, pose, seconds, &selected, blends);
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
    // What a game with no blend by the ground and no clip with a root never pays for.
    let paced_any = blends.iter().any(|blend| blend.phase_by.is_some());
    let rooted = events.iter().any(|said| !said.root.is_empty());
    // Nor one with no model whose clips were fitted to it from another body.
    let fitted = paced_any && world.skeletons.paced;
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
        let (from, under) = (text(world, entity, "from"), text(world, entity, "under"));
        let blended = |name: &str| blends.iter().find(|blend| blend.name == name);
        let playing = [clip.as_str(), from.as_str()];
        if let Some(by) =
            first_blend(playing, &under, blended).map(|blend| &blend.by).filter(|by| !by.is_empty())
        {
            for ((component, field), axis) in by.iter().zip(["x", "y"]) {
                let value = crate::blend::number(world, entity, component, field).unwrap_or(0.0);
                set(world, axis, Value::F32(value));
            }
            // A blend by the ground it covers, of clips fitted to longer legs: the point
            // is the speed those legs go at each gait, as much more.
            let ground =
                |name: &str| blended(name).filter(|blend| blend.phase_by.as_ref() == blend.by.first());
            if let Some(blend) = first_blend(playing, &under, ground).filter(|_| fitted) {
                let x = number(world, entity, "x") / own_pace(world, entity, &blend.name, blends);
                set(world, "x", Value::F32(x));
            }
        }
        let point = (number(world, entity, "x"), number(world, entity, "y"));
        // How fast a pose's time goes, a second a second for a clip; a blend's counts its
        // rounds, each as long as its clips' seconds weighted, or as far as their strides
        // weighted by the ground its `phase_by` says it covers.
        let paced = |name: &str| {
            let (component, field) = blended(name)?.phase_by.as_ref()?;
            crate::blend::number(world, entity, component, field)
        };
        // Clips fitted to longer legs cover as much more ground a round.
        let longer = |name: &str| match fitted {
            true => own_pace(world, entity, name, blends),
            false => 1.0,
        };
        let goes = |name: &str| match blended(name) {
            Some(blend) => {
                let pace = paced(name).unwrap_or(0.0) / longer(name);
                seconds * speed * blend.rounds(&blend.weights(point.0, point.1), events, pace)
            }
            None => seconds * speed,
        };
        // How far the time of the clip, of the one it fades from and of all under that go on.
        let (gone, from_gone) = (goes(&clip), goes(&from));
        let under_after = crate::fades::go_on(&under, |name| goes(name) - from_gone);
        // What ground a round of a blend by the ground covers, for scripts to read.
        if let Some(blend) = blended(&clip).filter(|blend| paced_any && blend.phase_by.is_some()) {
            let stride = blend.stride(&blend.weights(point.0, point.1), events);
            let longer = longer(&clip);
            set(world, "stride", Value::F32(stride * longer));
        }
        let before = number(world, entity, "time");
        let time = before + gone;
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
        // Root motion: what the clips playing carried their root, the one faded from by
        // what is left of the fade, carries the thing.
        if rooted {
            let share = number(world, entity, "blend").clamp(0.0, 1.0);
            let from_before = number(world, entity, "from_time");
            let now = carried(world, entity, &clip, (before, time), events, blends, point);
            let faded = (from.as_str(), (from_before, from_before + from_gone));
            let then = carried_under(world, entity, faded, (&under, &under_after), events, blends, point);
            // A clip that carried, left with no fade for one that does not, carries no more:
            // a mover asks for nothing rather than the last step's way.
            let stopped =
                clip != was && carried(world, entity, &was, (0.0, 0.0), events, blends, point).is_some();
            if now.is_some() || then.is_some() || stopped {
                let (now, then) = (now.unwrap_or([0.0; 3]), then.unwrap_or([0.0; 3]));
                let gone = std::array::from_fn(|c| now[c] * share + then[c] * (1.0 - share));
                carry(world, entity, gone, seconds);
            }
        }
        set(world, "then", Value::F32(time));
        // A layer's fade may be from nothing: its `blend` says it runs.
        let fading = !from.is_empty()
            || (layer.is_some_and(|layer| world.has(entity, layer)) && number(world, entity, "blend") < 1.0);
        if fading {
            let from_time = number(world, entity, "from_time") + from_gone;
            let blend = number(world, entity, "blend") + seconds / fade.max(f32::MIN_POSITIVE);
            set(world, "from_time", Value::F32(from_time));
            match blend >= 1.0 {
                true => {
                    set(world, "from", Value::Str(String::new()));
                    set(world, "under", Value::Str(String::new()));
                    set(world, "blend", Value::F32(1.0));
                }
                false => {
                    set(world, "blend", Value::F32(blend));
                    if under_after != under {
                        set(world, "under", Value::Str(under_after));
                    }
                }
            }
        } else if !under.is_empty() {
            // A script ended the fade by hand.
            set(world, "under", Value::Str(String::new()));
        }
    }
}

/// The blend a pose's point is of: the clip it plays or the one it fades from, or else the
/// newest `under` those ([`crate::fades`]) that is one, as `blend` finds it by its name.
fn first_blend<'a>(
    playing: [&str; 2],
    under: &str,
    blend: impl Fn(&str) -> Option<&'a Blend>,
) -> Option<&'a Blend> {
    let below = || crate::fades::fades_under(under).filter_map(|(.., name)| blend(name)).last();
    playing.into_iter().find_map(&blend).or_else(below)
}

/// How far the clip or blend `name` carried the thing's root, in its model, as its time
/// went from `before` to `after` (a blend's in rounds, each clip at its part of them):
/// None when no clip of it says a `root`, or its model has no such travel.
fn carried(
    world: &World,
    entity: Entity,
    name: &str,
    (before, after): (f32, f32),
    events: &[PoseEvents],
    blends: &[Blend],
    point: (f32, f32),
) -> Option<[f32; 3]> {
    let said = |clip: &str| events.iter().find(|said| said.clip == clip && !said.root.is_empty());
    let gone = |clip: &str, length: f32| -> Option<[f32; 3]> {
        said(clip)?;
        let (a, b) =
            (world.travelled(entity, clip, before * length)?, world.travelled(entity, clip, after * length)?);
        Some(std::array::from_fn(|c| b[c] - a[c]))
    };
    let Some(blend) = blends.iter().find(|blend| blend.name == name) else { return gone(name, 1.0) };
    let mut sum = None;
    for ((clip, _), weight) in blend.clips.iter().zip(blend.weights(point.0, point.1)) {
        let Some(length) = said(clip).map(|said| said.seconds) else { continue };
        if let Some(way) = gone(clip, length) {
            let total = sum.get_or_insert([0.0f32; 3]);
            (0..3).for_each(|c| total[c] += way[c] * weight);
        }
    }
    sum
}

/// [`carried`] of the clip `from` a fade is from, whose time went from `before` to `after`,
/// with what was `under` it and is `later` (`fades.rs`), mixed as the pose mixes them.
fn carried_under(
    world: &World,
    entity: Entity,
    (from, (before, after)): (&str, (f32, f32)),
    (under, later): (&str, &str),
    events: &[PoseEvents],
    blends: &[Blend],
    point: (f32, f32),
) -> Option<[f32; 3]> {
    let way = |clip: &str, times| carried(world, entity, clip, times, events, blends, point);
    if under.is_empty() {
        return way(from, (before, after));
    }
    let (mut sum, mut covered) = (None, 1.0);
    let then = crate::fades::fades_under(later).map(|(_, past, _)| past).chain([0.0]);
    let all = crate::fades::fades_under(under).chain([(1.0, 0.0, from)]).zip(then);
    for ((covers, past, clip), later) in all {
        let new = way(clip, (before + past, after + later));
        if new.is_some() || sum.is_some() {
            let (new, old): ([f32; 3], [f32; 3]) = (new.unwrap_or_default(), sum.unwrap_or_default());
            sum = Some(std::array::from_fn(|c| new[c] * covered + old[c] * (1.0 - covered)));
        }
        covered = covers;
    }
    sum
}

/// Carries a thing `gone` (in its model): a `Mover` asks to go that far in the step, as
/// the thing is turned and sized in the world (its `vx` and `vz`, which the physics takes
/// next step, colliding); any other thing's `Transform` moves as it is turned and sized
/// itself, in what it is under. A layer carries nothing.
fn carry(world: &mut World, entity: Entity, gone: [f32; 3], seconds: f32) {
    if world.component(LAYER).is_some_and(|layer| world.has(entity, layer)) {
        return;
    }
    let mover = world.component("Mover").filter(|mover| world.has(entity, *mover));
    let place = if mover.is_some() { world.place(entity) } else { world.own_place(entity) };
    let Some(place) = place else { return };
    let sized = std::array::from_fn(|c| f64::from(gone[c]) * place.scale[c]);
    let [x, _, z] = crate::quat::rotate(place.turn, sized);
    let number = |world: &World, component, field| match world.get(entity, component, field) {
        Ok(Value::F32(n)) => n,
        _ => 0.0,
    };
    if let Some(mover) = mover {
        let step = seconds.max(f32::MIN_POSITIVE);
        let _ = world.set(entity, mover, "vx", Value::F32(x as f32 / step));
        let _ = world.set(entity, mover, "vz", Value::F32(z as f32 / step));
    } else if let Some(transform) = world.component("Transform") {
        let (at_x, at_z) = (number(world, transform, "x"), number(world, transform, "z"));
        let _ = world.set(entity, transform, "x", Value::F32(at_x + x as f32));
        let _ = world.set(entity, transform, "z", Value::F32(at_z + z as f32));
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
    use crate::Schema;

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
    fn a_blend_by_the_ground_goes_round_by_the_metres_covered_over_its_mix_of_strides() {
        let mut world = World::new();
        let pose = world.declare(pose_schema()).unwrap();
        let hero = world.declare(Schema::new("Hero").field("speed", Value::F32(0.0))).unwrap();
        let thing = world.spawn();
        world.insert(thing, pose).unwrap();
        world.insert(thing, hero).unwrap();
        world.set(thing, pose, "clip", Value::Str("move".into())).unwrap();
        let by = ("Hero".to_owned(), "speed".to_owned());
        let blend = Blend {
            name: "move".into(),
            by: vec![by.clone()],
            clips: vec![("idle".into(), [0.0, 0.0]), ("walk".into(), [1.4, 0.0]), ("run".into(), [4.0, 0.0])],
            phase_by: Some(by),
        };
        let said = |clip: &str, seconds, speed| PoseEvents {
            clip: clip.into(),
            seconds,
            looped: true,
            speed,
            ..Default::default()
        };
        let poses = [said("idle", 2.0, 0.0), said("walk", 1.0, 1.4), said("run", 0.6, 4.0)];
        let time = |world: &World| match world.get(thing, pose, "time").unwrap() {
            Value::F32(t) => t,
            _ => panic!(),
        };
        // Half walk, half run at 2.7 m/s: 1.9 metres a round, so the feet cover 2.7 m/s.
        world.set(thing, hero, "speed", Value::F32(2.7)).unwrap();
        for _ in 0..60 {
            super::pose(&mut world, 1.0 / 60.0, &poses, std::slice::from_ref(&blend));
        }
        assert!((time(&world) - 2.7 / 1.9).abs() < 1e-4, "{}", time(&world));
        let Value::F32(stride) = world.get(thing, pose, "stride").unwrap() else { panic!() };
        assert!((stride - 1.9).abs() < 1e-5, "{stride}");
        // Standing still with the walk still mixed in (a script's point): the feet hold.
        world.set(thing, hero, "speed", Value::F32(0.0)).unwrap();
        let held = time(&world);
        let mut stand = blend.clone();
        stand.by.clear();
        super::pose(&mut world, 1.0 / 60.0, &poses, std::slice::from_ref(&stand));
        assert_eq!(time(&world), held);
    }

    /// A model whose walk and run were fitted to legs half as long again.
    #[derive(Debug)]
    struct LongLegs;

    impl crate::Skeleton for LongLegs {
        fn joint(&self, _: &World, _: Entity, _: &str, _: &[crate::Written]) -> Result<crate::Place, String> {
            Ok(crate::Place::ORIGIN)
        }

        fn pace(&self, clip: &str) -> f32 {
            if clip == "idle" {
                1.0
            } else {
                1.5
            }
        }

        fn paced(&self) -> bool {
            true
        }
    }

    #[test]
    fn clips_fitted_to_longer_legs_cover_as_much_more_ground_a_round_and_mix_at_as_much_more_speed() {
        let mut world = World::new();
        let pose = world.declare(pose_schema()).unwrap();
        let hero = world.declare(Schema::new("Hero").field("speed", Value::F32(0.0))).unwrap();
        let mesh = world.declare(Schema::new("Mesh").field("file", Value::Str(String::new()))).unwrap();
        let by = ("Hero".to_owned(), "speed".to_owned());
        let blend = Blend {
            name: "move".into(),
            by: vec![by.clone()],
            clips: vec![("idle".into(), [0.0, 0.0]), ("walk".into(), [1.4, 0.0]), ("run".into(), [4.0, 0.0])],
            phase_by: Some(by),
        };
        let said = |clip: &str, seconds, speed| PoseEvents {
            clip: clip.into(),
            seconds,
            looped: true,
            speed,
            ..Default::default()
        };
        let poses = [said("idle", 2.0, 0.0), said("walk", 1.0, 1.4), said("run", 0.6, 4.0)];
        // Two things at 4.05 m/s: one drawn as the long-legged model, one as a model with
        // clips of its own.
        world.set_skeleton("tall.glb", std::sync::Arc::new(LongLegs));
        let things = ["tall.glb", "plain.glb"].map(|file| {
            let thing = world.spawn();
            for part in [pose, hero, mesh] {
                world.insert(thing, part).unwrap();
            }
            world.set(thing, mesh, "file", Value::Str(file.into())).unwrap();
            world.set(thing, pose, "clip", Value::Str("move".into())).unwrap();
            world.set(thing, hero, "speed", Value::F32(4.05)).unwrap();
            thing
        });
        for _ in 0..60 {
            super::pose(&mut world, 1.0 / 60.0, &poses, std::slice::from_ref(&blend));
        }
        let read = |thing, field: &str| match world.get(thing, pose, field).unwrap() {
            Value::F32(value) => value,
            _ => panic!(),
        };
        // The long legs are at 2.7 of the clips' speeds, half walk and half run: 1.9 metres
        // a round as the clips were made, 2.85 on these legs, so 4.05 m/s is 2.7 / 1.9 rounds.
        let [tall, plain] = things;
        assert!((read(tall, "x") - 2.7).abs() < 1e-5, "{}", read(tall, "x"));
        assert!((read(tall, "stride") - 2.85).abs() < 1e-5, "{}", read(tall, "stride"));
        assert!((read(tall, "time") - 2.7 / 1.9).abs() < 1e-4, "{}", read(tall, "time"));
        // The other is past its run: a run's round, 2.4 metres, at 4.05 m/s.
        assert_eq!(read(plain, "x"), 4.05);
        assert!((read(plain, "stride") - 2.4).abs() < 1e-5, "{}", read(plain, "stride"));
        assert!((read(plain, "time") - 4.05 / 2.4).abs() < 1e-4, "{}", read(plain, "time"));
    }

    /// A model whose clip `lunge` carries its root 2 metres a second along its +z.
    #[derive(Debug)]
    struct Lunging;

    impl crate::Skeleton for Lunging {
        fn joint(&self, _: &World, _: Entity, _: &str, _: &[crate::Written]) -> Result<crate::Place, String> {
            Ok(crate::Place::ORIGIN)
        }

        fn travelled(&self, clip: &str, time: f32) -> Option<[f32; 3]> {
            (clip == "lunge").then_some([0.0, 0.0, 2.0 * time])
        }
    }

    #[test]
    fn a_clip_with_a_root_carries_its_thing_as_far_as_it_turns_and_a_mover_asks_to_go_there() {
        let mut world = World::new();
        let transform = world.declare(crate::Space::Three.transform()).unwrap();
        let pose = world.declare(pose_schema()).unwrap();
        let mesh = world.declare(Schema::new("Mesh").field("file", Value::Str(String::new()))).unwrap();
        world.set_skeleton("knight.glb", std::sync::Arc::new(Lunging));
        let thing = world.spawn();
        for component in [transform, pose, mesh] {
            world.insert(thing, component).unwrap();
        }
        world.set(thing, mesh, "file", Value::Str("knight.glb".into())).unwrap();
        world.set(thing, pose, "clip", Value::Str("lunge".into())).unwrap();
        // Turned a quarter about y: its +z is the world's +x.
        let turn = crate::quat::fields(crate::quat::turn(90.0, 0.0, 0.0));
        for (field, value) in ["qx", "qy", "qz", "qw"].into_iter().zip(turn) {
            world.set(thing, transform, field, Value::F32(value)).unwrap();
        }
        let lunge = PoseEvents {
            clip: "lunge".into(),
            seconds: 1.0,
            looped: false,
            root: "hips".into(),
            ..Default::default()
        };
        let at = |world: &World, field| match world.get(thing, transform, field).unwrap() {
            Value::F32(n) => n,
            _ => panic!(),
        };
        for _ in 0..30 {
            super::pose(&mut world, 1.0 / 60.0, std::slice::from_ref(&lunge), &[]);
        }
        assert!((at(&world, "x") - 1.0).abs() < 1e-4 && at(&world, "z").abs() < 1e-4, "{}", at(&world, "x"));
        // Without `root` the same clip carries nothing.
        let still = PoseEvents { root: String::new(), ..lunge.clone() };
        super::pose(&mut world, 1.0 / 60.0, std::slice::from_ref(&still), &[]);
        assert!((at(&world, "x") - 1.0).abs() < 1e-4);
        // A mover asks for the step's way as its velocity.
        let mover = world
            .declare(Schema::new("Mover").field("vx", Value::F32(0.0)).field("vz", Value::F32(0.0)))
            .unwrap();
        world.insert(thing, mover).unwrap();
        super::pose(&mut world, 1.0 / 60.0, std::slice::from_ref(&lunge), &[]);
        let Value::F32(vx) = world.get(thing, mover, "vx").unwrap() else { panic!() };
        assert!((vx - 2.0).abs() < 1e-3, "{vx}");
        assert!((at(&world, "x") - 1.0).abs() < 1e-4, "the mover's physics moves it, not the pose");
        // Under a thing turned and sized, it moves by its own turn in that thing's space,
        // and the world sees the turn and the size once.
        assert!(world.remove(thing, mover));
        let parent = world.declare(crate::parent_schema()).unwrap();
        let rig = world.spawn();
        world.name(rig, "rig").unwrap();
        world.insert(rig, transform).unwrap();
        for (field, value) in
            ["qx", "qy", "qz", "qw"].into_iter().zip(turn).chain(["sx", "sy", "sz"].map(|s| (s, 2.0)))
        {
            world.set(rig, transform, field, Value::F32(value)).unwrap();
        }
        for field in ["qx", "qy", "qz"] {
            world.set(thing, transform, field, Value::F32(0.0)).unwrap();
        }
        world.set(thing, transform, "qw", Value::F32(1.0)).unwrap();
        world.insert(thing, parent).unwrap();
        world.set(thing, parent, "of", Value::Str("rig".into())).unwrap();
        world.set(thing, pose, "time", Value::F32(0.0)).unwrap();
        let (x, z) = (at(&world, "x"), at(&world, "z"));
        for _ in 0..30 {
            super::pose(&mut world, 1.0 / 60.0, std::slice::from_ref(&lunge), &[]);
        }
        assert!(
            (at(&world, "z") - z - 1.0).abs() < 1e-4 && (at(&world, "x") - x).abs() < 1e-4,
            "its own +z, a metre"
        );
        let placed = world.place(thing).unwrap();
        assert!((placed.at[0] - 2.0 * f64::from(z + 1.0)).abs() < 1e-3, "two in the world: {placed:?}");
        world.insert(thing, mover).unwrap();
        // Left with no fade for a clip that carries nothing, it asks for nothing.
        world.set(thing, pose, "clip", Value::Str("idle".into())).unwrap();
        let idle = PoseEvents { clip: "idle".into(), root: String::new(), ..lunge.clone() };
        super::pose(&mut world, 1.0 / 60.0, &[lunge.clone(), idle], &[]);
        let Value::F32(vx) = world.get(thing, mover, "vx").unwrap() else { panic!() };
        assert_eq!(vx, 0.0, "the lunge's way is not kept");
    }

    /// A lunge faded out of goes on carrying by what is left of it, though another clip cuts
    /// that fade short.
    #[test]
    fn a_fade_cut_short_carries_its_thing_on_by_what_it_still_shows() {
        let mut world = World::new();
        let transform = world.declare(crate::Space::Three.transform()).unwrap();
        let pose = world.declare(pose_schema()).unwrap();
        let mesh = world.declare(Schema::new("Mesh").field("file", Value::Str("knight.glb".into()))).unwrap();
        world.set_skeleton("knight.glb", std::sync::Arc::new(Lunging));
        let thing = world.spawn();
        for component in [transform, pose, mesh] {
            world.insert(thing, component).unwrap();
        }
        world.set(thing, pose, "fade", Value::F32(0.5)).unwrap();
        let lunge = PoseEvents {
            clip: "lunge".into(),
            seconds: 1.0,
            looped: false,
            root: "hips".into(),
            ..Default::default()
        };
        // How far each step carries it, of the 2 metres a second the lunge does.
        let (mut z, mut ways) = (0.0, Vec::new());
        for step in 0..60 {
            let clip = ["lunge", "idle", "wave"][usize::from(step >= 10) + usize::from(step >= 20)];
            world.set(thing, pose, "clip", Value::Str(clip.into())).unwrap();
            super::pose(&mut world, 1.0 / 60.0, std::slice::from_ref(&lunge), &[]);
            let Value::F32(now) = world.get(thing, transform, "z").unwrap() else { panic!() };
            ways.push((now - z) * 30.0);
            z = now;
        }
        assert!((ways[9] - 1.0).abs() < 1e-3 && (0.6..0.72).contains(&ways[20]), "{ways:?}");
        assert!(ways.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 0.05), "no jump: {ways:?}");
        assert_eq!(ways[59], 0.0, "and in the end it stands");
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
            ..Default::default()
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
            ..Default::default()
        };
        assert_eq!(crossed(&walk, 0.2, 0.3), [(0.25, "step".to_owned())]);
        assert_eq!(crossed(&walk, 0.25, 0.3), [], "a moment already passed is not sent again");
        assert_eq!(crossed(&walk, 1.7, 2.3).len(), 2, "round the end: 1.75 and 2.25");
        let sit = PoseEvents {
            clip: "sit".into(),
            seconds: 0.8,
            looped: false,
            events: vec![(0.8, "seated".into())],
            ..Default::default()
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
