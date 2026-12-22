//! A glTF file's nodes, skins and clips: what a picture of one model posed at a moment of
//! one of its clips needs (`assets.picture`). The cook places every mesh at rest and keeps
//! no node; this reads the nodes again beside it, with each mesh the cook placed in the
//! cook's order ([`Rig::drawn`]), so a cooked mesh can be moved from its rest to a pose.
//!
//! A clip is a glTF animation of nodes' translation, rotation and scale (step, linear or
//! cubic), its length the last key of any of its channels. Morph weights are not read
//! (said in [`Rig::left_out`]). The cook keeps a model's rig in it (`mesh.rs`), so a
//! player, which reads no glTF, poses a game's `Mesh` by its `Pose` with the same code.
//!
//! Every pose is worked out with `+ - * /` and square roots alone, which IEEE 754 makes the
//! same bits on every machine and in a browser: a turn between two keys is the two
//! quaternions mixed and made one long again (nlerp), not an arc (slerp, which needs a
//! sine and an arc cosine the C libraries round their own ways). Keys a quarter turn
//! apart or nearer differ from the arc by under a degree midway.

#[cfg(feature = "cook")]
use serde_json::Value;

#[cfg(feature = "cook")]
use crate::gltf::{self, list};

/// The files beside a glTF its buffers need, by their URIs.
#[cfg(feature = "cook")]
pub use crate::gltf::buffer_files;

mod mix;
mod retarget;
mod travel;
pub use mix::{add, change, fade, lay};
pub use travel::Travel;

/// A model's nodes and what moves them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rig {
    /// Every node of the file, by its index.
    pub nodes: Vec<Node>,
    /// Each mesh the cook placed, in its order: the node that draws it and that node's skin.
    pub drawn: Vec<Drawn>,
    /// The file's skins, by index.
    pub skins: Vec<Skin>,
    /// The file's animations, by index.
    pub clips: Vec<Clip>,
    /// What was in the file and is not read here, one sentence each.
    pub left_out: Vec<String>,
}

/// One node: its name (`node N` when it has none), the node it is under, and how it is
/// placed under it at rest.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// Its name.
    pub name: String,
    /// The node it is a child of.
    pub parent: Option<usize>,
    /// How it is placed under that node at rest.
    pub rest: Local,
}

/// How a node is placed under its parent: a matrix as written (which no clip moves), or
/// a translation, a rotation (a quaternion, x y z w) and a scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Local {
    /// A matrix, column-major.
    Matrix([f32; 16]),
    /// A translation, a rotation and a scale.
    #[allow(missing_docs)]
    Parts { t: [f32; 3], r: [f32; 4], s: [f32; 3] },
}

/// A mesh the cook placed: the node that draws it (None in a file with no nodes) and its
/// skin, by its place in [`Rig::skins`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    /// The node.
    pub node: Option<usize>,
    /// The node's skin.
    pub skin: Option<usize>,
}

/// A skin: its joints, by node, and the matrix that takes each from the mesh to the
/// joint's own frame at bind time (column-major).
#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    /// Its joints, by node.
    pub joints: Vec<usize>,
    /// Each joint's inverse bind matrix.
    pub inverse: Vec<[f32; 16]>,
}

/// A clip: its name (`clip N` when it has none), how many seconds it lasts, whether it
/// ends where it began (every channel's last key is its first), and its channels.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// Its name.
    pub name: String,
    /// How long it lasts.
    pub seconds: f32,
    /// Whether it ends where it began.
    pub loops: bool,
    pub(crate) channels: Vec<Channel>,
    /// The ground its root covers, once taken out of it ([`Rig::take_travel`]).
    pub travel: Option<Travel>,
}

/// One part of one node a clip moves, with its keys.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Channel {
    pub(crate) node: usize,
    /// 0 translation, 1 rotation, 2 scale.
    pub(crate) path: u8,
    pub(crate) how: How,
    pub(crate) times: Vec<f32>,
    /// `width` numbers a key (three a key for cubic: in, value, out).
    pub(crate) values: Vec<f32>,
}

/// How far a channel's last key may be from its first for its clip still to end where it
/// began, so it goes round: a place by a millimetre, a turn by two degrees, a size by a
/// thousandth. Bought characters' cycles miss by that much (a Quaternius idle's hips by
/// 0.105 mm, a run's joints by up to 0.65 degrees, measured), which is not to be seen;
/// their one-off clips (a death, a strike) miss by centimetres and tens of degrees.
pub const LOOP_SLACK: [f32; 3] = [0.001, 2.0, 0.001];

/// Why a clip does not end where it began: its channel that misses the most for its slack
/// ([`LOOP_SLACK`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Miss {
    /// The node it moves.
    pub node: usize,
    /// 0 its place (metres), 1 its turn (degrees), 2 its size.
    pub path: u8,
    /// How far its last key is from its first.
    pub off: f32,
}

/// How a channel goes from one key to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum How {
    Step,
    Linear,
    Cubic,
}

