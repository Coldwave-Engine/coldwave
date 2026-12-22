//! The scene's glowing surfaces as lights: a point on one drawn by how much light it is
//! likely to give the probe it is drawn for, so a lamp's small bright glass lights what is
//! round it without blotches (a ray from a probe would meet it at some probes and miss it at
//! their neighbours), and a small bright glow beside a probe is drawn for it even when a
//! great dim one far off gives more light in all.
//!
//! The glowing triangles are kept in a tree, a light tree (Conty Estevez and Kulla,
//! "Importance Sampling of Many Lights with Adaptive Tree Splitting", Proc. ACM Comput.
//! Graph. Interact. Tech. 1(2), 2018; the bound as Pharr, Jakob and Humphreys give it,
//! "Physically Based Rendering", 4th edition, section 12.6.3): each node holds its
//! triangles' light (brightness times area), the box round them and the cone their fronts
//! face within. A point is drawn by going down from the root, to each child as likely as
//! the most light it could give the probe: its light over the square of its distance, times
//! the cosine of the least angle by which its cone could face the probe (none when even
//! that faces away). The way down is a chain of whole choices, and how likely a triangle
//! was is the product of the choices on its way, worked out again from the root for a ray
//! that meets it (multiple importance sampling needs it). Only `f64` sums, products,
//! quotients and square roots: the same bits everywhere.

use super::bvh::dot;
use super::Scene;

/// The plastic number's powers: R3, a sequence of points in the unit cube that fills it
/// evenly whatever its length, by additions alone (the same bits everywhere).
const R3: [f64; 3] = [0.819_172_513_396_164_4, 0.671_043_606_703_789_2, 0.549_700_477_901_970_8];

/// The `i`th point of R3.
pub(super) fn sequence(i: u32) -> [f64; 3] {
    R3.map(|a| (0.5 + a * f64::from(i)).fract())
}

/// No leaf: a triangle that does not glow.
const NONE: u32 = u32::MAX;

/// A node of the tree: the box round its triangles, their light, and the cone their fronts
/// face within (`axis`, and the cosine and sine of its half-angle: -1 and 0 when it may
/// face any way); two children at `first` and `first + 1`, or (`leaf`) one triangle.
#[derive(Clone, Copy, Debug)]
struct Node {
    middle: [f64; 3],
    /// The square of half the box's diagonal: the sphere round the box.
    reach: f64,
    power: f64,
    axis: [f64; 3],
    spread: [f64; 2],
    parent: u32,
    first: u32,
    leaf: bool,
}

/// Every glowing triangle, in a tree by how much light it gives and where.
pub(super) struct Glowing {
    nodes: Vec<Node>,
    /// Each of the scene's triangles' leaf in `nodes`, or [`NONE`].
    leaf_of: Vec<u32>,
    /// Each leaf's triangle and its area, by its place in `nodes`.
    triangles: Vec<(u32, f64)>,
}

/// A point drawn on a glowing triangle.
pub(super) struct Drawn {
    /// The triangle.
    pub(super) triangle: u32,
    /// The point, in the world.
    pub(super) at: [f32; 3],
    /// How likely the point was, per square metre.
    pub(super) density: f64,
}

/// A glowing triangle as the tree is built: its place, its light, its box and middle, the
/// way its front faces and whether it glows both ways.
struct Lit {
    triangle: u32,
    power: f64,
    area: f64,
    low: [f64; 3],
    high: [f64; 3],
    middle: [f64; 3],
    normal: [f64; 3],
    both: bool,
}

