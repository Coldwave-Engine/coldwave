//! What a ray of bounced light meets of a ground and of the woods on it: a height field of
//! at most [`SIDE`] cells a side with its layers' mean colours, and over each of its cells
//! how much leaf stands there, between which heights and of what colour (a scatter's trees,
//! `strewn.rs`). A tree is so no triangles and a wood of any number of them is the same few
//! bytes a cell: a ray goes through a cell's leaves by how far it goes in them, and stops at
//! the depth it was given (`trace.rs`'s `stop`), so of a probe's rays the share meets a wood
//! that would meet one leaf of it.
//!
//! The field is words ([`Land::words`]), which the processor and the card
//! (`relight_land.wgsl`, whose `march` is [`Land::march`]'s twin) walk alike: a head, a word a sample
//! (its height and its colour), a word a cell of leaves, and the most height of each square of
//! 2, 4, 8... cells, by which a ray over open land goes on in long steps.

/// The most cells a side of a field: 4 kilometres a cell every 4 metres.
const SIDE: usize = 1024;
/// The least a cell is wide, in metres, where the ground has more samples than that.
const CELL: f32 = 2.0;
/// Words of the head.
pub(super) const HEAD: usize = 32;
/// The head: its corner (x, its lowest height, z), a cell's size along x and z, the metres a
/// height's unit is, samples a side, how many squares' levels, the metres a unit of the leaves'
/// heights is, where the samples and the leaves (0: none) start, and where each level does.
pub(super) const AT: usize = 0;
pub(super) const SIZE: usize = 3;
pub(super) const UNIT: usize = 5;
pub(super) const SAMPLES: usize = 6;
pub(super) const LEVELS: usize = 7;
pub(super) const TALL: usize = 8;
pub(super) const GROUND: usize = 9;
pub(super) const LEAVES: usize = 10;
pub(super) const LEVEL_AT: usize = 12;
/// The densest leaves a cell holds: how much of a metre's way through them is stopped.
const DENSE: f32 = 2.0;
/// How far off a cell's edge a ray is taken to be past it, in cells.
const NUDGE: f32 = 1e-3;
/// The most steps a ray takes over a field.
const STEPS: usize = 512;

/// A ground as light meets it.
#[derive(Clone, Debug, PartialEq)]
pub struct Land {
    words: Vec<u32>,
}

/// The leaves over a cell while they are gathered: their area one side, and that times the
/// height they begin and end at over the ground and their colour.
#[derive(Clone, Copy, Default)]
struct Leaf {
    area: f32,
    base: f32,
    top: f32,
    colour: [f32; 3],
}

/// The trees of a ground, gathered place by place ([`Wood::plant`]).
pub(super) struct Wood<'a> {
    land: &'a Land,
    cells: Vec<Leaf>,
}

/// What a way over a land met: how far along it, the ground or leaves, its colour, the
/// ground's normal, and how deep in leaves it went before.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Marched {
    pub(super) met: Option<Kind>,
    pub(super) t: f32,
    pub(super) depth: f32,
    pub(super) normal: [f32; 3],
    pub(super) colour: [f32; 3],
}

/// What stopped a way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Ground,
    Leaves,
}

/// A colour in linear light in 16 bits: five, six and five of its square roots.
fn short(colour: [f32; 3]) -> u32 {
    let part = |v: f32, most: f32| (v.clamp(0.0, 1.0).sqrt() * most + 0.5) as u32;
    part(colour[0], 31.0) | part(colour[1], 63.0) << 5 | part(colour[2], 31.0) << 11
}

/// [`short`]'s colour back.
fn colour_of(word: u32) -> [f32; 3] {
    let part = |shift: u32, most: u32| (word >> shift & most) as f32 / most as f32;
    [part(0, 31), part(5, 63), part(11, 31)].map(|v| v * v)
}