const IDENTITY: [f32; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// Reads the rig of a `.glb` file, or a `.gltf` file's text, whose buffers beside it
/// `beside` reads. A file the cook reads with no nodes, skins or animations is a rig
/// with nothing in it.
#[cfg(feature = "cook")]
pub fn read(file: &[u8], beside: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> Result<Rig, String> {
    let (root, buffers) = gltf::open(file, beside)?;
    let mut rig = Rig::default();
    let nodes = list(&root, "nodes");
    for (at, node) in nodes.iter().enumerate() {
        let name = node["name"].as_str().map_or_else(|| format!("node {at}"), str::to_owned);
        let numbers = |key: &str, default: &[f32]| -> Vec<f32> {
            match node[key].as_array() {
                Some(list) if list.len() == default.len() => {
                    list.iter().map(|value| value.as_f64().unwrap_or(0.0) as f32).collect()
                }
                _ => default.to_vec(),
            }
        };
        let rest = if node.get("matrix").is_some() {
            Local::Matrix(gltf::local(node))
        } else {
            let (t, r, s) = (
                numbers("translation", &[0.0; 3]),
                numbers("rotation", &[0.0, 0.0, 0.0, 1.0]),
                numbers("scale", &[1.0; 3]),
            );
            Local::Parts { t: [t[0], t[1], t[2]], r: [r[0], r[1], r[2], r[3]], s: [s[0], s[1], s[2]] }
        };
        rig.nodes.push(Node { name, parent: None, rest });
    }
    for (at, node) in nodes.iter().enumerate() {
        for child in list(node, "children").iter().filter_map(Value::as_u64) {
            let child = rig
                .nodes
                .get_mut(child as usize)
                .ok_or_else(|| format!("node {at} has child {child}, which the file does not have"))?;
            child.parent = Some(at);
        }
    }
    rig.drawn = drawn(&root, &rig.nodes)?;
    for skin in list(&root, "skins") {
        let joints: Vec<usize> =
            list(skin, "joints").iter().filter_map(Value::as_u64).map(|at| at as usize).collect();
        if let Some(missing) = joints.iter().find(|at| **at >= rig.nodes.len()) {
            return Err(format!("a skin names joint {missing}, which is no node of the file"));
        }
        let inverse = match skin["inverseBindMatrices"].as_u64() {
            Some(at) => {
                let flat = gltf::floats(&root, &buffers, at as usize, 16)?;
                flat.as_chunks::<16>().0.to_vec()
            }
            None => vec![IDENTITY; joints.len()],
        };
        if inverse.len() < joints.len() {
            return Err(format!(
                "a skin has {} joints and {} inverse bind matrices",
                joints.len(),
                inverse.len()
            ));
        }
        rig.skins.push(Skin { joints, inverse });
    }
    if let Some(drawn) = rig.drawn.iter().find(|drawn| drawn.skin.is_some_and(|skin| skin >= rig.skins.len()))
    {
        return Err(format!("a node names skin {}, which the file does not have", drawn.skin.unwrap_or(0)));
    }
    for (at, animation) in list(&root, "animations").iter().enumerate() {
        let name = animation["name"].as_str().map_or_else(|| format!("clip {at}"), str::to_owned);
        let samplers = list(animation, "samplers");
        let mut channels = Vec::new();
        for channel in list(animation, "channels") {
            let target = &channel["target"];
            let path = match target["path"].as_str() {
                Some("translation") => 0,
                Some("rotation") => 1,
                Some("scale") => 2,
                other => {
                    let what = format!("{name}: its channels of {}", other.unwrap_or("nothing"));
                    if !rig.left_out.contains(&what) {
                        rig.left_out.push(what);
                    }
                    continue;
                }
            };
            let Some(node) = target["node"].as_u64().map(|at| at as usize) else { continue };
            if node >= rig.nodes.len() {
                return Err(format!("{name}: a channel moves node {node}, which the file does not have"));
            }
            let sampler = channel["sampler"]
                .as_u64()
                .and_then(|at| samplers.get(at as usize))
                .ok_or_else(|| format!("{name}: a channel names a sampler it does not have"))?;
            let how = match sampler["interpolation"].as_str().unwrap_or("LINEAR") {
                "STEP" => How::Step,
                "CUBICSPLINE" => How::Cubic,
                _ => How::Linear,
            };
            let width = if path == 1 { 4 } else { 3 };
            let input =
                sampler["input"].as_u64().ok_or_else(|| format!("{name}: a sampler with no input"))?;
            let output =
                sampler["output"].as_u64().ok_or_else(|| format!("{name}: a sampler with no output"))?;
            let times = gltf::floats(&root, &buffers, input as usize, 1)?;
            let values = gltf::floats(&root, &buffers, output as usize, width)?;
            let per = if how == How::Cubic { 3 } else { 1 };
            if times.is_empty() || values.len() != times.len() * width * per {
                return Err(format!("{name}: a sampler's keys and values do not match"));
            }
            if !times.iter().all(|t| t.is_finite()) || times.windows(2).any(|pair| pair[1] < pair[0]) {
                return Err(format!("{name}: a sampler's times do not go up"));
            }
            channels.push(Channel { node, path, how, times, values });
        }
        let seconds =
            channels.iter().filter_map(|channel| channel.times.last()).fold(0.0f32, |a, b| a.max(*b));
        let loops = !channels.is_empty() && channels.iter().all(Channel::ends_where_it_began);
        let mut clip = Clip { name, seconds, loops, channels, travel: None };
        if loops {
            clip.go_round();
        }
        rig.clips.push(clip);
    }
    Ok(rig)
}

/// Each node of the default scene that draws a mesh, with its skin, in the order the
/// cook places them (`gltf::placed`'s walk); with no nodes, every mesh as it is.
#[cfg(feature = "cook")]
fn drawn(root: &Value, nodes: &[Node]) -> Result<Vec<Drawn>, String> {
    let written = list(root, "nodes");
    if written.is_empty() {
        return Ok(list(root, "meshes").iter().map(|_| Drawn { node: None, skin: None }).collect());
    }
    let scene = root["scene"].as_u64().unwrap_or(0) as usize;
    let tops: Vec<usize> = match list(root, "scenes").get(scene) {
        Some(scene) => list(scene, "nodes").iter().filter_map(Value::as_u64).map(|at| at as usize).collect(),
        None => (0..nodes.len()).filter(|at| nodes[*at].parent.is_none()).collect(),
    };
    let mut out = Vec::new();
    let mut stack: Vec<(usize, usize)> = tops.into_iter().rev().map(|at| (at, 0)).collect();
    while let Some((at, depth)) = stack.pop() {
        if depth > 64 {
            return Err("its nodes are nested more than 64 deep, or in a loop".to_owned());
        }
        let node =
            written.get(at).ok_or_else(|| format!("its scene names node {at}, which it does not have"))?;
        if node["mesh"].as_u64().is_some() {
            out.push(Drawn { node: Some(at), skin: node["skin"].as_u64().map(|at| at as usize) });
        }
        for child in list(node, "children").iter().rev().filter_map(Value::as_u64) {
            stack.push((child as usize, depth + 1));
        }
    }
    Ok(out)
}

impl Channel {
    fn width(&self) -> usize {
        if self.path == 1 {
            4
        } else {
            3
        }
    }

    /// The key `at`'s value.
    fn key(&self, at: usize) -> &[f32] {
        let width = self.width();
        match self.how {
            How::Cubic => &self.values[(at * 3 + 1) * width..(at * 3 + 2) * width],
            _ => &self.values[at * width..(at + 1) * width],
        }
    }

    /// How far its last key is from its first: metres for a place, degrees for a turn, the
    /// factor for a size (the largest of its three numbers).
    fn off(&self) -> f32 {
        let (first, last) = (self.key(0), self.key(self.times.len() - 1));
        match self.path {
            1 => {
                let long = |q: &[f32]| q.iter().map(|c| f64::from(*c).powi(2)).sum::<f64>().sqrt();
                let dot: f64 = first.iter().zip(last).map(|(a, b)| f64::from(*a) * f64::from(*b)).sum();
                let cos = (dot.abs() / (long(first) * long(last)).max(f64::MIN_POSITIVE)).min(1.0);
                (2.0 * cos.acos()).to_degrees() as f32
            }
            _ => first.iter().zip(last).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max),
        }
    }

    /// Bends the channel so its last key is its first ([`Clip::go_round`]).
    fn close(&mut self) {
        let (width, keys) = (self.width(), self.times.len());
        if keys < 2 || self.times[keys - 1] <= self.times[0] {
            return;
        }
        let span = self.times[keys - 1] - self.times[0];
        let (first, mut last) = (self.key(0).to_vec(), self.key(keys - 1).to_vec());
        if first == last {
            return;
        }
        let cubic = self.how == How::Cubic;
        let at = move |key: usize| if cubic { (key * 3 + 1) * width } else { key * width };
        if self.path != 1 {
            let miss: Vec<f32> = first.iter().zip(&last).map(|(a, b)| a - b).collect();
            for key in 0..keys {
                let u = (self.times[key] - self.times[0]) / span;
                let from = at(key);
                for (value, miss) in self.values[from..from + width].iter_mut().zip(&miss) {
                    *value += miss * u;
                }
            }
            return;
        }
        // A turn: the same turn written the other way round is no miss.
        let dot: f32 = first.iter().zip(&last).map(|(a, b)| a * b).sum();
        if dot < 0.0 {
            last.iter_mut().for_each(|c| *c = -*c);
        }
        if first == last {
            return;
        }
        // The turn that takes the last key to the first: the first after the last's inverse.
        let miss = quat_multiply(&first, &[-last[0], -last[1], -last[2], last[3]]);
        let along = (miss[0] * miss[0] + miss[1] * miss[1] + miss[2] * miss[2]).sqrt();
        if along <= 0.0 {
            return;
        }
        let angle = 2.0 * along.atan2(miss[3]);
        let axis = [miss[0] / along, miss[1] / along, miss[2] / along];
        for key in 0..keys {
            let u = (self.times[key] - self.times[0]) / span;
            let (sin, cos) = (angle * u / 2.0).sin_cos();
            let part = [axis[0] * sin, axis[1] * sin, axis[2] * sin, cos];
            let from = at(key);
            let turned = quat_multiply(&part, &self.values[from..from + 4]);
            self.values[from..from + 4].copy_from_slice(&turned);
        }
    }

    #[cfg(feature = "cook")]
    fn ends_where_it_began(&self) -> bool {
        self.off() <= LOOP_SLACK[usize::from(self.path.min(2))]
    }

    /// Its value at `time` seconds: the first key's before it, the last's after it. The
    /// first `width` numbers are the value; it is sampled for every channel of every
    /// pose a picture, so it makes no list.
    fn at(&self, time: f32) -> [f32; 4] {
        let width = self.width();
        let mut value = [0.0; 4];
        let last = self.times.len() - 1;
        if time <= self.times[0] || last == 0 {
            value[..width].copy_from_slice(self.key(0));
            return value;
        }
        if time >= self.times[last] {
            value[..width].copy_from_slice(self.key(last));
            return value;
        }
        let next = self.times.partition_point(|t| *t <= time).clamp(1, last);
        let at = next - 1;
        let span = self.times[next] - self.times[at];
        let u = if span > 0.0 { (time - self.times[at]) / span } else { 0.0 };
        let (a, b) = (self.key(at), self.key(next));
        match self.how {
            How::Step => value[..width].copy_from_slice(a),
            How::Linear if self.path == 1 => return nlerp(a, b, u),
            How::Linear => {
                for (c, (a, b)) in a.iter().zip(b).enumerate() {
                    value[c] = a + (b - a) * u;
                }
            }
            How::Cubic => {
                let out_a = &self.values[(at * 3 + 2) * width..(at * 3 + 3) * width];
                let in_b = &self.values[(next * 3) * width..(next * 3 + 1) * width];
                let (u2, u3) = (u * u, u * u * u);
                for c in 0..width {
                    value[c] = (2.0 * u3 - 3.0 * u2 + 1.0) * a[c]
                        + (u3 - 2.0 * u2 + u) * span * out_a[c]
                        + (-2.0 * u3 + 3.0 * u2) * b[c]
                        + (u3 - u2) * span * in_b[c];
                }
            }
        }
        if self.path == 1 {
            normalise(&mut value);
        }
        value
    }
}

/// The turn `a` after `b` (x, y, z, w).
fn quat_multiply(a: &[f32], b: &[f32]) -> [f32; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn normalise(q: &mut [f32]) {
    let long = q.iter().map(|c| c * c).sum::<f32>().sqrt();
    if long > 0.0 {
        q.iter_mut().for_each(|c| *c /= long);
    }
}

/// The turn `u` of the way from `a` to `b`, the short way round, mixed and made one long
/// (nlerp): the same bits everywhere.
fn nlerp(a: &[f32], b: &[f32], u: f32) -> [f32; 4] {
    let dot: f32 = a.iter().zip(b).map(|(a, b)| a * b).sum();
    let side = if dot < 0.0 { -1.0 } else { 1.0 };
    let mut out = [0.0; 4];
    for (out, (a, b)) in out.iter_mut().zip(a.iter().zip(b)) {
        *out = a * (1.0 - u) + side * b * u;
    }
    normalise(&mut out);
    out
}

impl Clip {
    /// Has the clip go round with no tick where it starts again: each channel whose last key
    /// is not its first is bent so that it is, the miss spread over the channel from none at
    /// its first key to all of it at its last (a place and a size by adding a part of the
    /// difference, a turn by turning a part of the way about the one axis between them). A
    /// channel that already ends where it began, to the bit, is left as it was.
    pub fn go_round(&mut self) {
        self.loops = true;
        for channel in &mut self.channels {
            channel.close();
        }
    }

    /// The channel whose last key misses its first the most for its slack, when any misses
    /// by more ([`LOOP_SLACK`]): why the clip was cooked as one that holds its end.
    pub fn miss(&self) -> Option<Miss> {
        let slack = |channel: &Channel| LOOP_SLACK[usize::from(channel.path.min(2))];
        let worst =
            self.channels.iter().max_by(|a, b| (a.off() / slack(a)).total_cmp(&(b.off() / slack(b))))?;
        (worst.off() > slack(worst)).then(|| Miss { node: worst.node, path: worst.path, off: worst.off() })
    }

    /// The moment `time` seconds into the clip shows: round and round for a clip that ends
    /// where it began, else held at its end; never before its start.
    pub fn moment(&self, time: f32) -> f32 {
        match self.loops && self.seconds > 0.0 {
            true => time.max(0.0).rem_euclid(self.seconds),
            false => time.clamp(0.0, self.seconds.max(0.0)),
        }
    }
}

/// The matrix of a translation, a rotation and a scale, column-major.
fn compose(t: [f32; 3], r: [f32; 4], s: [f32; 3]) -> [f32; 16] {
    let mut q = r;
    normalise(&mut q);
    let [x, y, z, w] = q;
    let columns = [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w)],
        [2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w)],
        [2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y)],
    ];
    let mut m = IDENTITY;
    for (column, axis) in columns.iter().enumerate() {
        for row in 0..3 {
            m[column * 4 + row] = axis[row] * s[column];
        }
    }
    m[12..15].copy_from_slice(&t);
    m
}

