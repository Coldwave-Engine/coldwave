//! A model's coat, worked out once from its corners: where each tuft is rooted, which way it
//! lies there, and the order the tufts are drawn in.
//!
//! - Roots are spread evenly by rank: the first of any count are as far from each other as
//!   that many can be, so a far coat is the first of the same tufts and none jumps.
//! - Hair lies away from the nose (the model's farthest corner toward +z), along the skin:
//!   over the head and back, down the legs, out along the tail; and a little downward. A
//!   `comb` picture says it instead, with how long and how thick it grows, on the parts that
//!   wear a picture of their own; a plain-coloured part (a paw's pad, a whisker) is bare.
//! - A tuft's tip lies on the roots of those before it, so the coat is drawn from where the
//!   hair points to where it comes from, as tiles are laid on a roof, and nothing is sorted
//!   as the eye moves.
//!
//! Whole numbers and `+ - * / sqrt` alone, so a coat is the same on every machine.
//!
//! It is long work for one frame, so [`grow`] stops now and then ([`pause`]) for whoever asked
//! ([`crate::fur::Growing`]) to go on with it, in the same frame or a later one.

use crate::grounds::grass::mixed;
use crate::meshes::{Look, Parts};
use frost_gfx::MeshData;
use std::cmp::Reverse;

/// The levels of a coat: all its tufts, a quarter of them and a sixteenth, each drawn no
/// smaller than the count shown; and how many rows of corners a tuft of each has, two a row.
/// As wide at its tip as at its root: its hairs end in points and it does not.
pub(super) const ROWS: [usize; 3] = [4, 3, 2];

/// How many meshes a level is in, each its next tufts by rank, so that little more is drawn
/// than is shown.
pub(super) const PIECES: usize = 4;

/// How many tufts share a lock.
const LOCK: usize = 24;

/// How far over the skin the longest hair lies, beside its length: nearer than that to bare
/// skin, hair shortens and turns from it.
const BORDER: f32 = 0.8;

/// Stops here once, for whoever runs the growing to see how long it has been at it.
async fn pause() {
    let mut been = false;
    std::future::poll_fn(|_| match std::mem::replace(&mut been, true) {
        true => std::task::Poll::Ready(()),
        false => std::task::Poll::Pending,
    })
    .await;
}

/// [`pause`] at every 64th of many small things: some tenths of a millisecond on a desktop.
async fn rest(at: usize) {
    if at % 64 == 63 {
        pause().await;
    }
}

/// A coat: its meshes ([`PIECES`] of each of [`ROWS`] levels for each look its body has), how
/// many tufts, how much skin one has where hair is longest, how long most of it is (0 to 1),
/// and how far a lock reaches.
pub(super) struct Coat {
    pub(super) parts: Parts,
    pub(super) count: usize,
    pub(super) each: f32,
    pub(super) long: f32,
    pub(super) reach: f32,
}

/// What a `comb` picture says: its size and its pixels (red and green the way along u and
/// up v, 128 none; blue how long; alpha how thick it stands).
pub(super) type Comb<'a> = (u32, u32, &'a [u8]);

type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn plus(a: V3, b: V3, by: f32) -> V3 {
    [a[0] + b[0] * by, a[1] + b[1] * by, a[2] + b[2] * by]
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `a` one long; as it is where it has no length.
fn unit(a: V3) -> V3 {
    let long = dot(a, a).sqrt();
    if long > 1e-12 {
        a.map(|n| n / long)
    } else {
        a
    }
}

/// `a` laid on the surface that faces `n`, one long.
fn laid(a: V3, n: V3) -> V3 {
    unit(plus(a, n, -dot(a, n)))
}

/// From 0 to 1, the `at`th number of thing `of`.
fn chance(of: u64, at: u64) -> f32 {
    (mixed(of.wrapping_mul(8) ^ 0x6675_7200 ^ at) >> 40) as f32 / (1u64 << 24) as f32
}

/// The body's skin in one piece: every part's corners, one after another, those at one place
/// one point; its triangles by corner, each with its part.
struct Skin<'a> {
    body: &'a [(MeshData, Look)],
    comb: Option<Comb<'a>>,
    /// How long the longest hair is.
    length: f32,
    /// Places of the skin the comb leaves bare, close together, as [`split`] orders them.
    bald: Vec<Bald>,
    /// Of each corner, its part and its place there; and its point.
    corners: Vec<(u32, u32)>,
    point: Vec<u32>,
    points: Vec<V3>,
    /// Of each point, one of its corners.
    corner: Vec<u32>,
    triangles: Vec<[u32; 3]>,
    /// The points beside each, those of point `p` from `first[p]` to `first[p + 1]`.
    first: Vec<u32>,
    beside: Vec<u32>,
}