impl Land {
    /// The ground whose middle stands at `at` as light meets it, each sample of the colour
    /// `colour` gives at its column and row.
    pub fn of(at: [f64; 3], ground: &frost_assets::Ground, colour: &dyn Fn(u32, u32) -> [f32; 3]) -> Self {
        let last = ground.side as usize - 1;
        let cell = ground.size[0].min(ground.size[1]) / last as f32;
        let step = last.div_ceil(SIDE).max((CELL / cell).floor() as usize).max(1);
        let n = last.div_ceil(step) + 1;
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for height in &ground.heights {
            (low, high) = (low.min(*height), high.max(*height));
        }
        let unit = ((high - low) / 65535.0).max(1e-6);
        let mut words = vec![0u32; HEAD];
        let float = |words: &mut [u32], at: usize, v: f32| words[at] = v.to_bits();
        // Where a side is no whole number of steps its last cell is drawn out to the edge.
        let size = ground.size.map(|side| side / (n - 1) as f32);
        for (k, v) in [
            at[0] as f32 - ground.size[0] / 2.0,
            at[1] as f32 + low,
            at[2] as f32 - ground.size[1] / 2.0,
            size[0],
            size[1],
            unit,
        ]
        .into_iter()
        .enumerate()
        {
            float(&mut words, k, v);
        }
        words[SAMPLES] = n as u32;
        words[GROUND] = HEAD as u32;
        let from = |i: usize| (((i * last) as f64 / (n - 1) as f64).round() as u32).min(ground.side - 1);
        for z in 0..n {
            for x in 0..n {
                let (i, j) = (from(x), from(z));
                let height = ((ground.sample(i, j) - low) / unit + 0.5) as u32;
                words.push(height.min(65535) | short(colour(i, j)) << 16);
            }
        }
        let mut land = Self { words };
        land.levels();
        land
    }

    /// Makes the most heights of its squares again, after its samples and its leaves.
    fn levels(&mut self) {
        let cells = self.words[SAMPLES] as usize - 1;
        let leaves = self.words[LEAVES] as usize;
        let end = if leaves > 0 { leaves + cells * cells } else { HEAD + (cells + 1) * (cells + 1) };
        self.words.truncate(end);
        let mut before: Vec<f32> = (0..cells * cells).map(|at| self.most(at % cells, at / cells)).collect();
        let (mut side, mut level) = (cells, 0);
        while side > 1 {
            let half = side.div_ceil(2);
            let mut made = vec![f32::MIN; half * half];
            for (at, most) in before.iter().enumerate() {
                let to = &mut made[at % side / 2 + half * (at / side / 2)];
                *to = to.max(*most);
            }
            level += 1;
            self.words[LEVEL_AT + level] = self.words.len() as u32;
            self.words.extend(made.iter().map(|v| v.to_bits()));
            (before, side) = (made, half);
        }
        self.words[LEVELS] = level as u32;
    }

    /// Its words, as the card holds them.
    pub(super) fn words(&self) -> &[u32] {
        &self.words
    }

    fn float(&self, at: usize) -> f32 {
        f32::from_bits(self.words[at])
    }

    /// The height of a sample over its lowest.
    fn height(&self, x: usize, z: usize) -> f32 {
        let word = self.words[HEAD + z * self.words[SAMPLES] as usize + x];
        (word & 0xffff) as f32 * self.float(UNIT)
    }

    /// The heights of a cell's corners: at its least x and z, along x, along z, along both.
    fn corners(&self, x: usize, z: usize) -> [f32; 4] {
        [self.height(x, z), self.height(x + 1, z), self.height(x, z + 1), self.height(x + 1, z + 1)]
    }

    /// The word of a cell's leaves: 0 for none.
    fn leaves(&self, x: usize, z: usize) -> u32 {
        match self.words[LEAVES] as usize {
            0 => 0,
            at => self.words[at + z * (self.words[SAMPLES] as usize - 1) + x],
        }
    }

    /// A cell's leaves: how much of a metre's way they stop, and where they begin and end.
    fn leafy(&self, word: u32, corners: [f32; 4]) -> (f32, f32, f32) {
        let share = (word >> 16 & 63) as f32 / 63.0;
        let (mean, tall) = (corners.iter().sum::<f32>() / 4.0, self.float(TALL));
        let at = |shift: u32| mean + (word >> shift & 31) as f32 * tall;
        (share * share * DENSE, at(22), at(27))
    }

    /// The most height of a cell, its leaves' too.
    fn most(&self, x: usize, z: usize) -> f32 {
        let corners = self.corners(x, z);
        let ground = corners.into_iter().fold(f32::MIN, f32::max);
        match self.leaves(x, z) {
            0 => ground,
            word => ground.max(self.leafy(word, corners).2),
        }
    }

