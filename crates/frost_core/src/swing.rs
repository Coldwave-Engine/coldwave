//! What hangs, swings: hair, ears, tails, capes, a gun's sling, a belly. A `Swing` names the
//! joints of a skinned model where chains begin; every joint under one lags behind the body,
//! swings past, settles, lifts in a jump, blows in the wind and goes through neither the body
//! nor the ground.
//!
//! Drawing alone: the component is read and nothing is written, so the world, its checksum, a
//! recording and what a script reads of a joint are as they were. This file is the sums: a
//! [`Swings`] is planned once from a model's joints, and a [`Swung`] is one thing's, kept
//! beside the picture and stepped with the game. What it gives is a turn for each joint, laid
//! over whatever the thing's clips show, so no bone is ever longer or shorter than it was.
//!
//! Each joint is a bead with a velocity. A step has a few small ones ([`FINE`]): a spring
//! pulls the bead to where the clip has it (`stiff` times a second at a chain's tip, faster
//! the nearer its root, which bends a chain in one curve however many joints it is cut
//! into), gravity and the air push it, worked out at the end of the small step so that no
//! number blows up; then each bead is put back on its bone's length, out of what `hold`
//! names and over the ground, and beads of a cloth that lie beside each other are drawn
//! together again. Only `+ - * /`, square roots and `libm`'s sine.

use crate::math::sin;
use crate::{quat, Mat4, Place, Schema, Value, Wind};

/// The component's name.
pub const SWING: &str = "Swing";

/// The `Swing` component: declared in a 3D game whose texts name it.
pub fn swing_schema() -> Schema {
    Schema::new(SWING)
        .field("joints", Value::Str(String::new()))
        .field("stiff", Value::F32(3.0))
        .field("damp", Value::F32(0.3))
        .field("heavy", Value::F32(1.0))
        .field("cloth", Value::Bool(false))
        .field("hold", Value::Str(String::new()))
        .entity("of", "")
}

/// The joints a `Swing.joints` names, parted by commas.
pub fn swing_joints(text: &str) -> impl Iterator<Item = &str> {
    text.split(',').map(str::trim).filter(|name| !name.is_empty())
}

/// What a `Swing.hold` names: each joint and its radius, `"chest 0.25, head 0.2"`. An entry
/// that is not a joint and a radius is given back as the error.
pub fn swing_holds(text: &str) -> impl Iterator<Item = Result<(&str, f32), &str>> {
    swing_joints(text).map(|entry| {
        let (joint, radius) = entry.rsplit_once(char::is_whitespace).ok_or(entry)?;
        match radius.parse::<f32>() {
            Ok(radius) if radius > 0.0 && radius.is_finite() => Ok((joint.trim(), radius)),
            _ => Err(entry),
        }
    })
}

/// Small steps in a step of a thing seen near; one far off takes one.
const FINE: u32 = 2;

/// How often a cloth's beads are drawn together in a small step.
const DRAWN: usize = 3;

/// How much of its width a cloth gathers to, and no less.
const GATHERS: f32 = 0.8;

/// How fast what falls gains speed, metres a second a second.
const GRAVITY: f32 = 9.81;

/// How soon air going by takes a bead along, a second.
const AIR: f32 = 2.0;

/// Moved farther than this in a step (metres), or turned more than a quarter, a thing was put
/// there: what swings goes with it as it is, and nothing whips.
const PUT: f64 = 1.0;

/// How much sharper than its clip has it a chain may fold at a joint, of a cosine: a straight
/// one by 60 degrees.
const FOLDS: f32 = 0.5;

/// The same of a chain's first bone and the way right against its clip's: it lifts to ten
/// degrees past square to that, so a skirt flies up and never turns inside out.
const LIFTS: f32 = 0.17;

/// A thing all of whose beads moved less than this in a step (metres) is still.
const STILL: f32 = 1e-5;

type V = [f32; 3];
type Turn = [f32; 4];

const NO_TURN: Turn = [0.0, 0.0, 0.0, 1.0];

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn times(a: V, by: f32) -> V {
    a.map(|n| n * by)
}

fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn long(a: V) -> f32 {
    dot(a, a).sqrt()
}

/// `a` made one long, or `or` for one with no direction.
fn unit(a: V, or: V) -> V {
    let length = long(a);
    match length > 1e-9 {
        true => times(a, 1.0 / length),
        false => or,
    }
}