impl<'a> Skin<'a> {
    async fn new(body: &'a [(MeshData, Look)], comb: Option<Comb<'a>>, length: f32) -> Self {
        let mut found: std::collections::HashMap<[u32; 3], u32> = std::collections::HashMap::new();
        let (mut corners, mut point) = (Vec::new(), Vec::new());
        let (mut points, mut corner) = (Vec::new(), Vec::new());
        let mut triangles = Vec::new();
        for (part, (data, look)) in body.iter().enumerate() {
            if look.blend || comb.is_some() && look.base.is_none() {
                continue;
            }
            let base = corners.len() as u32;
            for (at, p) in data.positions.iter().enumerate() {
                corners.push((part as u32, at as u32));
                // -0.0 and 0.0 are one place.
                let key = p.map(|n| (n + 0.0).to_bits());
                point.push(*found.entry(key).or_insert_with(|| {
                    points.push(*p);
                    corner.push(corners.len() as u32 - 1);
                    points.len() as u32 - 1
                }));
            }
            triangles.extend(
                data.indices.as_chunks::<3>().0.iter().map(|t| [base + t[0], base + t[1], base + t[2]]),
            );
        }
        let mut pairs = Vec::with_capacity(triangles.len() * 6);
        for t in &triangles {
            let [a, b, c] = t.map(|corner| point[corner as usize]);
            pairs.extend([(a, b), (b, a), (b, c), (c, b), (c, a), (a, c)]);
        }
        pause().await;
        pairs.sort_unstable();
        pairs.dedup();
        let mut first = vec![0u32; points.len() + 1];
        pairs.iter().for_each(|(from, _)| first[*from as usize + 1] += 1);
        for at in 1..first.len() {
            first[at] += first[at - 1];
        }
        let beside = pairs.into_iter().map(|(_, to)| to).collect();
        let mut skin = Self {
            body,
            comb,
            length,
            bald: Vec::new(),
            corners,
            point,
            points,
            corner,
            triangles,
            first,
            beside,
        };
        pause().await;
        skin.find_bald().await;
        skin
    }

    /// Finds the skin the comb leaves bare: places a tenth of [`BORDER`] apart.
    async fn find_bald(&mut self) {
        let Some(comb) = self.comb.filter(|_| self.length > 0.0) else { return };
        for (at, t) in self.triangles.clone().into_iter().enumerate() {
            rest(at).await;
            let p = self.places(t);
            let sides = [sub(p[1], p[0]), sub(p[2], p[0]), sub(p[2], p[1])];
            let widest = sides.into_iter().map(|side| dot(side, side)).fold(0.0, f32::max).sqrt();
            let many = ((widest / (0.1 * BORDER * self.length)) as usize + 1).min(64);
            let face = unit(cross(sides[0], sides[1]));
            for (a, b) in (0..many).flat_map(|a| (0..many - a).map(move |b| (a, b))) {
                let [a, b] = [a, b].map(|n| (n as f32 + 1.0 / 3.0) / many as f32);
                let of = [1.0 - a - b, a, b];
                let [_, _, blue, alpha] = combed(comb, self.uv_at(t, of));
                if blue < 5 || alpha < 40 {
                    let at = (0..3).fold([0.0; 3], |sum, k| plus(sum, p[k], of[k]));
                    self.bald.push(Bald { at, face, made: self.bald.len() as u32 });
                }
            }
        }
        pause().await;
        split(&mut self.bald, 0);
    }

    /// How far a place of triangle `t` is from the bare skin near it that faces as it does, in
    /// [`BORDER`]s, below `within` (1 at most), and which way that lies; none farther off.
    fn bare(&self, t: [u32; 3], of: V3, within: f32) -> Option<(f32, V3)> {
        let p = self.places(t);
        let at = (0..3).fold([0.0; 3], |sum, k| plus(sum, p[k], of[k]));
        let face = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        let mut nearest = ((BORDER * self.length * within).powi(2), None);
        nearest_of(&self.bald, 0, (at, face), &mut nearest);
        nearest.1.map(|(to, _)| (nearest.0.sqrt() / (BORDER * self.length), unit(to)))
    }

    fn near(&self, point: usize) -> &[u32] {
        &self.beside[self.first[point] as usize..self.first[point + 1] as usize]
    }

    fn data(&self, corner: u32) -> (&MeshData, usize) {
        let (part, at) = self.corners[corner as usize];
        (&self.body[part as usize].0, at as usize)
    }

    fn places(&self, t: [u32; 3]) -> [V3; 3] {
        t.map(|corner| self.points[self.point[corner as usize] as usize])
    }

    fn uv(&self, corner: u32) -> [f32; 2] {
        let (data, at) = self.data(corner);
        data.uvs.get(at).copied().unwrap_or_default()
    }