impl Rig {
    /// Every node's place in the model, column-major, at `time` seconds into `clip` (at
    /// rest with none): a node a clip does not move keeps its rest.
    pub fn pose(&self, clip: Option<&Clip>, time: f32) -> Vec<[f32; 16]> {
        self.pose_mixed(clip.map(|clip| (clip, time)), None, 1.0)
    }

    /// Each node's own place at `time` seconds into `clip` (its rest with none).
    fn locals(&self, clip: Option<(&Clip, f32)>) -> Vec<Local> {
        let mut locals: Vec<Local> = self.nodes.iter().map(|node| node.rest).collect();
        if let Some((clip, time)) = clip {
            for channel in &clip.channels {
                if let Some(Local::Parts { t, r, s }) = locals.get_mut(channel.node) {
                    let value = channel.at(time);
                    match channel.path {
                        0 => t.copy_from_slice(&value[..3]),
                        1 => *r = value,
                        _ => s.copy_from_slice(&value[..3]),
                    }
                }
            }
        }
        locals
    }

    /// Every node's place in the model, as [`Rig::pose`], `blend` of the way from the
    /// pose `from` gives (a clip at a time, or the rest) to the one `now` gives: a
    /// cross-fade, each node's translation and scale mixed, its turn nlerped. `blend` 1
    /// is `now` alone, bit for bit.
    pub fn pose_mixed(
        &self,
        now: Option<(&Clip, f32)>,
        from: Option<(&Clip, f32)>,
        blend: f32,
    ) -> Vec<[f32; 16]> {
        self.pose_with(now, from, blend, |_, _| {})
    }

