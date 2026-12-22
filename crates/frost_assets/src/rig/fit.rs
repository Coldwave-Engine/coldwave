//! Fitting a clip to another skeleton by the two rigs' roles ([`super::roles`]): what makes
//! a clip made for one body play rightly on a body of other proportions, bound in another
//! pose, with other joints. It is the one carrying-over of `retarget.rs` with what the
//! roles let it know:
//!
//! - the two stand alike first: where a limb's bones point another way at rest (arms out
//!   in a T, or down in an A), this model's are turned to the clip's model's before the
//!   clip's turns are given from there; and a model that faces another way is turned to;
//! - the hips are placed by the legs: across by as much as the legs are longer, up by as
//!   much over the height the feet stand at, so a leg is as bent as the clip's;
//! - each foot (each of the four of a body on four legs, and a hand when asked) is put
//!   where the clip's is from under its own leg, as far as the legs are longer, and the two
//!   bones above it are bent to it in the plane the clip left them in;
//! - a bone that shares a roll (a twist bone) takes its part of the bones' on either side;
//! - a joint this model has and the clip's has not keeps its rest under its parent, and
//!   one the clip's model has and this has not is passed over: the joint under it is
//!   turned in the model as the clip's is, so nothing of the move is lost.
//!
//! Only `+ - * /` and square roots: the same bits on every machine.

use super::retarget::{times, undo};
use super::roles::{Family, Roles};
use super::{inverse, nlerp, normalise, Clip, Local, Rig, IDENTITY};

type V3 = [f32; 3];
type Q = [f32; 4];

