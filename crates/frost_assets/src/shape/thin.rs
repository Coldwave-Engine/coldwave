//! Fewer triangles for the same surface: a corner is moved onto a neighbour, the cheapest
//! first, where the cost is how far the neighbour lies from the planes of every triangle the
//! moved corner ever stood for (Garland and Heckbert's quadrics). No corner is made, so
//! every level of detail draws from the corners of the whole mesh. A hard edge and the line
//! between two materials or two colours hold their line: each adds planes through it,
//! square to its faces, so a corner on one moves along it for nothing and off it only when
//! the budget leaves no cheaper move; and a corner on the line between two paints never
//! leaves that line. No triangle may turn away from the whole mesh, however many moves turn
//! it a little: at each of its corners it faces as some triangle there did at first. Ties
//! are broken by the corners' numbers, so the same mesh thins the same way on every machine.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::contour::Raw;
use super::{cross, dot, sub, unit, V3};

/// Two faces whose directions are further apart than this (their dot product below it)
/// meet in a hard edge: about 25 degrees.
const HARD: f64 = 0.906;

/// How much more a hard edge's planes weigh than a face's.
const HELD: f64 = 4.0;

/// Two directions face apart below this (their dot product): over some 70 degrees.
pub(super) const APART: f64 = 0.3;

/// What a triangle is painted: its material, and its paint where it is of one alone (none
/// within a smooth join of two).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Kind {
    pub slot: u32,
    pub paint: Option<u32>,
}

impl Kind {
    /// Whether what is between two triangles is a line to hold: two materials, or two
    /// paints with no smooth join between them.
    fn parted(self, other: Self) -> bool {
        self.slot != other.slot || self.paint.zip(other.paint).is_some_and(|(a, b)| a != b)
    }
}

/// A plane's quadric, or a sum of them: the ten numbers of a symmetric 4 by 4 matrix.
type Quadric = [f64; 10];

fn plane(n: V3, through: V3) -> Quadric {
    let d = -(n[0] * through[0] + n[1] * through[1] + n[2] * through[2]);
    [
        n[0] * n[0],
        n[0] * n[1],
        n[0] * n[2],
        n[0] * d,
        n[1] * n[1],
        n[1] * n[2],
        n[1] * d,
        n[2] * n[2],
        n[2] * d,
        d * d,
    ]
}

/// The sum of the squared distances from `p` to a quadric's planes.
fn cost(q: &Quadric, [x, y, z]: V3) -> f64 {
    let sum = q[0] * x * x
        + 2.0 * q[1] * x * y
        + 2.0 * q[2] * x * z
        + 2.0 * q[3] * x
        + q[4] * y * y
        + 2.0 * q[5] * y * z
        + 2.0 * q[6] * y
        + q[7] * z * z
        + 2.0 * q[8] * z
        + q[9];
    sum.max(0.0)
}

fn edge(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

/// A move in the queue: its cost's bits (a cost is never below nought, so they order as it
/// does), the corner, the neighbour it moves onto, and what the two were raised to then.
type Move = (u64, u32, u32, u32, u32);

/// A mesh being thinned.
pub(super) struct Thinner<'a> {
    points: &'a [V3],
    triangles: Vec<[u32; 3]>,
    /// What each triangle is painted, which a move never changes.
    kinds: &'a [Kind],
    alive: Vec<bool>,
    left: usize,
    /// Each corner's triangles, now and in the whole mesh.
    around: Vec<Vec<u32>>,
    first: &'a [Vec<u32>],
    /// The way each triangle faced in the whole mesh; none for one with no area.
    faces: Vec<Option<V3>>,
    quadrics: Vec<Quadric>,
    /// Raised when a corner's triangles change, and when its quadric does.
    moved: Vec<u32>,
    summed: Vec<u32>,
    heap: BinaryHeap<Reverse<Move>>,
    /// The dearest move made so far.
    worst: f64,
}