    /// Samples a clip and fade, then lets the caller override local nodes before the
    /// hierarchy and skin are evaluated. The callback visits nodes in file order.
    pub fn pose_with(
        &self,
        now: Option<(&Clip, f32)>,
        from: Option<(&Clip, f32)>,
        blend: f32,
        mut edit: impl FnMut(usize, &mut Local),
    ) -> Vec<[f32; 16]> {
        let mut locals = self.locals(now);
        if blend < 1.0 {
            fade(&mut locals, &self.locals(from), blend.max(0.0));
        }
        for (at, local) in locals.iter_mut().enumerate() {
            edit(at, local);
        }
        self.place(&locals)
    }

    /// Every node's place in the model from each one's own: placed down from the top.
    pub fn place(&self, locals: &[Local]) -> Vec<[f32; 16]> {
        let own: Vec<[f32; 16]> = locals
            .iter()
            .map(|local| match *local {
                Local::Matrix(m) => m,
                Local::Parts { t, r, s } => compose(t, r, s),
            })
            .collect();
        let mut placed: Vec<Option<[f32; 16]>> = vec![None; own.len()];
        // The chain is kept on the stack: a crowd places every node of every pose each
        // picture, and no list is made for each node.
        let mut chain = [0usize; 66];
        for at in 0..own.len() {
            // The chain up to the first node already placed, then placed down it; a loop
            // (which `read` cannot be given by children alone) stops at 64.
            let mut long = 1;
            chain[0] = at;
            while let Some(up) = self.nodes[chain[long - 1]].parent {
                if placed[up].is_some() || long > 64 || chain[..long].contains(&up) {
                    break;
                }
                chain[long] = up;
                long += 1;
            }
            for &node in chain[..long].iter().rev() {
                if placed[node].is_some() {
                    continue;
                }
                let above = self.nodes[node].parent.and_then(|up| placed[up]).unwrap_or(IDENTITY);
                placed[node] = Some(multiply(&above, &own[node]));
            }
        }
        placed.into_iter().map(|m| m.unwrap_or(IDENTITY)).collect()
    }