fn product([ax, ay, az, aw]: Turn, [bx, by, bz, bw]: Turn) -> Turn {
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// `v` turned by the unit quaternion `q`.
fn turned(q: Turn, v: V) -> V {
    let axis = [q[0], q[1], q[2]];
    let twice = times(cross(axis, v), 2.0);
    add(add(v, times(twice, q[3])), cross(axis, twice))
}

fn unit_turn(q: Turn) -> Turn {
    let length = q.iter().map(|n| n * n).sum::<f32>().sqrt();
    match length > 1e-9 {
        true => q.map(|n| n / length),
        false => NO_TURN,
    }
}

/// A direction square to `a`.
fn square(a: V) -> V {
    let to = if a[0].abs() < 0.7 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    unit(cross(a, to), [0.0, 0.0, 1.0])
}

/// The shortest turn from the direction `a` to `b`, both one long; about `round` where they
/// are opposite, which every axis square to them does as well.
fn arc(a: V, b: V, round: V) -> Turn {
    let along = dot(a, b);
    if along < -0.9999 {
        return [round[0], round[1], round[2], 0.0];
    }
    let axis = cross(a, b);
    unit_turn([axis[0], axis[1], axis[2], 1.0 + along])
}

/// The part of a matrix that turns and scales, over `v`.
fn linear(m: &[f32; 16], v: V) -> V {
    std::array::from_fn(|r| m[r] * v[0] + m[4 + r] * v[1] + m[8 + r] * v[2])
}

fn spot(m: &[f32; 16]) -> V {
    [m[12], m[13], m[14]]
}

/// The rows of what undoes a matrix's [`linear`] part; no change for one flat to nothing.
fn undo(m: &[f32; 16]) -> [V; 3] {
    let column = |c: usize| [m[c * 4], m[c * 4 + 1], m[c * 4 + 2]];
    let (x, y, z) = (column(0), column(1), column(2));
    let volume = dot(x, cross(y, z));
    match volume.abs() > 1e-18 {
        true => [cross(y, z), cross(z, x), cross(x, y)].map(|row| times(row, 1.0 / volume)),
        false => [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    }
}

fn undone(rows: &[V; 3], v: V) -> V {
    rows.map(|row| dot(row, v))
}

/// A place's turn and scale as a matrix, and how large it makes a model: its scales' mean.
fn shape(place: &Place) -> ([f32; 16], f32) {
    let size = place.scale.iter().map(|n| n.abs()).sum::<f64>() / 3.0;
    (Mat4::of(&Place { at: [0.0; 3], ..*place }).0, size as f32)
}

/// One `Swing` of a thing as its model's nodes: where its chains begin, whether they are a
/// cloth, and what it holds (a node and its radius).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SwingPart {
    /// The nodes its chains begin at, in the order written.
    pub roots: Vec<usize>,
    /// Whether chains beside each other hold each other.
    pub cloth: bool,
    /// What nothing passes through: capsules from each node to the node above it.
    pub hold: Vec<(usize, f32)>,
}

/// How one `Swing` swings now: its numbers, which may change as it plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwingFeel {
    /// Swings a second at a chain's tip.
    pub stiff: f32,
    /// 0 swings on, 1 comes back without passing.
    pub damp: f32,
    /// Times gravity.
    pub heavy: f32,
}

impl SwingFeel {
    /// Its numbers within what the sums take.
    fn tame(self) -> Self {
        let within = |n: f32, low: f32, high: f32| if n.is_finite() { n.clamp(low, high) } else { 0.0 };
        Self {
            stiff: within(self.stiff, 0.0, 60.0),
            damp: within(self.damp, 0.0, 10.0),
            heavy: within(self.heavy, -20.0, 20.0),
        }
    }

    /// How fast the spring of a bead turns (radians a second): `stiff` at its chain's tip,
    /// and the faster the nearer the root, so that an even pull bends the chain in an even curve.
    fn spring(&self, bead: &Bead) -> f32 {
        std::f32::consts::TAU * self.stiff / bead.along.max(0.1)
    }
}

/// One bead: a joint, or the end of a chain's last joint, which only turns that joint.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bead {
    node: usize,
    /// The bead it hangs from; None for one that stays where the clip has it.
    up: Option<usize>,
    /// The first of the beads that hang from it, and how many.
    first: usize,
    kids: usize,
    /// The `Swing` it moves by.
    part: usize,
    /// The end of the joint's bone, in the joint's own frame, for a chain's end.
    tip: Option<V>,
    /// In the very place of the one it hangs from: it goes with it.
    stuck: bool,
    /// How far down its chain it is (0 to 1), and that chain's length at rest in the model.
    along: f32,
    chain: f32,
    /// The beads beside it in a cloth, itself where there is none.
    beside: Option<(usize, usize)>,
}

impl Bead {
    fn below(&self) -> std::ops::Range<usize> {
        self.first..self.first + self.kids
    }
}

/// The chains of one thing, planned from its model at rest: see the top of this file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Swings {
    /// Every bead after the one it hangs from.
    beads: Vec<Bead>,
    /// The beads of a cloth that hold each other.
    pairs: Vec<(usize, usize)>,
    /// Each part's capsules: a node, the node above it, a radius.
    holds: Vec<Vec<(usize, usize, f32)>>,
}

