//! Baked light: a grid of probes, each the light that reaches its point from every way,
//! made once by `frost_render::bake` and read by the lit pass in place of the light that is
//! everywhere (`shaders/baked.wgsl`, `const BAKED` in the module). This file owns the grid,
//! its bytes in the cache (`VBAK`), the 3D texture the device filters, and the CPU twin of
//! `baked_light`.
//!
//! A probe holds two things. The light the scene gives it (what surfaces give back of the
//! sun, the lights and the sky, and what glows), in red, green and blue, each as first-order
//! spherical harmonics already convolved with the cosine and divided by pi, four numbers
//! `[a, bx, by, bz]` (`a + bx * n.x + by * n.y + bz * n.z` for a surface facing `n`). And how
//! much of the light that is everywhere and the sky's it sees past what stands round it, as
//! the sky's own brightness weighs each way: six shares from 0 to 1, of a surface facing +x,
//! -x, +y, -y, +z and -z, each the cosine-weighted light it sees over the same with nothing
//! in the way, mixed for a surface between by the squares of its normal's parts (an ambient
//! cube). First order cannot hold such a share: its cosine is `1 + 2 cos` over 4 pi, which
//! counts what is at a surface's horizon as a third of what is overhead, and gives a street
//! floor's sky (open along the street, a strip overhead) half as much again as it sees. The
//! lit pass draws the sky's and the everywhere light as it always does (second order,
//! `sky_ambient`, and the sky's reflection) times that share, and adds the scene's: so where
//! nothing stands in the way the bake is the realtime light exactly.
//! The device holds the grid as a 3D texture of half floats, four a texel: the red, green,
//! blue grids and the two of the shares one above another along y, five filtered reads a
//! pixel, the card's own trilinear filter mixing the eight probes round the point. Every
//! backend filters half floats in 3D (Metal, Vulkan, Direct3D 12, WebGPU and WebGL2 alike),
//! so there is one way.

use std::sync::Arc;

use crate::reflection::{
    level_side, Reflection, LEVEL_AT, REFLECTIONS, REFLECTION_LEVELS, REFLECTION_SIDE, REFLECTION_WIDE,
};
use crate::visibility::{self, Faces, SEEN, SEEN_SIDE};

/// The most probes along any side: WebGL2 promises 3D textures of 256 a side, and a grid's
/// five slabs stand along y, so y holds a fifth of that and less.
pub const BAKED_SIDE: [u32; 3] = [256, 64, 256];
/// Grids stand one above another along y: red, green, blue and the sky's shares in two.
const SLABS: usize = 5;
/// How far along the surface's normal the grid is read, in spacings: off the surface, so a
/// probe behind a wall counts less than those in front of it.
pub const NORMAL_OFFSET: f32 = 0.25;
/// Over how many of its spacings a grid round the eye gives way to the next wider one.
const ROUND_BAND: f32 = 3.0;

/// `f32` to the nearest half float (ties to even), held to the largest one; nothing for NaN.
fn half(v: f32) -> u16 {
    let v = if v.is_nan() { 0.0 } else { v.clamp(-65504.0, 65504.0) };
    let x = v.to_bits();
    let sign = ((x >> 16) & 0x8000) as u16;
    let (exp, man) = (((x >> 23) & 0xff) as i32 - 127 + 15, x & 0x7f_ffff);
    let round = |kept: u32, rest: u32, halfway: u32| {
        kept + u32::from(rest > halfway || (rest == halfway && kept & 1 == 1))
    };
    if exp <= 0 {
        if exp < -10 {
            return sign;
        }
        let (m, shift) = (man | 0x80_0000, (14 - exp) as u32);
        return sign | round(m >> shift, m & ((1 << shift) - 1), 1 << (shift - 1)) as u16;
    }
    sign | round(((exp as u32) << 10) | (man >> 13), man & 0x1fff, 0x1000) as u16
}

/// A half float as `f32`, exactly.
fn unhalf(h: u16) -> f32 {
    let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let (exp, man) = (i32::from((h >> 10) & 0x1f), f32::from(h & 0x3ff));
    sign * match exp {
        0 => man / 1024.0 / 16384.0,
        31 => f32::INFINITY,
        _ => (1.0 + man / 1024.0) * 2f32.powi(exp - 15),
    }
}

const MAGIC: &[u8; 4] = b"VBAK";
/// The bytes' version: a bake without visibility is written as it always was.
const VERSION: u32 = 6;
/// A bake whose probes keep what they see (`visibility.rs`): each grid's faces after its
/// probes. 7 kept distances there, which nothing reads as faces.
const SEEING: u32 = 8;
/// Texels a side of a probe's faces in the texture: its map with a texel round it, each
/// edge's the texel across the fold (`visibility::wrapped`), so the four texels round a way
/// stand side by side (`visibility::past`).
const FACE_TILE: usize = SEEN_SIDE + 2;

/// The most denser boxes a bake may have inside its whole grid.
pub const BAKED_BOXES: usize = 3;
/// Where the view's block says how the texture is laid out and where the reflection
/// probes are: after the grids' two vectors each.
const LAID: usize = 2 * (1 + BAKED_BOXES);
/// The vectors the view's uniform block gives the baked light: two a grid, one for the
/// texture's layout and the reflection probes, then three a reflection probe.
pub const HEAD: usize = LAID + 1 + 3 * REFLECTIONS;

/// One probe: irradiance by channel, `[a, bx, by, bz]` each (half floats, once in a grid),
/// and whether it lies outside every wall.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Probe {
    /// The light the scene gives it, red, green and blue: `a + bx * n.x + by * n.y + bz * n.z`.
    pub sh: [[f32; 4]; 3],
    /// How much of the light that is everywhere and the sky's a surface here facing +x, -x,
    /// +y, -y, +z and -z sees past what stands round it, from 0 to 1, then two 0s.
    pub sky: [f32; 8],
    /// Outside every wall: inside one, the bake gives it the mean of its open neighbours.
    pub open: bool,
}