impl Glowing {
    /// The scene's glowing triangles in a tree, or None when nothing glows. A triangle whose
    /// glow is black is not in it: it costs nothing and changes nothing.
    pub(super) fn new(scene: &Scene) -> Option<Self> {
        let mut lit = Vec::new();
        for (at, corners) in scene.triangles.iter().enumerate() {
            let surface = scene.surfaces[scene.surface_of[at] as usize];
            let glow = surface.glow;
            let bright =
                0.2126 * f64::from(glow[0]) + 0.7152 * f64::from(glow[1]) + 0.0722 * f64::from(glow[2]);
            let c = corners.map(|p| p.map(f64::from));
            let e1 = [0, 1, 2].map(|k| c[1][k] - c[0][k]);
            let e2 = [0, 1, 2].map(|k| c[2][k] - c[0][k]);
            let n =
                [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
            let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let area = 0.5 * long;
            if bright <= 0.0 || area <= 0.0 {
                continue;
            }
            let low = [0, 1, 2].map(|k| c[0][k].min(c[1][k]).min(c[2][k]));
            let high = [0, 1, 2].map(|k| c[0][k].max(c[1][k]).max(c[2][k]));
            lit.push(Lit {
                triangle: at as u32,
                power: bright * area,
                area,
                low,
                high,
                middle: [0, 1, 2].map(|k| (c[0][k] + c[1][k] + c[2][k]) / 3.0),
                normal: n.map(|v| v / long),
                both: surface.double_sided,
            });
        }
        if lit.is_empty() {
            return None;
        }
        let mut tree = Self {
            nodes: Vec::with_capacity(2 * lit.len()),
            leaf_of: vec![NONE; scene.triangles.len()],
            triangles: Vec::new(),
        };
        let empty = Node {
            middle: [0.0; 3],
            reach: 0.0,
            power: 0.0,
            axis: [0.0; 3],
            spread: [-1.0, 0.0],
            parent: NONE,
            first: 0,
            leaf: false,
        };
        tree.nodes.push(empty);
        // Built top down: each node's triangles in two halves of the widest way their middles
        // spread, by their middles' order along it (ties to the lower triangle), so the same
        // scene makes the same tree everywhere.
        let mut work = vec![(0usize, 0usize, lit.len())];
        while let Some((node, from, to)) = work.pop() {
            let part = &mut lit[from..to];
            let (mut low, mut high) = ([f64::MAX; 3], [f64::MIN; 3]);
            let (mut mlow, mut mhigh) = ([f64::MAX; 3], [f64::MIN; 3]);
            let (mut power, mut sum, mut both) = (0.0, [0.0f64; 3], false);
            for t in part.iter() {
                for k in 0..3 {
                    low[k] = low[k].min(t.low[k]);
                    high[k] = high[k].max(t.high[k]);
                    mlow[k] = mlow[k].min(t.middle[k]);
                    mhigh[k] = mhigh[k].max(t.middle[k]);
                    sum[k] += t.normal[k];
                }
                power += t.power;
                both |= t.both;
            }
            // The cone: round the mean of the fronts, as wide as the farthest from it.
            let long = dot64(sum, sum).sqrt();
            let (axis, spread) = if both || long < 1e-9 {
                ([0.0, 1.0, 0.0], [-1.0, 0.0])
            } else {
                let axis = sum.map(|v| v / long);
                let cos = part.iter().fold(1.0f64, |least, t| least.min(dot64(axis, t.normal))).max(-1.0);
                (axis, [cos, (1.0 - cos * cos).max(0.0).sqrt()])
            };
            let d = [0, 1, 2].map(|k| high[k] - low[k]);
            tree.nodes[node] = Node {
                middle: [0, 1, 2].map(|k| (low[k] + high[k]) / 2.0),
                reach: dot64(d, d) / 4.0,
                power,
                axis,
                spread,
                parent: tree.nodes[node].parent,
                first: 0,
                leaf: false,
            };
            if to - from == 1 {
                tree.nodes[node].leaf = true;
                tree.nodes[node].first = tree.triangles.len() as u32;
                tree.leaf_of[part[0].triangle as usize] = node as u32;
                tree.triangles.push((part[0].triangle, part[0].area));
                continue;
            }
            let way = (0..3)
                .fold(0, |best, k| if mhigh[k] - mlow[k] > mhigh[best] - mlow[best] { k } else { best });
            part.sort_unstable_by(|a, b| {
                a.middle[way].total_cmp(&b.middle[way]).then(a.triangle.cmp(&b.triangle))
            });
            let first = tree.nodes.len();
            tree.nodes[node].first = first as u32;
            tree.nodes.push(Node { parent: node as u32, ..empty });
            tree.nodes.push(Node { parent: node as u32, ..empty });
            let half = from + (to - from) / 2;
            work.push((first + 1, half, to));
            work.push((first, from, half));
        }
        Some(tree)
    }

    /// The tree as the card draws from it (`relight.wgsl`), appended to `out`: its nodes,
    /// sixteen words each (middle, reach, light, axis, the cone's cosine and sine, parent,
    /// first child or leaf, whether a leaf), then its leaves, two words each (triangle,
    /// area). Where each starts, and each scene triangle's leaf (`u32::MAX`: none).
    pub(super) fn put(&self, out: &mut Vec<u32>) -> (u32, u32, &[u32]) {
        let nodes = out.len() as u32;
        let f = |v: f64| (v as f32).to_bits();
        for node in &self.nodes {
            out.extend(node.middle.map(f));
            out.extend([f(node.reach), f(node.power)]);
            out.extend(node.axis.map(f));
            out.extend(node.spread.map(f));
            out.extend([node.parent, node.first, u32::from(node.leaf), 0, 0, 0]);
        }
        let tris = out.len() as u32;
        for &(triangle, area) in &self.triangles {
            out.extend([triangle, f(area)]);
        }
        (nodes, tris, &self.leaf_of)
    }

    /// How many nodes the tree has.
    pub(super) fn len(&self) -> usize {
        self.nodes.len()
    }

    /// The most light `node` could give a point at `p`: its light over the square of its
    /// distance (no nearer than the sphere round its box), times the cosine of the least
    /// angle its cone could face `p` by once the box's own spread is allowed for, and none
    /// past a right angle.
    fn importance(&self, node: &Node, p: [f64; 3]) -> f64 {
        let to = [0, 1, 2].map(|k| p[k] - node.middle[k]);
        let d2 = dot64(to, to);
        if node.spread[0] > -1.0 {
            let d = d2.sqrt();
            let cos_w = if d > 0.0 { (dot64(node.axis, to) / d).clamp(-1.0, 1.0) } else { 1.0 };
            let sin_w = (1.0 - cos_w * cos_w).max(0.0).sqrt();
            let [cos_o, sin_o] = node.spread;
            // The angle to p less the cone's half-angle, no less than 0.
            let (cos_x, sin_x) = if cos_w >= cos_o {
                (1.0, 0.0)
            } else {
                (cos_w * cos_o + sin_w * sin_o, sin_w * cos_o - cos_w * sin_o)
            };
            // Less the half-angle the box's sphere fills seen from p, no less than 0.
            let facing = if d2 <= node.reach {
                1.0
            } else {
                let sin2 = node.reach / d2;
                let (cos_b, sin_b) = ((1.0 - sin2).sqrt(), sin2.sqrt());
                if cos_x >= cos_b {
                    1.0
                } else {
                    cos_x * cos_b + sin_x * sin_b
                }
            };
            if facing <= 0.0 {
                return 0.0;
            }
            return node.power * facing / d2.max(node.reach);
        }
        node.power / d2.max(node.reach)
    }

    /// How likely the way from `node` to its child `second` (else its first) is for `p`:
    /// each as likely as its importance, both nothing when neither could light it.
    fn choice(&self, node: &Node, p: [f64; 3]) -> (f64, f64) {
        let a = self.importance(&self.nodes[node.first as usize], p);
        let b = self.importance(&self.nodes[node.first as usize + 1], p);
        if a + b > 0.0 {
            (a / (a + b), b / (a + b))
        } else {
            (0.0, 0.0)
        }
    }

    /// How likely a point drawn for a probe at `from` is on `triangle`, per square metre: 0
    /// on one that does not glow or could not light it.
    pub(super) fn density(&self, from: [f32; 3], triangle: u32) -> f64 {
        let leaf = self.leaf_of[triangle as usize];
        if leaf == NONE {
            return 0.0;
        }
        let p = from.map(f64::from);
        // The way down to it, then its choices in that order, from the root.
        let mut way = [0u32; 128];
        let (mut depth, mut at) = (0, leaf);
        while at != 0 && depth < way.len() {
            way[depth] = at;
            depth += 1;
            at = self.nodes[at as usize].parent;
        }
        let mut likely = 1.0;
        for &child in way[..depth].iter().rev() {
            let node = &self.nodes[self.nodes[child as usize].parent as usize];
            let (first, second) = self.choice(node, p);
            likely *= if child == node.first { first } else { second };
        }
        let (_, area) = self.triangles[self.nodes[leaf as usize].first as usize];
        likely / area
    }

    /// The point `u` (three numbers from 0 to 1) names for a probe at `from`: the triangle by
    /// the first, down the tree, a place on it, evenly, by the other two. None where nothing
    /// in the tree could light `from`.
    pub(super) fn draw(&self, scene: &Scene, from: [f32; 3], u: [f64; 3]) -> Option<Drawn> {
        let p = from.map(f64::from);
        let (mut at, mut pick) = (0usize, u[0]);
        while !self.nodes[at].leaf {
            let node = &self.nodes[at];
            let (first, second) = self.choice(node, p);
            if first + second <= 0.0 {
                return None;
            }
            // The number used again for the choice below, scaled back to 0 to 1.
            if pick < first {
                pick /= first;
                at = node.first as usize;
            } else {
                pick = ((pick - first) / second).min(1.0);
                at = node.first as usize + 1;
            }
        }
        let (triangle, _) = self.triangles[self.nodes[at].first as usize];
        let [a, b, c] = scene.triangles[triangle as usize];
        let root = u[1].sqrt();
        let (wa, wb, wc) = (1.0 - root, root * (1.0 - u[2]), root * u[2]);
        let at =
            [0, 1, 2].map(|k| (wa * f64::from(a[k]) + wb * f64::from(b[k]) + wc * f64::from(c[k])) as f32);
        Some(Drawn { triangle, at, density: self.density(from, triangle) })
    }
}

fn dot64(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// How a glowing triangle facing `n` (one long) shows towards `towards` (one long, from it
/// to the point it lights): the cosine, both sides of a double-sided one.
pub(super) fn showing(n: [f32; 3], towards: [f32; 3], double_sided: bool) -> f32 {
    let cosine = dot(n, towards);
    if double_sided {
        cosine.abs()
    } else {
        cosine.max(0.0)
    }
}