    /// Every joint of every skin, by node, each once, in the order the skins name them.
    pub fn bones(&self) -> Vec<usize> {
        let mut bones = Vec::new();
        for joint in self.skins.iter().flat_map(|skin| &skin.joints) {
            if !bones.contains(joint) {
                bones.push(*joint);
            }
        }
        bones
    }

    /// The bone a bone is under: the nearest node above it that is a bone too.
    pub fn bone_above(&self, bone: usize, bones: &[usize]) -> Option<usize> {
        let mut up = self.nodes.get(bone)?.parent;
        for _ in 0..64 {
            let at = up?;
            if bones.contains(&at) {
                return Some(at);
            }
            up = self.nodes[at].parent;
        }
        None
    }

    /// Where the cook places drawn mesh `mesh` (its place in [`Rig::drawn`]), the nodes at
    /// rest as `rest` has them: a skinned one where its skin binds it, its first joint at
    /// rest by that joint's inverse bind matrix (glTF has a skinned mesh's node's own place
    /// ignored, and a packer that quantizes its corners puts their undoing in the skin), so
    /// its corners are the model as its rest draws it; any other where its node is. None
    /// for a mesh no node places, or a place with no inverse, which nothing could undo.
    pub fn placed(&self, mesh: usize, rest: &[[f32; 16]]) -> Option<[f32; 16]> {
        let drawn = self.drawn.get(mesh)?;
        let bound = drawn.skin.and_then(|skin| self.joints(skin, rest).first().copied());
        let placed = bound.or_else(|| rest.get(drawn.node?).copied())?;
        inverse(&placed).map(|_| placed)
    }

    /// Each joint of `skin` posed as `pose` places the nodes: what takes a point of the
    /// mesh to the model, joint by joint.
    pub fn joints(&self, skin: usize, pose: &[[f32; 16]]) -> Vec<[f32; 16]> {
        let Some(skin) = self.skins.get(skin) else { return Vec::new() };
        skin.joints
            .iter()
            .zip(&skin.inverse)
            .map(|(joint, inverse)| match pose.get(*joint) {
                Some(placed) => multiply(placed, inverse),
                None => IDENTITY,
            })
            .collect()
    }
}

