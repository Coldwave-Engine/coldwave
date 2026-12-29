//! Mixing poses: clips by weights (a blend), one pose laid over another at some joints
//! (a layer), and the change a clip makes added over a pose (an additive clip). Each
//! works on nodes' own places ([`Local`]) before they are placed down the hierarchy, with
//! `+ - * /` and square roots only, so every machine gets the same bits.

use super::{nlerp, normalise, quat_multiply, Clip, Local, Rig, WEIGHT};

/// A place nothing has changed: no move, no turn, a size of 1; for a shape, no weight.
pub(super) const STILL: Local = Local::Parts { t: [0.0; 3], r: [0.0, 0.0, 0.0, 1.0], s: [1.0; 3] };

/// Fades `before` into `locals`, `u` of the way from it (0: `before`, 1: `locals`): each
/// node's translation and scale mixed, its turn nlerped. A node either has as a matrix is
/// left as `locals` has it.
pub fn fade(locals: &mut [Local], before: &[Local], u: f32) {
    for (local, before) in locals.iter_mut().zip(before) {
        if let (Local::Parts { t, r, s }, Local::Parts { t: t0, r: r0, s: s0 }) = (local, before) {
            *t = std::array::from_fn(|c| t0[c] * (1.0 - u) + t[c] * u);
            *s = std::array::from_fn(|c| s0[c] * (1.0 - u) + s[c] * u);
            let mixed = nlerp(&r0[..], &r[..], u);
            r.copy_from_slice(&mixed);
        }
    }
}

/// Lays `over` on `base`, `weight` of the way, at the nodes `mask` takes ([`Rig::below`]).
pub fn lay(base: &mut [Local], over: &[Local], mask: &[bool], weight: f32) {
    for ((local, over), taken) in base.iter_mut().zip(over).zip(mask) {
        if *taken {
            let mut laid = *over;
            fade(std::slice::from_mut(&mut laid), std::slice::from_ref(local), weight);
            *local = laid;
        }
    }
}

/// Makes `locals` their change from `reference`: the move from its place, the turn after
/// its turn, the size over its size; what [`add`] adds.
pub fn change(locals: &mut [Local], reference: &[Local]) {
    for (local, reference) in locals.iter_mut().zip(reference) {
        if let (Local::Parts { t, r, s }, Local::Parts { t: t0, r: r0, s: s0 }) = (local, reference) {
            *t = std::array::from_fn(|c| t[c] - t0[c]);
            *s = std::array::from_fn(|c| if s0[c] != 0.0 { s[c] / s0[c] } else { 1.0 });
            let mut turned = quat_multiply(&[-r0[0], -r0[1], -r0[2], r0[3]], &r[..]);
            normalise(&mut turned);
            *r = turned;
        }
    }
}

/// Adds the change `changed` ([`change`]) to `base`, `weight` of it, at the nodes `mask`
/// takes: an additive clip (a breath, a recoil) over whatever plays.
pub fn add(base: &mut [Local], changed: &[Local], mask: &[bool], weight: f32) {
    for ((local, changed), taken) in base.iter_mut().zip(changed).zip(mask) {
        if let (true, Local::Parts { t, r, s }, Local::Parts { t: dt, r: dr, s: ds }) =
            (*taken, local, changed)
        {
            *t = std::array::from_fn(|c| t[c] + dt[c] * weight);
            *s = std::array::from_fn(|c| s[c] * (1.0 + (ds[c] - 1.0) * weight));
            let part = nlerp(&[0.0, 0.0, 0.0, 1.0], &dr[..], weight);
            let mut turned = quat_multiply(&r[..], &part);
            normalise(&mut turned);
            *r = turned;
        }
    }
}

impl Clip {
    /// The shapes it weighs at the moment it weighs most of them, by their places in
    /// [`Rig::shapes`]: a hundredth of one is none.
    pub fn fullest(&self) -> Vec<usize> {
        let weights: Vec<_> = self.channels.iter().filter(|channel| channel.path == WEIGHT).collect();
        let weighed = |time: f32| -> Vec<usize> {
            let shown = weights.iter().filter(|channel| channel.at(time)[0].abs() > 0.01);
            shown.map(|channel| channel.node).collect()
        };
        // The keys of the one that has most: a clip's are at the same moments, as a face's are.
        let times = weights.iter().map(|channel| channel.times.as_slice()).max_by_key(|times| times.len());
        let all = times.unwrap_or_default().iter().map(|time| weighed(*time));
        all.max_by_key(Vec::len).unwrap_or_default()
    }
}