impl Swings {
    /// Plans the chains of `parts` in a model whose nodes are under `ups` and stand as `rest`
    /// at rest; `skinned` says which of them bend a skin. A chain that begins under another
    /// goes on with its own numbers from there.
    pub fn plan(
        parts: &[SwingPart],
        ups: &[Option<usize>],
        rest: &[[f32; 16]],
        skinned: impl Fn(usize) -> bool,
    ) -> Self {
        let begins = |node: usize| parts.iter().position(|part| part.roots.contains(&node));
        let mut below: Vec<Vec<usize>> = vec![Vec::new(); ups.len()];
        for (node, up) in ups.iter().enumerate() {
            if let Some(up) = up {
                below[*up].push(node);
            }
        }
        let within = |node: usize| {
            std::iter::successors(ups[node], |up| ups[*up]).take(ups.len()).any(|up| begins(up).is_some())
        };
        let mut beads: Vec<Bead> = Vec::new();
        // How far each bead is from its chain's root, and from the farthest end below it.
        let mut run: Vec<(f32, f32)> = Vec::new();
        let roots = parts.iter().enumerate().flat_map(|(at, part)| part.roots.iter().map(move |r| (at, *r)));
        for (part, root) in roots {
            if within(root) || beads.iter().any(|bead| bead.node == root) {
                continue;
            }
            let bead = |node, up, part| Bead {
                node,
                up,
                first: 0,
                kids: 0,
                part,
                tip: None,
                stuck: false,
                along: 1.0,
                chain: 0.0,
                beside: None,
            };
            let mut at = beads.len();
            beads.push(bead(root, None, part));
            run.push((0.0, 0.0));
            while at < beads.len() {
                let Bead { node, up, tip, part, .. } = beads[at];
                beads[at].first = beads.len();
                if tip.is_none() {
                    // One that begins a chain hands its own numbers down.
                    let (part, from) = begins(node).map_or((part, run[at].0), |own| (own, 0.0));
                    for &child in &below[node] {
                        let length = long(sub(spot(&rest[child]), spot(&rest[node])));
                        beads.push(Bead { stuck: length < 1e-6, ..bead(child, Some(at), part) });
                        run.push((from + length, 0.0));
                    }
                    if below[node].is_empty() && skinned(node) {
                        let above = up.map(|up| beads[up].node).or(ups[node]);
                        let bone = above.map_or([0.0; 3], |up| sub(spot(&rest[node]), spot(&rest[up])));
                        let bone = if long(bone) < 1e-6 { [0.0, 0.1, 0.0] } else { bone };
                        let end = undone(&undo(&rest[node]), bone);
                        beads.push(Bead { tip: Some(end), ..bead(node, Some(at), part) });
                        run.push((from + long(bone), 0.0));
                    }
                }
                beads[at].kids = beads.len() - beads[at].first;
                at += 1;
            }
        }
        for at in (0..beads.len()).rev() {
            let (from, under) = run[at];
            beads[at].chain = from + under;
            if from + under > 0.0 {
                beads[at].along = from / (from + under);
            }
            // A chain that begins under another is no part of that one's length.
            let up = beads[at].up.filter(|up| beads[*up].up.is_none() || begins(beads[*up].node).is_none());
            if let Some(up) = up {
                run[up].1 = run[up].1.max(from + under - run[up].0);
            }
        }
        let above = |node: usize| ups[node].unwrap_or(node);
        let held = |part: &SwingPart| part.hold.iter().map(|&(at, r)| (at, above(at), r)).collect();
        let mut made = Self { beads, pairs: Vec::new(), holds: parts.iter().map(held).collect() };
        for part in parts.iter().filter(|part| part.cloth) {
            made.weave(&part.roots, rest);
        }
        made
    }

    /// The chains that begin at `roots`, each from its root to an end, in order.
    fn chains(&self, roots: &[usize]) -> Vec<Vec<usize>> {
        let mut chains = Vec::new();
        for root in roots {
            let begin = self.beads.iter().position(|bead| bead.node == *root);
            let mut open: Vec<Vec<usize>> = begin.map(|at| vec![at]).into_iter().collect();
            while let Some(chain) = open.pop() {
                let bead = self.beads[*chain.last().expect("a chain has its root")];
                let kids: Vec<usize> = bead.below().filter(|kid| !self.beads[*kid].stuck).collect();
                if kids.is_empty() {
                    chains.push(chain);
                    continue;
                }
                // The first is taken up next.
                open.extend(kids.iter().rev().map(|kid| chain.iter().chain([kid]).copied().collect()));
            }
        }
        chains
    }