impl<'a> Thinner<'a> {
    /// The mesh `raw`, whose corners have the triangles `fans` says, painted as `kinds` says.
    pub(super) fn new(raw: &'a Raw, fans: &'a [Vec<u32>], kinds: &'a [Kind]) -> Self {
        let (points, triangles) = (raw.points.as_slice(), raw.triangles.clone());
        let mut quadrics = vec![[0.0; 10]; points.len()];
        let mut faces = Vec::with_capacity(triangles.len());
        for three in &triangles {
            let [a, b, c] = three.map(|corner| points[corner as usize]);
            let face = unit(cross(sub(b, a), sub(c, a)));
            faces.push(face);
            if let Some(face) = face {
                let q = plane(face, a);
                for corner in three {
                    (0..10).for_each(|i| quadrics[*corner as usize][i] += q[i]);
                }
            }
        }
        // Every edge with its triangles, in order: hard where it has not two, where they
        // are of two paints, or where they turn.
        let mut edges: Vec<(u32, u32, u32)> = Vec::with_capacity(triangles.len() * 3);
        for (at, [a, b, c]) in triangles.iter().enumerate() {
            for (from, to) in [(a, b), (b, c), (c, a)] {
                let (low, high) = edge(*from, *to);
                edges.push((low, high, at as u32));
            }
        }
        edges.sort_unstable();
        for group in edges.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
            let (a, b) = (group[0].0, group[0].1);
            let turns = match group {
                [one, other] => {
                    let (n, m) = (faces[one.2 as usize], faces[other.2 as usize]);
                    kinds[one.2 as usize].parted(kinds[other.2 as usize])
                        || n.zip(m).is_none_or(|(n, m)| dot(n, m) < HARD)
                }
                _ => true,
            };
            if !turns {
                continue;
            }
            // The edge holds its line: a plane through it square to each of its faces.
            let along = sub(points[b as usize], points[a as usize]);
            for (.., triangle) in group {
                let Some(wall) = faces[*triangle as usize].and_then(|n| unit(cross(along, n))) else {
                    continue;
                };
                let q = plane(wall, points[a as usize]);
                for corner in [a, b] {
                    (0..10).for_each(|i| quadrics[corner as usize][i] += HELD * q[i]);
                }
            }
        }
        let count = triangles.len();
        let mut thinner = Thinner {
            points,
            kinds,
            alive: vec![true; count],
            left: count,
            triangles,
            around: fans.to_vec(),
            first: fans,
            faces,
            quadrics,
            moved: vec![0; points.len()],
            summed: vec![0; points.len()],
            heap: BinaryHeap::new(),
            worst: 0.0,
        };
        for corner in 0..points.len() as u32 {
            thinner.offer(corner);
        }
        thinner
    }

    /// The corners that share a triangle with `corner`, in order, each once.
    fn beside(&self, corner: u32) -> Vec<u32> {
        let mut found: Vec<u32> = self.around[corner as usize]
            .iter()
            .flat_map(|triangle| self.triangles[*triangle as usize])
            .filter(|other| *other != corner)
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    /// Puts the move of `from` onto `to` in the queue, at what it costs now.
    fn queue(&mut self, from: u32, to: u32) {
        let mut sum = self.quadrics[from as usize];
        (0..10).for_each(|i| sum[i] += self.quadrics[to as usize][i]);
        let cost = cost(&sum, self.points[to as usize]);
        let entry = (cost.to_bits(), from, to, self.moved[from as usize], self.summed[to as usize]);
        self.heap.push(Reverse(entry));
    }

    /// Puts every move of `from` onto a neighbour in the queue.
    fn offer(&mut self, from: u32) {
        for to in self.beside(from) {
            self.queue(from, to);
        }
    }

    /// Whether two of `triangles` are parted by a line to hold.
    fn lined(&self, triangles: &[u32]) -> bool {
        let kind = |triangle: &u32| self.kinds[*triangle as usize];
        triangles.iter().any(|one| triangles.iter().any(|other| kind(one).parted(kind(other))))
    }

    /// Whether `from` may move onto `to`: the mesh stays one sheet, and no triangle turns
    /// away from the whole mesh or loses its area.
    fn sound(&self, from: u32, to: u32) -> bool {
        let shared: Vec<u32> = self.around[from as usize]
            .iter()
            .filter(|triangle| self.triangles[**triangle as usize].contains(&to))
            .copied()
            .collect();
        let mut third: Vec<u32> = shared
            .iter()
            .flat_map(|triangle| self.triangles[*triangle as usize])
            .filter(|corner| *corner != from && *corner != to)
            .collect();
        third.sort_unstable();
        let theirs = self.beside(to);
        let common: Vec<u32> =
            self.beside(from).into_iter().filter(|c| theirs.binary_search(c).is_ok()).collect();
        if shared.is_empty() || common != third {
            return false;
        }
        // A corner on the line between two paints moves along that line only, so what is
        // painted keeps its outline however few triangles are left.
        if self.lined(&self.around[from as usize]) && !self.lined(&shared) {
            return false;
        }
        let target = self.points[to as usize];
        for triangle in &self.around[from as usize] {
            let three = self.triangles[*triangle as usize];
            if three.contains(&to) {
                continue;
            }
            let [a, b, c] = three.map(|corner| self.points[corner as usize]);
            let [d, e, f] =
                three.map(|corner| if corner == from { target } else { self.points[corner as usize] });
            let (before, after) = (cross(sub(b, a), sub(c, a)), cross(sub(e, d), sub(f, d)));
            if dot(after, after) <= dot(before, before) * 1e-6 {
                return false;
            }
            let Some(face) = unit(after) else { return false };
            let at = three.map(|corner| if corner == from { to } else { corner });
            if !at.iter().all(|corner| self.faced(*corner, face)) {
                return false;
            }
        }
        true
    }

    /// Whether a triangle of the whole mesh at `corner` faced within some 70 degrees of `face`.
    fn faced(&self, corner: u32, face: V3) -> bool {
        let first = &self.first[corner as usize];
        first.iter().any(|triangle| self.faces[*triangle as usize].is_some_and(|was| dot(was, face) > APART))
    }

    fn apply(&mut self, from: u32, to: u32) {
        let ring = self.beside(from);
        for triangle in std::mem::take(&mut self.around[from as usize]) {
            let three = &mut self.triangles[triangle as usize];
            if three.contains(&to) {
                self.alive[triangle as usize] = false;
                self.left -= 1;
                for corner in *three {
                    self.around[corner as usize].retain(|other| *other != triangle);
                }
            } else {
                three.iter_mut().filter(|corner| **corner == from).for_each(|corner| *corner = to);
                self.around[to as usize].push(triangle);
            }
        }
        self.around[to as usize].sort_unstable();
        let q = self.quadrics[from as usize];
        (0..10).for_each(|i| self.quadrics[to as usize][i] += q[i]);
        self.summed[to as usize] += 1;
        for corner in ring {
            self.moved[corner as usize] += 1;
            self.offer(corner);
        }
    }

    /// Thins while a move costs no more than `free` metres (the surface is as good as
    /// kept) or more than `most` triangles are left. Says how far, at most, the surface
    /// has moved since the whole mesh, in metres.
    pub(super) fn thin(&mut self, most: usize, free: f64) -> f64 {
        while let Some(Reverse(entry)) = self.heap.pop() {
            let (bits, from, to, moved, summed) = entry;
            let cost = f64::from_bits(bits);
            if cost > free * free && self.left <= most {
                self.heap.push(Reverse(entry));
                break;
            }
            if self.moved[from as usize] != moved || self.around[from as usize].is_empty() {
                continue;
            }
            // Another corner moved onto `to` meanwhile: the move is still there, no cheaper.
            if self.summed[to as usize] != summed {
                self.queue(from, to);
                continue;
            }
            if !self.sound(from, to) {
                continue;
            }
            // How far the surface went is at most how far the corner did, and (a corner
            // moved in its own flat or along its own edge) no more than the cost says.
            let way = sub(self.points[to as usize], self.points[from as usize]);
            self.worst = self.worst.max(cost.min(dot(way, way)));
            self.apply(from, to);
        }
        self.worst.sqrt()
    }

    /// The triangles left, in the order they were given, each with what it is painted.
    pub(super) fn left(&self) -> Vec<([u32; 3], Kind)> {
        (0..self.triangles.len())
            .filter(|at| self.alive[*at])
            .map(|at| (self.triangles[at], self.kinds[at]))
            .collect()
    }
}