/// One grid of probes: `counts` along x, y and z from `origin`, `spacing` apart, x fastest.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    /// The corner of the grid with the lowest x, y and z: probe 0.
    pub origin: [f32; 3],
    /// The distance between neighbouring probes, in metres.
    pub spacing: f32,
    /// How many probes along x, y and z, each at least 1.
    pub counts: [u32; 3],
    /// Every probe, x fastest, then y, then z; shared, so that grids which only move (light
    /// round the eye) are made again for nothing.
    pub probes: Arc<Vec<Probe>>,
    /// What each probe sees (`[render.baked] visibility`, `visibility.rs`), in the same
    /// order; empty for a bake without it, whose surfaces mix the probes by nearness alone.
    pub faces: Vec<Faces>,
}

impl Grid {
    /// Whether the counts match the probes, none is 0, and the spacing is more than 0.
    fn sound(&self) -> bool {
        let total = self.counts.iter().try_fold(1usize, |n, &c| n.checked_mul(c as usize));
        !self.counts.contains(&0)
            && total == Some(self.probes.len())
            && self.spacing > 0.0
            && (self.faces.is_empty() || self.faces.len() == self.probes.len())
    }

    /// Where the grid is read for a surface at `world` facing `n`: a quarter spacing off it,
    /// in probes from the corner, held to the grid.
    fn place(&self, world: [f32; 3], n: [f32; 3]) -> [f32; 3] {
        [0, 1, 2].map(|k| {
            let at = (world[k] + n[k] * (self.spacing * NORMAL_OFFSET) - self.origin[k]) / self.spacing;
            at.clamp(0.0, (self.counts[k] - 1) as f32)
        })
    }

    /// How far inside this grid a surface at `world` is, in spacings of `whole` from its
    /// nearest edge, from 0 to 1: how much a denser box counts over the whole grid there.
    fn inside(&self, world: [f32; 3], whole: f32) -> f32 {
        (0..3)
            .map(|k| {
                let low = world[k] - self.origin[k];
                let high = self.origin[k] + (self.counts[k] - 1) as f32 * self.spacing - world[k];
                low.min(high) / whole
            })
            .fold(1.0f32, f32::min)
            .clamp(0.0, 1.0)
    }

    /// The eight probes round the point, mixed by how near each is, as the card's trilinear
    /// filter mixes them: red, green, blue and the sky's shares, as the texels hold them.
    /// With visibility each is weighed by how well it sees the point too, and the weights
    /// made to sum to one (`visibility.rs`; `baked.wgsl`'s `baked_seen`).
    fn mixed(&self, world: [f32; 3], n: [f32; 3]) -> [[f32; 4]; SLABS] {
        let p = self.place(world, n);
        let base = [0, 1, 2].map(|k| (p[k].floor() as u32).min(self.counts[k].saturating_sub(2)));
        let f = [0, 1, 2].map(|k| p[k] - base[k] as f32);
        let read = [0, 1, 2].map(|k| world[k] + n[k] * (self.spacing * NORMAL_OFFSET));
        let mut sh = [[0.0f32; 4]; SLABS];
        let mut total = 0.0f32;
        for c in 0u32..8 {
            let o = [c & 1, (c >> 1) & 1, (c >> 2) & 1];
            let cell = [0, 1, 2].map(|k| (base[k] + o[k]).min(self.counts[k] - 1));
            let i = cell[0] + self.counts[0] * (cell[1] + self.counts[1] * cell[2]);
            let near = [0, 1, 2].map(|k| if o[k] == 1 { f[k] } else { 1.0 - f[k] });
            let mut w = near[0] * near[1] * near[2];
            if let Some(map) = self.faces.get(i as usize) {
                let at = [0, 1, 2].map(|k| self.origin[k] + cell[k] as f32 * self.spacing);
                w *= visibility::weight(map, at, world, n, read);
                total += w;
            }
            let probe = &self.probes[i as usize];
            for (out, own) in sh.iter_mut().zip(probe.slabs()) {
                (0..4).for_each(|k| out[k] += own[k] * w);
            }
        }
        if !self.faces.is_empty() {
            sh.iter_mut().flatten().for_each(|v| *v /= total);
        }
        sh
    }

    /// What its probes round `world` say there, mixed by how near each is, as a probe.
    pub fn at(&self, world: [f32; 3]) -> Probe {
        let [r, g, b, [s0, s1, s2, s3], [s4, s5, s6, s7]] = self.mixed(world, [0.0; 3]);
        Probe { sh: [r, g, b], sky: [s0, s1, s2, s3, s4, s5, s6, s7], open: true }
    }

    /// How far outside this grid's box a surface at `world` is, in its own spacings: 0 up to
    /// half a spacing past its outer probes, which is the box it was asked for.
    fn outside(&self, world: [f32; 3]) -> f32 {
        (0..3)
            .map(|k| {
                let low = self.origin[k] - world[k];
                let high = world[k] - (self.origin[k] + (self.counts[k] - 1) as f32 * self.spacing);
                (low.max(high) / self.spacing - 0.5).max(0.0)
            })
            .fold(0.0f32, f32::max)
    }

    /// How much this grid counts at `world` over the next wider one, of grids that stand
    /// round `eye`: whole near it, nothing where the grid may end next as the eye goes on,
    /// between them over [`ROUND_BAND`] of its spacings. By the way from the eye alone, not
    /// from the grid's edge, which moves a spacing at a time.
    fn round(&self, eye: [f32; 3], world: [f32; 3]) -> f32 {
        (0..3)
            .map(|k| {
                let reach = (self.counts[k] / 2) as f32 - 1.0;
                (reach - (world[k] - eye[k]).abs() / self.spacing) / ROUND_BAND
            })
            .fold(1.0f32, f32::min)
            .clamp(0.0, 1.0)
    }
}

/// The light where no probe is, as a grid's texels hold it: none of the scene's, all of the
/// sky.
const OPEN: [[f32; 4]; SLABS] = [[0.0; 4], [0.0; 4], [0.0; 4], [1.0; 4], [1.0; 4]];

impl Probe {
    /// A probe that nothing was found out about yet: no light of the scene's, all of the sky.
    pub const OPEN: Self =
        Self { sh: [[0.0; 4]; 3], sky: [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0], open: true };

