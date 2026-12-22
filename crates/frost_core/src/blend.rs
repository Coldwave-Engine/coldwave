//! Blends: a pose of the project's `[poses]` made of clips placed at one or two numbers,
//! `move = { by = "Gait.speed", clips = { idle = 0, walk = 1.4, run = 4.0 } }`. A `Pose`
//! whose `clip` names it mixes its clips by where its point (`Pose.x`, `Pose.y`) falls
//! among theirs, and plays them in step: each at the same part of its own length, so a
//! walk and a run keep their feet together. Its `time` counts rounds.
//!
//! The weights are gradient bands: each clip's is the least, over every other clip, of
//! how far the point is from passing that clip on the way to it, none below 0, the whole
//! made to sum to 1. In one number that is the two neighbours mixed in a straight line; in
//! two it is smooth over any layout, with no triangles to find and only `+ - * /`, so
//! every machine gets the same bits.
//!
//! A blend with `phase_by` goes round by the ground covered, not by time: each of its clips
//! that says the `speed` it was made at covers `speed * seconds` metres a round (its
//! stride), the mix covers its clips' strides weighted ([`Blend::stride`]), and each step
//! its time goes on by the metres the field `phase_by` names says it went (metres a second,
//! times the step) over that stride. So the feet cover the ground the body does at any mix
//! and any speed, two feet or four: every clip of a gait set shares the one phase.

use crate::{ComponentId, Entity, PoseEvents, Value, World};

/// A blend of clips, as the project's `[poses]` declares it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Blend {
    /// Its name: what a `Pose.clip` names to play it.
    pub name: String,
    /// The fields copied into `Pose.x` and `Pose.y` each step, as (component, field):
    /// none when a script writes them.
    pub by: Vec<(String, String)>,
    /// Each clip, by its name in the model, and its point (y 0 in a blend of one number).
    pub clips: Vec<(String, [f32; 2])>,
    /// The field, as (component, field), whose metres a second the blend goes round by,
    /// over its stride: none when it goes round by time.
    pub phase_by: Option<(String, String)>,
}

impl Blend {
    /// Each clip's weight at the point (x, y), in the order of `clips`: from 0, summing to 1.
    pub fn weights(&self, x: f32, y: f32) -> Vec<f32> {
        let points: Vec<[f32; 2]> = self.clips.iter().map(|(_, at)| *at).collect();
        let mut bands: Vec<f32> = points
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let mut least = f32::INFINITY;
                for (j, b) in points.iter().enumerate() {
                    let (gx, gy) = (b[0] - a[0], b[1] - a[1]);
                    let long = gx * gx + gy * gy;
                    if j == i || long <= 0.0 {
                        continue;
                    }
                    let along = ((x - a[0]) * gx + (y - a[1]) * gy) / long;
                    least = least.min(1.0 - along);
                }
                match least.is_finite() {
                    true => least.max(0.0),
                    false => 1.0,
                }
            })
            .collect();
        let sum: f32 = bands.iter().sum();
        match sum > 0.0 && sum.is_finite() {
            true => bands.iter_mut().for_each(|band| *band /= sum),
            false => {
                bands.iter_mut().enumerate().for_each(|(at, band)| *band = if at == 0 { 1.0 } else { 0.0 });
            }
        }
        bands
    }

    /// How many seconds one round of it lasts at these weights: its clips' seconds as the
    /// project's `[poses]` says them, weighted (a clip it does not say counts as 1).
    pub fn seconds(&self, weights: &[f32], said: &[PoseEvents]) -> f32 {
        self.clips
            .iter()
            .zip(weights)
            .map(|((clip, _), weight)| {
                weight * said.iter().find(|s| s.clip == *clip).map_or(1.0, |s| s.seconds)
            })
            .sum()
    }

    /// The metres of ground one round of it covers at these weights: each clip's stride
    /// (the `speed` `[poses]` says it was made at, times its seconds; 0 for a clip that
    /// says none) weighted.
    pub fn stride(&self, weights: &[f32], said: &[PoseEvents]) -> f32 {
        self.clips
            .iter()
            .zip(weights)
            .map(|((clip, _), weight)| {
                weight * said.iter().find(|s| s.clip == *clip).map_or(0.0, |s| s.speed * s.seconds)
            })
            .sum()
    }

    /// How many rounds a second it goes at these weights: by time, one round in its
    /// [`Blend::seconds`]; by the ground (`phase_by`), the `pace` (metres a second, either
    /// way) over its [`Blend::stride`], and by time again while no clip of the mix covers
    /// any ground (an idle alone).
    pub fn rounds(&self, weights: &[f32], said: &[PoseEvents], pace: f32) -> f32 {
        let stride = self.stride(weights, said);
        match self.phase_by.is_some() && stride > 0.0 {
            true => pace.abs() / stride,
            false => 1.0 / self.seconds(weights, said).max(f32::MIN_POSITIVE),
        }
    }

    /// The clip with the most weight (the first of those with as much): the one whose
    /// events the blend sends.
    pub fn heaviest(&self, weights: &[f32]) -> usize {
        let mut best = 0;
        for (at, weight) in weights.iter().enumerate() {
            if *weight > weights[best] {
                best = at;
            }
        }
        best
    }
}

/// The thing whose fields an entity's blend and acts read: itself when it has the
/// component, else the thing its `Layer` is laid over.
pub(crate) fn reader(world: &World, entity: Entity, component: ComponentId) -> Entity {
    if world.has(entity, component) {
        return entity;
    }
    over(world, entity).unwrap_or(entity)
}