impl Rig {
    /// Each node's own place with the clips of `parts` mixed, each a clip, the moment of
    /// it and its weight (the weights summing to 1): one after another, each faded into
    /// those before it by its share of the weight so far, so translation and scale are
    /// weighted and turns nlerped. One clip is that clip's places, bit for bit; none is
    /// the rest.
    pub fn locals_mixed(&self, parts: &[(&Clip, f32, f32)]) -> Vec<Local> {
        let Some(((first, time, weight), rest)) = parts.split_first() else { return self.locals(None) };
        let mut mixed = self.locals(Some((first, *time)));
        let mut sum = *weight;
        for (clip, time, weight) in rest {
            sum += weight;
            if *weight <= 0.0 || sum <= 0.0 {
                continue;
            }
            let mut next = self.locals(Some((clip, *time)));
            fade(&mut next, &mixed, weight / sum);
            mixed = next;
        }
        mixed
    }

    /// Each node's own place as nothing changes it: no move, no turn, a size of 1 (what
    /// [`change`] makes of a pose that is its reference). A matrix stays as written.
    pub fn unchanged(&self) -> Vec<Local> {
        let still = |local: &Local| match local {
            Local::Parts { .. } => STILL,
            matrix => *matrix,
        };
        let shapes = self.shapes.iter().map(|_| STILL);
        self.nodes.iter().map(|node| still(&node.rest)).chain(shapes).collect()
    }

    /// Which nodes are `node` or under it, by index, and after them which shapes are part of
    /// one: what a layer from that joint takes.
    pub fn below(&self, node: usize) -> Vec<bool> {
        let mut under = self.nodes_below(node);
        under.extend(self.shapes.iter().map(|shape| under[shape.node]).collect::<Vec<_>>());
        under
    }

    /// Has `base` do what `clip` ends in, `weight` of the way there from what it does: only
    /// what the clip moves, and never past it, however much of it `base` does already (an eye
    /// a smile narrows is shut by a blink, no more).
    pub fn toward(&self, base: &mut [Local], clip: &Clip, weight: f32) {
        for channel in &clip.channels {
            let Local::Parts { t, r, s } = &mut base[self.place_of(channel)] else { continue };
            let end = channel.at(clip.seconds);
            match channel.path {
                1 => *r = nlerp(&r[..], &end, weight),
                2 => *s = std::array::from_fn(|c| s[c] + (end[c] - s[c]) * weight),
                _ => *t = std::array::from_fn(|c| t[c] + (end[c] - t[c]) * weight),
            }
        }
    }

    /// Which nodes are `node` or under it.
    pub(super) fn nodes_below(&self, node: usize) -> Vec<bool> {
        let mut under = vec![false; self.nodes.len()];
        for (at, flag) in under.iter_mut().enumerate() {
            let mut up = Some(at);
            for _ in 0..=64 {
                match up {
                    Some(n) if n == node => {
                        *flag = true;
                        break;
                    }
                    Some(n) => up = self.nodes.get(n).and_then(|n| n.parent),
                    None => break,
                }
            }
        }
        under
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Channel, How, Node};
    use super::*;

    fn turn(degrees: f32) -> [f32; 4] {
        let half = (degrees / 2.0).to_radians();
        [0.0, half.sin(), 0.0, half.cos()]
    }

    /// Three nodes in a line (hips, chest under it, hand under that) and three clips of
    /// one second: `walk` turns the hips, `wave` the chest, `lift` moves the hand up a
    /// metre.
    fn rig() -> Rig {
        let node = |name: &str, parent| Node {
            name: name.into(),
            parent,
            rest: Local::Parts { t: [0.0, 1.0, 0.0], r: [0.0, 0.0, 0.0, 1.0], s: [1.0; 3] },
        };
        let clip = |name: &str, node: usize, path: u8, first: &[f32], last: &[f32]| Clip {
            name: name.into(),
            seconds: 1.0,
            loops: false,
            travel: None,
            pace: 1.0,
            channels: vec![Channel {
                node,
                path,
                how: How::Linear,
                times: vec![0.0, 1.0],
                values: first.iter().chain(last).copied().collect(),
            }],
        };
        Rig {
            nodes: vec![node("hips", None), node("chest", Some(0)), node("hand", Some(1))],
            clips: vec![
                clip("walk", 0, 1, &turn(0.0), &turn(60.0)),
                clip("wave", 1, 1, &turn(0.0), &turn(90.0)),
                clip("lift", 2, 0, &[0.0, 1.0, 0.0], &[0.0, 2.0, 0.0]),
            ],
            ..Default::default()
        }
    }

