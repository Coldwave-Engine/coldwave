//! Retargeting: a model plays a clip made for another model, its joints bound by name
//! (or by a map of names) once, as the game loads.
//!
//! What a joint of the clip's own model does is taken as a turn from its rest, in the
//! model's space: at each moment, how its place in the model is turned from where it is at
//! rest. The same turn is given to the joint of that name in the model that borrows it,
//! from that model's rest; its own turn under its parent is worked out from there. So two
//! rigs whose joints point along other axes, or that have joints the other has not (two
//! spine joints for three), stand and move alike, as long as both stand alike at rest (a T
//! pose, say). The hips' move is carried over too, made as much larger or smaller as the
//! hips stand higher or lower at rest; no other joint's place is.
//!
//! The clip made is an ordinary clip of the model that borrows it, with a key at every
//! moment any channel of the clip had one, worked out with `+ - * /` and square roots: the
//! same bits on every machine, and nothing more to do as it plays.

use super::fit::Fit;
use super::{inverse, normalise, quat_multiply, Channel, Clip, How, Local, Rig, WEIGHT};

/// The turn a node's own place has: its rotation, or a matrix's.
pub(super) fn turn_of(local: &Local) -> [f32; 4] {
    match local {
        Local::Parts { r, .. } => *r,
        Local::Matrix(m) => turn_of_matrix(m),
    }
}

/// The turn of a matrix's three columns, each made one long first (a size taken out).
fn turn_of_matrix(m: &[f32; 16]) -> [f32; 4] {
    let column = |c: usize| {
        let v = [m[c * 4], m[c * 4 + 1], m[c * 4 + 2]];
        let long = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if long > 0.0 {
            [v[0] / long, v[1] / long, v[2] / long]
        } else {
            v
        }
    };
    let (x, y, z) = (column(0), column(1), column(2));
    // Element (row, column) of the turn.
    let at = |row: usize, col: usize| [x, y, z][col][row];
    let trace = at(0, 0) + at(1, 1) + at(2, 2);
    let mut q = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        [(at(2, 1) - at(1, 2)) / s, (at(0, 2) - at(2, 0)) / s, (at(1, 0) - at(0, 1)) / s, s / 4.0]
    } else if at(0, 0) > at(1, 1) && at(0, 0) > at(2, 2) {
        let s = (1.0 + at(0, 0) - at(1, 1) - at(2, 2)).sqrt() * 2.0;
        [s / 4.0, (at(0, 1) + at(1, 0)) / s, (at(0, 2) + at(2, 0)) / s, (at(2, 1) - at(1, 2)) / s]
    } else if at(1, 1) > at(2, 2) {
        let s = (1.0 + at(1, 1) - at(0, 0) - at(2, 2)).sqrt() * 2.0;
        [(at(0, 1) + at(1, 0)) / s, s / 4.0, (at(1, 2) + at(2, 1)) / s, (at(0, 2) - at(2, 0)) / s]
    } else {
        let s = (1.0 + at(2, 2) - at(0, 0) - at(1, 1)).sqrt() * 2.0;
        [(at(0, 2) + at(2, 0)) / s, (at(1, 2) + at(2, 1)) / s, s / 4.0, (at(1, 0) - at(0, 1)) / s]
    };
    normalise(&mut q);
    q
}

pub(super) fn undo(q: &[f32; 4]) -> [f32; 4] {
    [-q[0], -q[1], -q[2], q[3]]
}

pub(super) fn times(a: &[f32; 4], b: &[f32; 4]) -> [f32; 4] {
    let mut q = quat_multiply(a, b);
    normalise(&mut q);
    q
}

impl Rig {
    /// Each node's turn in the model from each one's own (`locals`): placed down from the top.
    pub(super) fn turns(&self, locals: &[Local]) -> Vec<[f32; 4]> {
        let mut placed: Vec<Option<[f32; 4]>> = vec![None; self.nodes.len()];
        for at in 0..self.nodes.len() {
            let mut chain = vec![at];
            while let Some(up) = self.nodes[*chain.last().expect("one")].parent {
                if placed[up].is_some() || chain.len() > 64 || chain.contains(&up) {
                    break;
                }
                chain.push(up);
            }
            for node in chain.into_iter().rev() {
                if placed[node].is_some() {
                    continue;
                }
                let above = self.nodes[node].parent.and_then(|up| placed[up]).unwrap_or([0.0, 0.0, 0.0, 1.0]);
                placed[node] = Some(times(&above, &turn_of(&locals[node])));
            }
        }
        placed.into_iter().map(|q| q.unwrap_or([0.0, 0.0, 0.0, 1.0])).collect()
    }