    /// The ground's height in the world at `x`, `z`, or None off it.
    pub(super) fn at(&self, x: f32, z: f32) -> Option<f32> {
        let cells = self.words[SAMPLES] as usize - 1;
        let u = (x - self.float(AT)) / self.float(SIZE);
        let v = (z - self.float(AT + 2)) / self.float(SIZE + 1);
        if !(0.0..=cells as f32).contains(&u) || !(0.0..=cells as f32).contains(&v) {
            return None;
        }
        let (i, j) = ((u as usize).min(cells - 1), (v as usize).min(cells - 1));
        Some(self.float(AT + 1) + surface(self.corners(i, j), [u - i as f32, v - j as f32]))
    }

    /// The heights in the world its leaves begin and end at over `x`, `z`; None where none stand.
    pub(super) fn leaves_over(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        self.at(x, z)?;
        let cells = self.words[SAMPLES] as usize - 1;
        let cell = |v: f32, k: usize| {
            (((v - self.float(AT + 2 * k)) / self.float(SIZE + k)) as usize).min(cells - 1)
        };
        let (i, j) = (cell(x, 0), cell(z, 1));
        let word = self.leaves(i, j);
        let (_, base, top) = self.leafy(word, self.corners(i, j));
        let low = self.float(AT + 1);
        (word >> 16 & 63 > 0).then_some((low + base, low + top))
    }

    /// The least height of the ground and the most of it and its leaves over the square
    /// `reach` either way of `x` and `z`, read at nine points and over its squares; None off it.
    pub(super) fn span(&self, x: f32, z: f32, reach: f32) -> Option<(f32, f32)> {
        let mut least = f32::MAX;
        for k in 0..9 {
            let off = |n: usize| (n as f32 - 1.0) * reach;
            if let Some(height) = self.at(x + off(k % 3), z + off(k / 3)) {
                least = least.min(height);
            }
        }
        if least == f32::MAX {
            return None;
        }
        let cells = self.words[SAMPLES] as usize - 1;
        // The level a square of which is as wide as the reach: at most three a side.
        let size = self.float(SIZE).min(self.float(SIZE + 1));
        let mut level = 0;
        while level < self.words[LEVELS] as usize && size * (1 << level) as f32 <= reach {
            level += 1;
        }
        let side = cells.div_ceil(1 << level);
        let square = |at: f32, k: usize| {
            let from = self.float(AT + 2 * k);
            let wide = self.float(SIZE + k) * (1 << level) as f32;
            (((at - from) / wide).max(0.0) as usize).min(side - 1)
        };
        let mut most = f32::MIN;
        for j in square(z - reach, 1)..=square(z + reach, 1) {
            for i in square(x - reach, 0)..=square(x + reach, 0) {
                most = most.max(self.square(level, i, j));
            }
        }
        Some((least, self.float(AT + 1) + most))
    }

    /// The most height of a square of `level`.
    fn square(&self, level: usize, x: usize, z: usize) -> f32 {
        if level == 0 {
            return self.most(x, z);
        }
        let side = (self.words[SAMPLES] as usize - 1).div_ceil(1 << level);
        self.float(self.words[LEVEL_AT + level] as usize + z * side + x)
    }