/// The thing a layer is laid over: its `Layer.of`, by name.
pub(crate) fn over(world: &World, entity: Entity) -> Option<Entity> {
    let layer = world.component(crate::LAYER)?;
    match world.get(entity, layer, "of") {
        Ok(Value::Str(name)) if !name.is_empty() => world.named(&name),
        _ => None,
    }
}

/// A field as a number: a number as it is, true 1 and false 0; None for text, or a
/// field that is not.
pub(crate) fn number(world: &World, entity: Entity, component: &str, field: &str) -> Option<f32> {
    let id = world.component(component)?;
    let reader = reader(world, entity, id);
    match world.get(reader, id, field).ok()? {
        Value::F32(n) => Some(n),
        Value::F64(n) => Some(n as f32),
        Value::I32(n) => Some(n as f32),
        Value::U32(n) => Some(n as f32),
        Value::Bool(b) => Some(if b { 1.0 } else { 0.0 }),
        Value::Str(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blend(clips: &[(&str, [f32; 2])]) -> Blend {
        Blend {
            name: "move".into(),
            by: Vec::new(),
            clips: clips.iter().map(|(name, at)| ((*name).to_owned(), *at)).collect(),
            phase_by: None,
        }
    }

    #[test]
    fn one_number_mixes_the_two_neighbours_in_a_straight_line_and_holds_the_ends() {
        let walk = blend(&[("idle", [0.0, 0.0]), ("walk", [1.4, 0.0]), ("run", [4.0, 0.0])]);
        let near = |got: Vec<f32>, want: [f32; 3]| {
            assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-5), "{got:?} for {want:?}");
        };
        near(walk.weights(0.0, 0.0), [1.0, 0.0, 0.0]);
        near(walk.weights(0.7, 0.0), [0.5, 0.5, 0.0]);
        near(walk.weights(1.4, 0.0), [0.0, 1.0, 0.0]);
        near(walk.weights(2.7, 0.0), [0.0, 0.5, 0.5]);
        near(walk.weights(9.0, 0.0), [0.0, 0.0, 1.0]);
        near(walk.weights(-3.0, 0.0), [1.0, 0.0, 0.0]);
        let said = |clip: &str, seconds| PoseEvents {
            clip: clip.into(),
            seconds,
            looped: true,
            ..Default::default()
        };
        let poses = [said("idle", 2.0), said("walk", 1.0), said("run", 0.6)];
        assert!((walk.seconds(&walk.weights(2.7, 0.0), &poses) - 0.8).abs() < 1e-5);
        assert_eq!(walk.heaviest(&walk.weights(3.0, 0.0)), 2);
    }

    #[test]
    fn two_numbers_weigh_the_clips_round_the_point_and_sum_to_one() {
        let strafe = blend(&[
            ("idle", [0.0, 0.0]),
            ("forward", [0.0, 1.0]),
            ("back", [0.0, -1.0]),
            ("left", [-1.0, 0.0]),
            ("right", [1.0, 0.0]),
        ]);
        for (x, y) in [(0.0, 0.0), (0.0, 1.0), (0.5, 0.5), (-0.3, 0.8), (2.0, -2.0)] {
            let weights = strafe.weights(x, y);
            assert!((weights.iter().sum::<f32>() - 1.0).abs() < 1e-5, "{weights:?}");
            assert!(weights.iter().all(|w| *w >= 0.0));
        }
        assert_eq!(strafe.weights(0.0, 1.0), [0.0, 1.0, 0.0, 0.0, 0.0], "on a clip's point: that clip");
        let w = strafe.weights(0.5, 0.5);
        assert!(w[1] > 0.0 && w[4] > 0.0 && (w[1] - w[4]).abs() < 1e-6, "between forward and right: {w:?}");
        assert_eq!((w[2], w[3]), (0.0, 0.0), "nothing of back or left: {w:?}");
        // The same bits each time: only + - * / go into them.
        assert_eq!(strafe.weights(-0.3, 0.8), strafe.weights(-0.3, 0.8));
    }

    #[test]
    fn a_blend_by_the_ground_covers_its_mix_of_strides_a_round_and_an_idle_alone_goes_by_time() {
        let mut gaits = blend(&[("idle", [0.0, 0.0]), ("walk", [1.4, 0.0]), ("run", [4.0, 0.0])]);
        let said = |clip: &str, seconds, speed| PoseEvents {
            clip: clip.into(),
            seconds,
            looped: true,
            speed,
            ..Default::default()
        };
        let poses = [said("idle", 2.0, 0.0), said("walk", 1.0, 1.4), said("run", 0.6, 4.0)];
        // Half walk, half run: 0.7 + 1.2 metres a round.
        let mixed = gaits.weights(2.7, 0.0);
        assert!((gaits.stride(&mixed, &poses) - 1.9).abs() < 1e-5);
        assert!((gaits.rounds(&mixed, &poses, 2.7) - 1.0 / 0.8).abs() < 1e-5, "by time until phase_by");
        gaits.phase_by = Some(("Gait".into(), "speed".into()));
        assert!((gaits.rounds(&mixed, &poses, 2.7) - 2.7 / 1.9).abs() < 1e-5, "by the ground");
        assert!((gaits.rounds(&mixed, &poses, -2.7) - 2.7 / 1.9).abs() < 1e-5, "either way");
        // Between idle and walk the walk's share covers the ground: one walk round a second.
        let started = gaits.weights(0.35, 0.0);
        assert!((gaits.rounds(&started, &poses, 0.35) - 1.0).abs() < 1e-5);
        let still = gaits.weights(0.0, 0.0);
        assert_eq!(gaits.rounds(&still, &poses, 0.0), 0.5, "an idle alone breathes by time");
    }
}