    /// Has each chain hold the next, bead by bead and slantwise; the last the first too where
    /// they lie as near as neighbours do (a gown).
    fn weave(&mut self, roots: &[usize], rest: &[[f32; 16]]) {
        let chains = self.chains(roots);
        let count = chains.len();
        let apart = |a: usize, b: usize| {
            let at = |chain: &[usize]| spot(&rest[self.beads[chain[1.min(chain.len() - 1)]].node]);
            long(sub(at(&chains[a]), at(&chains[b])))
        };
        let gaps: f32 = (1..count).map(|at| apart(at - 1, at)).sum();
        let ring = count > 2 && apart(count - 1, 0) < 1.5 * gaps / (count - 1) as f32;
        let mut pairs = Vec::new();
        for at in 1..count + usize::from(ring) {
            let (a, b) = (&chains[at - 1], &chains[at % count]);
            for down in 0..a.len().min(b.len()) {
                pairs.push((a[down], b[down]));
                if a[down] != b[down] {
                    let known = |bead: usize| self.beads[bead].beside.unwrap_or((bead, bead));
                    let (before, after) = (known(a[down]).0, known(b[down]).1);
                    self.beads[a[down]].beside = Some((before, b[down]));
                    self.beads[b[down]].beside = Some((a[down], after));
                }
                if let (Some(&under_a), Some(&under_b)) = (a.get(down + 1), b.get(down + 1)) {
                    pairs.extend([(a[down], under_b), (under_a, b[down])]);
                }
            }
        }
        pairs.retain(|(a, b)| a != b && (self.beads[*a].up.is_some() || self.beads[*b].up.is_some()));
        self.pairs.extend(pairs);
    }

    /// Lays the turns of `swung`, `t` of the way from its last step but one to its last, over
    /// `nodes` (each in the model, as the thing's clips have them).
    pub fn lay(&self, swung: &Swung, t: f32, nodes: &mut [[f32; 16]]) {
        let was: Vec<V> = self.beads.iter().map(|bead| spot(&nodes[bead.node])).collect();
        let mut at = was.clone();
        for (i, bead) in self.beads.iter().enumerate().filter(|(_, bead)| bead.tip.is_none()) {
            let (a, b) = (swung.was[i], swung.now[i]);
            let same = a.iter().zip(&b).map(|(a, b)| a * b).sum::<f32>() >= 0.0;
            let part = if same { 1.0 - t } else { t - 1.0 };
            let turn = unit_turn(std::array::from_fn(|n| a[n] * part + b[n] * t));
            for kid in bead.below() {
                at[kid] = add(at[i], turned(turn, sub(was[kid], was[i])));
            }
            let m = &mut nodes[bead.node];
            for column in 0..3 {
                let axis = turned(turn, [m[column * 4], m[column * 4 + 1], m[column * 4 + 2]]);
                m[column * 4..column * 4 + 3].copy_from_slice(&axis);
            }
            m[12..15].copy_from_slice(&at[i]);
        }
    }

    /// What each part holds: its own model's joints, and those of what it hangs from.
    fn held(&self, step: &SwingStep<'_>) -> Vec<Vec<SwingRod>> {
        let own = |&(at, up, radius): &(usize, usize, f32)| {
            SwingRod::new((step.place, step.nodes), (at, up), radius, step.place.at)
        };
        let worn = |part: usize| step.worn.get(part).into_iter().flatten().copied();
        let parts = self.holds.iter().enumerate();
        parts.map(|(part, holds)| holds.iter().map(own).chain(worn(part)).collect()).collect()
    }

    /// Where the clip has each bead, from where the thing is.
    fn targets(&self, step: &SwingStep<'_>) -> Vec<V> {
        let place = shape(step.place).0;
        let target = |bead: &Bead| {
            let node = &step.nodes[bead.node];
            linear(&place, bead.tip.map_or(spot(node), |tip| add(spot(node), linear(node, tip))))
        };
        self.beads.iter().map(target).collect()
    }
}

/// What a thing's chains are stepped by.
#[derive(Clone, Copy, Debug)]
pub struct SwingStep<'a> {
    /// Where the thing is.
    pub place: &'a Place,
    /// Its model's nodes, as its clips have them now.
    pub nodes: &'a [[f32; 16]],
    /// What each of its parts holds of the bodies it hangs from, beside its own joints.
    pub worn: &'a [Vec<SwingRod>],
    /// How each of its parts swings.
    pub feel: &'a [SwingFeel],
    /// The scene's wind, and the seconds the game has played.
    pub wind: (Wind, f32),
    /// The ground under it: its height and its up.
    pub ground: Option<(f32, V)>,
    /// How long the step is.
    pub seconds: f32,
    /// Whether it is far off, where one small step does.
    pub far: bool,
    /// Whether it was posed anew at once (a clip cut to another): no blow to what swings.
    pub cut: bool,
}

/// One thing's chains as they swing. Places are from where the thing is, in the world's axes.
#[derive(Clone, Debug, Default)]
pub struct Swung {
    at: Vec<V>,
    speed: Vec<V>,
    /// Where the clip had each bead at the last step.
    clip: Vec<V>,
    origin: [f64; 3],
    turn: quat::Quat,
    /// Each bead's turn over its clip's, in the model, at the last step but one and the last.
    was: Vec<Turn>,
    now: Vec<Turn>,
    /// What it swung by at the last step, what each part held, and whether nothing of it
    /// moved then.
    by: (Vec<SwingFeel>, Option<(f32, V)>),
    holds: Vec<Vec<SwingRod>>,
    still: bool,
    /// Begun, and not stepped yet.
    fresh: bool,
}

