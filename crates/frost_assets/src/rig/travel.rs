//! Root motion: the ground a clip's root joint covers, taken out of the clip so that it is
//! drawn in place, and kept beside it so that the thing playing it is moved as far
//! (`frost_core`'s `Pose`, by the project's `[poses]` `root`). Only the root's way over
//! the ground (x and z in the model) is taken; its rise and fall stay in the clip.
//!
//! Only `+ - * /`: the same bits on every machine and in a browser.

use super::{inverse, Clip, How, Rig, IDENTITY};

/// The ground a clip's root covers: at each of its keys, how far it is from where it was
/// at the first, in the model (y is 0).
#[derive(Clone, Debug, PartialEq)]
pub struct Travel {
    /// The keys' moments, in seconds.
    pub times: Vec<f32>,
    /// How far the root has gone by each.
    pub at: Vec<[f32; 3]>,
}

impl Travel {
    /// How far it has gone `time` seconds in: straight between keys, held past the ends.
    fn at(&self, time: f32) -> [f32; 3] {
        let last = self.times.len() - 1;
        if time <= self.times[0] || last == 0 {
            return self.at[0];
        }
        if time >= self.times[last] {
            return self.at[last];
        }
        let next = self.times.partition_point(|t| *t <= time).clamp(1, last);
        let span = self.times[next] - self.times[next - 1];
        let u = if span > 0.0 { (time - self.times[next - 1]) / span } else { 0.0 };
        let (a, b) = (self.at[next - 1], self.at[next]);
        std::array::from_fn(|c| a[c] + (b[c] - a[c]) * u)
    }
}

impl Clip {
    /// How far its root has gone over the ground `time` seconds into it, in the model:
    /// every whole round's way and the part of this one for a clip that goes round, else
    /// held at its end. None for a clip whose travel was not taken.
    pub fn travelled(&self, time: f32) -> Option<[f32; 3]> {
        let travel = self.travel.as_ref()?;
        if !(self.loops && self.seconds > 0.0) {
            return Some(travel.at(time.clamp(0.0, self.seconds.max(0.0))));
        }
        let rounds = (time.max(0.0) / self.seconds).floor();
        let (whole, part) = (travel.at(self.seconds), travel.at(time.max(0.0) - rounds * self.seconds));
        Some(std::array::from_fn(|c| whole[c] * rounds + part[c]))
    }
}

impl Rig {
    /// Takes the way over the ground of `node` out of clip `clip` (by their places among
    /// the rig's), so the clip plays in place, and keeps it as the clip's [`Travel`]. Its
    /// translation's keys each lose how far the node is, in the model, from where it was
    /// at the first key, across (x and z): in the node's own frame, through its parent's
    /// rest. A cubic channel's tangents are left. A clip that does not move the node's
    /// place travels nowhere. Taken once: a clip taken already is left.
    pub fn take_travel(&mut self, clip: usize, node: usize) {
        let rest: Vec<_> = self.nodes.iter().map(|node| node.rest).collect();
        let above = self.nodes[node].parent.map_or(IDENTITY, |up| self.place(&rest)[up]);
        let back = inverse(&above).unwrap_or(IDENTITY);
        let Some(clip) = self.clips.get_mut(clip).filter(|clip| clip.travel.is_none()) else { return };
        let Some(channel) = clip.channels.iter_mut().find(|c| c.node == node && c.path == 0) else {
            clip.travel = Some(Travel { times: vec![0.0], at: vec![[0.0; 3]] });
            return;
        };
        let turn = |m: &[f32; 16], v: [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|r| m[r] * v[0] + m[4 + r] * v[1] + m[8 + r] * v[2])
        };
        let placed = |t: &[f32]| {
            let turned = turn(&above, [t[0], t[1], t[2]]);
            std::array::from_fn::<f32, 3, _>(|r| turned[r] + above[12 + r])
        };
        let first = placed(channel.key(0));
        let mut at = Vec::with_capacity(channel.times.len());
        for key in 0..channel.times.len() {
            let here = placed(channel.key(key));
            let gone = [here[0] - first[0], 0.0, here[2] - first[2]];
            let own = turn(&back, gone);
            let from = match channel.how {
                How::Cubic => (key * 3 + 1) * 3,
                _ => key * 3,
            };
            for (value, own) in channel.values[from..from + 3].iter_mut().zip(own) {
                *value -= own;
            }
            at.push(gone);
        }
        clip.travel = Some(Travel { times: channel.times.clone(), at });
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Channel, Local, Node};
    use super::*;

    /// A hips under a node turned a quarter about y and scaled by 2, and a clip that walks
    /// the hips 1 along their own x while bobbing them, over a second.
    fn walking() -> Rig {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let nodes = vec![
            Node {
                name: "armature".into(),
                parent: None,
                rest: Local::Parts { t: [0.0; 3], r: [0.0, half, 0.0, half], s: [2.0; 3] },
            },
            Node {
                name: "hips".into(),
                parent: Some(0),
                rest: Local::Parts { t: [0.0, 0.5, 0.0], r: [0.0, 0.0, 0.0, 1.0], s: [1.0; 3] },
            },
        ];
        let channel = Channel {
            node: 1,
            path: 0,
            how: How::Linear,
            times: vec![0.0, 0.5, 1.0],
            values: vec![0.0, 0.5, 0.0, 0.5, 0.6, 0.0, 1.0, 0.5, 0.0],
        };
        let clip = Clip {
            name: "walk".into(),
            seconds: 1.0,
            loops: true,
            channels: vec![channel],
            travel: None,
            pace: 1.0,
        };
        Rig { nodes, clips: vec![clip], ..Default::default() }
    }

    #[test]
    fn a_clip_s_way_over_the_ground_is_taken_out_and_kept_and_its_rise_stays() {
        let mut rig = walking();
        let before = rig.pose(Some(&rig.clips[0]), 0.75);
        rig.take_travel(0, 1);
        let clip = &rig.clips[0];
        let after = rig.pose(Some(clip), 0.75);
        // A quarter turn about y takes the hips' x to the model's -z, twice as far.
        let gone = clip.travelled(0.75).unwrap();
        assert!((gone[0]).abs() < 1e-6 && (gone[2] + 1.5).abs() < 1e-6 && gone[1] == 0.0, "{gone:?}");
        for c in [12, 14] {
            assert!((after[1][c] - (before[1][c] - gone[c - 12])).abs() < 1e-5, "drawn in place");
        }
        assert_eq!(after[1][13], before[1][13], "the bob stays");
        // Round and round: two rounds and a quarter go 4.5 metres along -z.
        let far = clip.travelled(2.25).unwrap();
        assert!((far[2] + 4.5).abs() < 1e-5, "{far:?}");
        // Taken once.
        let kept = rig.clone();
        rig.take_travel(0, 1);
        assert_eq!(rig, kept);
    }

    #[test]
    fn a_clip_that_holds_its_end_holds_its_way_and_one_that_never_moves_the_root_goes_nowhere() {
        let mut rig = walking();
        rig.clips[0].loops = false;
        rig.take_travel(0, 1);
        assert_eq!(rig.clips[0].travelled(3.0), rig.clips[0].travelled(1.0));
        let mut still = walking();
        still.take_travel(0, 0);
        assert_eq!(still.clips[0].travelled(0.5), Some([0.0; 3]));
        assert_eq!(walking().clips[0].travelled(0.5), None, "not taken: no travel");
    }
}
