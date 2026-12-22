//! A bounding volume hierarchy over a scene's triangles, for the bake's rays: built by the
//! surface area of eight bins along the widest axis of the triangles' middles, the same
//! tree on every machine (plain `f32` sums and compares, no fused multiply, ties to the
//! lower index), and walked nearest child first.

/// One node: its box, and either two children (`count` 0, at `first` and `first + 1`) or
/// `count` triangles from `first` in the tree's order.
#[derive(Clone, Copy, Debug)]
struct Node {
    low: [f32; 3],
    high: [f32; 3],
    first: u32,
    count: u32,
}

/// What a ray met first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Met {
    /// How far along the ray.
    pub t: f32,
    /// The triangle, by its place among the scene's.
    pub triangle: u32,
    /// Whether the ray met the side its corners wind round anticlockwise (glTF's front).
    pub front: bool,
}

/// The tree, and the triangles in its order.
pub(crate) struct Bvh {
    nodes: Vec<Node>,
    order: Vec<u32>,
    corners: Vec<[[f32; 3]; 3]>,
}

const LEAF: usize = 4;
const BINS: usize = 8;

fn grow(low: &mut [f32; 3], high: &mut [f32; 3], p: [f32; 3]) {
    for k in 0..3 {
        low[k] = low[k].min(p[k]);
        high[k] = high[k].max(p[k]);
    }
}

fn area(low: [f32; 3], high: [f32; 3]) -> f32 {
    let d = [0, 1, 2].map(|k| (high[k] - low[k]).max(0.0));
    d[0] * d[1] + d[1] * d[2] + d[2] * d[0]
}

impl Bvh {
    /// The tree over `corners`, three a triangle.
    pub(crate) fn new(corners: Vec<[[f32; 3]; 3]>) -> Self {
        let middles: Vec<[f32; 3]> =
            corners.iter().map(|t| [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0)).collect();
        let mut tree = Self { nodes: Vec::new(), order: (0..corners.len() as u32).collect(), corners };
        tree.nodes.push(Node { low: [0.0; 3], high: [0.0; 3], first: 0, count: 0 });
        let mut work = vec![(0usize, 0usize, tree.order.len())];
        while let Some((node, from, to)) = work.pop() {
            let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
            let (mut mlow, mut mhigh) = ([f32::MAX; 3], [f32::MIN; 3]);
            for &t in &tree.order[from..to] {
                tree.corners[t as usize].iter().for_each(|&p| grow(&mut low, &mut high, p));
                grow(&mut mlow, &mut mhigh, middles[t as usize]);
            }
            tree.nodes[node] = Node { low, high, first: from as u32, count: (to - from) as u32 };
            if to - from <= LEAF {
                continue;
            }
            let axis = (0..3)
                .fold(0, |best, k| if mhigh[k] - mlow[k] > mhigh[best] - mlow[best] { k } else { best });
            let span = mhigh[axis] - mlow[axis];
            if span <= 0.0 {
                continue;
            }
            let bin = |t: u32| {
                (((middles[t as usize][axis] - mlow[axis]) / span * BINS as f32) as usize).min(BINS - 1)
            };
            let mut boxes = [([f32::MAX; 3], [f32::MIN; 3], 0usize); BINS];
            for &t in &tree.order[from..to] {
                let b = &mut boxes[bin(t)];
                tree.corners[t as usize].iter().for_each(|&p| grow(&mut b.0, &mut b.1, p));
                b.2 += 1;
            }
            // The split with the least cost: each side's area times its count.
            let mut best = (f32::MAX, 0);
            for split in 1..BINS {
                let side = |range: std::ops::Range<usize>| {
                    let (mut l, mut h, mut n) = ([f32::MAX; 3], [f32::MIN; 3], 0);
                    for b in &boxes[range] {
                        if b.2 > 0 {
                            grow(&mut l, &mut h, b.0);
                            grow(&mut l, &mut h, b.1);
                            n += b.2;
                        }
                    }
                    if n == 0 {
                        0.0
                    } else {
                        area(l, h) * n as f32
                    }
                };
                let cost = side(0..split) + side(split..BINS);
                if cost < best.0 {
                    best = (cost, split);
                }
            }
            // A stable partition: the tree's order is the scene's within each side.
            let (left, right): (Vec<u32>, Vec<u32>) =
                tree.order[from..to].iter().partition(|&&t| bin(t) < best.1);
            if left.is_empty() || right.is_empty() {
                continue;
            }
            let middle = from + left.len();
            tree.order[from..middle].copy_from_slice(&left);
            tree.order[middle..to].copy_from_slice(&right);
            let child = tree.nodes.len();
            tree.nodes.push(tree.nodes[node]);
            tree.nodes.push(tree.nodes[node]);
            tree.nodes[node] = Node { low, high, first: child as u32, count: 0 };
            work.push((child, from, middle));
            work.push((child + 1, middle, to));
        }
        tree
    }