    /// Its texels: red, green, blue, then its shares in two.
    fn slabs(&self) -> [[f32; 4]; SLABS] {
        let [r, g, b] = self.sh;
        let s = self.sky;
        [r, g, b, [s[0], s[1], s[2], s[3]], [s[4], s[5], s[6], s[7]]]
    }
}

/// `a + bx * n.x + by * n.y + bz * n.z`.
fn at(c: [f32; 4], n: [f32; 3]) -> f32 {
    c[0] + c[1] * n[0] + c[2] * n[1] + c[3] * n[2]
}

/// The share of the sky a surface facing `n` sees, of the shares `[+x, -x, +y, -y]` and
/// `[+z, -z, _, _]` facing each way: each weighed by the square of `n`'s part along it.
fn cube(a: [f32; 4], b: [f32; 4], n: [f32; 3]) -> f32 {
    let side = |k: usize, plus: f32, minus: f32| n[k] * n[k] * if n[k] >= 0.0 { plus } else { minus };
    (side(0, a[0], a[1]) + side(1, a[2], a[3]) + side(2, b[0], b[1])).clamp(0.0, 1.0)
}

/// The game's baked light: its whole grid first, then up to [`BAKED_BOXES`] denser ones in
/// boxes where it is looked at closely; and its reflection probes (`reflection.rs`).
#[derive(Clone, Debug, PartialEq)]
pub struct Baked {
    /// The grids, the whole one first.
    pub grids: Vec<Grid>,
    /// The reflection probes, the smallest box first: what a glossy surface in a box
    /// reflects there.
    pub reflections: Vec<Reflection>,
    /// The eye the grids stand round, when they go with it (`frost_render`'s `bake/round.rs`):
    /// the second the finest, each after it wider, the first the widest. None: each grid is
    /// the box it was made for.
    pub eye: Option<[f32; 3]>,
    /// The texels the device reads, made once: shared by the upload and every view group.
    packed: Arc<Vec<u8>>,
}

impl Baked {
    /// The grids made ready to upload, their numbers as the device reads them (half floats).
    /// None when one does not match its probes, there are none or more than one and
    /// [`BAKED_BOXES`], or they do not fit [`BAKED_SIDE`] (side by side along z).
    pub fn new(grids: Vec<Grid>) -> Option<Self> {
        Self::with_reflections(grids, Vec::new())
    }

    /// [`Baked::new`] with reflection probes, at most [`REFLECTIONS`], each with its four
    /// levels at their sizes, put smallest box first; their slices after the grids'.
    pub fn with_reflections(grids: Vec<Grid>, mut reflections: Vec<Reflection>) -> Option<Self> {
        if grids.is_empty() || grids.len() > 1 + BAKED_BOXES || !grids.iter().all(Grid::sound) {
            return None;
        }
        // Visibility is the whole bake's or none of it.
        if grids.iter().any(|grid| grid.faces.is_empty() != grids[0].faces.is_empty()) {
            return None;
        }
        if reflections.len() > REFLECTIONS || !reflections.iter().all(Reflection::sound) {
            return None;
        }
        reflections.sort_by(|a, b| a.volume().total_cmp(&b.volume()));
        for reflection in &mut reflections {
            for level in &mut reflection.levels {
                level.iter_mut().for_each(|texel| *texel = texel.map(|v| unhalf(half(v))));
            }
        }
        let grids: Vec<Grid> = grids
            .into_iter()
            .map(|grid| Grid {
                probes: Arc::new(
                    grid.probes
                        .iter()
                        .map(|probe| Probe {
                            sh: probe.sh.map(|c| c.map(|v| unhalf(half(v)))),
                            sky: probe.sky.map(|v| unhalf(half(v))),
                            ..*probe
                        })
                        .collect(),
                ),
                faces: grid
                    .faces
                    .into_iter()
                    .map(|map| map.map(|face| face.map(|v| unhalf(half(v)))))
                    .collect(),
                ..grid
            })
            .collect();
        let mut baked = Self { grids, reflections, eye: None, packed: Default::default() };
        let [x, y, z] = baked.size();
        if x > BAKED_SIDE[0] || y > SLABS as u32 * BAKED_SIDE[1] || z > BAKED_SIDE[2] {
            return None;
        }
        let texels = baked.texels();
        let mut packed = Vec::with_capacity(texels.len() * 8);
        for texel in &texels {
            texel.iter().for_each(|value| packed.extend(value.to_le_bytes()));
        }
        baked.packed = Arc::new(packed);
        Some(baked)
    }

    /// Puts each of `changed`, a grid, a probe's place in it and the probe, in place of the
    /// probe there, its texels written again where the device reads them: the same texture,
    /// another upload of it (live light, `frost_render`'s `bake/live.rs`). Each keeps
    /// whether it is open.
    pub fn set_probes(&mut self, changed: &[(usize, usize, Probe)]) {
        let [width, height, _] = self.size().map(|n| n as usize);
        let slab = self.slab();
        let packed = Arc::make_mut(&mut self.packed);
        let mut deep = vec![0usize; self.grids.len()];
        (1..self.grids.len()).for_each(|g| deep[g] = deep[g - 1] + self.grids[g - 1].counts[2] as usize);
        for (g, i, probe) in changed {
            let Some(grid) = self.grids.get_mut(*g) else { continue };
            let Some(kept) = Arc::make_mut(&mut grid.probes).get_mut(*i) else { continue };
            *kept = Probe {
                sh: probe.sh.map(|c| c.map(|v| unhalf(half(v)))),
                sky: probe.sky.map(|v| unhalf(half(v))),
                open: kept.open,
            };
            let [x, y, _] = grid.counts.map(|c| c as usize);
            let (px, py, pz) = (i % x, i / x % y, i / (x * y));
            for (c, texel) in kept.slabs().iter().enumerate() {
                let at = 8 * (px + width * (py + c * slab + height * (deep[*g] + pz)));
                texel.iter().enumerate().for_each(|(k, v)| {
                    packed[at + 2 * k..at + 2 * k + 2].copy_from_slice(&half(*v).to_le_bytes())
                });
            }
        }
    }