    fn parts(local: &Local) -> ([f32; 3], [f32; 4]) {
        match local {
            Local::Parts { t, r, .. } => (*t, *r),
            Local::Matrix(_) => panic!("parts"),
        }
    }

    #[test]
    fn one_clip_mixed_is_that_clip_bit_for_bit_and_two_are_weighted() {
        let rig = rig();
        let walk = &rig.clips[0];
        assert_eq!(rig.locals_mixed(&[(walk, 0.5, 1.0)]), rig.locals(Some((walk, 0.5))));
        assert_eq!(rig.locals_mixed(&[]), rig.locals(None));
        // Half the walk at its end (60 degrees) and half the rest: about 30 degrees.
        let lift = &rig.clips[2];
        let mixed = rig.locals_mixed(&[(walk, 1.0, 0.5), (lift, 1.0, 0.5)]);
        let (_, hips) = parts(&mixed[0]);
        assert!((hips[1] - turn(30.0)[1]).abs() < 0.01, "{hips:?}");
        let (hand, _) = parts(&mixed[2]);
        assert!((hand[1] - 1.5).abs() < 1e-6, "half the lift: {hand:?}");
        // One node placed is what it is where all are, to the bit.
        let placed = rig.place(&mixed);
        assert!((0..3).all(|at| rig.place_one(&mixed, at) == placed[at]));
        // A clip of no weight changes nothing.
        assert_eq!(rig.locals_mixed(&[(walk, 1.0, 1.0), (lift, 1.0, 0.0)]), rig.locals(Some((walk, 1.0))));
    }

    #[test]
    fn a_layer_takes_the_joints_from_its_own_down_and_leaves_the_rest() {
        let rig = rig();
        assert_eq!(rig.below(1), [false, true, true]);
        assert_eq!(rig.below(0), [true, true, true]);
        let mut base = rig.locals(Some((&rig.clips[0], 1.0)));
        let walked = base.clone();
        let over = rig.locals(Some((&rig.clips[1], 1.0)));
        lay(&mut base, &over, &rig.below(1), 1.0);
        assert_eq!(base[0], walked[0], "the hips keep the walk");
        let (waved, wave) = (parts(&base[1]).1, parts(&over[1]).1);
        assert!(waved.iter().zip(wave).all(|(a, b)| (a - b).abs() < 1e-6), "the chest waves: {waved:?}");
        let mut half = walked.clone();
        lay(&mut half, &over, &rig.below(1), 0.5);
        assert!((parts(&half[1]).1[1] - turn(45.0)[1]).abs() < 0.01, "half the wave: {:?}", parts(&half[1]));
    }

    #[test]
    fn an_additive_clip_adds_its_change_from_its_first_moment_over_what_plays() {
        let rig = rig();
        let (walk, lift) = (&rig.clips[0], &rig.clips[2]);
        let mut changed = rig.locals(Some((lift, 0.5)));
        change(&mut changed, &rig.locals(Some((lift, 0.0))));
        assert_eq!(parts(&changed[2]).0, [0.0, 0.5, 0.0], "half a metre up from its first moment");
        assert_eq!(parts(&changed[0]), parts(&rig.unchanged()[0]), "nodes it does not move do not change");
        let mut base = rig.locals(Some((walk, 1.0)));
        let walked = base.clone();
        add(&mut base, &changed, &[true; 3], 1.0);
        assert_eq!(parts(&base[2]).0, [0.0, 1.5, 0.0], "the lift added over the walk's hand");
        let (_, hips) = parts(&base[0]);
        assert!(hips.iter().zip(parts(&walked[0]).1).all(|(a, b)| (a - b).abs() < 1e-6), "the walk kept");
        // A turn adds after the turn it is over: the wave's quarter turn on a turned chest.
        let mut waved = rig.locals(Some((&rig.clips[1], 1.0)));
        change(&mut waved, &rig.locals(Some((&rig.clips[1], 0.0))));
        let mut turned = rig.locals(Some((&rig.clips[1], 0.5)));
        add(&mut turned, &waved, &rig.below(1), 0.5);
        assert!(
            (parts(&turned[1]).1[1] - turn(90.0)[1]).abs() < 0.01,
            "45 and half of 90: {:?}",
            parts(&turned[1])
        );
        let mut none = walked.clone();
        add(&mut none, &changed, &[true; 3], 0.0);
        assert!(none.iter().zip(&walked).all(|(a, b)| {
            let ((ta, ra), (tb, rb)) = (parts(a), parts(b));
            ta == tb && ra.iter().zip(rb).all(|(x, y)| (x - y).abs() < 1e-6)
        }));
    }
}