    /// The hair at a place of triangle `t` that is `of` each of its corners: how long it grows
    /// there, 0 (none) to 1 (its colour's alpha, by the comb's blue), and how thick it stands.
    /// Where it thins out it is shorter too, and none reaches the bare skin beside it.
    fn hair(&self, t: [u32; 3], of: V3) -> (f32, f32) {
        let own = |corner| {
            let (data, at) = self.data(corner);
            data.colors.get(at).map_or(1.0, |c| f32::from(c[3]) / 255.0)
        };
        let long = (0..3).map(|k| own(t[k]) * of[k]).sum::<f32>();
        self.comb.map_or((long, 1.0), |comb| {
            let [_, _, blue, alpha] = combed(comb, self.uv_at(t, of));
            let thick = f32::from(alpha) / 255.0;
            let long = long * f32::from(blue) / 255.0 * (thick / 0.6).min(1.0);
            // A hair farther than it is long from bare skin is as long as it is.
            (self.bare(t, of, (long * 1.001).min(1.0)).map_or(long, |(far, _)| long.min(far)), thick)
        })
    }

    fn uv_at(&self, t: [u32; 3], of: V3) -> [f32; 2] {
        (0..3).fold([0.0; 2], |sum, k| {
            let own = self.uv(t[k]);
            [sum[0] + own[0] * of[k], sum[1] + own[1] * of[k]]
        })
    }

    /// How far the uv of triangle `t` moves for one step along `way` over it.
    fn slope(&self, t: [u32; 3], way: V3) -> [f32; 2] {
        let p = self.places(t);
        let own = t.map(|corner| self.uv(corner));
        let (a, b) = (sub(p[1], p[0]), sub(p[2], p[0]));
        let (aa, ab, bb) = (dot(a, a), dot(a, b), dot(b, b));
        let (wa, wb) = (dot(way, a), dot(way, b));
        let whole = aa * bb - ab * ab;
        if whole <= 1e-6 * aa * bb {
            return [0.0; 2];
        }
        let (s, r) = ((wa * bb - wb * ab) / whole, (wb * aa - wa * ab) / whole);
        [0, 1].map(|k| s * (own[1][k] - own[0][k]) + r * (own[2][k] - own[0][k]))
    }

    /// Which way the comb says hair lies there, on a skin that faces `face`; none where it
    /// says nothing.
    fn combed(&self, t: [u32; 3], of: V3, face: V3) -> Option<V3> {
        let [red, green, ..] = combed(self.comb?, self.uv_at(t, of));
        let [along, up] = [red, green].map(|n| (f32::from(n) - 128.0) / 127.0);
        if along * along + up * up < 0.001 {
            return None;
        }
        // Which way u and v run over this triangle.
        let p = self.places(t);
        let own = t.map(|corner| self.uv(corner));
        let (a, b) = (sub(p[1], p[0]), sub(p[2], p[0]));
        let [ua, va] = [own[1][0] - own[0][0], own[1][1] - own[0][1]];
        let [ub, vb] = [own[2][0] - own[0][0], own[2][1] - own[0][1]];
        let turn = if ua * vb - ub * va < 0.0 { -1.0 } else { 1.0 };
        let u = laid(plus(a.map(|n| n * vb), b, -va).map(|n| n * turn), face);
        let v = laid(plus(b.map(|n| n * ua), a, -ub).map(|n| n * turn), face);
        Some(laid(plus(u.map(|n| n * along), v, -up), face))
    }

    /// How far each point is from the nose along the skin: from the farthest point toward
    /// +z (-z when `nose` is -1), and for a piece that does not touch it from that piece's
    /// own, as far as the crow flies.
    fn away(&self, nose: f32) -> Vec<f32> {
        let mut order: Vec<u32> = (0..self.points.len() as u32).collect();
        order.sort_unstable_by(|a, b| {
            let z = |at: u32| self.points[at as usize][2] * nose;
            z(*b).total_cmp(&z(*a)).then(a.cmp(b))
        });
        let mut away = vec![f32::INFINITY; self.points.len()];
        let mut next = std::collections::BinaryHeap::new();
        let Some(nose) = order.first().map(|nose| self.points[*nose as usize]) else { return away };
        for start in order {
            if away[start as usize].is_finite() {
                continue;
            }
            let from = sub(self.points[start as usize], nose);
            away[start as usize] = dot(from, from).sqrt();
            next.push(Reverse((away[start as usize].to_bits(), start)));
            // Distances are never below 0, so their bits are in their order.
            while let Some(Reverse((bits, at))) = next.pop() {
                let far = f32::from_bits(bits);
                if far > away[at as usize] {
                    continue;
                }
                for &to in self.near(at as usize) {
                    let step = sub(self.points[to as usize], self.points[at as usize]);
                    let through = far + dot(step, step).sqrt();
                    if through < away[to as usize] {
                        away[to as usize] = through;
                        next.push(Reverse((through.to_bits(), to)));
                    }
                }
            }
        }
        away
    }