    /// The way from `at` along `dir` over the land, up to `most`: what it meets of the ground
    /// from above, or in the leaves once it has gone `stop` deep into them.
    pub(super) fn march(&self, at: [f32; 3], dir: [f32; 3], most: f32, stop: f32) -> Marched {
        let cells = self.words[SAMPLES] as usize - 1;
        let top = self.words[LEVELS] as usize;
        let size = [self.float(SIZE), self.float(SIZE + 1)];
        let p = [(at[0] - self.float(AT)) / size[0], (at[2] - self.float(AT + 2)) / size[1]];
        let d = [dir[0] / size[0], dir[2] / size[1]];
        let (y, dy) = (at[1] - self.float(AT + 1), dir[1]);
        let mut out = Marched::default();
        // The part of the way over the field and under its most height.
        let (mut t, mut end) = (0.0f32, most);
        for k in 0..2 {
            if d[k] == 0.0 {
                if !(0.0..=cells as f32).contains(&p[k]) {
                    return out;
                }
                continue;
            }
            let (a, b) = (-p[k] / d[k], (cells as f32 - p[k]) / d[k]);
            (t, end) = (t.max(a.min(b)), end.min(a.max(b)));
        }
        let highest = self.square(top, 0, 0);
        if dy > 0.0 {
            end = end.min((highest - y) / dy);
        } else if y > highest {
            if dy == 0.0 {
                return out;
            }
            t = t.max((highest - y) / dy);
        }
        let nudge = d.map(|v| if v > 0.0 { NUDGE } else { -NUDGE });
        let least = NUDGE * size[0].min(size[1]);
        let mut level = top;
        for _ in 0..STEPS {
            if t >= end {
                break;
            }
            let wide = (1u32 << level) as f32;
            let last = cells.div_ceil(1 << level) as f32 - 1.0;
            let cell = [0, 1].map(|k| ((p[k] + d[k] * t + nudge[k]) / wide).floor().clamp(0.0, last));
            let mut next = end;
            for k in 0..2 {
                if d[k] != 0.0 {
                    let edge = if d[k] > 0.0 { cell[k] + 1.0 } else { cell[k] } * wide;
                    next = next.min((edge - p[k]) / d[k]);
                }
            }
            let next = next.max(t + least);
            let (i, j) = (cell[0] as usize, cell[1] as usize);
            if (y + dy * t).min(y + dy * next) >= self.square(level, i, j) {
                t = next;
                level = (level + 1).min(top);
                continue;
            }
            if level > 0 {
                level -= 1;
                continue;
            }
            let corners = self.corners(i, j);
            let inside = |t: f32| [p[0] + d[0] * t - cell[0], p[1] + d[1] * t - cell[1]];
            let ground = crossed(corners, (inside, y, dy), (d, t, next));
            let word = self.leaves(i, j);
            if word >> 16 & 63 > 0 {
                let (dense, base, top) = self.leafy(word, corners);
                let (mut a, mut b) = (t, ground.map_or(next, |(t, _)| t));
                if dy == 0.0 {
                    if y < base || y > top {
                        b = a;
                    }
                } else {
                    let (low, high) = ((base - y) / dy, (top - y) / dy);
                    (a, b) = (a.max(low.min(high)), b.min(low.max(high)));
                }
                let long = (b - a).max(0.0);
                if out.depth + dense * long >= stop {
                    let t = a + (stop - out.depth) / dense;
                    return Marched {
                        met: Some(Kind::Leaves),
                        t,
                        depth: stop,
                        normal: dir.map(|v| -v),
                        colour: colour_of(word),
                    };
                }
                out.depth += dense * long;
            }
            if let Some((t, lower)) = ground {
                let [h00, h10, h01, h11] = corners;
                let (x, z) = if lower { (h10 - h00, h11 - h10) } else { (h11 - h01, h01 - h00) };
                let n = [-x / size[0], 1.0, -z / size[1]];
                let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                let near = inside(t).map(|v| usize::from(v >= 0.5));
                let sample = HEAD + (j + near[1]) * (cells + 1) + i + near[0];
                out.met = Some(Kind::Ground);
                (out.t, out.normal) = (t, n.map(|v| v / long));
                out.colour = colour_of(self.words[sample] >> 16);
                return out;
            }
            t = next;
        }
        out
    }
}

/// The height at `u`, `v` of a cell of these corners: two triangles split from its first to
/// its last, as the ground is drawn and stood on.
fn surface([h00, h10, h01, h11]: [f32; 4], [u, v]: [f32; 2]) -> f32 {
    if u >= v {
        h00 + (h10 - h00) * u + (h11 - h10) * v
    } else {
        h00 + (h11 - h01) * u + (h01 - h00) * v
    }
}