    /// Puts `reflection` in place of the probe `at` in [`Baked::reflections`], with its box,
    /// its texels written again where the device reads them; nothing when it is not sound
    /// or its box is another's (the order is by box).
    pub fn set_reflection(&mut self, at: usize, mut reflection: Reflection) {
        let Some((z, slice)) = self.reflection_slice(at, &reflection) else { return };
        for level in &mut reflection.levels {
            level.iter_mut().for_each(|texel| *texel = texel.map(|v| unhalf(half(v))));
        }
        let start = slice.len() * z as usize;
        Arc::make_mut(&mut self.packed)[start..start + slice.len()].copy_from_slice(&slice);
        self.reflections[at] = reflection;
    }

    /// The slice of the texture the reflection probe `at` is kept in, holding `reflection`:
    /// its depth and its bytes, for [`Baked::set_reflection`] and for live light on the card,
    /// which writes the slice alone. None when it is not sound or its box is another's.
    pub fn reflection_slice(&self, at: usize, reflection: &Reflection) -> Option<(u32, Vec<u8>)> {
        let kept = self.reflections.get(at)?;
        if kept.from != reflection.from || kept.to != reflection.to || !reflection.sound() {
            return None;
        }
        let [width, height, _] = self.size().map(|n| n as usize);
        let z = self.grids.iter().map(|grid| grid.counts[2]).sum::<u32>() + at as u32;
        let mut slice = vec![0u8; width * height * 8];
        for (l, level) in reflection.levels.iter().enumerate() {
            let side = level_side(l);
            for (i, texel) in level.iter().enumerate() {
                let p = 8 * (LEVEL_AT[l] + i % side + width * (i / side));
                [texel[0], texel[1], texel[2], 1.0].iter().enumerate().for_each(|(k, v)| {
                    slice[p + 2 * k..p + 2 * k + 2].copy_from_slice(&half(*v).to_le_bytes())
                });
            }
        }
        Some((z, slice))
    }

    /// Texels a slab of the texture is tall: the tallest grid's probes.
    fn slab(&self) -> usize {
        self.grids.iter().map(|grid| grid.counts[1]).max().unwrap_or(1) as usize
    }

    /// How many probes in all.
    pub fn probes(&self) -> usize {
        self.grids.iter().map(|grid| grid.probes.len()).sum()
    }

    /// Whether its probes keep what they see (`[render.baked] visibility`).
    pub fn seen(&self) -> bool {
        !self.grids[0].faces.is_empty()
    }

    /// The depth the probes' faces start at in the texture, after the grids and the
    /// reflection probes; and how many slices they fill at `width` and `height`: each
    /// probe's tile of [`FACE_TILE`] texels a side, side by side along x, rows of them up
    /// a slice. None without visibility.
    fn face_slices(&self, width: u32, height: u32) -> Option<(u32, u32)> {
        let deep: u32 = self.grids.iter().map(|grid| grid.counts[2]).sum();
        let start = deep + self.reflections.len() as u32;
        let tile = FACE_TILE as u32;
        let rows = || (self.probes() as u32).div_ceil(width / tile);
        self.seen().then(|| (start, rows().div_ceil(height / tile)))
    }

    /// Probe `p`'s tile in a texture `width` by `height` whose faces start at depth
    /// `start`: its corner (`baked.wgsl`'s `baked_past`).
    fn face_at(p: usize, [width, height]: [usize; 2], start: usize) -> [usize; 3] {
        let (across, up) = (width / FACE_TILE, height / FACE_TILE);
        let row = p / across;
        [(p - row * across) * FACE_TILE, row % up * FACE_TILE, start + row / up]
    }

    /// The texture's width, height and depth in texels: the grids side by side along z, as
    /// wide and five times as tall as the widest and tallest, then a slice for each
    /// reflection probe, its four levels side by side (and the texture at least that wide
    /// and tall).
    pub fn size(&self) -> [u32; 3] {
        let most = |k: usize| self.grids.iter().map(|grid| grid.counts[k]).max().unwrap_or(1);
        let (wide, tall) = match self.reflections.is_empty() {
            true => (0, 0),
            false => (REFLECTION_WIDE as u32, REFLECTION_SIDE as u32),
        };
        let deep: u32 = self.grids.iter().map(|grid| grid.counts[2]).sum();
        let (width, height) = (most(0).max(wide), (SLABS as u32 * most(1)).max(tall));
        let depth = deep + self.reflections.len() as u32;
        // The faces after the rest, in a texture a tile wide and tall at least and as it
        // is, or as wide as a texture may be where they would not fit its depth.
        let tile = if self.seen() { FACE_TILE as u32 } else { 0 };
        let (width, height) = (width.max(tile), height.max(tile));
        match self.face_slices(width, height) {
            None => [width, height, depth],
            Some((start, slices)) if start + slices <= BAKED_SIDE[2] => [width, height, start + slices],
            Some(_) => {
                let width = width.max(BAKED_SIDE[0]);
                [width, height, depth + self.face_slices(width, height).map_or(0, |(_, n)| n)]
            }
        }
    }

    /// The texels, x fastest, then y, then z: four half floats each. Each grid from its own
    /// depth on, red's probes, then green's above them, then blue's, then the two of the
    /// shares, a fifth of the height apart.
    pub fn texels(&self) -> Vec<[u16; 4]> {
        let [width, height, depth] = self.size().map(|n| n as usize);
        let slab = self.slab();
        let mut texels = vec![[0u16; 4]; width * height * depth];
        let mut deep = 0;
        for grid in &self.grids {
            let [x, y, _] = grid.counts.map(|c| c as usize);
            for (i, probe) in grid.probes.iter().enumerate() {
                let (px, py, pz) = (i % x, i / x % y, i / (x * y));
                for (c, sh) in probe.slabs().iter().enumerate() {
                    texels[px + width * (py + c * slab + height * (deep + pz))] = sh.map(half);
                }
            }
            deep += grid.counts[2] as usize;
        }
        for (r, reflection) in self.reflections.iter().enumerate() {
            for (l, level) in reflection.levels.iter().enumerate() {
                let side = level_side(l);
                for (i, texel) in level.iter().enumerate() {
                    let at = LEVEL_AT[l] + i % side + width * (i / side + height * (deep + r));
                    texels[at] = [texel[0], texel[1], texel[2], 1.0].map(half);
                }
            }
        }
        if let Some((start, _)) = self.face_slices(width as u32, height as u32) {
            let maps = self.grids.iter().flat_map(|grid| grid.faces.iter());
            for (p, map) in maps.enumerate() {
                let [x, y, z] = Self::face_at(p, [width, height], start as usize);
                for i in 0..FACE_TILE * FACE_TILE {
                    let (tx, ty) = (i % FACE_TILE, i / FACE_TILE);
                    let face = map[visibility::wrapped(tx as i32 - 1, ty as i32 - 1)];
                    texels[x + tx + width * (y + ty + height * z)] = face.map(half);
                }
            }
        }
        texels
    }

