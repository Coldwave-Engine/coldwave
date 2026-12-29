//! A clip set in the middle of a fade: the new fade begins from what was shown, which is no
//! clip but a mix. `Pose.under` is what else than its `from` was in it, for as long as the new
//! fade runs: a line for each clip, the oldest first, of three things with a space between.
//!
//! - How much of the way the next newer clip covers it, 0 to 1 (the last line's is `from`).
//! - Its time past `from_time`, so a picture between two steps has its moment too. It is
//!   written again only for one whose time goes at another rate than that of `from` ([`go_on`]).
//! - The clip, which may be none: what a layer fades from as it is first laid.
//!
//! A pose that is let end its fades never has one, and adds nothing to a checksum.

/// Less than this of a clip under a fade is not seen, and it is dropped.
const LEAST: f32 = 0.002;
/// The most clips under a fade: past them the least seen is dropped, but for the one a fade
/// was just cut short of.
const MOST: usize = 8;

/// The clips a `Pose.under` says are left under the one it fades from, the oldest first: how
/// much of the way the next covers each, its time past `from_time`, and its name.
pub fn fades_under(text: &str) -> impl Iterator<Item = (f32, f32, &str)> + '_ {
    text.lines().filter_map(|line| {
        let mut parts = line.splitn(3, ' ');
        Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?))
    })
}

/// The `Pose.under` of a fade that begins while another runs: `old` was that one's, which has
/// gone `blend` of its way from `from`; `past` is how far that clip's time is past the time of
/// the clip the new fade is from.
pub(crate) fn cut(old: &str, (blend, past, from): (f32, f32, &str)) -> String {
    let mut all: Vec<(f32, f32, &str)> =
        fades_under(old).map(|(share, offset, clip)| (share, offset + past, clip)).collect();
    all.push((blend.clamp(0.0, 1.0), past, from));
    // What all that is newer than the clip `at` leaves of it.
    let left = |all: &[(f32, f32, &str)], at: usize| {
        all[at..].iter().map(|(share, ..)| 1.0 - *share).product::<f32>()
    };
    while !all.is_empty() && left(&all, 0) < LEAST {
        all.remove(0);
    }
    while all.len() > MOST {
        let seen = |at: usize| left(&all, at) * if at == 0 { 1.0 } else { all[at - 1].0 };
        // Not the last, which the picture before this one still faded from.
        let older = 0..all.len() - 1;
        let least = older.min_by(|a, b| seen(*a).total_cmp(&seen(*b))).unwrap_or(0);
        let (share, ..) = all.remove(least);
        // What it covered of those before it, the next covers.
        if let Some(before) = least.checked_sub(1) {
            all[before].0 = 1.0 - (1.0 - all[before].0) * (1.0 - share);
        }
    }
    written(all.into_iter())
}

/// The `Pose.under` a step later, each clip of it having gone on by `more` than the clip the
/// fade is from.
pub(crate) fn go_on(old: &str, more: impl Fn(&str) -> f32) -> String {
    written(fades_under(old).map(|(share, offset, clip)| (share, offset + more(clip), clip)))
}