/// What the beads are kept within, worked out once a step.
struct Bounds<'a> {
    /// Each bead's bone's length, the most of the cosine between it and the way back up the
    /// bone above (how sharply a chain folds), and for a chain's first the way back up it.
    bones: Vec<(f32, f32, V)>,
    /// Each pair's distance.
    apart: Vec<f32>,
    /// What each part holds.
    holds: &'a [Vec<SwingRod>],
    ground: Option<(f32, V)>,
}

/// A capsule nothing enters: an end, the way to the other and what makes that one long twice
/// over, the radius. It is from where what swings is, in the world's axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwingRod {
    end: V,
    along: V,
    over: f32,
    radius: f32,
}

impl SwingRod {
    /// The rod from a node of the body at `place` to another, `radius` thick in its model's
    /// metres, as what swings at `from` meets it. `nodes` are the body's as it is posed.
    pub fn new(
        (place, nodes): (&Place, &[[f32; 16]]),
        (end, other): (usize, usize),
        radius: f32,
        from: [f64; 3],
    ) -> Self {
        let (turned, size) = shape(place);
        let away: V = std::array::from_fn(|axis| (place.at[axis] - from[axis]) as f32);
        let [end, other] = [end, other].map(|node| add(linear(&turned, spot(&nodes[node])), away));
        let along = sub(other, end);
        Self { end, along, over: 1.0 / dot(along, along).max(1e-12), radius: radius * size }
    }

    /// Whether it is where `other` is, to what is [`STILL`].
    fn stays(&self, other: &Self) -> bool {
        let ends = |rod: &Self| [rod.end, add(rod.end, rod.along)];
        let moved = ends(self).into_iter().zip(ends(other)).map(|(a, b)| long(sub(a, b)));
        self.radius == other.radius && moved.fold(0.0, f32::max) < STILL
    }

    /// The nearest place on its axis to `on`.
    fn nearest(&self, on: V) -> V {
        let part = (dot(sub(on, self.end), self.along) * self.over).clamp(0.0, 1.0);
        add(self.end, times(self.along, part))
    }

    /// Which of `rods` come within `reach` of `on`, a bit for each (the last for all past it).
    fn near(rods: &[Self], on: V, reach: f32) -> u64 {
        let near = |rod: &Self| long(sub(on, rod.nearest(on))) < rod.radius + reach;
        rods.iter().enumerate().filter(|(_, rod)| near(rod)).fold(0, |bits, (at, _)| bits | Self::bit(at))
    }

    fn bit(at: usize) -> u64 {
        1 << at.min(63)
    }

    /// Those of `rods` that `bits` says are near.
    fn of(rods: &[Self], bits: u64) -> impl Iterator<Item = &Self> {
        let some = if bits == 0 { &rods[..0] } else { rods };
        some.iter().enumerate().filter(move |(at, _)| bits & Self::bit(*at) != 0).map(|(_, rod)| rod)
    }
}

impl Swung {
    /// Chains at rest on a thing as it stands: hung and settled, so nothing falls at first.
    pub fn begin(swings: &Swings, step: &SwingStep<'_>) -> Self {
        let clip = swings.targets(step);
        let count = swings.beads.len();
        let mut new = Self {
            at: clip.clone(),
            speed: vec![[0.0; 3]; count],
            clip,
            origin: step.place.at,
            turn: step.place.turn,
            was: Vec::new(),
            now: vec![NO_TURN; count],
            by: (Vec::new(), None),
            holds: swings.held(step),
            still: false,
            fresh: true,
        };
        let holds = std::mem::take(&mut new.holds);
        let bounds = new.bounds(swings, step, &holds);
        // Hung as gravity alone would have it, then half a second with as much damping as
        // stops it soonest and no wind, which comes up by itself.
        let size = shape(step.place).1;
        for (at, bead) in swings.beads.iter().enumerate().filter(|(_, bead)| bead.up.is_some()) {
            let feel = step.feel[bead.part].tame();
            let most = 2.0 * bead.chain * size;
            let fall = GRAVITY * feel.heavy / feel.spring(bead).powi(2).max(1e-6);
            new.at[at][1] -= fall.clamp(-most, most);
        }
        for _ in 0..12 {
            bounds.keep(swings, (&new.clip, &new.clip), &mut new.at);
        }
        let calm: Vec<SwingFeel> = step.feel.iter().map(|feel| SwingFeel { damp: 1.0, ..*feel }).collect();
        let calm = SwingStep { feel: &calm, wind: (Wind::default(), 0.0), ..*step };
        let from = new.clip.clone();
        for _ in 0..30 {
            new.small(swings, &calm, &bounds, &from, (1.0, 1.0 / 60.0));
        }
        new.holds = holds;
        new.speed.fill([0.0; 3]);
        new.turns(swings, step.place);
        new.was.clone_from(&new.now);
        new
    }