    /// Which way each point faces: its triangles' normals, by their size.
    fn faces(&self) -> Vec<V3> {
        let mut faces = vec![[0.0f32; 3]; self.points.len()];
        for t in &self.triangles {
            let [a, b, c] = t.map(|corner| self.point[corner as usize] as usize);
            let n = cross(sub(self.points[b], self.points[a]), sub(self.points[c], self.points[a]));
            [a, b, c].into_iter().for_each(|at| faces[at] = plus(faces[at], n, 1.0));
        }
        faces.into_iter().map(unit).collect()
    }

    /// Which way hair lies at each point, and how far down the coat each is: what grows along
    /// it. With no comb, away from the nose; with one, as it says, and down the coat from
    /// whichever end of the body the hair comes from.
    async fn lie(&self) -> (Vec<V3>, Vec<f32>) {
        let faces = self.faces();
        let away = self.away(1.0);
        pause().await;
        let ways = self.ways(&away, &faces);
        pause().await;
        if self.comb.is_none() {
            return (ways, away);
        }
        let mut said = vec![[0.0f32; 3]; self.points.len()];
        for t in &self.triangles {
            let at = t.map(|corner| self.point[corner as usize] as usize);
            let Some(way) = self.combed(
                *t,
                [1.0 / 3.0; 3],
                unit(at.iter().fold([0.0; 3], |sum, at| plus(sum, faces[*at], 1.0))),
            ) else {
                continue;
            };
            at.into_iter().for_each(|at| said[at] = plus(said[at], way, 1.0));
        }
        let agree = said.iter().zip(&ways).map(|(a, b)| dot(*a, *b)).sum::<f32>();
        let mut down = if agree < 0.0 { self.away(-1.0) } else { away };
        let said: Vec<V3> = said.into_iter().map(unit).collect();
        // The number whose slope is nearest the comb's way, found from how far the nose is.
        // Along each way from a point to one beside it the comb's own slope is always the same.
        let rise: Vec<f32> = (0..down.len())
            .flat_map(|at| self.near(at).iter().map(move |to| (at, *to as usize)))
            .map(|(at, to)| 0.5 * dot(plus(said[at], said[to], 1.0), sub(self.points[at], self.points[to])))
            .collect();
        for _ in 0..200 {
            pause().await;
            down = (0..down.len())
                .map(|at| {
                    let near = self.near(at);
                    let rise = &rise[self.first[at] as usize..];
                    let sum: f32 = near.iter().zip(rise).map(|(to, rise)| down[*to as usize] + rise).sum();
                    if near.is_empty() {
                        down[at]
                    } else {
                        sum / near.len() as f32
                    }
                })
                .collect();
        }
        let least = down.iter().copied().fold(f32::MAX, f32::min);
        down.iter_mut().for_each(|n| *n -= least);
        (ways, down)
    }

    /// Which way hair lies at each point with no comb: as `away` grows fastest along the skin
    /// and a little downward, smoothed over its neighbours.
    fn ways(&self, away: &[f32], faces: &[V3]) -> Vec<V3> {
        let mut ways = vec![[0.0f32; 3]; self.points.len()];
        for t in &self.triangles {
            let at = t.map(|corner| self.point[corner as usize] as usize);
            let p = at.map(|at| self.points[at]);
            let n = unit(cross(sub(p[1], p[0]), sub(p[2], p[0])));
            // The slope of what is linear over the triangle, times its area.
            let mut slope = [0.0f32; 3];
            for k in 0..3 {
                let across = cross(n, sub(p[(k + 2) % 3], p[(k + 1) % 3]));
                slope = plus(slope, across, away[at[k]] - away[at[0]]);
            }
            at.into_iter().for_each(|at| ways[at] = plus(ways[at], slope, 1.0));
        }
        let down = [0.0, -1.0, 0.0];
        for (way, face) in ways.iter_mut().zip(faces) {
            *way = laid(plus(laid(*way, *face), down, 0.3), *face);
        }
        for _ in 0..8 {
            ways = (0..ways.len())
                .map(|at| {
                    let sum =
                        self.near(at).iter().fold(ways[at], |sum, to| plus(sum, ways[*to as usize], 1.0));
                    laid(sum, faces[at])
                })
                .collect();
        }
        ways
    }
}

/// One tuft, in the body's frame at rest.
struct Tuft {
    triangle: u32,
    /// How much of each of the triangle's corners it is.
    of: V3,
    at: V3,
    /// How long its hair grows there, 0 to 1.
    long: f32,
}

/// A place of the skin no hair grows on, and which way it faces.
struct Bald {
    at: V3,
    face: V3,
    /// How many were made before it.
    made: u32,
}