    /// The order to place nodes in: each after its parent.
    pub(super) fn downwards(&self) -> Vec<usize> {
        let depth = |mut at: usize| {
            let mut depth = 0;
            while let Some(up) = self.nodes[at].parent {
                depth += 1;
                at = up;
                if depth > 64 {
                    break;
                }
            }
            depth
        };
        let mut order: Vec<usize> = (0..self.nodes.len()).collect();
        order.sort_by_key(|at| (depth(*at), *at));
        order
    }

    /// `clip` of the model `source` made into a clip of this one: each of this model's joints
    /// plays the joint of `source` of the same name, or the joint `names` gives that name
    /// (pairs of `source`'s name and this model's). None when no joint of this model is bound
    /// to one `clip` moves.
    pub fn borrow(&self, source: &Rig, clip: &Clip, names: &[(String, String)]) -> Option<Clip> {
        let mut source_of: Vec<Option<usize>> = vec![None; self.nodes.len()];
        for (from, node) in source.nodes.iter().enumerate() {
            let renamed = names.iter().find(|(from, _)| *from == node.name).map(|(_, to)| to.as_str());
            let named = |name: &str| self.nodes.iter().position(|n| n.name == name);
            if let Some(to) = renamed.and_then(named).or_else(|| named(&node.name)) {
                source_of[to].get_or_insert(from);
            }
        }
        self.carry(source, clip, &source_of, None)
    }