    /// What the view's uniform block gives the shader, two vectors a grid (nothing for a
    /// grid there is not): its corner and spacing, then the depth it starts at and its counts.
    /// Then the layout: how far up the texture one slab is (a fifth with no reflection
    /// probe), how many reflection probes there are and the depth the probes' faces start
    /// at (0 without visibility), and 1 for grids round the eye, whose place is the next
    /// vector; and three vectors a probe: where it
    /// is and the depth of its slice, its box's low corner and how far in it fades, its
    /// high corner.
    pub fn head(&self) -> [[f32; 4]; HEAD] {
        let mut head = [[0.0; 4]; HEAD];
        let mut deep = 0;
        for (at, grid) in self.grids.iter().enumerate() {
            let [x, y, z] = grid.origin;
            head[2 * at] = [x, y, z, grid.spacing];
            let [cx, cy, cz] = grid.counts;
            head[2 * at + 1] = [deep as f32, cx as f32, cy as f32, cz as f32];
            deep += cz;
        }
        let height = self.size()[1];
        let [width, _, _] = self.size();
        let faces = self.face_slices(width, height).map_or(0.0, |(start, _)| start as f32);
        let round = f32::from(u8::from(self.eye.is_some()));
        head[LAID] = [self.slab() as f32 / height as f32, self.reflections.len() as f32, faces, round];
        // Grids round the eye have no reflection probe, whose place the eye takes.
        if let Some([x, y, z]) = self.eye {
            head[LAID + 1] = [x, y, z, 0.0];
        }
        for (r, reflection) in self.reflections.iter().enumerate() {
            let [x, y, z] = reflection.at;
            head[LAID + 1 + 3 * r] = [x, y, z, (deep as usize + r) as f32];
            let [x, y, z] = reflection.from;
            head[LAID + 2 + 3 * r] = [x, y, z, reflection.fade()];
            let [x, y, z] = reflection.to;
            head[LAID + 3 + 3 * r] = [x, y, z, 0.0];
        }
        head
    }