const NONE: Q = [0.0, 0.0, 0.0, 1.0];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scaled(a: V3, by: f32) -> V3 {
    [a[0] * by, a[1] * by, a[2] * by]
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn long(a: V3) -> f32 {
    dot(a, a).sqrt()
}

/// `a` made one long; None for one too short to point anywhere.
fn unit(a: V3) -> Option<V3> {
    let length = long(a);
    (length > 1e-6).then(|| scaled(a, 1.0 / length))
}

/// `v` turned by `q`.
fn turned(q: &Q, v: V3) -> V3 {
    let axis = [q[0], q[1], q[2]];
    let once = cross(axis, v);
    let twice = cross(axis, once);
    add(v, add(scaled(once, 2.0 * q[3]), scaled(twice, 2.0)))
}

/// The shortest turn that takes the direction `from` to `to` (each one long).
fn arc(from: V3, to: V3) -> Q {
    let with = 1.0 + dot(from, to);
    if with < 1e-6 {
        // Opposite: half a turn about any line square to them.
        let other = if from[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let axis = unit(cross(from, other)).unwrap_or([0.0, 0.0, 1.0]);
        return [axis[0], axis[1], axis[2], 0.0];
    }
    let c = cross(from, to);
    let mut q = [c[0], c[1], c[2], with];
    normalise(&mut q);
    q
}

/// The part of the turn `q` that is about `axis` (one long): its roll along a bone.
fn roll(q: &Q, axis: V3) -> Q {
    let along = dot([q[0], q[1], q[2]], axis);
    let mut out = [axis[0] * along, axis[1] * along, axis[2] * along, q[3]];
    if out[3] < 0.0 {
        out = out.map(|c| -c);
    }
    match dot([out[0], out[1], out[2]], [out[0], out[1], out[2]]) + out[3] * out[3] > 1e-12 {
        true => normalise(&mut out),
        false => out = NONE,
    }
    out
}

fn at(placed: &[[f32; 16]], node: usize) -> V3 {
    [placed[node][12], placed[node][13], placed[node][14]]
}

/// One limb whose end is put where the clip's is.
#[derive(Clone, Debug)]
struct Reach {
    /// The clip's model's upper bone and the joint that is followed (the end, or the tip
    /// of a leg that stands on it).
    theirs: [usize; 2],
    /// This model's upper bone, lower bone and end.
    own: [usize; 3],
    /// This model's tip, when the limb is followed by it.
    tip: Option<usize>,
    /// Stands on the ground (a leg), or reaches from its shoulder (a hand).
    ground: bool,
    /// Where the followed joint is at rest, in each model, and where the upper bone is.
    rests: [V3; 4],
    /// The limb's length here over the clip's model's.
    longer: f32,
}

/// A bone that shares the roll of the limb bone it hangs from.
#[derive(Clone, Debug)]
struct Twist {
    node: usize,
    /// The limb bone, and the next joint down the limb.
    of: usize,
    next: usize,
    /// How far along the bone it is, 0 to 1.
    along: f32,
    /// The bone's line, in the bone's own frame.
    axis: V3,
}

/// What the two rigs' roles add to carrying a clip over ([`Rig::carry`]).
#[derive(Clone, Debug)]
pub(super) struct Fit {
    /// The turn about up that takes the way the clip's model faces to the way this does.
    facing: Option<Q>,
    /// This model's joints' turns at rest, stood as the clip's model stands; None: as it is.
    stood: Vec<Option<Q>>,
    hips: (usize, usize),
    /// The way this model faces, flat.
    forward: V3,
    /// The legs' length here over the clip's model's: what the hips and the feet go by.
    ratio: f32,
    /// Whether a limb on the ground was measured: the ratio is the legs'.
    grounded: bool,
    /// The height the feet stand at, in the clip's model and here.
    floors: (f32, f32),
    /// What the hips are placed by: the clip's model's joints whose middle is followed (the
    /// tops of its legs, or its hips alone), where that middle rests in the clip's model
    /// and here, and how far from this model's hips it rests.
    tops: (Vec<usize>, V3, V3, V3),
    reaches: Vec<Reach>,
    twists: Vec<Twist>,
    /// This model's root, when both have one, with the clip's.
    root: Option<(usize, usize)>,
    rest: Vec<Local>,
    still: Vec<Q>,
    their_rest: Vec<Local>,
    /// Each of the clip's model's nodes' parent, placed at rest.
    their_placed: Vec<[f32; 16]>,
    own_placed: Vec<[f32; 16]>,
}

/// The joints of two runs paired: each of `own` with the one of `theirs` as far along.
fn along(own: &[usize], theirs: &[usize]) -> Vec<(usize, usize)> {
    if theirs.is_empty() {
        return Vec::new();
    }
    let (n, m) = (own.len(), theirs.len());
    own.iter()
        .enumerate()
        .map(|(k, at)| {
            let from = if n == 1 { m - 1 } else { (2 * k * (m - 1) + (n - 1)) / (2 * (n - 1)) };
            (*at, theirs[from])
        })
        .collect()
}

impl Fit {
    /// The pairs of joints the roles bind: this model's node, and the clip's model's.
    fn pairs(own: &Roles, theirs: &Roles) -> Vec<(usize, usize)> {
        let mut pairs = Vec::new();
        let mut one = |a: Option<usize>, b: Option<usize>| pairs.extend(a.zip(b));
        one(own.root, theirs.root);
        one(own.hips, theirs.hips);
        one(own.head, theirs.head);
        for (a, b) in own.limbs.iter().zip(&theirs.limbs) {
            one(a.base, b.base);
            one(a.upper, b.upper);
            one(a.lower, b.lower);
            one(a.end, b.end);
            one(a.tip, b.tip);
        }
        pairs.extend(along(&own.spine, &theirs.spine));
        pairs.extend(along(&own.neck, &theirs.neck));
        pairs.extend(along(&own.tail, &theirs.tail));
        for (a, b) in own.fingers.iter().flatten().zip(theirs.fingers.iter().flatten()) {
            pairs.extend(a.iter().copied().zip(b.iter().copied()));
        }
        pairs
    }

    /// The turn that faces the clip's model as this one faces, when they differ.
    pub(super) fn facing(&self) -> Option<Q> {
        self.facing
    }

    /// Node `at`'s turn in the model at rest, stood as the clip's model stands.
    pub(super) fn stood(&self, at: usize) -> Option<Q> {
        self.stood[at]
    }

    /// How much more ground a round of a fitted clip covers than the clip's own.
    pub(super) fn pace(&self) -> f32 {
        if self.grounded {
            self.ratio
        } else {
            1.0
        }
    }

    /// Whether the fit turns node `at` though no joint of the clip's model is bound to it.
    pub(super) fn rolls(&self, at: usize) -> bool {
        self.twists.iter().any(|twist| twist.node == at)
    }

    /// Whether the fit places node `at`.
    pub(super) fn places(&self, at: usize) -> bool {
        self.hips.0 == at || self.root.is_some_and(|(own, _)| own == at)
    }

    /// The places of the nodes of this model at one moment of the clip: `turns` are each
    /// node's turn in the model as the clip's turns gave them, which the reaches change;
    /// `theirs` the clip's model's own places then, and `their_places` them placed.
    pub(super) fn moment(
        &self,
        rig: &Rig,
        (order, source_of): (&[usize], &[Option<usize>]),
        turns: &mut [Q],
        (theirs, their_places): (&[Local], &[[f32; 16]]),
    ) -> Vec<Local> {
        let face = |p: V3| self.facing.map_or(p, |facing| turned(&facing, p));
        let their = |node: usize| face(at(their_places, node));
        let mut locals = self.rest.clone();
        let own_turns = |locals: &mut [Local], turns: &[Q]| {
            for &node in order {
                let above = rig.nodes[node].parent.map_or(NONE, |up| turns[up]);
                if let (true, Local::Parts { r, .. }) = (source_of[node].is_some(), &mut locals[node]) {
                    *r = times(&undo(&above), &turns[node]);
                }
            }
        };
        own_turns(&mut locals, turns);
        // Into a node's parent's frame, as the parents are placed now.
        let put = |locals: &mut [Local], node: usize, to: V3| {
            let placed = rig.place(locals);
            let above = rig.nodes[node].parent.map_or(IDENTITY, |up| placed[up]);
            let back = inverse(&above).unwrap_or(IDENTITY);
            if let Local::Parts { t, .. } = &mut locals[node] {
                *t = std::array::from_fn(|r| {
                    back[r] * to[0] + back[4 + r] * to[1] + back[8 + r] * to[2] + back[12 + r]
                });
            }
        };
        // The root: its move from rest, in the model, as much larger as the legs.
        if let Some((own, from)) = self.root {
            if let (Local::Parts { t: now, .. }, Local::Parts { t: rest, .. }) =
                (theirs[from], self.their_rest[from])
            {
                let up = self.their_placed[from];
                let d = sub(now, rest);
                let gone = face(std::array::from_fn(|r| up[r] * d[0] + up[4 + r] * d[1] + up[8 + r] * d[2]));
                put(&mut locals, own, add(at(&self.own_placed, own), scaled(gone, self.ratio)));
            }
        }
        // The hips: the tops of the legs across from where they rest by the legs' ratio and
        // up by it from the floor, the hips as far from them as they rest, turned as they are.
        let (followed, their_tops, own_tops, off) = &self.tops;
        let sum = followed.iter().fold([0.0; 3], |sum, node| add(sum, their(*node)));
        let tops = scaled(sum, 1.0 / followed.len() as f32);
        let since = times(&turns[self.hips.0], &undo(&self.still[self.hips.0]));
        let wanted = [
            own_tops[0] + (tops[0] - their_tops[0]) * self.ratio,
            self.floors.1 + (tops[1] - self.floors.0) * self.ratio,
            own_tops[2] + (tops[2] - their_tops[2]) * self.ratio,
        ];
        put(&mut locals, self.hips.0, sub(wanted, turned(&since, *off)));
        if self.reaches.is_empty() && self.twists.is_empty() {
            return locals;
        }
        let placed = rig.place(&locals);
        for reach in &self.reaches {
            let [upper, lower, end] = reach.own;
            let (hip, knee, ankle) = (at(&placed, upper), at(&placed, lower), at(&placed, end));
            let [their_rest, own_rest, their_top, own_top] = reach.rests;
            let followed = their(reach.theirs[1]);
            let mut goal = match reach.ground {
                // From under the leg, at the height it stands at, by the legs' ratio.
                true => [
                    own_top[0] + (followed[0] - their_top[0]) * self.ratio,
                    own_rest[1] + (followed[1] - their_rest[1]) * self.ratio,
                    own_top[2] + (followed[2] - their_top[2]) * self.ratio,
                ],
                // From its own shoulder, by the arms' ratio.
                false => add(hip, scaled(sub(followed, their(reach.theirs[0])), reach.longer)),
            };
            // The end's turn is the clip's: a tip that is followed puts the end that far back.
            if let Some(tip) = reach.tip {
                goal = sub(goal, sub(at(&placed, tip), ankle));
            }
            let (first, second) = (long(sub(knee, hip)), long(sub(ankle, knee)));
            let Some(to) = unit(sub(goal, hip)) else { continue };
            if first <= 1e-6 || second <= 1e-6 {
                continue;
            }
            // No farther than the leg is long: it is straight there, and bends as it nears.
            let least = (first - second).abs() + 1e-5;
            let far = long(sub(goal, hip)).clamp(least, (first + second).max(least));
            // The knee stays on the side of the line the clip's turns left it on.
            let bend = sub(knee, hip);
            let off = |v: V3| unit(sub(v, scaled(to, dot(v, to))));
            // A straight leg bends forward and a straight arm back, as the body faces.
            let ahead = if reach.ground { self.forward } else { scaled(self.forward, -1.0) };
            let Some(side) = off(bend).or_else(|| off(sub(knee, ankle))).or_else(|| off(ahead)) else {
                continue;
            };
            let near = (first * first - second * second + far * far) / (2.0 * far);
            let high = (first * first - near * near).max(0.0).sqrt();
            let knee_to = add(hip, add(scaled(to, near), scaled(side, high)));
            let ankle_to = add(hip, scaled(to, far));
            let (Some(was), Some(now)) = (unit(bend), unit(sub(knee_to, hip))) else { continue };
            let swing = arc(was, now);
            let (Some(was), Some(now)) =
                (unit(turned(&swing, sub(ankle, knee))), unit(sub(ankle_to, knee_to)))
            else {
                continue;
            };
            let fold = times(&arc(was, now), &swing);
            turns[upper] = times(&swing, &turns[upper]);
            turns[lower] = times(&fold, &turns[lower]);
        }
        // What hangs from a bent bone and is bound to nothing goes with it.
        for &node in order {
            if source_of[node].is_none() {
                let above = rig.nodes[node].parent.map_or(NONE, |up| turns[up]);
                turns[node] = times(&above, &super::retarget::turn_of(&self.rest[node]));
            }
        }
        own_turns(&mut locals, turns);
        for twist in &self.twists {
            let (Local::Parts { r: now, .. }, Local::Parts { r: rest, .. }) =
                (locals[twist.of], self.rest[twist.of])
            else {
                continue;
            };
            // The bone's own roll since rest, which the skin near its root does not follow,
            // and the next joint's, which the skin near its end does.
            let own = roll(&times(&undo(&rest), &now), twist.axis);
            let under = times(&undo(&turns[twist.of]), &turns[twist.next]);
            let under_rest = times(&undo(&self.still[twist.of]), &self.still[twist.next]);
            let next = roll(&times(&under, &undo(&under_rest)), twist.axis);
            let back = nlerp(&NONE, &undo(&own), 1.0 - twist.along);
            let on = nlerp(&NONE, &next, twist.along);
            if let (Local::Parts { r, .. }, Local::Parts { r: rest, .. }) =
                (&mut locals[twist.node], self.rest[twist.node])
            {
                *r = times(&times(&back, &on), &rest);
            }
        }
        locals
    }
}

impl Rig {
    /// `clip` of the model `source` as a clip of this one, fitted by the two rigs' roles
    /// (the top of this file says how); `hands` also puts each hand of a body on two legs
    /// where the clip's is from its shoulder. None when either has no hips, or the clip
    /// moves no joint the roles bind.
    pub fn fit(
        &self,
        (own, hands): (&Roles, bool),
        (source, theirs): (&Rig, &Roles),
        clip: &Clip,
    ) -> Option<Clip> {
        let hips = own.hips.zip(theirs.hips)?;
        let mut source_of: Vec<Option<usize>> = vec![None; self.nodes.len()];
        for (to, from) in Fit::pairs(own, theirs) {
            source_of[to].get_or_insert(from);
        }
        let (rest, their_rest) = (self.locals(None), source.locals(None));
        let (own_placed, their_raw) = (self.place(&rest), source.place(&their_rest));
        let still = self.turns(&rest);
        // The way each faces: square to the line from its right leg to its left, flat.
        let faces = |roles: &Roles, placed: &[[f32; 16]]| {
            let side = |limb: usize| roles.limbs[limb].upper.map(|node| at(placed, node));
            let across = side(2).zip(side(3)).or_else(|| side(0).zip(side(1)))?;
            let line = sub(across.0, across.1);
            unit([line[2], 0.0, -line[0]])
        };
        let forward = faces(own, &own_placed).unwrap_or([0.0, 0.0, 1.0]);
        let facing = match (faces(own, &own_placed), faces(theirs, &their_raw)) {
            (Some(own), Some(theirs)) if dot(own, theirs) < 0.9999 => Some(arc(theirs, own)),
            _ => None,
        };
        let face = |p: V3| facing.map_or(p, |facing| turned(&facing, p));
        let their = |node: usize| face(at(&their_raw, node));
        let quadruped = own.family == Family::Quadruped && theirs.family == Family::Quadruped;
        // The limbs that are followed, and how long each is in the two models.
        let mut reaches = Vec::new();
        let (mut own_long, mut their_long, mut floors, mut stand) = (0.0, 0.0, (0.0, 0.0), 0);
        for (limb, (a, b)) in own.limbs.iter().zip(&theirs.limbs).enumerate() {
            let ground = limb >= 2 || quadruped;
            if !(ground || hands) {
                continue;
            }
            let (Some(own_bones), Some(their_bones)) =
                (a.upper.zip(a.lower).zip(a.end), b.upper.zip(b.lower).zip(b.end))
            else {
                continue;
            };
            let ((upper, lower), end) = own_bones;
            let ((their_upper, their_lower), their_end) = their_bones;
            if ![upper, lower, end].iter().all(|node| matches!(rest[*node], Local::Parts { .. })) {
                continue;
            }
            // A body on four legs stands on its tips, where both have them.
            let tips = a.tip.zip(b.tip).filter(|_| quadruped);
            let (followed, their_followed) = tips.unwrap_or((end, their_end));
            let span = |placed: &[[f32; 16]], joints: &[usize]| -> f32 {
                joints.windows(2).map(|pair| long(sub(at(placed, pair[1]), at(placed, pair[0])))).sum()
            };
            let mut chain = vec![upper, lower, end];
            let mut their_chain = vec![their_upper, their_lower, their_end];
            if let Some((tip, their_tip)) = tips {
                chain.push(tip);
                their_chain.push(their_tip);
            }
            let (here, there) = (span(&own_placed, &chain), span(&their_raw, &their_chain));
            if here <= 0.0 || there <= 0.0 {
                continue;
            }
            if ground {
                own_long += here;
                their_long += there;
                floors.0 += their(their_followed)[1];
                floors.1 += at(&own_placed, followed)[1];
                stand += 1;
            }
            reaches.push(Reach {
                theirs: [their_upper, their_followed],
                own: [upper, lower, end],
                tip: tips.map(|(tip, _)| tip),
                ground,
                rests: [
                    their(their_followed),
                    at(&own_placed, followed),
                    their(their_upper),
                    at(&own_placed, upper),
                ],
                longer: here / there,
            });
        }
        let grounded = stand > 0;
        let (their_hips, own_hips) = (their(hips.1), at(&own_placed, hips.0));
        // The middle of the tops of the two legs (a body on four: its hind legs), in both.
        let leg_tops = |roles: &Roles| roles.limbs[2].upper.zip(roles.limbs[3].upper);
        let tops = match leg_tops(own).zip(leg_tops(theirs)) {
            Some(((left, right), (their_left, their_right))) => {
                let own_tops = scaled(add(at(&own_placed, left), at(&own_placed, right)), 0.5);
                let their_tops = scaled(add(their(their_left), their(their_right)), 0.5);
                (vec![their_left, their_right], their_tops, own_tops, sub(own_tops, own_hips))
            }
            None => (vec![hips.1], their_hips, own_hips, [0.0; 3]),
        };
        let (ratio, floors) = match grounded {
            true => (own_long / their_long, (floors.0 / stand as f32, floors.1 / stand as f32)),
            // No legs to go by: as much larger as the hips stand higher.
            false if own_hips[1] > 0.0 && their_hips[1] > 0.0 => (own_hips[1] / their_hips[1], (0.0, 0.0)),
            false => (1.0, (0.0, 0.0)),
        };
        // Stood alike: a limb's bones of a body on two legs turned to point as the clip's
        // model's do at rest, the hand and the fingers with the lower arm.
        let mut stood: Vec<Option<Q>> = vec![None; self.nodes.len()];
        if !quadruped && own.family == theirs.family {
            for (limb, (a, b)) in own.limbs.iter().zip(&theirs.limbs).enumerate() {
                let line = |placed: &dyn Fn(usize) -> V3, from: Option<usize>, to: Option<usize>| {
                    let (from, to) = from.zip(to)?;
                    unit(sub(placed(to), placed(from)))
                };
                let own_at = |node: usize| at(&own_placed, node);
                let mut last = None;
                for (from, to, their_from, their_to) in
                    [(a.upper, a.lower, b.upper, b.lower), (a.lower, a.end, b.lower, b.end)]
                {
                    let (Some(here), Some(there)) =
                        (line(&own_at, from, to), line(&their, their_from, their_to))
                    else {
                        continue;
                    };
                    let turn = arc(here, there);
                    let node = from.expect("a line has both");
                    stood[node] = Some(times(&turn, &still[node]));
                    last = Some(turn);
                }
                // A hand goes with its lower arm; a foot stands as it does.
                if let (true, Some(turn), Some(hand)) = (limb < 2, last, a.end) {
                    stood[hand] = Some(times(&turn, &still[hand]));
                    for joint in own.fingers[limb].iter().flatten() {
                        stood[*joint] = Some(times(&turn, &still[*joint]));
                    }
                }
            }
        }
        let mut twists = Vec::new();
        for &(node, limb, lower) in &own.twists {
            let bone = &own.limbs[limb];
            let (Some(of), Some(next)) =
                (if lower { bone.lower } else { bone.upper }, if lower { bone.end } else { bone.lower })
            else {
                continue;
            };
            let span = sub(at(&own_placed, next), at(&own_placed, of));
            let Some(line) = unit(span) else { continue };
            let along = (dot(sub(at(&own_placed, node), at(&own_placed, of)), span) / dot(span, span))
                .clamp(0.0, 1.0);
            twists.push(Twist { node, of, next, along, axis: turned(&undo(&still[of]), line) });
        }
        let root = own.root.zip(theirs.root).filter(|(own, theirs)| {
            matches!((rest[*own], their_rest[*theirs]), (Local::Parts { .. }, Local::Parts { .. }))
        });
        let mut their_up = vec![IDENTITY; source.nodes.len()];
        for (node, up) in their_up.iter_mut().enumerate() {
            *up = source.nodes[node].parent.map_or(IDENTITY, |above| their_raw[above]);
        }
        let fit = Fit {
            facing,
            stood,
            hips,
            forward,
            ratio,
            grounded,
            floors,
            tops,
            reaches,
            twists,
            root,
            rest,
            still,
            their_rest,
            their_placed: their_up,
            own_placed,
        };
        self.carry(source, clip, &source_of, Some(&fit))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Channel, How, Node, Skin};
    use super::*;

    fn turn(axis: V3, degrees: f32) -> Q {
        let (s, c) = (degrees.to_radians() / 2.0).sin_cos();
        [axis[0] * s, axis[1] * s, axis[2] * s, c]
    }

    /// A rig of joints given where each is in the model and how it is turned there.
    fn body(joints: &[(&str, Option<usize>, V3, Q)]) -> Rig {
        let nodes = joints
            .iter()
            .map(|(name, parent, at, turn)| {
                let (up_at, up_turn) = parent.map_or(([0.0; 3], NONE), |up| (joints[up].2, joints[up].3));
                let t = turned(&undo(&up_turn), sub(*at, up_at));
                let rest = Local::Parts { t, r: times(&undo(&up_turn), turn), s: [1.0; 3] };
                Node { name: (*name).to_owned(), parent: *parent, rest }
            })
            .collect::<Vec<_>>();
        let skin = Skin { joints: (0..nodes.len()).collect(), inverse: vec![IDENTITY; nodes.len()] };
        Rig { nodes, skins: vec![skin], ..Default::default() }
    }

    /// The clips' body: 1.6 high, legs of 0.5 and 0.5, arms straight out, every joint's
    /// axes the model's.
    fn library() -> Rig {
        let mut joints = vec![
            ("hips", None, [0.0, 1.0, 0.0], NONE),
            ("spine", Some(0), [0.0, 1.2, 0.0], NONE),
            ("chest", Some(1), [0.0, 1.4, 0.0], NONE),
            ("head", Some(2), [0.0, 1.6, 0.0], NONE),
        ];
        for (side, sign) in [("l", 1.0), ("r", -1.0)] {
            let arm = joints.len();
            joints.push((
                ["upperarm.l", "upperarm.r"][usize::from(side == "r")],
                Some(2),
                [0.2 * sign, 1.4, 0.0],
                NONE,
            ));
            joints.push((
                ["lowerarm.l", "lowerarm.r"][usize::from(side == "r")],
                Some(arm),
                [0.5 * sign, 1.4, 0.0],
                NONE,
            ));
            joints.push((
                ["hand.l", "hand.r"][usize::from(side == "r")],
                Some(arm + 1),
                [0.8 * sign, 1.4, 0.0],
                NONE,
            ));
        }
        for (side, sign) in [("l", 1.0), ("r", -1.0)] {
            let leg = joints.len();
            joints.push((
                ["upperleg.l", "upperleg.r"][usize::from(side == "r")],
                Some(0),
                [0.1 * sign, 1.0, 0.0],
                NONE,
            ));
            joints.push((
                ["lowerleg.l", "lowerleg.r"][usize::from(side == "r")],
                Some(leg),
                [0.1 * sign, 0.5, 0.0],
                NONE,
            ));
            joints.push((
                ["foot.l", "foot.r"][usize::from(side == "r")],
                Some(leg + 1),
                [0.1 * sign, 0.0, 0.0],
                NONE,
            ));
        }
        body(&joints)
    }

    /// Another body: half as large again, its arms 45 degrees down, no joint between its
    /// hips and its chest, a bag on its back, every joint turned its own way at rest, the
    /// whole of it facing `facing` degrees round.
    fn other(facing: f32) -> Rig {
        let round = turn([0.0, 1.0, 0.0], facing);
        let odd = |at: usize| {
            times(&round, &turn(unit([1.0, 0.3 * at as f32, -0.5]).unwrap(), 25.0 + 20.0 * at as f32))
        };
        let down = 0.5f32.sqrt();
        let mut joints: Vec<(&str, Option<usize>, V3, Q)> = vec![
            ("Hips", None, [0.0, 1.5, 0.0], NONE),
            ("Spine", Some(0), [0.0, 1.9, 0.0], NONE),
            ("Head", Some(1), [0.0, 2.2, 0.0], NONE),
        ];
        for (names, sign) in
            [(["LeftArm", "LeftForeArm", "LeftHand"], 1.0), (["RightArm", "RightForeArm", "RightHand"], -1.0)]
        {
            let arm = joints.len();
            joints.push((names[0], Some(1), [0.2 * sign, 1.9, 0.0], NONE));
            joints.push((names[1], Some(arm), [(0.2 + 0.3 * down) * sign, 1.9 - 0.3 * down, 0.0], NONE));
            joints.push((names[2], Some(arm + 1), [(0.2 + 0.6 * down) * sign, 1.9 - 0.6 * down, 0.0], NONE));
        }
        for (names, sign) in
            [(["LeftUpLeg", "LeftLeg", "LeftFoot"], 1.0), (["RightUpLeg", "RightLeg", "RightFoot"], -1.0)]
        {
            let leg = joints.len();
            joints.push((names[0], Some(0), [0.1 * sign, 1.5, 0.0], NONE));
            joints.push((names[1], Some(leg), [0.1 * sign, 0.75, 0.0], NONE));
            joints.push((names[2], Some(leg + 1), [0.1 * sign, 0.0, 0.0], NONE));
        }
        joints.push(("Bag", Some(1), [0.0, 1.8, -0.2], NONE));
        for (at, joint) in joints.iter_mut().enumerate() {
            (joint.2, joint.3) = (turned(&round, joint.2), odd(at));
        }
        body(&joints)
    }

    /// A clip of two keys a second apart: each node's turn from none to `turns`, and the
    /// hips from their rest to `hips`.
    fn clip(rig: &Rig, turns: &[(&str, Q)], hips: V3) -> Clip {
        let node = |name: &str| rig.nodes.iter().position(|node| node.name == name).unwrap();
        let mut channels: Vec<Channel> = turns
            .iter()
            .map(|(name, to)| Channel {
                node: node(name),
                path: 1,
                how: How::Linear,
                times: vec![0.0, 1.0],
                values: NONE.into_iter().chain(*to).collect(),
            })
            .collect();
        let Local::Parts { t: rest, .. } = rig.nodes[0].rest else { unreachable!() };
        channels.push(Channel {
            node: 0,
            path: 0,
            how: How::Linear,
            times: vec![0.0, 1.0],
            values: rest.into_iter().chain(hips).collect(),
        });
        Clip { name: "move".into(), seconds: 1.0, loops: false, channels, travel: None, pace: 1.0 }
    }

    fn place_of(rig: &Rig, clip: &Clip, time: f32, name: &str) -> V3 {
        let node = rig.nodes.iter().position(|node| node.name == name).unwrap();
        at(&rig.pose(Some(clip), time), node)
    }

    fn close(a: V3, b: V3) -> bool {
        long(sub(a, b)) < 2e-4
    }

    /// The library's clip: a crouch forward, the back bent at two joints, the left arm let
    /// down, the left leg swung forward.
    fn moved(library: &Rig) -> Clip {
        let x = [1.0, 0.0, 0.0];
        let turns = [
            ("spine", turn(x, 10.0)),
            ("chest", turn(x, 10.0)),
            ("upperarm.l", turn([0.0, 0.0, 1.0], -90.0)),
            ("upperleg.l", turn(x, -30.0)),
            ("lowerleg.l", turn(x, 40.0)),
        ];
        clip(library, &turns, [0.0, 0.8, 0.1])
    }

    #[test]
    fn a_body_bound_in_another_pose_with_other_axes_is_posed_as_the_clip_s() {
        let (library, own) = (library(), other(0.0));
        let source = moved(&library);
        let fitted = own.fit((&own.roles(), false), (&library, &library.roles()), &source).unwrap();
        // The library at rest has its arms straight out: so has this body then, bound with
        // them down; and each bone of its limbs points as the clip's does after.
        let pairs = [
            (("upperarm.l", "lowerarm.l"), ("LeftArm", "LeftForeArm")),
            (("lowerarm.l", "hand.l"), ("LeftForeArm", "LeftHand")),
            (("lowerarm.r", "hand.r"), ("RightForeArm", "RightHand")),
            (("upperleg.l", "lowerleg.l"), ("LeftUpLeg", "LeftLeg")),
            (("lowerleg.l", "foot.l"), ("LeftLeg", "LeftFoot")),
            (("upperleg.r", "lowerleg.r"), ("RightUpLeg", "RightLeg")),
        ];
        for time in [0.0, 0.5, 1.0] {
            for ((from, to), (own_from, own_to)) in pairs {
                let theirs =
                    unit(sub(place_of(&library, &source, time, to), place_of(&library, &source, time, from)));
                let ours =
                    unit(sub(place_of(&own, &fitted, time, own_to), place_of(&own, &fitted, time, own_from)));
                assert!(
                    close(theirs.unwrap(), ours.unwrap()),
                    "{own_from} at {time}: {ours:?}, the clip's {theirs:?}"
                );
            }
        }
        let (arm, hand) = (place_of(&own, &fitted, 0.0, "LeftArm"), place_of(&own, &fitted, 0.0, "LeftHand"));
        assert!(close(sub(hand, arm), [0.6, 0.0, 0.0]), "{:?}", sub(hand, arm));
    }

    #[test]
    fn hips_and_feet_go_as_far_as_the_legs_are_longer_and_a_round_covers_as_much_more() {
        let (library, own) = (library(), other(0.0));
        let source = moved(&library);
        let fitted = own.fit((&own.roles(), false), (&library, &library.roles()), &source).unwrap();
        assert!((fitted.pace - 1.5).abs() < 1e-6, "{}", fitted.pace);
        assert_eq!((fitted.seconds, fitted.name.as_str()), (1.0, "move"));
        for time in [0.0, 0.25, 1.0] {
            for (theirs, ours, out) in
                [("hips", "Hips", 0.0), ("foot.l", "LeftFoot", 0.1), ("foot.r", "RightFoot", -0.1)]
            {
                // Both stand on the floor at 0, each leg `out` from the middle in both: as
                // far from under its own leg, and as high, by the legs' ratio.
                let there = place_of(&library, &source, time, theirs);
                let here = place_of(&own, &fitted, time, ours);
                let wanted = [out + (there[0] - out) * 1.5, there[1] * 1.5, there[2] * 1.5];
                assert!(close(here, wanted), "{ours} at {time}: {here:?}, the clip's {there:?}");
            }
        }
        // A body facing the other way goes its own way forward.
        let turned = other(180.0);
        let fitted = turned.fit((&turned.roles(), false), (&library, &library.roles()), &source).unwrap();
        assert!(close(place_of(&turned, &fitted, 1.0, "Hips"), [0.0, 1.2, -0.15]));
        let foot = place_of(&library, &source, 1.0, "foot.l");
        let ours = place_of(&turned, &fitted, 1.0, "LeftFoot");
        assert!(close(ours, [-0.1 - (foot[0] - 0.1) * 1.5, foot[1] * 1.5, -foot[2] * 1.5]), "{ours:?}");
    }

    #[test]
    fn a_joint_the_body_has_not_is_passed_over_and_one_only_it_has_keeps_its_rest() {
        let (library, own) = (library(), other(0.0));
        let source = moved(&library);
        let fitted = own.fit((&own.roles(), false), (&library, &library.roles()), &source).unwrap();
        // The library bends its back at two joints, this body has one: it is turned as the
        // upper of the two is in the model, so the head is carried as far over.
        let node = |rig: &Rig, name: &str| rig.nodes.iter().position(|node| node.name == name).unwrap();
        let turn_of = |rig: &Rig, clip: &Clip, name: &str| {
            let locals = rig.locals(Some((clip, 1.0)));
            let (now, rest) = (rig.turns(&locals), rig.turns(&rig.locals(None)));
            times(&now[node(rig, name)], &undo(&rest[node(rig, name)]))
        };
        let (theirs, ours) = (turn_of(&library, &source, "chest"), turn_of(&own, &fitted, "Spine"));
        let same: f32 = theirs.iter().zip(&ours).map(|(a, b)| a * b).sum();
        assert!(same.abs() > 0.99999, "{ours:?}, the clip's {theirs:?}");
        // The bag is no joint of the library's: no channel moves it.
        let bag = node(&own, "Bag");
        assert!(fitted.channels.iter().all(|channel| channel.node != bag));
        // A clip that moves nothing the roles bind is not carried over.
        let mut none = source.clone();
        none.channels.clear();
        assert_eq!(own.fit((&own.roles(), false), (&library, &library.roles()), &none), None);
    }

    #[test]
    fn a_twist_bone_takes_its_part_of_the_roll_and_hands_are_put_where_the_clip_s_are_when_asked() {
        let library = library();
        // The Unreal names, the library's size, a twist bone half along the left lower arm.
        let mut joints: Vec<(&str, Option<usize>, V3, Q)> = Vec::new();
        let names = [
            "pelvis",
            "spine_01",
            "spine_02",
            "head",
            "upperarm_l",
            "lowerarm_l",
            "hand_l",
            "upperarm_r",
            "lowerarm_r",
            "hand_r",
            "thigh_l",
            "calf_l",
            "foot_l",
            "thigh_r",
            "calf_r",
            "foot_r",
        ];
        let rest = library.pose(None, 0.0);
        for (node, name) in names.iter().enumerate() {
            joints.push((name, library.nodes[node].parent, at(&rest, node), turn([0.0, 0.0, 1.0], 30.0)));
        }
        joints.push(("lowerarm_twist_01_l", Some(5), [0.65, 1.4, 0.0], NONE));
        let own = body(&joints);
        let roles = own.roles();
        assert_eq!(roles.twists, [(16, 0, true)]);
        // The hand rolled 60 degrees about the arm: the twist bone rolls 30 about it.
        let roll = clip(&library, &[("hand.l", turn([1.0, 0.0, 0.0], 60.0))], [0.0, 1.0, 0.0]);
        let fitted = own.fit((&roles, false), (&library, &library.roles()), &roll).unwrap();
        let locals = own.locals(Some((&fitted, 1.0)));
        let (now, still) = (own.turns(&locals), own.turns(&own.locals(None)));
        let rolled = times(&now[16], &undo(&still[16]));
        let half = turn([1.0, 0.0, 0.0], 30.0);
        let same: f32 = rolled.iter().zip(&half).map(|(a, b)| a * b).sum();
        assert!(same.abs() > 0.99999, "{rolled:?}");
        // Arms a third longer, the clip's arm let down: with `hands` the hand is as far
        // from its shoulder as the clip's, by the arms' lengths.
        let mut long_arms = joints.clone();
        (long_arms[5].2, long_arms[6].2) = ([0.6, 1.4, 0.0], [1.0, 1.4, 0.0]);
        long_arms.truncate(16);
        let own = body(&long_arms);
        let bent =
            [("upperarm.l", turn([0.0, 0.0, 1.0], -60.0)), ("lowerarm.l", turn([0.0, 1.0, 0.0], -70.0))];
        let bent = clip(&library, &bent, [0.0, 1.0, 0.0]);
        let fitted = own.fit((&own.roles(), true), (&library, &library.roles()), &bent).unwrap();
        let reach = |rig: &Rig, clip: &Clip, names: [&str; 2]| {
            sub(place_of(rig, clip, 1.0, names[1]), place_of(rig, clip, 1.0, names[0]))
        };
        let (theirs, ours) = (
            reach(&library, &bent, ["upperarm.l", "hand.l"]),
            reach(&own, &fitted, ["upperarm_l", "hand_l"]),
        );
        assert!(close(ours, scaled(theirs, 0.8 / 0.6)), "{ours:?}, the clip's {theirs:?}");
    }
}