/// Puts `places` in the order [`nearest_of`] reads: the middle one splits the others by one
/// side, and each half is split the same by the next.
fn split(places: &mut [Bald], side: usize) {
    if places.len() <= LEAF {
        return;
    }
    let middle = places.len() / 2;
    let (low, _, high) = places.select_nth_unstable_by(middle, |a, b| a.at[side].total_cmp(&b.at[side]));
    split(low, (side + 1) % 3);
    split(high, (side + 1) % 3);
}

/// How many places [`split`] leaves together.
const LEAF: usize = 8;

/// The nearest place found yet: how far, squared, the way there and its number.
type Nearest = (f32, Option<(V3, u32)>);

/// Finds the place nearest `at` that faces as `face` does, nearer than `nearest` already is;
/// of two as near the one made later, so that the order [`split`] left them in says nothing.
fn nearest_of(places: &[Bald], side: usize, (at, face): (V3, V3), nearest: &mut Nearest) {
    let mut look = |place: &Bald| {
        let to = sub(place.at, at);
        let far = dot(to, to);
        let first =
            far < nearest.0 || far == nearest.0 && nearest.1.is_some_and(|(_, made)| place.made > made);
        if first && dot(place.face, face) > 0.0 {
            *nearest = (far, Some((to, place.made)));
        }
    };
    if places.len() <= LEAF {
        return places.iter().for_each(look);
    }
    let (low, high) = places.split_at(places.len() / 2);
    let (middle, high) = (&high[0], &high[1..]);
    look(middle);
    let past = at[side] - middle.at[side];
    let (own, other) = if past < 0.0 { (low, high) } else { (high, low) };
    nearest_of(own, (side + 1) % 3, (at, face), nearest);
    if past * past <= nearest.0 {
        nearest_of(other, (side + 1) % 3, (at, face), nearest);
    }
}

/// Points of one size of cell found by where they are.
struct Grid {
    cell: f32,
    heads: Vec<u32>,
    next: Vec<u32>,
}

impl Grid {
    fn new(cell: f32, most: usize) -> Self {
        Self { cell, heads: vec![u32::MAX; most.next_power_of_two().max(1024)], next: Vec::new() }
    }

    fn head(&self, cell: [i32; 3]) -> usize {
        let [x, y, z] = cell.map(|n| n as u32);
        let h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ z.wrapping_mul(0xC2B2_AE3D);
        (h ^ (h >> 15)) as usize & (self.heads.len() - 1)
    }

    fn cell(&self, at: V3) -> [i32; 3] {
        at.map(|n| (n / self.cell).floor() as i32)
    }

    /// Keeps the point `at` as the next number.
    fn push(&mut self, at: V3) {
        let head = self.head(self.cell(at));
        self.next.push(self.heads[head]);
        self.heads[head] = self.next.len() as u32 - 1;
    }

    /// Hands `each` the number of every point kept within a cell of `at` (and some farther),
    /// until it says to stop.
    fn round(&self, at: V3, mut each: impl FnMut(usize) -> bool) {
        let [x, y, z] = self.cell(at);
        for k in 0..27 {
            let cell = [x + k % 3 - 1, y + k / 3 % 3 - 1, z + k / 9 - 1];
            let mut at = self.heads[self.head(cell)];
            while at != u32::MAX {
                if !each(at as usize) {
                    return;
                }
                at = self.next[at as usize];
            }
        }
    }
}

/// How far apart tufts are where hair is `long` (0 to 1), beside where it is longest: closer
/// where it is shorter, as each covers less. It is so that a tuft half as long is about two
/// thirds as wide (`fur.wgsl`), and the coat as thick everywhere.
fn spacing(long: f32) -> f32 {
    let long = long.max(0.06);
    (long * long.sqrt()).sqrt()
}