    /// The tree as the card walks it (`frost_gfx`'s `relight.wgsl`, `walk`), appended to
    /// `out`: its nodes, eight words each (low corner, high corner, first child or
    /// triangle, how many triangles), then its triangles in its order, ten words each (three
    /// corners, the triangle's place in the list it was made from). Where each starts.
    pub(crate) fn put(&self, out: &mut Vec<u32>) -> (u32, u32) {
        let nodes = out.len() as u32;
        for node in &self.nodes {
            out.extend(node.low.iter().chain(&node.high).map(|v| v.to_bits()));
            out.extend([node.first, node.count]);
        }
        let tris = out.len() as u32;
        for &t in &self.order {
            out.extend(self.corners[t as usize].iter().flatten().map(|v| v.to_bits()));
            out.push(t);
        }
        (nodes, tris)
    }

    /// Where the ray from `at` along `dir` enters the node's box, if it does before `most`.
    fn enters(node: &Node, at: [f32; 3], inverse: [f32; 3], most: f32) -> Option<f32> {
        let (mut near, mut far) = (0.0f32, most);
        for k in 0..3 {
            let a = (node.low[k] - at[k]) * inverse[k];
            let b = (node.high[k] - at[k]) * inverse[k];
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        (near <= far).then_some(near)
    }

    /// Möller and Trumbore's test: how far along the ray it meets triangle `t`, and from
    /// which side.
    fn meets(&self, t: u32, at: [f32; 3], dir: [f32; 3]) -> Option<(f32, bool)> {
        let [a, b, c] = self.corners[t as usize];
        let e1 = [0, 1, 2].map(|k| b[k] - a[k]);
        let e2 = [0, 1, 2].map(|k| c[k] - a[k]);
        let p = cross(dir, e2);
        let det = dot(e1, p);
        if det.abs() < 1e-12 {
            return None;
        }
        let inv = 1.0 / det;
        let s = [0, 1, 2].map(|k| at[k] - a[k]);
        let u = dot(s, p) * inv;
        if !(0.0..=1.0).contains(&u) {
            return None;
        }
        let q = cross(s, e1);
        let v = dot(dir, q) * inv;
        if v < 0.0 || u + v > 1.0 {
            return None;
        }
        let t = dot(e2, q) * inv;
        (t > 0.0).then_some((t, det > 0.0))
    }

    /// The first triangle the ray from `at` along `dir` (one long) meets before `most`;
    /// with `any`, the first found, which is enough for a shadow.
    pub(crate) fn cast(&self, at: [f32; 3], dir: [f32; 3], most: f32, any: bool) -> Option<Met> {
        if self.order.is_empty() {
            return None;
        }
        let inverse = dir.map(|d| if d == 0.0 { f32::MAX } else { 1.0 / d });
        let mut best: Option<Met> = None;
        let mut most = most;
        let mut stack = [0u32; 64];
        let mut depth = 1;
        while depth > 0 {
            depth -= 1;
            let node = &self.nodes[stack[depth] as usize];
            if Self::enters(node, at, inverse, most).is_none() {
                continue;
            }
            if node.count > 0 {
                for &t in &self.order[node.first as usize..(node.first + node.count) as usize] {
                    if let Some((along, front)) = self.meets(t, at, dir) {
                        let nearer = along < most || (along == most && best.is_some_and(|b| t < b.triangle));
                        if nearer {
                            most = along;
                            best = Some(Met { t: along, triangle: t, front });
                            if any {
                                return best;
                            }
                        }
                    }
                }
                continue;
            }
            let (l, r) = (node.first, node.first + 1);
            let near = |i: u32| Self::enters(&self.nodes[i as usize], at, inverse, most);
            // The farther first onto the stack, so the nearer is walked first.
            let (first, second) = match (near(l), near(r)) {
                (Some(a), Some(b)) if b < a => (r, Some(l)),
                (Some(_), Some(_)) => (l, Some(r)),
                (Some(_), None) => (l, None),
                (None, Some(_)) => (r, None),
                (None, None) => continue,
            };
            if let Some(second) = second {
                if depth < stack.len() {
                    stack[depth] = second;
                    depth += 1;
                }
            }
            if depth < stack.len() {
                stack[depth] = first;
                depth += 1;
            }
        }
        best
    }
}

pub(crate) fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_meets_the_nearest_of_many_triangles_and_says_its_side() {
        // A row of squares along z, each two triangles facing +z.
        let mut corners = Vec::new();
        for i in 0..40 {
            let z = -(i as f32);
            corners.push([[-1.0, -1.0, z], [1.0, -1.0, z], [1.0, 1.0, z]]);
            corners.push([[-1.0, -1.0, z], [1.0, 1.0, z], [-1.0, 1.0, z]]);
        }
        let tree = Bvh::new(corners);
        let met = tree.cast([0.2, 0.1, 5.0], [0.0, 0.0, -1.0], f32::MAX, false).unwrap();
        assert_eq!((met.t, met.triangle / 2, met.front), (5.0, 0, true));
        let back = tree.cast([0.2, 0.1, -50.0], [0.0, 0.0, 1.0], f32::MAX, false).unwrap();
        assert_eq!((back.t, back.triangle / 2, back.front), (11.0, 39, false));
        assert!(tree.cast([0.2, 0.1, 5.0], [0.0, 0.0, -1.0], 4.0, true).is_none());
        assert!(tree.cast([3.0, 0.0, 5.0], [0.0, 0.0, -1.0], f32::MAX, false).is_none());
    }
}