    /// The texels as the device takes them: four little-endian half floats each.
    #[cfg(feature = "webgpu")]
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.packed
    }

    /// [`Self::bytes`], to be held: the device keeps what its texture has.
    #[cfg(any(feature = "wgpu", feature = "webgpu"))]
    pub(crate) fn shared(&self) -> Arc<Vec<u8>> {
        Arc::clone(&self.packed)
    }

    /// The texels as the device takes them now.
    #[cfg(test)]
    fn bytes_now(&self) -> &[u8] {
        &self.packed
    }

    /// Whether two grids are the same upload.
    pub fn same_texture(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.packed, &other.packed)
    }

    /// The bytes kept in the cache and shipped beside an exported game: `VBAK`, a version,
    /// how many grids, then each grid's corner, spacing and counts and its probes, its five
    /// texels two half floats a 32-bit word and whether it is open (44 bytes a probe), all
    /// little-endian. With visibility the version is `SEEING`, and each grid's probes are
    /// followed by their faces, four half floats a way (512 bytes a probe; 800 in the
    /// texture, `FACE_TILE`).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(12 + self.grids.len() * 28 + self.probes() * 44);
        out.extend(MAGIC);
        out.extend(if self.seen() { SEEING } else { VERSION }.to_le_bytes());
        out.extend((self.grids.len() as u32).to_le_bytes());
        let two = |a: f32, b: f32| u32::from(half(a)) | (u32::from(half(b)) << 16);
        for grid in &self.grids {
            grid.origin.iter().chain([&grid.spacing]).for_each(|v| out.extend(v.to_le_bytes()));
            grid.counts.iter().for_each(|c| out.extend(c.to_le_bytes()));
            for probe in grid.probes.iter() {
                for texel in probe.slabs() {
                    [two(texel[0], texel[1]), two(texel[2], texel[3])]
                        .iter()
                        .for_each(|w| out.extend(w.to_le_bytes()));
                }
                out.extend(u32::from(probe.open).to_le_bytes());
            }
            for face in grid.faces.iter().flatten() {
                out.extend(two(face[0], face[1]).to_le_bytes());
                out.extend(two(face[2], face[3]).to_le_bytes());
            }
        }
        out.extend((self.reflections.len() as u32).to_le_bytes());
        for reflection in &self.reflections {
            [reflection.at, reflection.from, reflection.to]
                .iter()
                .flatten()
                .for_each(|v| out.extend(v.to_le_bytes()));
            for texel in reflection.levels.iter().flatten() {
                [two(texel[0], texel[1]), two(texel[2], 0.0)]
                    .iter()
                    .for_each(|w| out.extend(w.to_le_bytes()));
            }
        }
        out
    }

    /// Reads [`Self::to_bytes`]'s bytes back; why not, in words, when they are not a grid.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let words: Vec<u32> = bytes.as_chunks::<4>().0.iter().map(|word| u32::from_le_bytes(*word)).collect();
        if !bytes.len().is_multiple_of(4) || words.len() < 3 || bytes[..4] != MAGIC[..] {
            return Err("it is not baked light (VBAK)".to_owned());
        }
        let seeing = words[1] == SEEING;
        if words[1] != VERSION && !seeing {
            return Err(format!(
                "its file is version {} of baked light, which this engine does not read: run `frost export` again, which bakes it anew",
                words[1]
            ));
        }
        let short = || "its probes are cut short".to_owned();
        let two = |word: u32| [unhalf(word as u16), unhalf((word >> 16) as u16)];
        let four = |a: u32, b: u32| {
            let ([x, y], [z, w]) = (two(a), two(b));
            [x, y, z, w]
        };
        let mut at = 3;
        let mut grids = Vec::new();
        for _ in 0..words[2].min(1 + BAKED_BOXES as u32) {
            let head = words.get(at..at + 7).ok_or_else(short)?;
            let float = |k: usize| f32::from_bits(head[k]);
            let (origin, spacing, counts) =
                ([float(0), float(1), float(2)], float(3), [head[4], head[5], head[6]]);
            let total = counts.iter().map(|c| *c as usize).product::<usize>();
            at += 7;
            let body = words.get(at..at + total * 11).ok_or_else(short)?;
            at += total * 11;
            let probes = body
                .as_chunks::<11>()
                .0
                .iter()
                .map(|p| {
                    let ([a, b, c, d], [e, f, g, h]) = (four(p[6], p[7]), four(p[8], p[9]));
                    Probe {
                        sh: [four(p[0], p[1]), four(p[2], p[3]), four(p[4], p[5])],
                        sky: [a, b, c, d, e, f, g, h],
                        open: p[10] == 1,
                    }
                })
                .collect();
            let mut faces = Vec::new();
            if seeing {
                let body = words.get(at..at + total * SEEN * 2).ok_or_else(short)?;
                at += total * SEEN * 2;
                let ways: Vec<[f32; 4]> = body.as_chunks::<2>().0.iter().map(|[a, b]| four(*a, *b)).collect();
                faces = ways.as_chunks::<SEEN>().0.to_vec();
            }
            grids.push(Grid { origin, spacing, counts, probes: Arc::new(probes), faces });
        }
        let count = *words.get(at).ok_or_else(short)?;
        at += 1;
        let mut reflections = Vec::new();
        let texels: usize = (0..REFLECTION_LEVELS).map(|l| level_side(l) * level_side(l)).sum();
        for _ in 0..count.min(REFLECTIONS as u32) {
            let head = words.get(at..at + 9).ok_or_else(short)?;
            let corner = |k: usize| [0, 1, 2].map(|c| f32::from_bits(head[3 * k + c]));
            at += 9;
            let body = words.get(at..at + 2 * texels).ok_or_else(short)?;
            at += 2 * texels;
            let mut all = body.as_chunks::<2>().0.iter().map(|w| {
                let ([r, g], [b, _]) = (two(w[0]), two(w[1]));
                [r, g, b]
            });
            let levels = (0..REFLECTION_LEVELS)
                .map(|l| all.by_ref().take(level_side(l) * level_side(l)).collect())
                .collect();
            reflections.push(Reflection { at: corner(0), from: corner(1), to: corner(2), levels });
        }
        if at != words.len() {
            return Err("it has more than its grids and reflection probes".to_owned());
        }
        Self::with_reflections(grids, reflections)
            .ok_or_else(|| "its grids do not match their probes".to_owned())
    }

    /// What the grids say for a surface at `world` facing `n` (one long): `shaders/baked.wgsl`'s
    /// `baked_light`. The light the scene gives it, and the share of the light that is
    /// everywhere and the sky's it sees (from 0 to 1). The first denser box the point is
    /// inside answers, mixed into the whole grid over the box's outer spacing of the whole
    /// grid; elsewhere the whole grid; and past the whole grid's box, over one of its spacings,
    /// nothing of the scene's and all of the sky: the light as it is with no bake.
    pub fn light(&self, world: [f32; 3], n: [f32; 3]) -> ([f32; 3], f32) {
        let (scene, share, _) = self.light_toward(world, n, n);
        (scene, share)
    }

    /// [`Baked::light`], and beside it the scene's light the same probes give facing `r`: a
    /// glossy surface's reflected way (`baked.wgsl`'s second).
    pub fn light_toward(&self, world: [f32; 3], n: [f32; 3], r: [f32; 3]) -> ([f32; 3], f32, [f32; 3]) {
        if let Some(eye) = self.eye {
            let mix = self.round(eye, world, n);
            let scene = [0, 1, 2].map(|c| at(mix[c], n).max(0.0));
            let toward = [0, 1, 2].map(|c| at(mix[c], r).max(0.0));
            return (scene, cube(mix[3], mix[4], n), toward);
        }
        let whole = &self.grids[0];
        let found = self.grids[1..]
            .iter()
            .map(|grid| (grid, grid.inside(world, whole.spacing)))
            .find(|(_, w)| *w > 0.0);
        let mix = match found {
            Some((grid, w)) if w >= 1.0 => grid.mixed(world, n),
            Some((grid, w)) => {
                let (fine, coarse) = (grid.mixed(world, n), whole.mixed(world, n));
                std::array::from_fn(|c| {
                    std::array::from_fn(|k| coarse[c][k] + (fine[c][k] - coarse[c][k]) * w)
                })
            }
            None => whole.mixed(world, n),
        };
        let seen = cube(mix[3], mix[4], n);
        let inside = (1.0 - whole.outside(world)).clamp(0.0, 1.0);
        let scene = [0, 1, 2].map(|c| at(mix[c], n).max(0.0) * inside);
        let toward = [0, 1, 2].map(|c| at(mix[c], r).max(0.0) * inside);
        (scene, 1.0 - (1.0 - seen) * inside, toward)
    }

    /// What grids round `eye` say for a surface at `world` facing `n`: the finest that counts
    /// there, mixed into the next wider where it ends, and the widest into the light with no
    /// bake (`baked.wgsl`'s `baked_round`).
    fn round(&self, eye: [f32; 3], world: [f32; 3], n: [f32; 3]) -> [[f32; 4]; SLABS] {
        let wider = |g: usize| if g + 1 < self.grids.len() { g + 1 } else { 0 };
        let mut g = wider(0);
        while g != 0 && self.grids[g].round(eye, world) <= 0.0 {
            g = wider(g);
        }
        let w = self.grids[g].round(eye, world);
        let fine = if w > 0.0 { self.grids[g].mixed(world, n) } else { OPEN };
        if w >= 1.0 {
            return fine;
        }
        let coarse = if g == 0 { OPEN } else { self.grids[wider(g)].mixed(world, n) };
        std::array::from_fn(|c| std::array::from_fn(|k| coarse[c][k] + (fine[c][k] - coarse[c][k]) * w))
    }

    /// What the reflection probes show a surface at `world` of roughness `rough` reflecting
    /// along `r` (one long), and how much of its reflection they stand for, 0 to 1:
    /// `baked.wgsl`'s `baked_reflected`.
    pub fn reflected(&self, world: [f32; 3], r: [f32; 3], rough: f32) -> ([f32; 3], f32) {
        crate::reflection::reflected(&self.reflections, world, r, rough)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(origin: [f32; 3], spacing: f32, counts: [u32; 3], value: f32) -> Grid {
        let total = counts.iter().product::<u32>() as usize;
        let probes = (0..total)
            .map(|i| Probe {
                sh: [[value + 0.01 * i as f32, 0.05, 0.0, -0.02], [0.2, 0.0, 0.1, 0.0], [0.3, 0.0, 0.0, 0.1]],
                sky: [0.25, 0.5, 0.75, 1.0, 0.125, 0.375, 0.0, 0.0],
                open: i != 5,
            })
            .collect();
        Grid { origin, spacing, counts, probes: Arc::new(probes), faces: Vec::new() }
    }

    #[test]
    fn bytes_come_back_as_the_same_grids_and_each_stands_at_its_own_depth() {
        let grids = vec![grid([-1.0, 0.0, 2.0], 0.5, [3, 2, 2], 0.1), grid([0.0; 3], 0.25, [2, 3, 4], 0.5)];
        let baked = Baked::new(grids).unwrap();
        assert_eq!(Baked::from_bytes(&baked.to_bytes()).unwrap(), baked);
        assert_eq!(baked.size(), [3, 15, 6]);
        assert_eq!(baked.probes(), 12 + 24);
        // The first grid's probe 4 (x 1, y 1, z 0): its blue numbers two fifths up, its
        // shares above.
        assert_eq!(baked.texels()[1 + 3 * (1 + 2 * 3)], [0.3, 0.0, 0.0, 0.1].map(half));
        assert_eq!(baked.texels()[1 + 3 * (1 + 3 * 3)], [0.25, 0.5, 0.75, 1.0].map(half));
        assert_eq!(baked.texels()[1 + 3 * (1 + 4 * 3)], [0.125, 0.375, 0.0, 0.0].map(half));
        // The second grid starts at depth 2.
        assert_eq!(baked.head()[3][0], 2.0);
        assert!(!Baked::from_bytes(&baked.to_bytes()).unwrap().grids[0].probes[5].open);
        assert!(Baked::from_bytes(b"VBAK").is_err());
        let short =
            Grid { probes: Arc::new(vec![Probe::default(); 7]), ..grid([0.0; 3], 1.0, [2, 2, 2], 0.0) };
        assert!(Baked::new(vec![short]).is_none());
        assert!(Baked::new(vec![grid([0.0; 3], 1.0, [257, 1, 1], 0.0)]).is_none());
        let deep = vec![grid([0.0; 3], 1.0, [1, 1, 200], 0.0), grid([0.0; 3], 1.0, [1, 1, 100], 0.0)];
        assert!(Baked::new(deep).is_none());
    }

    /// A probe lit by its way: each level's texels, as `reflection.rs` keeps them.
    fn reflection(from: [f32; 3], to: [f32; 3]) -> Reflection {
        let levels = (0..REFLECTION_LEVELS)
            .map(|l| {
                let side = level_side(l);
                (0..side * side).map(|i| crate::texel_way(side, i % side, i / side).map(f32::abs)).collect()
            })
            .collect();
        Reflection { at: [0.5; 3], from, to, levels }
    }

    /// Reflection probes stand after the grids, a slice each, the smallest box first, the
    /// texture made wide and tall enough; the slab's height is in the head, and they come
    /// back from their bytes; one put in place again writes the same texels.
    #[test]
    fn reflection_probes_stand_after_the_grids_and_come_back_from_their_bytes() {
        let grids = vec![grid([-1.0, 0.0, 2.0], 0.5, [3, 2, 2], 0.1)];
        let probes = vec![reflection([-4.0; 3], [4.0; 3]), reflection([-1.0; 3], [1.0; 3])];
        let baked = Baked::with_reflections(grids.clone(), probes).unwrap();
        assert_eq!(baked.size(), [120, 64, 4]);
        assert_eq!(baked.reflections[0].from, [-1.0; 3], "the smallest box first");
        let head = baked.head();
        assert_eq!(head[LAID], [2.0 / 64.0, 2.0, 0.0, 0.0]);
        assert_eq!(head[LAID + 1][3], 2.0);
        assert_eq!(head[LAID + 4][3], 3.0);
        assert_eq!(Baked::from_bytes(&baked.to_bytes()).unwrap(), baked);
        // Level 1's first texel stands 64 across in the first probe's slice.
        let texel = baked.reflections[0].levels[1][0];
        assert_eq!(baked.texels()[64 + 120 * 64 * 2], [texel[0], texel[1], texel[2], 1.0].map(half));
        let mut again = baked.clone();
        again.set_reflection(0, reflection([-1.0; 3], [1.0; 3]));
        assert_eq!(again.bytes_now(), baked.bytes_now());
        // Without probes the slab is a fifth of the texture, as it always was.
        assert_eq!(Baked::new(grids).unwrap().head()[LAID][0], 0.2);
    }

    /// With visibility the bytes are a version of their own and bring the faces back; they
    /// stand after the reflection probes' slices, a tile a probe, from the depth the head
    /// names, and a probe put in place again leaves them be. A bake without is written as
    /// before, and one that kept distances in their place (7) is refused, with what to run.
    #[test]
    fn faces_come_back_from_their_bytes_and_stand_after_the_reflection_probes() {
        let plain = vec![grid([-1.0, 0.0, 2.0], 0.5, [3, 2, 2], 0.1), grid([0.0; 3], 0.25, [2, 3, 4], 0.5)];
        assert_eq!(Baked::new(plain.clone()).unwrap().to_bytes()[4..8], VERSION.to_le_bytes());
        let mut seeing = plain.clone();
        for grid in &mut seeing {
            grid.faces = (0..grid.probes.len())
                .map(|i| std::array::from_fn(|w| [0.5 + i as f32 + w as f32 / 64.0, 2.0, -1.0, 0.25]))
                .collect();
        }
        let probes = vec![reflection([-4.0; 3], [4.0; 3])];
        let baked = Baked::with_reflections(seeing.clone(), probes).unwrap();
        let bytes = baked.to_bytes();
        assert_eq!(bytes[4..8], SEEING.to_le_bytes());
        assert_eq!(Baked::from_bytes(&bytes).unwrap(), baked);
        let older = [&bytes[..4], &7u32.to_le_bytes(), &bytes[8..]].concat();
        let refused = Baked::from_bytes(&older).unwrap_err();
        assert!(refused.contains("version 7") && refused.contains("`frost export`"), "{refused}");
        // 36 probes in tiles of 10 by 10, twelve a row of 120 and six rows a slice 64 tall,
        // after the six slices of the grids and the one of the reflection probe: the second
        // grid's first probe, the thirteenth, starts the second row, its map's first texel a
        // texel in, and the texel left of it is the one across the fold.
        assert_eq!(baked.size(), [120, 64, 8]);
        assert_eq!(baked.head()[LAID][2], 7.0);
        let texels = baked.texels();
        let second = baked.grids[1].faces[0];
        let at = |x: usize, y: usize| texels[x + 120 * (10 + y + 64 * 7)];
        assert_eq!(at(1, 1), second[0].map(half));
        assert_eq!(at(0, 1), second[56].map(half));
        let mut again = baked.clone();
        again.set_probes(&[(1, 3, Probe { sh: [[0.7; 4]; 3], sky: [0.5; 8], open: true })]);
        assert_eq!(again.grids[1].faces, baked.grids[1].faces);
        // Visibility is every grid's or none.
        seeing[1].faces.clear();
        assert!(Baked::new(seeing).is_none());
    }

    /// A probe put in place writes its texels where `texels` puts them, and closed stays closed.
    #[test]
    fn a_probe_set_again_writes_its_texels_in_place() {
        let grids = vec![grid([-1.0, 0.0, 2.0], 0.5, [3, 2, 2], 0.1), grid([0.0; 3], 0.25, [2, 3, 4], 0.5)];
        let mut baked = Baked::new(grids).unwrap();
        let probe = Probe { sh: [[0.7, 0.1, 0.2, 0.3]; 3], sky: [0.5; 8], open: true };
        baked.set_probes(&[(1, 7, probe), (0, 5, probe)]);
        assert!(!baked.grids[0].probes[5].open);
        let mut made = baked.grids.clone();
        Arc::make_mut(&mut made[1].probes)[7] = probe;
        Arc::make_mut(&mut made[0].probes)[5] = Probe { open: false, ..probe };
        let fresh = Baked::new(made).unwrap();
        assert_eq!(baked.bytes_now(), fresh.bytes_now());
    }

    #[test]
    fn half_floats_round_to_the_nearest_and_come_back_exactly() {
        for v in [0.0f32, 1.0, -2.5, 0.1, 65504.0, 1e-6, 3.0e-5, 1234.567] {
            let back = unhalf(half(v));
            assert!((back - v).abs() <= v.abs() / 1024.0 + 6.0e-8, "{v} {back}");
            assert_eq!(half(back), half(v));
        }
        assert_eq!(half(1.0), 0x3c00);
        assert_eq!(half(-2.0), 0xc000);
        assert_eq!(half(1e9), 0x7bff);
        assert_eq!(unhalf(0x0001), 2f32.powi(-24));
    }

    /// A grid of one value, seeing `seen` of the open sky every way.
    fn flat(value: f32, seen: f32, counts: [u32; 3], origin: [f32; 3], spacing: f32) -> Grid {
        let total = counts.iter().product::<u32>() as usize;
        let probe = Probe {
            sh: [[value, 0.0, 0.0, 0.0]; 3],
            sky: [seen, seen, seen, seen, seen, seen, 0.0, 0.0],
            open: true,
        };
        Grid { origin, spacing, counts, probes: Arc::new(vec![probe; total]), faces: Vec::new() }
    }

    #[test]
    fn a_grid_gives_its_light_and_its_share_of_the_sky_and_a_box_takes_over_inside_it() {
        let whole = flat(0.4, 0.5, [5, 5, 5], [0.0; 3], 1.0);
        let baked = Baked::new(vec![whole.clone()]).unwrap();
        let (light, seen) = baked.light([0.3, 0.6, 0.2], [0.0, 1.0, 0.0]);
        assert!(
            light.iter().all(|c| (c - 0.4).abs() < 1e-3) && (seen - 0.5).abs() < 1e-3,
            "{light:?} {seen}"
        );
        // A box from 1 to 3 at 0.25 m, lit 0.8: whole inside it, from one metre in; mixed nearer its edge.
        let baked = Baked::new(vec![whole, flat(0.8, 1.0, [9, 9, 9], [1.0; 3], 0.25)]).unwrap();
        assert!((baked.light([2.0; 3], [0.0, 1.0, 0.0]).0[0] - 0.8).abs() < 1e-3);
        let edge = baked.light([1.5, 2.0, 2.0], [1.0, 0.0, 0.0]).0[0];
        assert!(edge > 0.45 && edge < 0.75, "{edge}");
        assert!((baked.light([3.5, 2.0, 2.0], [0.0, 1.0, 0.0]).0[0] - 0.4).abs() < 1e-3);
        // Past the whole grid's box (half a spacing past its outer probes), over one spacing,
        // the bake gives way to the light as it is.
        assert_eq!(baked.light([4.5, 2.0, 2.0], [0.0, 1.0, 0.0]).1, 0.5);
        let (light, seen) = baked.light([5.0, 2.0, 2.0], [0.0, 1.0, 0.0]);
        assert!((light[0] - 0.2).abs() < 1e-3 && (seen - 0.75).abs() < 1e-3, "{light:?} {seen}");
        assert_eq!(baked.light([9.0, 2.0, 2.0], [0.0, 1.0, 0.0]), ([0.0; 3], 1.0));
    }
}