/// `count` roots on the skin where hair grows, in rank order, and how much skin one has.
async fn roots(skin: &Skin<'_>, count: usize) -> (Vec<Tuft>, f32) {
    // Each triangle's share: its size, more where hair is short, none where it is bald.
    let mut sums = Vec::with_capacity(skin.triangles.len());
    let mut sum = 0.0f64;
    for (at, t) in skin.triangles.iter().enumerate() {
        rest(at).await;
        let p = skin.places(*t);
        let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        let (long, thick) = skin.hair(*t, [1.0 / 3.0; 3]);
        if long > 0.02 {
            sum += f64::from(dot(n, n).sqrt() * 0.5 * thick / spacing(long).powi(2));
        }
        sums.push(sum);
    }
    if sum <= 0.0 {
        return (Vec::new(), 0.0);
    }
    let each = (sum / count as f64) as f32;
    // More than are wanted, in an order with no pattern in it, of which each is kept that is
    // far enough from those kept: at first very far, then half as far, to the last.
    let many = count * 3;
    let mut order: Vec<u32> = (0..many as u32).collect();
    for at in (1..many).rev() {
        order.swap(at, (mixed(at as u64) % (at as u64 + 1)) as usize);
    }
    let mut tried: Vec<(Tuft, f32)> = Vec::with_capacity(many);
    for (at, k) in order.into_iter().enumerate() {
        rest(at).await;
        let k = u64::from(k);
        let at = (k as f64 + f64::from(chance(k, 0))) / many as f64 * sum;
        let triangle = sums.partition_point(|sum| *sum <= at).min(sums.len() - 1);
        let root = chance(k, 1).sqrt();
        let along = chance(k, 2);
        let of = [1.0 - root, root * (1.0 - along), root * along];
        let t = skin.triangles[triangle];
        let p = skin.places(t);
        let at = (0..3).fold([0.0; 3], |sum, k| plus(sum, p[k], of[k]));
        let (long, thick) = skin.hair(t, of);
        if long > 0.02 && thick > 0.02 {
            tried.push((Tuft { triangle: triangle as u32, of, at, long }, spacing(long) / thick.sqrt()));
        }
    }
    let many = tried.len();
    let count = count.min(many);
    let mut kept: Vec<usize> = Vec::with_capacity(count);
    let mut taken = vec![false; many];
    for halved in (0..5).rev() {
        let far = 0.75 * each.sqrt() * (1u32 << halved) as f32;
        let mut grid = Grid::new(far, count);
        kept.iter().for_each(|at| grid.push(tried[*at].0.at));
        for (at, (tuft, spacing)) in tried.iter().enumerate() {
            rest(at).await;
            if taken[at] || kept.len() >= count {
                continue;
            }
            // Short hair last: from afar it is under a pixel, and what is seen is long.
            if halved > 0 && tuft.long < 0.12 * halved as f32 {
                continue;
            }
            let (mut free, least) = (true, (far * spacing).powi(2));
            grid.round(tuft.at, |other| {
                let from = sub(tried[kept[other]].0.at, tuft.at);
                free = dot(from, from) >= least;
                free
            });
            if free {
                taken[at] = true;
                kept.push(at);
                grid.push(tuft.at);
            }
        }
    }
    // What is left to fill the count, wherever it is.
    kept.extend((0..many).filter(|at| !taken[*at]).take(count - kept.len()));
    let mut tried: Vec<Option<Tuft>> = tried.into_iter().map(|(tuft, _)| Some(tuft)).collect();
    (kept.into_iter().filter_map(|at| tried[at].take()).collect(), each)
}

/// Joints a corner is moved by, the four that move it most, and by how much each.
type Bent = ([u32; 4], [f32; 4]);

/// The four strongest joints of `corners`, each by how much of it there is.
fn joints(skin: &Skin, corners: impl Iterator<Item = (u32, f32)>) -> Option<Bent> {
    let mut all: Vec<(u32, f32)> = Vec::with_capacity(12);
    for (corner, share) in corners {
        let (data, at) = skin.data(corner);
        let (joints, weights) = (data.joints.get(at)?, data.weights.get(at)?);
        let more = data.more.get(at).into_iter().flat_map(|(joints, weights)| joints.iter().zip(weights));
        for (joint, weight) in joints.iter().zip(weights).chain(more) {
            match all.iter_mut().find(|(known, _)| known == joint) {
                Some((_, sum)) => *sum += weight * share,
                None => all.push((*joint, weight * share)),
            }
        }
    }
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    all.resize(4, (0, 0.0));
    let sum = all.iter().map(|(_, weight)| weight).sum::<f32>().max(f32::MIN_POSITIVE);
    Some((std::array::from_fn(|k| all[k].0), std::array::from_fn(|k| all[k].1 / sum)))
}

/// The joints of the skin under `at`, a place near the surface: from the point `from`, over
/// the points beside it, to the nearest, and those beside that one, the nearer the more.
fn joints_under(skin: &Skin, from: usize, at: V3) -> Option<Bent> {
    let far = |point: usize| {
        let to = sub(skin.points[point], at);
        dot(to, to)
    };
    let mut here = from;
    while let Some(next) =
        skin.near(here).iter().map(|to| *to as usize).min_by(|a, b| far(*a).total_cmp(&far(*b)))
    {
        if far(next) >= far(here) {
            break;
        }
        here = next;
    }
    let least = far(here).max(1e-12);
    let near = skin.near(here).iter().map(|to| *to as usize).chain([here]);
    joints(skin, near.map(|point| (skin.corner[point], least / (far(point) + least))))
}

/// The pixel of a comb picture at `uv`.
fn combed((wide, high, pixels): Comb, uv: [f32; 2]) -> [u8; 4] {
    let at = |n: f32, side: u32| (((n - n.floor()) * side as f32) as u32).min(side - 1);
    let first = (at(uv[1], high) as usize * wide as usize + at(uv[0], wide) as usize) * 4;
    pixels.get(first..first + 4).map_or([128, 128, 255, 255], |p| [p[0], p[1], p[2], p[3]])
}