/// The inverse of a column-major 4×4 matrix; None when it has none.
pub fn inverse(m: &[f32; 16]) -> Option<[f32; 16]> {
    let m: [f64; 16] = m.map(f64::from);
    let mut inv = [0.0f64; 16];
    inv[0] = m[5] * m[10] * m[15] - m[5] * m[11] * m[14] - m[9] * m[6] * m[15]
        + m[9] * m[7] * m[14]
        + m[13] * m[6] * m[11]
        - m[13] * m[7] * m[10];
    inv[4] = -m[4] * m[10] * m[15] + m[4] * m[11] * m[14] + m[8] * m[6] * m[15]
        - m[8] * m[7] * m[14]
        - m[12] * m[6] * m[11]
        + m[12] * m[7] * m[10];
    inv[8] = m[4] * m[9] * m[15] - m[4] * m[11] * m[13] - m[8] * m[5] * m[15]
        + m[8] * m[7] * m[13]
        + m[12] * m[5] * m[11]
        - m[12] * m[7] * m[9];
    inv[12] = -m[4] * m[9] * m[14] + m[4] * m[10] * m[13] + m[8] * m[5] * m[14]
        - m[8] * m[6] * m[13]
        - m[12] * m[5] * m[10]
        + m[12] * m[6] * m[9];
    inv[1] = -m[1] * m[10] * m[15] + m[1] * m[11] * m[14] + m[9] * m[2] * m[15]
        - m[9] * m[3] * m[14]
        - m[13] * m[2] * m[11]
        + m[13] * m[3] * m[10];
    inv[5] = m[0] * m[10] * m[15] - m[0] * m[11] * m[14] - m[8] * m[2] * m[15]
        + m[8] * m[3] * m[14]
        + m[12] * m[2] * m[11]
        - m[12] * m[3] * m[10];
    inv[9] = -m[0] * m[9] * m[15] + m[0] * m[11] * m[13] + m[8] * m[1] * m[15]
        - m[8] * m[3] * m[13]
        - m[12] * m[1] * m[11]
        + m[12] * m[3] * m[9];
    inv[13] = m[0] * m[9] * m[14] - m[0] * m[10] * m[13] - m[8] * m[1] * m[14]
        + m[8] * m[2] * m[13]
        + m[12] * m[1] * m[10]
        - m[12] * m[2] * m[9];
    inv[2] = m[1] * m[6] * m[15] - m[1] * m[7] * m[14] - m[5] * m[2] * m[15]
        + m[5] * m[3] * m[14]
        + m[13] * m[2] * m[7]
        - m[13] * m[3] * m[6];
    inv[6] = -m[0] * m[6] * m[15] + m[0] * m[7] * m[14] + m[4] * m[2] * m[15]
        - m[4] * m[3] * m[14]
        - m[12] * m[2] * m[7]
        + m[12] * m[3] * m[6];
    inv[10] = m[0] * m[5] * m[15] - m[0] * m[7] * m[13] - m[4] * m[1] * m[15]
        + m[4] * m[3] * m[13]
        + m[12] * m[1] * m[7]
        - m[12] * m[3] * m[5];
    inv[14] = -m[0] * m[5] * m[14] + m[0] * m[6] * m[13] + m[4] * m[1] * m[14]
        - m[4] * m[2] * m[13]
        - m[12] * m[1] * m[6]
        + m[12] * m[2] * m[5];
    inv[3] = -m[1] * m[6] * m[11] + m[1] * m[7] * m[10] + m[5] * m[2] * m[11]
        - m[5] * m[3] * m[10]
        - m[9] * m[2] * m[7]
        + m[9] * m[3] * m[6];
    inv[7] = m[0] * m[6] * m[11] - m[0] * m[7] * m[10] - m[4] * m[2] * m[11]
        + m[4] * m[3] * m[10]
        + m[8] * m[2] * m[7]
        - m[8] * m[3] * m[6];
    inv[11] = -m[0] * m[5] * m[11] + m[0] * m[7] * m[9] + m[4] * m[1] * m[11]
        - m[4] * m[3] * m[9]
        - m[8] * m[1] * m[7]
        + m[8] * m[3] * m[5];
    inv[15] = m[0] * m[5] * m[10] - m[0] * m[6] * m[9] - m[4] * m[1] * m[10]
        + m[4] * m[2] * m[9]
        + m[8] * m[1] * m[6]
        - m[8] * m[2] * m[5];
    let det = m[0] * inv[0] + m[1] * inv[4] + m[2] * inv[8] + m[3] * inv[12];
    if det.abs() < 1e-12 || !det.is_finite() {
        return None;
    }
    Some(inv.map(|value| (value / det) as f32))
}

/// `a × b`, column-major: each number summed in one order, the same bits everywhere.
pub fn multiply(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    std::array::from_fn(|at| {
        let (column, row) = (at / 4, at % 4);
        (0..4).map(|k| a[k * 4 + row] * b[column * 4 + k]).sum()
    })
}

/// A rig in a cooked model's bytes (the layout is at the top of `mesh.rs`).
impl Rig {
    pub(crate) fn write(&self, out: &mut crate::mesh::Writer) {
        let index = |at: Option<usize>| at.map_or(u32::MAX, |at| at as u32);
        out.words(&[self.nodes.len() as u32]);
        for node in &self.nodes {
            out.text(&node.name);
            out.words(&[index(node.parent)]);
            match node.rest {
                Local::Matrix(m) => {
                    out.words(&[0]);
                    out.floats(&m);
                }
                Local::Parts { t, r, s } => {
                    out.words(&[1]);
                    out.floats(&t);
                    out.floats(&r);
                    out.floats(&s);
                }
            }
        }
        for drawn in &self.drawn {
            out.words(&[index(drawn.node), index(drawn.skin)]);
        }
        out.words(&[self.skins.len() as u32]);
        for skin in &self.skins {
            out.words(&[skin.joints.len() as u32]);
            out.words(&skin.joints.iter().map(|at| *at as u32).collect::<Vec<_>>());
            for inverse in &skin.inverse[..skin.joints.len()] {
                out.floats(inverse);
            }
        }
        out.words(&[self.clips.len() as u32]);
        for clip in &self.clips {
            out.text(&clip.name);
            out.floats(&[clip.seconds]);
            out.words(&[u32::from(clip.loops), clip.channels.len() as u32]);
            for channel in &clip.channels {
                let how = match channel.how {
                    How::Step => 0,
                    How::Linear => 1,
                    How::Cubic => 2,
                };
                out.words(&[channel.node as u32, u32::from(channel.path), how, channel.times.len() as u32]);
                out.floats(&channel.times);
                out.words(&[channel.values.len() as u32]);
                out.floats(&channel.values);
            }
        }
    }