/// Where the way goes down through a cell's surface between `from` and `to`, and whether
/// through its triangle along x (`surface`'s first).
fn crossed(
    corners: [f32; 4],
    (inside, y, dy): (impl Fn(f32) -> [f32; 2], f32, f32),
    (d, from, to): ([f32; 2], f32, f32),
) -> Option<(f32, bool)> {
    let [u, v] = inside(0.0);
    // Where it goes over the cell's diagonal, when it does in between.
    let split = if d[0] == d[1] { from } else { (v - u) / (d[0] - d[1]) };
    let split = split.clamp(from, to);
    let [h00, h10, h01, h11] = corners;
    for (a, b) in [(from, split), (split, to)] {
        if b <= a {
            continue;
        }
        let [u, v] = inside((a + b) / 2.0);
        let lower = u >= v;
        let over = |t: f32| {
            let [u, v] = inside(t);
            let height = if lower {
                h00 + (h10 - h00) * u + (h11 - h10) * v
            } else {
                h00 + (h11 - h01) * u + (h01 - h00) * v
            };
            y + dy * t - height
        };
        let (above, below) = (over(a), over(b));
        // A hair under at the start is a cell's edge met exactly, not a way from under it.
        if below < 0.0 && above >= -0.01 {
            let above = above.max(0.0);
            return Some((a + (b - a) * above / (above - below), lower));
        }
    }
    None
}

impl<'a> Wood<'a> {
    /// No tree yet over `land`.
    pub(super) fn over(land: &'a Land) -> Self {
        let cells = land.words[SAMPLES] as usize - 1;
        Self { land, cells: vec![Leaf::default(); cells * cells] }
    }

    /// Plants a crown: its middle `at` in the world, `reach` wide, its leaves from `base` to
    /// `top` in the world, `area` square metres of them one side, of `colour`. False off the
    /// land.
    pub(super) fn plant(
        &mut self,
        at: [f32; 2],
        reach: f32,
        (base, top): (f32, f32),
        (area, colour): (f32, [f32; 3]),
    ) -> bool {
        let Some(foot) = self.land.at(at[0], at[1]) else { return false };
        let n = self.land.words[SAMPLES] as usize - 1;
        let size = [self.land.float(SIZE), self.land.float(SIZE + 1)];
        let mid = [0, 1].map(|k| (at[k] - self.land.float(AT + 2 * k)) / size[k]);
        // Over the cells it reaches, each by how near its middle is.
        let wide = [0, 1].map(|k| reach / size[k] + 0.5);
        let range = |k: usize| {
            let (low, high) = (mid[k] - wide[k], mid[k] + wide[k]);
            (low.max(0.0) as usize).min(n - 1)..=(high.max(0.0) as usize).min(n - 1)
        };
        let share = |x: usize, z: usize| {
            let off = [(x, 0), (z, 1)].map(|(c, k)| (c as f32 + 0.5 - mid[k]) / wide[k]);
            (1.0 - off[0] * off[0] - off[1] * off[1]).max(0.0)
        };
        let whole: f32 = range(1).flat_map(|z| range(0).map(move |x| (x, z))).map(|(x, z)| share(x, z)).sum();
        if whole <= 0.0 {
            return true;
        }
        for z in range(1) {
            for x in range(0) {
                let area = area * share(x, z) / whole;
                let leaf = &mut self.cells[z * n + x];
                leaf.area += area;
                leaf.base += area * (base - foot);
                leaf.top += area * (top - foot);
                (0..3).for_each(|c| leaf.colour[c] += area * colour[c]);
            }
        }
        true
    }

    /// The land with what was planted.
    pub(super) fn grown(self) -> Land {
        let mut land = self.land.clone();
        let tallest = self.cells.iter().filter(|leaf| leaf.area > 0.0).map(|leaf| leaf.top / leaf.area);
        let tallest = tallest.fold(0.0f32, f32::max);
        if tallest <= 0.0 {
            return land;
        }
        let tall = tallest / 31.0;
        let floor = land.float(SIZE) * land.float(SIZE + 1);
        land.words[TALL] = tall.to_bits();
        land.words.truncate(HEAD + (land.words[SAMPLES] as usize).pow(2));
        land.words[LEAVES] = land.words.len() as u32;
        land.words.extend(self.cells.iter().map(|leaf| {
            if leaf.area <= 0.0 {
                return 0;
            }
            let base = ((leaf.base / leaf.area / tall).max(0.0) as u32).min(30);
            let top = ((leaf.top / leaf.area / tall + 0.5) as u32).clamp(base + 1, 31);
            // A leaf turned any way stops half its area of the light that comes at it.
            let dense = 0.5 * leaf.area / (floor * (top - base) as f32 * tall);
            let dense = ((dense / DENSE).min(1.0).sqrt() * 63.0 + 0.5) as u32;
            short(leaf.colour.map(|c| c / leaf.area)) | dense << 16 | base << 22 | top << 27
        }));
        land.levels();
        land
    }
}