    /// Whether a picture at any part of the last step is the same.
    pub fn is_still(&self) -> bool {
        self.was == self.now
    }

    /// Takes the chains along to where the thing was put and posed, as they are: nothing of
    /// the way there is felt.
    pub fn put(&mut self, swings: &Swings, step: &SwingStep<'_>) {
        let place = step.place;
        let back = [-self.turn[0], -self.turn[1], -self.turn[2], self.turn[3]];
        let by = quat::unit(quat::mul(place.turn, back)).map(|n| n as f32);
        for v in self.at.iter_mut().chain(&mut self.speed).chain(&mut self.clip) {
            *v = turned(by, *v);
        }
        (self.origin, self.turn) = (place.at, place.turn);
        let carried = std::mem::replace(&mut self.clip, swings.targets(step));
        for (at, (clip, carried)) in self.at.iter_mut().zip(self.clip.iter().zip(&carried)) {
            *at = add(*at, sub(*clip, *carried));
        }
    }

    /// Steps the chains to where the thing is now. Whether any turned: at rest, none does.
    pub fn step(&mut self, swings: &Swings, step: &SwingStep<'_>) -> bool {
        let went: [f64; 3] = std::array::from_fn(|axis| step.place.at[axis] - self.origin[axis]);
        let spun = self.turn.iter().zip(&step.place.turn).map(|(a, b)| a * b).sum::<f64>();
        if step.cut
            || went.iter().map(|n| n * n).sum::<f64>() > PUT * PUT
            || spun.abs() < std::f64::consts::FRAC_1_SQRT_2
        {
            self.put(swings, step);
            self.was.clone_from(&self.now);
            self.still = false;
            return true;
        }
        let back = went.map(|n| -n as f32);
        for v in self.at.iter_mut().chain(&mut self.clip) {
            *v = add(*v, back);
        }
        (self.origin, self.turn) = (step.place.at, step.place.turn);
        let from = std::mem::replace(&mut self.clip, swings.targets(step));
        let seconds = step.seconds.max(1e-4);
        if std::mem::replace(&mut self.fresh, false) {
            // Begun on a thing that was already going: it goes along.
            for (at, from) in from.iter().enumerate() {
                self.speed[at] = times(sub(self.clip[at], *from), 1.0 / seconds);
            }
        }
        self.was.clone_from(&self.now);
        let same = |a: &[V], b: &[V]| a.iter().zip(b).all(|(a, b)| long(sub(*a, *b)) < STILL);
        let holds = swings.held(step);
        let stays = |(a, b): (&Vec<SwingRod>, &Vec<SwingRod>)| {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.stays(b))
        };
        let held = same(&from, &self.clip) && holds.iter().zip(&self.holds).all(stays);
        let calm = step.wind.0.strength() == 0.0;
        if self.still && held && calm && step.feel == self.by.0 && step.ground == self.by.1 {
            return false;
        }
        self.by.0.clear();
        self.by.0.extend_from_slice(step.feel);
        self.by.1 = step.ground;
        let bounds = self.bounds(swings, step, &holds);
        let before = self.at.clone();
        let count = if step.far { 1 } else { FINE };
        for part in 1..=count {
            self.small(swings, step, &bounds, &from, (part as f32 / count as f32, seconds / count as f32));
        }
        self.holds = holds;
        self.still = held && same(&before, &self.at);
        self.turns(swings, step.place);
        true
    }

    fn bounds<'a>(&self, swings: &Swings, step: &SwingStep<'_>, holds: &'a [Vec<SwingRod>]) -> Bounds<'a> {
        let way = |a: usize, b: usize| sub(self.clip[b], self.clip[a]);
        let bone = |(at, bead): (usize, &Bead)| {
            let up = bead.up.unwrap_or(at);
            let above = swings.beads[up].up.unwrap_or(up);
            let (bone, back) = (way(up, at), way(up, above));
            let (way, back) = (unit(bone, [0.0; 3]), unit(back, [0.0; 3]));
            match swings.beads[up].up {
                Some(_) => (long(bone), dot(way, back) + FOLDS, [0.0; 3]),
                None => (long(bone), LIFTS, times(way, -1.0)),
            }
        };
        Bounds {
            bones: swings.beads.iter().enumerate().map(bone).collect(),
            apart: swings.pairs.iter().map(|(a, b)| long(way(*a, *b))).collect(),
            holds,
            ground: step.ground.map(|(height, up)| ((f64::from(height) - step.place.at[1]) as f32, up)),
        }
    }

    /// One small step of `seconds`, at whose end the clip has gone `part` of the way from
    /// `from` to where it is now.
    fn small(
        &mut self,
        swings: &Swings,
        step: &SwingStep<'_>,
        bounds: &Bounds,
        from: &[V],
        (part, seconds): (f32, f32),
    ) {
        let size = shape(step.place).1;
        let ways: Vec<V> = from.iter().zip(&self.clip).map(|(a, b)| sub(*b, *a)).collect();
        let clip: Vec<V> = from.iter().zip(&ways).map(|(a, way)| add(*a, times(*way, part))).collect();
        let before = self.at.clone();
        for (at, bead) in swings.beads.iter().enumerate() {
            if bead.up.is_none() {
                self.at[at] = clip[at];
                continue;
            }
            let feel = step.feel[bead.part].tame();
            let goes = times(ways[at], 1.0 / step.seconds.max(1e-4));
            let pull = feel.spring(bead).powi(2);
            // A chain with no spring is slowed as the pendulum it is.
            let hangs = GRAVITY * feel.heavy.abs() / (bead.chain * size).max(1e-3);
            let slows = 2.0 * feel.damp * (pull + hangs).sqrt();
            let mut push = add(times(sub(clip[at], self.at[at]), pull), times(goes, slows));
            push = add(push, times(self.air(at, bead, step, goes), AIR));
            push[1] -= GRAVITY * feel.heavy;
            // Worked out at the step's end: what pulls hard only stops sooner.
            let over = 1.0 + seconds * (slows + AIR) + seconds * seconds * pull;
            let speed = times(add(self.speed[at], times(push, seconds)), 1.0 / over);
            self.at[at] = add(self.at[at], times(speed, seconds));
        }
        bounds.keep(swings, (&clip, &before), &mut self.at);
        for (at, speed) in self.speed.iter_mut().enumerate() {
            *speed = times(sub(self.at[at], before[at]), 1.0 / seconds);
        }
    }

    /// The air at a bead: the wind there, and a flutter across it.
    fn air(&self, at: usize, bead: &Bead, step: &SwingStep<'_>, goes: V) -> V {
        let (wind, clock) = &step.wind;
        let spot = |axis: usize| (self.origin[axis] + f64::from(self.at[at][axis])) as f32;
        let [x, z] = if wind.strength() > 0.0 { wind.at([spot(0), spot(2)], *clock) } else { [0.0; 2] };
        let past = sub([x, 0.0, z], goes);
        let down = bead.up.map_or([0.0; 3], |up| unit(sub(self.at[at], self.at[up]), [0.0; 3]));
        // As hard as the air goes by, and not at all along what already trails in it.
        // Its mirror image (an odd number of scales below 0) flutters as a mirror shows it.
        let hand = step.place.scale.iter().map(|n| n.signum()).product::<f64>();
        let across = times(cross(past, down), hand as f32);
        let wave = 9.0 * clock - 4.0 * bead.along + 5.0 * dot(self.at[at], unit(across, [0.0; 3]));
        add([x, 0.0, z], times(across, 0.3 * sin(f64::from(wave)) as f32))
    }

    /// Each bead's turn over its clip's, in the model: that of the one it hangs from, then the
    /// shortest one that points it at what hangs from it, and in a cloth its sides where they are.
    fn turns(&mut self, swings: &Swings, place: &Place) {
        let undo = undo(&shape(place).0);
        for (at, bead) in swings.beads.iter().enumerate() {
            let above = bead.up.map_or(NO_TURN, |up| self.now[up]);
            let way = |of: &[V]| {
                let hangs = bead.below().filter(|kid| !swings.beads[*kid].stuck);
                hangs.fold([0.0; 3], |sum, kid| add(sum, unit(undone(&undo, sub(of[kid], of[at])), [0.0; 3])))
            };
            let (clip, now) = (way(&self.clip), way(&self.at));
            if long(clip) < 1e-6 || long(now) < 1e-6 {
                self.now[at] = above;
                continue;
            }
            let now = unit(now, [0.0; 3]);
            let clip = turned(above, unit(clip, [0.0; 3]));
            let mut turn = product(arc(clip, now, square(clip)), above);
            if let Some((a, b)) = bead.beside {
                let across = |v: V| sub(v, times(now, dot(v, now)));
                let clip = across(turned(turn, undone(&undo, sub(self.clip[b], self.clip[a]))));
                let real = across(undone(&undo, sub(self.at[b], self.at[a])));
                if long(clip) > 1e-6 && long(real) > 1e-6 {
                    turn = product(arc(unit(clip, [0.0; 3]), unit(real, [0.0; 3]), now), turn);
                }
            }
            self.now[at] = unit_turn(turn);
        }
    }
}