    /// Reads a rig written by [`Rig::write`] for a model of `meshes` meshes, refusing one
    /// that names what it has not.
    pub(crate) fn read_cooked(read: &mut crate::mesh::Reader<'_>, meshes: usize) -> Result<Rig, String> {
        let bad = |what: &str| format!("its rig {what}");
        let mut rig = Rig::default();
        let count = read.word()? as usize;
        let index = |word: u32, below: usize| match word {
            u32::MAX => Ok(None),
            at if (at as usize) < below => Ok(Some(at as usize)),
            _ => Err(bad("names a node, a skin or a joint it has not")),
        };
        for _ in 0..count {
            let name = read.text()?;
            let parent = index(read.word()?, count)?;
            let rest = match read.word()? {
                0 => Local::Matrix(read.floats::<16>()?),
                1 => Local::Parts { t: read.floats::<3>()?, r: read.floats::<4>()?, s: read.floats::<3>()? },
                _ => return Err(bad("has a node placed in a way it does not know")),
            };
            rig.nodes.push(Node { name, parent, rest });
        }
        let mut skins_named = Vec::new();
        for _ in 0..meshes {
            let node = index(read.word()?, count)?;
            skins_named.push((node, read.word()?));
        }
        let skins = read.word()? as usize;
        for (node, skin) in skins_named {
            rig.drawn.push(Drawn { node, skin: index(skin, skins)? });
        }
        for _ in 0..skins {
            let joints = (0..read.word()?).map(|_| read.word()).collect::<Result<Vec<u32>, String>>()?;
            let joints = joints
                .into_iter()
                .map(|at| index(at, count)?.ok_or_else(|| bad("names no joint")))
                .collect::<Result<Vec<usize>, String>>()?;
            let inverse = (0..joints.len()).map(|_| read.floats::<16>()).collect::<Result<_, _>>()?;
            rig.skins.push(Skin { joints, inverse });
        }
        for _ in 0..read.word()? {
            let name = read.text()?;
            let seconds = read.float()?;
            let (loops, channels) = (read.word()? != 0, read.word()?);
            let mut clip = Clip { name, seconds, loops, channels: Vec::new(), travel: None };
            for _ in 0..channels {
                let (node, path, how, keys) =
                    (read.word()? as usize, read.word()?, read.word()?, read.word()? as usize);
                let how = match how {
                    0 => How::Step,
                    1 => How::Linear,
                    2 => How::Cubic,
                    _ => {
                        return Err(bad("has a channel that goes from key to key in a way it does not know"))
                    }
                };
                let times = (0..keys).map(|_| read.float()).collect::<Result<Vec<f32>, String>>()?;
                let values = (0..read.word()?).map(|_| read.float()).collect::<Result<Vec<f32>, String>>()?;
                let width = if path == 1 { 4 } else { 3 };
                let per = if how == How::Cubic { 3 } else { 1 };
                if node >= count || path > 2 || keys == 0 || values.len() != keys * width * per {
                    return Err(bad("has a channel whose keys and values do not match"));
                }
                clip.channels.push(Channel { node, path: path as u8, how, times, values });
            }
            rig.clips.push(clip);
        }
        Ok(rig)
    }
}

#[cfg(all(test, feature = "cook"))]
mod tests {
    use super::*;