    /// The clip `clip` of `source` as a clip of this model, each of this model's nodes
    /// playing the node of `source` that `source_of` gives it. With no `fit`, each joint is
    /// turned as the clip's turns from its rest and the hips' move is as much larger as they
    /// stand higher; a `fit` (`fit.rs`, from the two rigs' roles) also stands the two alike
    /// first, places the hips by the legs and puts the feet where the clip's are.
    pub(super) fn carry(
        &self,
        source: &Rig,
        clip: &Clip,
        source_of: &[Option<usize>],
        fit: Option<&Fit>,
    ) -> Option<Clip> {
        // The shapes of the same name take their weights as they are.
        let weighed = self.shapes.iter().enumerate().filter_map(|(node, shape)| {
            let same = |c: &&Channel| c.path == WEIGHT && source.shapes[c.node].name == shape.name;
            Some(Channel { node, ..clip.channels.iter().find(same)?.clone() })
        });
        let weighed: Vec<Channel> = weighed.collect();
        let bound = |c: &&Channel| c.path != WEIGHT && source_of.contains(&Some(c.node));
        if !clip.channels.iter().any(|channel| bound(&channel)) && weighed.is_empty() {
            return None;
        }
        // Every moment any channel of a joint has a key at.
        let jointed = clip.channels.iter().filter(|channel| channel.path != WEIGHT);
        let mut moments: Vec<f32> = jointed.flat_map(|c| c.times.iter().copied()).collect();
        moments.sort_by(f32::total_cmp);
        moments.dedup();
        let (source_rest, own_rest) = (source.locals(None), self.locals(None));
        let (mut source_still, own_still) = (source.turns(&source_rest), self.turns(&own_rest));
        let facing = fit.and_then(Fit::facing);
        if let Some(facing) = facing {
            source_still.iter_mut().for_each(|turn| *turn = times(&facing, turn));
        }
        let order = self.downwards();
        // The hips: of this model's bound joints whose clip joint's place changes (a key
        // other than its first), the highest; its move made as much larger as it stands
        // higher at rest. A place written the same at every key is not a move.
        let moved = |node: usize| {
            let changes = |c: &Channel| (1..c.times.len()).any(|at| c.key(at) != c.key(0));
            clip.channels.iter().any(|c| c.node == node && c.path == 0 && changes(c))
        };
        let hips = order
            .iter()
            .copied()
            .filter(|_| fit.is_none())
            .find(|at| source_of[*at].is_some_and(moved))
            .filter(|at| {
                matches!(
                    (own_rest[*at], source_rest[source_of[*at].expect("bound")]),
                    (Local::Parts { .. }, Local::Parts { .. })
                )
            });
        let (source_placed, own_placed) = (source.place(&source_rest), self.place(&own_rest));
        let ratio = hips
            .map(|at| (own_placed[at][13], source_placed[source_of[at].expect("bound")][13]))
            .filter(|(own, theirs)| *own > 0.0 && *theirs > 0.0)
            .map_or(1.0, |(own, theirs)| own / theirs);
        let mut turned: Vec<Vec<f32>> = vec![Vec::new(); self.nodes.len()];
        let mut placed: Vec<Vec<f32>> = vec![Vec::new(); self.nodes.len()];
        for time in &moments {
            let theirs = source.locals(Some((clip, *time)));
            let mut their_turns = source.turns(&theirs);
            if let Some(facing) = facing {
                their_turns.iter_mut().for_each(|turn| *turn = times(&facing, turn));
            }
            let mut own_turns = vec![[0.0, 0.0, 0.0, 1.0]; self.nodes.len()];
            for &at in &order {
                let above = self.nodes[at].parent.map_or([0.0, 0.0, 0.0, 1.0], |up| own_turns[up]);
                own_turns[at] = match source_of[at] {
                    // The bound joint's turn from its rest, in the model, given from this rest.
                    Some(from) => {
                        let change = times(&their_turns[from], &undo(&source_still[from]));
                        let stood = fit.and_then(|fit| fit.stood(at)).unwrap_or(own_still[at]);
                        times(&change, &stood)
                    }
                    None => times(&above, &turn_of(&own_rest[at])),
                };
            }
            if let Some(fit) = fit {
                let their_places = source.place(&theirs);
                let locals = fit.moment(self, (&order, source_of), &mut own_turns, (&theirs, &their_places));
                for at in 0..self.nodes.len() {
                    let Local::Parts { t, r, .. } = locals[at] else { continue };
                    if source_of[at].is_some() || fit.rolls(at) {
                        turned[at].extend(r);
                    }
                    if fit.places(at) {
                        placed[at].extend(t);
                    }
                }
                continue;
            }
            for &at in &order {
                let above = self.nodes[at].parent.map_or([0.0, 0.0, 0.0, 1.0], |up| own_turns[up]);
                if source_of[at].is_some() && matches!(own_rest[at], Local::Parts { .. }) {
                    turned[at].extend(times(&undo(&above), &own_turns[at]));
                }
            }
            if let Some(at) = hips {
                let from = source_of[at].expect("bound");
                let (Local::Parts { t: now, .. }, Local::Parts { t: rest, .. }) =
                    (theirs[from], source_rest[from])
                else {
                    unreachable!("the hips were chosen with places of their own");
                };
                // The move from rest, into the model's space by the parent's rest, and back
                // into this model's parent's.
                let their_up = source.nodes[from].parent.map_or(super::IDENTITY, |up| source_placed[up]);
                let own_up = self.nodes[at].parent.map_or(super::IDENTITY, |up| own_placed[up]);
                let back = inverse(&own_up).unwrap_or(super::IDENTITY);
                let d = [now[0] - rest[0], now[1] - rest[1], now[2] - rest[2]];
                let world: [f32; 3] = std::array::from_fn(|r| {
                    their_up[r] * d[0] + their_up[4 + r] * d[1] + their_up[8 + r] * d[2]
                });
                let own: [f32; 3] = std::array::from_fn(|r| {
                    back[r] * world[0] + back[4 + r] * world[1] + back[8 + r] * world[2]
                });
                let Local::Parts { t: own_rest_t, .. } = own_rest[at] else {
                    unreachable!("the hips were chosen with places of their own");
                };
                placed[at].extend((0..3).map(|c| own_rest_t[c] + own[c] * ratio));
            }
        }
        let channel = |path: u8| {
            let moments = &moments;
            move |(node, values): (usize, Vec<f32>)| Channel {
                node,
                path,
                how: How::Linear,
                times: moments.clone(),
                values,
            }
        };
        let filled = |values: Vec<Vec<f32>>| values.into_iter().enumerate().filter(|(_, v)| !v.is_empty());
        let mut channels: Vec<Channel> = filled(turned).map(channel(1)).collect();
        channels.extend(filled(placed).map(channel(0)));
        channels.extend(weighed);
        // What a round of it covers of the ground is as much larger as its legs.
        let pace = clip.pace * fit.map_or(1.0, |fit| fit.pace());
        Some(Clip {
            name: clip.name.clone(),
            seconds: clip.seconds,
            loops: clip.loops,
            channels,
            // Its root motion, taken out of the clip before it was borrowed, goes with it, as
            // much larger as the hips' move.
            travel: clip.travel.as_ref().map(|travel| super::Travel {
                times: travel.times.clone(),
                at: travel.at.iter().map(|at| at.map(|c| c * ratio)).collect(),
            }),
            pace,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Node;
    use super::*;

    fn turn(axis: [f32; 3], degrees: f32) -> [f32; 4] {
        let (s, c) = (degrees.to_radians() / 2.0).sin_cos();
        [axis[0] * s, axis[1] * s, axis[2] * s, c]
    }

    fn node(name: &str, parent: Option<usize>, t: [f32; 3], r: [f32; 4]) -> Node {
        Node { name: name.into(), parent, rest: Local::Parts { t, r, s: [1.0; 3] } }
    }

    /// A rig of hips and an arm; the arm's rest turned by `arm`, all of it under a node
    /// turned by `top` (a model exported with another up).
    fn rig(top: [f32; 4], arm: [f32; 4], hips: [f32; 3], names: [&str; 2]) -> Rig {
        Rig {
            nodes: vec![
                node("Armature", None, [0.0; 3], top),
                node(names[0], Some(0), hips, [0.0, 0.0, 0.0, 1.0]),
                node(names[1], Some(1), [0.3, 0.4, 0.0], arm),
            ],
            ..Default::default()
        }
    }

    fn near(a: [f32; 4], b: [f32; 4]) -> bool {
        let dot: f32 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
        dot.abs() > 0.99999
    }

    #[test]
    fn a_borrowed_turn_is_the_same_turn_from_this_model_s_rest_whatever_its_joints_axes() {
        // The clip's model: the arm raised 90 degrees about the model's z over a second, and
        // the hips lifted 0.5 (its hips stand 1 high).
        let source = rig([0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0], ["hips", "arm"]);
        let raise = turn([0.0, 0.0, 1.0], 90.0);
        let clip = Clip {
            name: "raise".into(),
            seconds: 1.0,
            loops: false,
            travel: None,
            pace: 1.0,
            channels: vec![
                Channel {
                    node: 2,
                    path: 1,
                    how: How::Linear,
                    times: vec![0.0, 1.0],
                    values: [[0.0, 0.0, 0.0, 1.0], raise].concat(),
                },
                Channel {
                    node: 1,
                    path: 0,
                    how: How::Linear,
                    times: vec![0.0, 1.0],
                    values: vec![0.0, 1.0, 0.0, 0.0, 1.5, 0.0],
                },
            ],
        };
        // A model exported lying down (turned -90 about x under its top, so its hips' own z
        // is the model's up), whose arm's own axes are turned 40 degrees about y at rest, its
        // hips 2 high, named otherwise.
        let top = turn([1.0, 0.0, 0.0], -90.0);
        let own = rig(top, turn([0.0, 1.0, 0.0], 40.0), [0.0, 0.0, 2.0], ["Hips", "Arm"]);
        assert!(own.borrow(&source, &clip, &[]).is_none(), "no joint of the same name");
        let names = [("hips".to_owned(), "Hips".to_owned()), ("arm".to_owned(), "Arm".to_owned())];
        let borrowed = own.borrow(&source, &clip, &names).expect("bound by the map");
        assert_eq!((borrowed.name.as_str(), borrowed.seconds), ("raise", 1.0));
        assert_eq!(borrowed.travel, None, "a clip with no root motion lends none");
        let travel = super::super::Travel { times: vec![0.0, 1.0], at: vec![[0.0; 3], [0.0, 0.0, 1.0]] };
        let walking = Clip { travel: Some(travel), ..clip.clone() };
        let walked = own.borrow(&source, &walking, &names).expect("bound by the map");
        let [x, y, z] = walked.travelled(1.0).expect("it lends its root motion");
        assert!(x == 0.0 && y == 0.0 && (z - 2.0).abs() < 1e-5, "a metre, by hips twice as high: {z}");
        // At its end, this model's arm is turned in the model as the clip's is, from its rest.
        let end = own.turns(&own.locals(Some((&borrowed, 1.0))));
        let rest = own.turns(&own.locals(None));
        assert!(near(end[2], times(&raise, &rest[2])), "{:?} for {:?}", end[2], times(&raise, &rest[2]));
        let start = own.turns(&own.locals(Some((&borrowed, 0.0))));
        assert!(near(start[2], rest[2]), "at the start it stands at rest");
        // The hips rose half a metre in the clip's model, a metre in this one (twice as
        // high), up in the model's space although this one's parent lies down.
        let placed = own.place(&own.locals(Some((&borrowed, 1.0))));
        let resting = own.place(&own.locals(None));
        assert!((placed[1][13] - resting[1][13] - 1.0).abs() < 1e-5, "{}", placed[1][13] - resting[1][13]);
        assert!(
            (placed[1][12] - resting[1][12]).abs() < 1e-5 && (placed[1][14] - resting[1][14]).abs() < 1e-5
        );
        // The same bits each time.
        assert_eq!(own.borrow(&source, &clip, &names), Some(borrowed));
    }

    #[test]
    fn a_matrix_turn_is_read_back_as_the_turn_it_was_made_of() {
        for q in [turn([0.0, 1.0, 0.0], 30.0), turn([1.0, 0.0, 0.0], 170.0), turn([0.6, 0.0, 0.8], -120.0)] {
            let m = super::super::compose([1.0, 2.0, 3.0], q, [2.0, 0.5, 3.0]);
            assert!(near(turn_of_matrix(&m), q), "{q:?} read as {:?}", turn_of_matrix(&m));
        }
    }
}