fn written<'a>(all: impl Iterator<Item = (f32, f32, &'a str)>) -> String {
    let lines: Vec<String> = all.map(|(share, offset, clip)| format!("{share} {offset} {clip}")).collect();
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pose_schema, Blend, ComponentId, Entity, PoseEvents, Schema, Value, World};

    const STEP: f32 = 1.0 / 60.0;

    fn thing(clip: &str) -> (World, ComponentId, Entity) {
        let mut world = World::new();
        let pose = world.declare(pose_schema()).unwrap();
        let thing = world.spawn();
        world.insert(thing, pose).unwrap();
        world.set(thing, pose, "clip", Value::Str(clip.into())).unwrap();
        world.set(thing, pose, "fade", Value::F32(0.5)).unwrap();
        crate::pose(&mut world, STEP, &[], &[]);
        (world, pose, thing)
    }

    /// How much of each clip is shown, and at which of its moments.
    fn shown(world: &World, (pose, thing): (ComponentId, Entity)) -> Vec<(String, f32, f32)> {
        let text = |field| match world.get(thing, pose, field).unwrap() {
            Value::Str(text) => text,
            _ => panic!("{field}"),
        };
        let number = |field| match world.get(thing, pose, field).unwrap() {
            Value::F32(n) => n,
            _ => panic!("{field}"),
        };
        let mut out: Vec<(String, f32, f32)> = Vec::new();
        let mut covered = 1.0;
        let mut lay = |clip: String, time: f32, covers: f32| {
            out.iter_mut().for_each(|(_, much, _)| *much *= 1.0 - covered);
            out.push((clip, covered, time));
            covered = covers;
        };
        let (from, blend) = (text("from"), number("blend"));
        for (share, offset, clip) in fades_under(&text("under")) {
            lay(clip.to_owned(), number("from_time") + offset, share);
        }
        if blend < 1.0 {
            lay(from, number("from_time"), blend);
        }
        lay(text("clip"), number("time"), 1.0);
        out
    }

    #[test]
    fn a_clip_set_in_the_middle_of_a_fade_begins_from_what_was_shown() {
        let (mut world, pose, thing) = thing("walk");
        let at = (pose, thing);
        let set = |world: &mut World, clip: &str| {
            world.set(thing, pose, "clip", Value::Str(clip.into())).unwrap();
            world.set(thing, pose, "time", Value::F32(0.0)).unwrap();
        };
        let mut before = shown(&world, at);
        for step in 1..90 {
            // Lifted in the middle of a walk, waved in the middle of that, and sat down in the last.
            match step {
                10 => set(&mut world, "lift"),
                20 => set(&mut world, "wave"),
                26 => set(&mut world, "sit"),
                _ => {}
            }
            crate::pose(&mut world, STEP, &[], &[]);
            let now = shown(&world, at);
            assert!((now.iter().map(|(_, much, _)| much).sum::<f32>() - 1.0).abs() < 1e-5, "{now:?}");
            for (clip, much, time) in &now {
                let was = before.iter().find(|(known, ..)| known == clip);
                let (more, on) =
                    was.map_or((*much, STEP), |(_, was, then)| ((much - was).abs(), time - then));
                assert!(more < 0.04, "step {step}: {clip} jumps by {more}: {before:?} {now:?}");
                assert!((on - STEP).abs() < 1e-4, "step {step}: {clip} goes on by {on}");
            }
            for (clip, much, _) in &before {
                assert!(*much < 0.04 || now.iter().any(|(known, ..)| known == clip), "{clip} is dropped");
            }
            before = now;
        }
        assert_eq!(before.len(), 1, "and in the end it is the last alone: {before:?}");
        assert_eq!(world.get(thing, pose, "under"), Ok(Value::Str(String::new())));
    }

    /// A game whose fades are let end has the checksums it had before there was an `under`.
    #[test]
    fn fades_that_end_add_nothing_to_the_checksum() {
        let (mut world, pose, thing) = thing("walk");
        let without = |world: &World| {
            world.checksum_of(|part| {
                !matches!(part, crate::Part::Field { component: "Pose", field: "under", .. })
            })
        };
        for step in 0..200 {
            let clip = ["walk", "lift"][step / 40 % 2];
            world.set(thing, pose, "clip", Value::Str(clip.into())).unwrap();
            crate::pose(&mut world, STEP, &[], &[]);
            assert_eq!(world.checksum(), without(&world), "step {step}");
        }
        world.set(thing, pose, "clip", Value::Str("sit".into())).unwrap();
        crate::pose(&mut world, STEP, &[], &[]);
        world.set(thing, pose, "clip", Value::Str("wave".into())).unwrap();
        crate::pose(&mut world, STEP, &[], &[]);
        assert_ne!(world.checksum(), without(&world), "one cut short is in it");
    }

    #[test]
    fn a_clip_a_step_keeps_few_and_drops_the_least_seen() {
        let mut text = String::new();
        for step in 0..200 {
            text = cut(&text, (0.05, 0.1, &format!("clip {step}")));
        }
        let all: Vec<(f32, f32, &str)> = fades_under(&text).collect();
        assert_eq!((all.len(), all.last().unwrap().2), (MOST, "clip 199"));
        assert!(all.iter().all(|(share, offset, _)| (0.0..=1.0).contains(share) && *offset > 0.0));
        // Of eight under a fade and a ninth, seen less than any, it is the least seen of the
        // eight that goes: the one that came to a hundredth over what was before it.
        let mut eight = String::new();
        for (clip, share) in [0.4, 0.4, 0.01, 0.05, 0.4, 0.4, 0.4, 0.0001].into_iter().enumerate() {
            eight = cut(&eight, (share, 0.0, &format!("clip {clip}")));
        }
        assert_eq!(fades_under(&eight).count(), MOST);
        let kept = cut(&eight, (0.001, 0.0, "newest"));
        let kept: Vec<&str> = fades_under(&kept).map(|(.., clip)| clip).collect();
        assert_eq!(kept, ["clip 0", "clip 1", "clip 2", "clip 4", "clip 5", "clip 6", "clip 7", "newest"]);
        // A layer's from nothing, and a fade that was all but over.
        assert_eq!(fades_under(&cut("", (0.25, 0.5, ""))).collect::<Vec<_>>(), [(0.25, 0.5, "")]);
        assert_eq!(cut("", (0.9999, 0.5, "walk")), "");
    }

    /// A blend that goes round by the ground keeps its feet to it under a fade cut short too,
    /// whatever the clip that cut it goes by.
    #[test]
    fn each_clip_under_a_fade_goes_on_at_its_own_rate() {
        let (mut world, pose, thing) = thing("move");
        let hero = world.declare(Schema::new("Hero").field("speed", Value::F32(2.7))).unwrap();
        world.insert(thing, hero).unwrap();
        let by = ("Hero".to_owned(), "speed".to_owned());
        let blend = Blend {
            name: "move".into(),
            by: vec![by.clone()],
            clips: vec![("walk".into(), [1.4, 0.0]), ("run".into(), [4.0, 0.0])],
            phase_by: Some(by),
        };
        let said = |clip: &str, seconds, speed| PoseEvents {
            clip: clip.into(),
            seconds,
            looped: true,
            speed,
            ..Default::default()
        };
        let poses = [said("walk", 1.0, 1.4), said("run", 0.6, 4.0)];
        let go = |world: &mut World, clip: &str, steps: usize| {
            world.set(thing, pose, "clip", Value::Str(clip.into())).unwrap();
            (0..steps).for_each(|_| crate::pose(world, STEP, &poses, std::slice::from_ref(&blend)));
        };
        go(&mut world, "move", 30);
        go(&mut world, "lift", 5);
        go(&mut world, "wave", 1);
        let time = |world: &World| {
            let all = shown(world, (pose, thing));
            all.iter().find(|(clip, ..)| clip == "move").map(|(.., time)| *time).unwrap()
        };
        // Half walk, half run at 2.7 metres a second: 1.9 metres a round. Then at half of it.
        for (speed, rounds) in [(2.7, 2.7 / 1.9), (1.4, 1.0)] {
            world.set(thing, hero, "speed", Value::F32(speed)).unwrap();
            for _ in 0..5 {
                let before = time(&world);
                go(&mut world, "wave", 1);
                let gone = time(&world) - before;
                assert!((gone - rounds * STEP).abs() < 1e-5, "{gone} at {speed}");
            }
        }
    }

    #[test]
    fn a_fade_a_script_ends_by_hand_leaves_nothing_under_it() {
        let (mut world, pose, thing) = thing("walk");
        for clip in ["lift", "wave"] {
            world.set(thing, pose, "clip", Value::Str(clip.into())).unwrap();
            (0..5).for_each(|_| crate::pose(&mut world, STEP, &[], &[]));
        }
        assert_ne!(world.get(thing, pose, "under"), Ok(Value::Str(String::new())));
        world.set(thing, pose, "from", Value::Str(String::new())).unwrap();
        world.set(thing, pose, "blend", Value::F32(1.0)).unwrap();
        crate::pose(&mut world, STEP, &[], &[]);
        assert_eq!(world.get(thing, pose, "under"), Ok(Value::Str(String::new())));
    }
}