/// Rows of a slow roll over space, -1 to 1: hair lies one way here and a little aside there.
fn roll(at: V3, size: f32) -> f32 {
    let cell = at.map(|n| (n / size).floor());
    let within: V3 = std::array::from_fn(|k| at[k] / size - cell[k]);
    let eased = within.map(|n| n * n * (3.0 - 2.0 * n));
    let mut sum = 0.0;
    for k in 0..8u32 {
        let corner: [u32; 3] = [k & 1, k >> 1 & 1, k >> 2];
        let [x, y, z] = [0, 1, 2].map(|a| (cell[a] as i64 + i64::from(corner[a])) as u64 & 0xf_ffff);
        let own = chance(x | y << 20 | z << 40, 3);
        let share: f32 = (0..3).map(|a| if corner[a] == 1 { eased[a] } else { 1.0 - eased[a] }).product();
        sum += own * share;
    }
    sum * 2.0 - 1.0
}

/// The coat of `body`, `count` tufts of hair `length` long, lying as `comb` says or away from
/// its nose; none for a body on which no hair grows.
pub(super) async fn grow(
    body: &[(MeshData, Look)],
    (count, length): (usize, f32),
    comb: Option<Comb<'_>>,
) -> Option<Coat> {
    let skin = Skin::new(body, comb, length).await;
    let (tufts, each) = roots(&skin, count).await;
    if tufts.is_empty() {
        return None;
    }
    let (ways, down) = skin.lie().await;
    let reach = (LOCK as f32 * each).sqrt();
    // The first of them are the middles of the locks.
    let mut locks = Grid::new(reach, tufts.len().div_ceil(LOCK));
    tufts.iter().take(tufts.len().div_ceil(LOCK)).for_each(|tuft| locks.push(tuft.at));

    // The looks the coat is read by: the body's own, one mesh a level for each.
    let mut looks: Vec<(Look, Vec<u32>)> = Vec::new();
    let mut look_of = Vec::with_capacity(body.len());
    for (_, look) in body {
        let own = Look {
            base: look.base.clone(),
            uv: look.uv,
            samplers: look.samplers,
            double_sided: true,
            ..Look::default()
        };
        look_of.push(looks.iter().position(|(known, _)| *known == own).unwrap_or_else(|| {
            looks.push((own, Vec::new()));
            looks.len() - 1
        }));
    }
    let far_of = |tuft: &Tuft| {
        let t = skin.triangles[tuft.triangle as usize];
        (0..3).map(|k| down[skin.point[t[k] as usize] as usize] * tuft.of[k]).sum::<f32>()
    };
    let mut order: Vec<(u32, u32)> =
        tufts.iter().enumerate().map(|(rank, tuft)| (far_of(tuft).to_bits(), rank as u32)).collect();
    order.sort_unstable_by(|a, b| b.cmp(a));
    for (_, rank) in order {
        let corner = skin.triangles[tufts[rank as usize].triangle as usize][0];
        looks[look_of[skin.corners[corner as usize].0 as usize]].1.push(rank);
    }
    looks.retain(|(_, ranks)| !ranks.is_empty());

    let long = tufts.iter().map(|tuft| tuft.long).sum::<f32>() / tufts.len() as f32;
    let mut parts = Parts::new();
    for (look, ranks) in looks {
        let least = ranks.iter().copied().min().unwrap_or(0);
        for (level, piece) in (0..ROWS.len()).flat_map(|level| (0..PIECES).map(move |piece| (level, piece))) {
            let rows = ROWS[level];
            let from = |piece: usize| (tufts.len() >> (2 * level)) * piece / PIECES;
            let within = |rank: u32| (from(piece)..from(piece + 1)).contains(&(rank as usize));
            // A piece none of these is in has the first of them: no mesh is empty.
            let none = !ranks.iter().any(|rank| within(*rank));
            let mut data = MeshData::default();
            let own = ranks.iter().filter(|rank| within(**rank) || none && **rank == least);
            for (at, &rank) in own.enumerate() {
                rest(at).await;
                let tuft = &tufts[rank as usize];
                let t = skin.triangles[tuft.triangle as usize];
                let own = Own::of(&skin, tuft, (t, &ways), (&tufts, &locks, reach, each.sqrt()), length);
                own.corners(rank, rows, &mut data);
            }
            parts.push((data, look.clone()));
        }
    }
    Some(Coat { parts, count: tufts.len(), each, long, reach })
}

/// A way, one long, in one whole number: on an octahedron unfolded to a square, twelve bits
/// each way (`fur_way` in `fur.wgsl` takes it back).
fn packed(way: V3) -> f32 {
    let sum = way.iter().map(|n| n.abs()).sum::<f32>().max(f32::MIN_POSITIVE);
    let [x, y, z] = way.map(|n| n / sum);
    let one = |n: f32| if n < 0.0 { -1.0 } else { 1.0 };
    let (x, y) = if z < 0.0 { ((1.0 - y.abs()) * one(x), (1.0 - x.abs()) * one(y)) } else { (x, y) };
    let whole = |n: f32| ((n * 0.5 + 0.5) * 4095.0).round();
    whole(x) + 4096.0 * whole(y)
}