    /// Two nodes, the second under the first, and a clip that turns the first a quarter
    /// round y over one second and back; the second is a skin's joint.
    const FILE: &str = r#"{"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "root", "children": [1]}, {"name": "tip", "translation": [0, 2, 0]}],
        "skins": [{"joints": [0, 1]}],
        "buffers": [{"byteLength": 44, "uri": "data:application/octet-stream;base64,AAAAAAAAAD8AAIA/AAAAAAAAAAAAAAAAAACAPwAAAADzBDU/AAAAAPMENT8="}],
        "bufferViews": [{"buffer": 0, "byteLength": 12}, {"buffer": 0, "byteOffset": 12, "byteLength": 32}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "SCALAR"},
            {"bufferView": 1, "componentType": 5126, "count": 2, "type": "VEC4"}],
        "animations": [{"name": "turn", "samplers": [{"input": 0, "output": 1}],
            "channels": [{"sampler": 0, "target": {"node": 0, "path": "rotation"}}]}]}"#;

    #[test]
    fn a_clip_is_read_with_its_length_and_poses_the_nodes_under_it() {
        // Three times (0, 0.5, 1) and two values: a sampler whose keys do not match.
        let refused = read(FILE.as_bytes(), &|_| Err("none".into())).unwrap_err();
        assert!(refused.contains("keys and values do not match"), "{refused}");
        let fixed = FILE.replace("\"count\": 3", "\"count\": 2");
        let rig = read(fixed.as_bytes(), &|_| Err("none".into())).unwrap();
        assert_eq!(rig.bones(), [0, 1]);
        assert_eq!(rig.bone_above(1, &rig.bones()), Some(0));
        let clip = &rig.clips[0];
        assert_eq!((clip.name.as_str(), clip.seconds, clip.loops), ("turn", 0.5, false));
        let rest = rig.pose(None, 0.0);
        assert_eq!(&rest[1][12..15], &[0.0, 2.0, 0.0]);
        // At its end the root is a quarter turn about y: the tip is still above it.
        let end = rig.pose(Some(clip), 9.0);
        assert!((end[1][13] - 2.0).abs() < 1e-5 && end[1][12].abs() < 1e-5, "{:?}", &end[1][12..15]);
        // Its x axis now points along -z.
        assert!((end[0][2] + 1.0).abs() < 1e-5, "{:?}", &end[0][..3]);
        let half = rig.pose(Some(clip), 0.25);
        assert!((half[0][2] + std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3, "{:?}", &half[0][..3]);
        // Cooked into a model and read back, the same rig, said to follow; and a model of
        // version 3 (a rig always, nothing said of it) reads as the same.
        let model = crate::Model { rig: Some(rig.clone()), ..Default::default() };
        let bytes = model.to_bytes();
        assert_eq!((bytes[4], bytes[20]), (6, 1));
        assert_eq!(crate::Model::from_bytes(&bytes).unwrap(), model);
        let mut three = bytes.clone();
        three[4] = 3;
        three.drain(20..24);
        assert_eq!(crate::Model::from_bytes(&three).unwrap(), model);
        assert_eq!(crate::Model::default().to_bytes()[20], 0);
        let moved = multiply(&end[0], &inverse(&end[0]).unwrap());
        assert!(moved.iter().zip(IDENTITY).all(|(a, b)| (a - b).abs() < 1e-5));
    }

    #[test]
    fn a_cycle_that_misses_its_start_by_less_than_can_be_seen_goes_round_and_one_that_misses_by_more_says_where(
    ) {
        let turn = |degrees: f32| {
            let half = (degrees / 2.0).to_radians();
            [0.0, half.sin(), 0.0, half.cos()]
        };
        let channel = |node: usize, path: u8, first: &[f32], last: &[f32]| Channel {
            node,
            path,
            how: How::Linear,
            times: vec![0.0, 1.0],
            values: first.iter().chain(last).copied().collect(),
        };
        // A bought idle: the hips 0.105 mm off, a shoulder 0.5 degrees, a hand's size a ten-thousandth.
        let idle = [
            channel(0, 0, &[0.0, 1.0, 0.0], &[0.0, 1.000105, 0.0]),
            channel(1, 1, &turn(10.0), &turn(10.5)),
            channel(2, 2, &[1.0; 3], &[1.0001, 1.0, 1.0]),
        ];
        assert!(idle.iter().all(Channel::ends_where_it_began));
        let clip = |channels: Vec<Channel>| Clip {
            name: "c".into(),
            seconds: 1.0,
            loops: false,
            channels,
            travel: None,
        };
        assert_eq!(clip(idle.to_vec()).miss(), None);
        // A trot whose leg turns 2.65 degrees short: named, by node, kind and how far.
        let trot = clip(vec![idle[0].clone(), channel(4, 1, &turn(0.0), &turn(2.65))]);
        assert!(!trot.channels[1].ends_where_it_began());
        let miss = trot.miss().expect("misses");
        assert_eq!((miss.node, miss.path), (4, 1));
        assert!((miss.off - 2.65).abs() < 0.01, "{miss:?}");
        // A strike that ends a metre from where it began: its place, before a small turn.
        let strike =
            clip(vec![channel(1, 1, &turn(0.0), &turn(3.0)), channel(0, 0, &[0.0; 3], &[1.0, 0.0, 0.0])]);
        assert_eq!(strike.miss().map(|miss| (miss.node, miss.path)), Some((0, 0)));
        // Made to go round, a clip has no tick where it starts again: each channel's last key
        // is its first, the miss spread from none at the first key to all at the last.
        let mut round = clip(vec![
            Channel {
                times: vec![0.0, 0.5, 1.0],
                values: [0.0, 1.0, 0.0, 0.0, 1.5, 0.0, 0.0, 1.0, 0.002].to_vec(),
                ..idle[0].clone()
            },
            Channel {
                times: vec![0.0, 0.5, 1.0],
                values: [turn(10.0), turn(40.0), turn(11.27)].concat(),
                ..idle[1].clone()
            },
        ]);
        round.go_round();
        assert!(round.loops && round.miss().is_none());
        for channel in &round.channels {
            assert!(channel.off() < 1e-4, "closed: {:?}", channel.values);
        }
        assert!(
            (round.channels[0].values[5] + 0.001).abs() < 1e-6,
            "half the place's miss at the middle key"
        );
        assert!((round.channels[1].at(0.5)[1] - turn(39.365)[1]).abs() < 1e-4, "half the turn's");
        let mut bits = clip(vec![channel(0, 1, &turn(5.0), &turn(5.0).map(|c| -c))]);
        let before = bits.channels[0].values.clone();
        bits.go_round();
        assert_eq!(bits.channels[0].values, before, "a turn written the other way round is no miss");
    }
}