impl Bounds<'_> {
    /// Puts the beads `at` within them: a cloth's drawn together, then every bead from the
    /// root down on its bone's length, out of what is held and over the ground. `clip` is where
    /// the clip has them, `before` where they were.
    fn keep(&self, swings: &Swings, (clip, before): (&[V], &[V]), at: &mut [V]) {
        let rounds = if swings.pairs.is_empty() { 1 } else { DRAWN };
        // What is farther than its bone, or its neighbour, is not come to in one small step.
        let rods = |bead: usize| self.holds[swings.beads[bead].part].as_slice();
        let near: Vec<u64> =
            (0..at.len()).map(|bead| SwingRod::near(rods(bead), at[bead], self.bones[bead].0)).collect();
        let middle = |a: V, b: V| times(add(a, b), 0.5);
        let across = swings.pairs.iter().zip(&self.apart);
        let across = across.map(|(&(a, b), &apart)| SwingRod::near(rods(b), middle(at[a], at[b]), apart));
        let between: Vec<u64> = across.collect();
        for _ in 0..rounds {
            for ((&(a, b), &apart), &near) in swings.pairs.iter().zip(&self.apart).zip(&between) {
                let moves = [a, b].map(|bead| swings.beads[bead].up.is_some());
                let share = if moves[0] && moves[1] { 0.5 } else { 1.0 };
                let mut shift = |by: [V; 2]| {
                    for ((bead, by), _) in [a, b].into_iter().zip(by).zip(moves).filter(|(_, moves)| *moves) {
                        at[bead] = add(at[bead], by);
                    }
                    (at[a], at[b])
                };
                let (mut one, mut other) = shift([[0.0; 3]; 2]);
                // What is held is kept out between two chains too: a leg is thinner than that.
                for rod in SwingRod::of(rods(b), near) {
                    let on = middle(one, other);
                    let out = sub(on, rod.nearest(on));
                    let far = long(out).max(1e-6);
                    if far < rod.radius {
                        (one, other) = shift([times(out, 2.0 * share * (rod.radius - far) / far); 2]);
                    }
                }
                let way = sub(other, one);
                // Cloth gathers, and does not stretch.
                let now = long(way).max(1e-9);
                let by = times(way, share * (now - now.clamp(apart * GATHERS, apart)) / now);
                shift([by, times(by, -1.0)]);
            }
            for (up, bead) in swings.beads.iter().enumerate() {
                for kid in bead.below() {
                    at[kid] = match swings.beads[kid].stuck {
                        true => at[up],
                        false => self.within(swings, (up, kid), near[kid], (before, at)),
                    };
                }
                if bead.kids > 1 {
                    // One joint turns all that hang from it as one.
                    let way = |of: &[V]| {
                        bead.below().fold([0.0; 3], |sum, kid| add(sum, unit(sub(of[kid], of[up]), [0.0; 3])))
                    };
                    let [clip_way, way] = [clip, &*at].map(|of| unit(way(of), [0.0, 1.0, 0.0]));
                    let turn = arc(clip_way, way, square(clip_way));
                    for kid in bead.below() {
                        at[kid] = add(at[up], turned(turn, sub(clip[kid], clip[up])));
                    }
                }
            }
        }
    }

    /// Where the bead `kid` is, on its bone from `up`, out of what its part holds and over the
    /// ground: the bone is turned as little as does it.
    fn within(&self, swings: &Swings, (up, kid): (usize, usize), near: u64, (before, at): (&[V], &[V])) -> V {
        let (from, (bone, folds, back)) = (at[up], self.bones[kid]);
        let bone = bone.max(1e-6);
        let was = unit(sub(before[kid], before[up]), [0.0, -1.0, 0.0]);
        let mut way = unit(sub(at[kid], from), was);
        for _ in 0..12 {
            let before = way;
            let back = swings.beads[up].up.map_or(back, |above| unit(sub(at[above], from), [0.0; 3]));
            way = off(way, back, folds, was);
            for rod in SwingRod::of(&self.holds[swings.beads[kid].part], near) {
                let middle = sub(rod.nearest(add(from, times(way, bone))), from);
                let far = long(middle).max(1e-6);
                let most = (far * far + bone * bone - rod.radius * rod.radius) / (2.0 * far * bone);
                way = off(way, times(middle, 1.0 / far), most, was);
            }
            if let Some((height, up)) = self.ground {
                let over = dot(sub(from, [0.0, height, 0.0]), up);
                way = off(way, times(up, -1.0), over / bone, was);
            }
            if way == before {
                break;
            }
        }
        add(from, times(way, bone))
    }
}

/// The direction `way`, turned away from `middle` until their cosine is `most` at most. What
/// lies on something rubs on it: it leans to where it `was`, and so stays on the side it is on
/// where both are as near.
fn off(way: V, middle: V, most: f32, was: V) -> V {
    let near = dot(way, middle);
    if near <= most {
        return way;
    }
    let most = most.max(-1.0);
    let across = |v: V| sub(v, times(middle, dot(v, middle)));
    let leans = add(across(way), times(across(was), 0.5));
    let side = unit(leans, square(middle));
    add(times(middle, most), times(side, (1.0 - most * most).sqrt()))
}

#[cfg(test)]
#[path = "swing_tests.rs"]
mod tests;