/// What a tuft's corners share.
struct Own {
    at: V3,
    face: V3,
    way: V3,
    colour: [u8; 4],
    uv: [f32; 2],
    /// How the uv moves for one step along its way and across it.
    slope: [[f32; 2]; 2],
    lock: f32,
    /// The joints of the skin its root, its third, its two thirds and its tip lie over.
    bent: Option<[Bent; 4]>,
}

impl Own {
    fn of(
        skin: &Skin,
        tuft: &Tuft,
        (t, ways): ([u32; 3], &[V3]),
        (tufts, locks, reach, side): (&[Tuft], &Grid, f32, f32),
        length: f32,
    ) -> Self {
        let of = tuft.of;
        let mut face = [0.0; 3];
        let mut way = [0.0; 3];
        let uv = skin.uv_at(t, of);
        let mut colour = [0.0f32; 4];
        for (corner, share) in t.into_iter().zip(of) {
            let (data, at) = skin.data(corner);
            face = plus(face, data.normals.get(at).copied().unwrap_or([0.0, 1.0, 0.0]), share);
            way = plus(way, ways[skin.point[corner as usize] as usize], share);
            let own = data.colors.get(at).copied().unwrap_or([255; 4]);
            (0..3).for_each(|k| colour[k] += f32::from(own[k]) * share);
        }
        let face = unit(face);
        let way = skin.combed(t, of, face).unwrap_or_else(|| laid(way, face));
        // It lies along bare skin and not over it.
        let way = skin.bare(t, of, 1.0).map_or(way, |(far, to)| {
            laid(plus(way, to, -0.8 * (1.0 - far).powi(2) * dot(way, to).max(0.0)), face)
        });
        colour[3] = 255.0 * tuft.long;
        // It lies a little aside here and there.
        let aside = roll(tuft.at, side * 20.0) * 0.45 + roll(tuft.at, side * 7.0) * 0.25;
        let way = laid(plus(way, cross(face, way), aside), face);
        // The middle of its lock from its root, along its way and across it.
        let mut nearest = (f32::MAX, [0.0; 3]);
        locks.round(tuft.at, |lock| {
            let to = sub(tufts[lock].at, tuft.at);
            if dot(to, to) < nearest.0 {
                nearest = (dot(to, to), to);
            }
            true
        });
        let code = |n: f32| (((n / reach).clamp(-1.0, 1.0) * 0.5 + 0.5) * 4095.0).round();
        let beside = cross(face, way);
        let lock = code(dot(nearest.1, way)) + 4096.0 * code(dot(nearest.1, beside));
        let slope = [skin.slope(t, way), skin.slope(t, beside)];
        let colour = colour.map(|n| n.round().clamp(0.0, 255.0) as u8);
        // It reaches over the skin some two thirds of its length.
        let far = 0.7 * length * f32::from(colour[3]) / 255.0;
        let root = joints(skin, t.into_iter().zip(of));
        let bent = root.map(|root| {
            std::array::from_fn(|k| match k {
                0 => root,
                _ => {
                    let over = plus(tuft.at, way, far * k as f32 / 3.0);
                    joints_under(skin, skin.point[t[0] as usize] as usize, over).unwrap_or(root)
                }
            })
        });
        Self { at: tuft.at, face, way, colour, uv, slope, lock, bent }
    }

    /// Its corners, a pair a row from its root to its tip, and its triangles.
    fn corners(&self, rank: u32, rows: usize, data: &mut MeshData) {
        // Short hair bends too little to need the fourth.
        let rows = if self.colour[3] < 100 { rows.min(3) } else { rows };
        let first = data.positions.len() as u32;
        let [[au, av], [bu, bv]] = self.slope;
        for row in 0..rows {
            let up = row as f32 / (rows - 1) as f32;
            for side in [-1.0, 1.0] {
                data.positions.push(self.at);
                data.normals.push([packed(self.face), au, av]);
                data.colors.push(self.colour);
                data.uvs.push(self.uv);
                data.uv2s.push([side * (1.0 + up), self.lock]);
                data.tangents.push([packed(self.way), bu, bv, (rank + 1) as f32 / 1_048_576.0]);
                if let Some(bent) = &self.bent {
                    let (joints, weights) = bent[(up * 3.0).round() as usize];
                    data.joints.push(joints);
                    data.weights.push(weights);
                }
            }
        }
        for row in 0..rows as u32 - 1 {
            let at = first + row * 2;
            data.indices.extend([at, at + 1, at + 2, at + 1, at + 3, at + 2]);
        }
    }
}
