//! Kinds a scatter grows round the eye (`grown = true`, `frost_assets`' `scatter/grown.rs`):
//! ground cover too dense to keep a place of, drawn by the device from pages of the ground.
//!
//! A scatter's ground is cut into pages of 16 by 16 cells, coarser for a kind seen far. A
//! page near the eye has each sample's height, normal and tone and how much of each kind
//! stands there, worked out once, on the threads of [`frost_gfx::split`], when the eye comes
//! near: a few a frame ahead of a walk, all that are lacking at once after a leap. The pages
//! lie in the frame's floats ([`frost_gfx::Cover`]), only those new written there.
//!
//! A page is one or more patches of a kind, each one draw: a mesh of many copies of the
//! kind's model, placed on the page by the vertex stage (`frost_gfx`'s `grown.wgsl`) in an
//! order whose any first part is spread evenly, so a patch that needs few of them, thin or
//! far, is drawn by a mesh of fewer. The processor goes through patches, never copies; a
//! patch is culled by a ball of its own ([`Growing::ball`]), and is drawn at the level of
//! its model its middle's size in the picture asks for, as a thing is (`lods.rs`), but that in
//! the band between two each copy is of one or the other, whole: no screen door.
//!
//! A scatter's `budget` is the most triangles its kinds are together the whole way round the
//! eye where they stand thickest, each at its level: past it all are thinned alike, and those
//! left made wider.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use frost_assets::scatter::grown::{Cover, Grown, Spot};
use frost_assets::Ground;
use frost_core::{ComponentId, Entity, Eyes, Mat4};
use frost_gfx::{split, Growth, MeshData, MeshDraw, COVER_ROW, COVER_ROWS, GROWN, GROWTH, PAGE};

mod afar;

use super::{number, Kind, Out, Seen, Sight, Strewn};
use crate::meshes::Parts;

/// Cells a side of a page.
const CELLS: usize = PAGE - 1;

/// The most corners a patch of a kind's largest part has, while it can be cut smaller; of a
/// model with levels beside it at the second, since the first is drawn a few metres round
/// the eye alone and patches cut for it would be many draws all the way out.
const MOST: usize = 16_384;

/// The most pages worked out in a frame ahead of the eye.
const AHEAD: usize = 3;

/// Fewer pages than this a part are not worth a thread.
const LEAST: usize = 8;

/// How many meshes of fewer copies a patch has: each half the one before. Of a level that
/// has another after it every second one: it is drawn on few patches, those near the eye,
/// and each mesh is a draw call the processor pays for.
const FEWER: usize = 4;

/// The frames a page is kept out of sight before another takes its place.
const KEPT: u32 = 600;

/// The stamp the next rows written have ([`Growing::write`]): a program's own, for the device
/// keeps what it was sent when a game loaded again grows anew, from its first row on. 1 is that of
/// rows nothing was written in.
static STAMP: AtomicU32 = AtomicU32::new(2);

/// A scatter's grown kinds with what they grow on.
#[derive(Debug)]
struct Field {
    /// The scatter's file, and the ground's.
    file: String,
    name: String,
    ground: Arc<Ground>,
    cover: Cover,
    /// Metres between a page's samples at level 0; each level after doubles them.
    finest: [f32; 2],
    crops: Vec<Crop>,
}

/// One kind as it is grown.
#[derive(Debug)]
struct Crop {
    /// Its place among the scatter's kinds, its rules, and how far it is seen here.
    kind: usize,
    rule: Grown,
    far: [f32; 2],
    near: [f32; 2],
    /// The level of its pages, and how its patches lie on one.
    level: u8,
    patches: Patches,
    /// Copies a patch has where all of it stands, and the part of them the budget lets be.
    copies: f32,
    kept: f32,
    /// How many copies each of its meshes has, the most first, and those meshes' names, by
    /// its model's level.
    counts: Vec<usize>,
    names: Vec<Vec<String>>,
    /// The place of its first part's [`Growth`], by its model's level.
    growths: [u32; 3],
    /// Where its patches' numbers begin among a page's, and its shares in [`Page::most`].
    numbered: usize,
    most: usize,
    shown: afar::Shown,
}

/// How a crop's patches lie on a page: how many a side of it is, metres a side of one, and
/// how far a copy reaches from its root at most.
#[derive(Clone, Copy, Debug)]
struct Patches {
    across: usize,
    side: [f32; 2],
    reach: f32,
}

/// Which page of which ground: the field, the level, and its place across x and z.
type Which = (u16, u8, u16, u16);

/// A page the device has or is to have.
#[derive(Debug, Default)]
struct Page {
    which: Which,
    /// The frame it was last near the eye, and whether it is still to be worked out.
    used: u32,
    fresh: bool,
    /// The lowest and the highest its ground is.
    heights: [f32; 2],
    /// The most each crop of its level stands anywhere in each of its patches, a byte.
    most: Vec<u8>,
}

/// A thing that grows anything: which field, its matrix, the eye in its frame and how far
/// its frame stretches.
type Thing = (Entity, usize, [f32; 16], [f32; 3], f32);

/// What the renderer keeps of what grows.
#[derive(Debug, Default)]
pub(crate) struct Growing {
    phone: bool,
    /// Whether a scatter or a model's levels changed since the fields were made.
    stale: bool,
    fields: Vec<Field>,
    /// The models the crops were made of, as they were then; None for one not there yet.
    bodies: Vec<(String, Option<Arc<Parts>>)>,
    pages: Vec<Page>,
    by: HashMap<Which, u32>,
    /// The frame's cover: the growths, in whole rows, then each page's texels.
    texels: Vec<[f32; 4]>,
    stamps: Vec<u32>,
    head: usize,
    /// Texels a sample is and a page is, and how many numbers a page's patches have.
    sample: usize,
    each: usize,
    numbers: usize,
    /// By growth, its crop's patches.
    patches: Vec<Patches>,
    frame: u32,
    /// Each model's picture's average colour, linear, and alpha, by its name; and those the
    /// grounds' pictures of their cover were made without.
    averages: HashMap<String, [f32; 4]>,
    unknown: Vec<String>,
    /// The pages a frame lacks and the things it draws, kept between frames for their room.
    lacking: Vec<Which>,
    things: Vec<Thing>,
}

impl crate::Renderer {
    /// Whether a scatter kept grows anything round the eye: the game's graph then places it
    /// (`frost_gfx::graph::Graph::grown`).
    pub fn grows(&self) -> bool {
        self.solid.iter().flat_map(|solid| &solid.strewn).any(|(_, strewn)| strewn.grows())
    }

    /// What grows is made again at the next picture: a scatter or a model's levels are others.
    pub(crate) fn grow_anew(&mut self) {
        if let Some(solid) = &mut self.solid {
            solid.growing.get_mut().stale = true;
        }
    }

    /// What grows, for a frame to be drawn from ([`Growing::cover`]).
    pub(crate) fn growing(&self) -> Option<std::cell::Ref<'_, Growing>> {
        self.solid.as_ref().map(|solid| solid.growing.borrow())
    }

    /// Makes what the kept scatters grow: each kind's meshes of many copies of its model,
    /// and what its copies are placed by. Nothing while all it is made of is as it was.
    /// Says whether it made a picture that is yet to go to the device.
    pub(crate) fn grow_cover(&mut self) -> Result<bool, frost_gfx::GfxError> {
        if !self.grows() {
            return Ok(false);
        }
        let Some(solid) = &mut self.solid else { return Ok(false) };
        let phone = solid.grass.phone();
        let growing = solid.growing.get_mut();
        let meshes = &self.meshes;
        let body = |name: &str| meshes.iter().find(|(known, _)| known == name).map(|(_, parts)| parts);
        let same = |(name, was): &(String, Option<Arc<Parts>>)| match (was, body(name)) {
            (Some(was), Some(now)) => Arc::ptr_eq(was, now),
            (None, None) => true,
            _ => false,
        };
        // The pictures it was made without are all there now.
        let known = |name: &String| growing.averages.contains_key(name);
        let told = !growing.unknown.is_empty() && growing.unknown.iter().all(known);
        if !growing.stale && !told && growing.phone == phone && growing.bodies.iter().all(same) {
            return Ok(false);
        }
        let _span = frost_profile::span("render.cover.grow");
        let averages = std::mem::take(&mut growing.averages);
        *growing = Growing { phone, averages, sample: 1, ..Growing::default() };
        let mut growths = Vec::new();
        let mut made: Vec<(String, Parts)> = Vec::new();
        for (file, strewn) in &solid.strewn {
            let Some((ground, cover)) = &strewn.cover else { continue };
            let mut field = Field::of(file, ground.clone(), cover.clone());
            let average = |name: &str| growing.averages.get(name).copied();
            for (at, kind) in strewn.kinds.iter().enumerate() {
                let Some(rule) = kind.grown else { continue };
                let levels = self.lods.levels_named(&kind.model);
                for name in &levels {
                    if !growing.bodies.iter().any(|(known, _)| known == name) {
                        growing.bodies.push(((*name).to_owned(), body(name).cloned()));
                    }
                }
                let bodies: Option<Vec<&Arc<Parts>>> = levels.iter().map(|name| body(name)).collect();
                let crop = bodies.and_then(|bodies| {
                    Crop::of((at, kind, rule), &field, (bodies[0], bodies[1.min(bodies.len() - 1)]), phone)
                });
                if let (Some(mut crop), Some(body)) = (crop, body(&kind.model)) {
                    crop.shown = afar::Shown::of(kind, body, average);
                    let bases = body.iter().filter_map(|(_, look)| look.base.as_ref());
                    growing.unknown.extend(bases.filter(|name| average(name).is_none()).cloned());
                    crop.names = levels.iter().map(|name| vec![(*name).to_owned()]).collect();
                    field.crops.push(crop);
                }
            }
            field.thin(phone, self.lods.rule().0, |crop, level| {
                let level = level.min(crop.names.len() - 1);
                body(&crop.names[level][0])
                    .map_or(0, |parts| parts.iter().map(|(data, _)| data.indices.len() / 3).sum())
            });
            if field.crops.len() > 3 {
                growing.sample = 2;
            }
            let (seed, half) = (growing.fields.len() as u32, field.ground.size.map(|n| n / 2.0));
            let mut most = [0usize; 8];
            for (share, crop) in field.crops.iter_mut().enumerate() {
                let (kind, count) = (&strewn.kinds[crop.kind], crop.patches.across.pow(2));
                crop.most = most[usize::from(crop.level)];
                most[usize::from(crop.level)] += count;
                let whole = (crop.copies * crop.kept).ceil().max(1.0) as usize;
                crop.counts = (0..FEWER).map(|fewer| whole.div_ceil(1 << fewer)).collect();
                crop.counts.dedup();
                let mut wide = 0;
                for level in 0..crop.names.len() {
                    let source = crop.names[level].remove(0);
                    let Some(parts) = body(&source) else { continue };
                    crop.growths[level] = growths.len() as u32;
                    wide = wide.max(parts.len());
                    for part in parts.iter() {
                        growths.push(crop.growth(kind, part, (share, seed), half));
                        growing.patches.push(crop.patches);
                    }
                    let step = if level + 1 < crop.names.len() { 2 } else { 1 };
                    for &count in crop.counts.iter().step_by(step) {
                        let name = format!("{source}#{count}");
                        if !made.iter().any(|(known, _)| *known == name) {
                            made.push((name.clone(), many(parts, count)));
                        }
                        crop.names[level].push(name);
                    }
                }
                crop.numbered = growing.numbers;
                growing.numbers += count * 3 * wide;
            }
            growing.fields.push(field);
        }
        growing.start(growths);
        for (name, parts) in made {
            let there = self.meshes.iter().any(|(known, was)| *known == name && **was == parts);
            if !there {
                self.set_model(&name, parts);
            }
        }
        self.show_cover()
    }
}

/// `parts` `count` times over, copy after copy: a patch's mesh, one a part.
fn many(parts: &Parts, count: usize) -> Parts {
    fn over<T: Clone>(from: &[T], count: usize) -> Vec<T> {
        std::iter::repeat_n(from, count).flatten().cloned().collect()
    }
    let part = |data: &MeshData| {
        let corners = data.positions.len() as u32;
        let copy = |copy: u32| data.indices.iter().map(move |at| at + copy * corners);
        MeshData {
            positions: over(&data.positions, count),
            normals: over(&data.normals, count),
            colors: over(&data.colors, count),
            uvs: over(&data.uvs, count),
            uv2s: over(&data.uv2s, count),
            tangents: over(&data.tangents, count),
            indices: (0..count as u32).flat_map(copy).collect(),
            ..MeshData::default()
        }
    };
    parts.iter().map(|(data, look)| (part(data), look.clone())).collect()
}

/// An sRGB byte as linear light.
fn linear(byte: u8) -> f32 {
    let c = f32::from(byte) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// How far `at` is from `from` to `to`, 0 to 1.
fn over(at: f32, [from, to]: [f32; 2]) -> f32 {
    ((at - from) / (to - from).max(1e-3)).clamp(0.0, 1.0)
}

impl Field {
    fn of(file: &str, (name, ground): (String, Arc<Ground>), cover: Cover) -> Self {
        // As fine as its heights are, or, by halves, as the finest picture is.
        let mut finest = ground.spacing();
        let picture = |axis: usize| {
            let cells = cover.pictures.iter().map(|picture| picture.size[axis].max(2) - 1).max();
            cells.map_or(f32::MAX, |cells| ground.size[axis] / cells as f32)
        };
        for _ in 0..4 {
            if (0..2).any(|axis| picture(axis) < finest[axis] * 0.75) {
                finest = finest.map(|n| n / 2.0);
            }
        }
        Self { file: file.to_owned(), name, ground, cover, finest, crops: Vec::new() }
    }

    /// Metres a side of a page of `level`, and how many pages of it the ground is.
    fn pages(&self, level: u8) -> ([f32; 2], [u16; 2]) {
        let side = self.finest.map(|n| n * CELLS as f32 * f32::from(1u16 << level));
        let count = |axis: usize| (self.ground.size[axis] / side[axis] - 1e-3).ceil().max(1.0) as u16;
        (side, [count(0), count(1)])
    }

    /// The pages of `level` within `reach` of `eye` (x and z) that are on the ground.
    fn near(&self, level: u8, eye: [f32; 2], reach: f32) -> impl Iterator<Item = (u16, u16)> + use<> {
        let (side, count) = self.pages(level);
        let at = [0, 1].map(|axis| (eye[axis] + self.ground.size[axis] / 2.0) / side[axis]);
        let range = move |axis: usize| {
            let (far, last) = (reach / side[axis], f32::from(count[axis]));
            (at[axis] - far).floor().clamp(0.0, last) as u16..(at[axis] + far).ceil().clamp(0.0, last) as u16
        };
        let apart = move |n: u16, axis: usize| {
            let n = f32::from(n);
            (n - at[axis]).max(at[axis] - n - 1.0).max(0.0) * side[axis]
        };
        range(1).flat_map(move |iz| {
            let across = range(0).filter(move |ix| apart(*ix, 0).hypot(apart(iz, 1)) < reach);
            across.map(move |ix| (ix, iz))
        })
    }

    /// Thins every crop alike when all of them round an eye are more triangles than the
    /// budget where the ground is thickest; `size` is how many a copy of a crop is at a level
    /// of its model, which changes as it is `sizes` of the picture's height.
    fn thin(&mut self, phone: bool, sizes: [f32; 2], size: impl Fn(&Crop, usize) -> usize) {
        const RINGS: usize = 16;
        let whole = |crop: &Crop| {
            // Each ring at the level a copy there is as tall as in a lens of some 60 degrees.
            let ring = |at: usize| {
                let [from, to] = [at, at + 1].map(|at| at as f32 / RINGS as f32 * crop.far[1]);
                let tall = (crop.patches.reach - crop.rule.rows / 2.0) / ((from + to) / 2.0) / 1.2;
                let sizes = crop.sizes(sizes);
                let level = sizes.iter().filter(|size| tall < **size).count();
                let copies = std::f32::consts::PI * (to * to - from * from) * crop.rule.density / 100.0;
                f64::from(copies) * size(crop, level) as f64
            };
            (0..RINGS).map(ring).sum::<f64>()
        };
        let each: Vec<f64> = self.crops.iter().map(whole).collect();
        let budget = f64::from(self.cover.budget) * if phone { 0.25 } else { 1.0 };
        let kept = (budget / self.thickest(&each).max(1.0)).min(1.0) as f32;
        self.crops.iter_mut().for_each(|crop| crop.kept = kept);
    }

    /// The most the ground has anywhere of its crops, `each` how much one is where all of it
    /// stands: of 8 by 8 pieces of it, by 16 samples a piece.
    fn thickest(&self, each: &[f64]) -> f64 {
        const SIDE: usize = 32;
        let mut pieces = [0.0f64; 64];
        let mut weights = Vec::new();
        for at in 0..SIDE * SIDE {
            let on = |n: usize, axis: usize| ((n as f32 + 0.5) / SIDE as f32 - 0.5) * self.ground.size[axis];
            let share = self.shares((on(at % SIDE, 0), on(at / SIDE, 1)), &mut weights);
            let Some((.., shares)) = share else { continue };
            let there: f64 = each.iter().zip(shares).map(|(each, share)| each * f64::from(share)).sum();
            pieces[at / SIDE / 4 * 8 + at % SIDE / 4] += there / 16.0;
        }
        pieces.into_iter().fold(0.0, f64::max)
    }

    /// How high the ground is at `x` and `z`, and how much of each crop stands there; the
    /// ground's layers there go in `weights`.
    fn shares(
        &self,
        (x, z): (f32, f32),
        weights: &mut Vec<f32>,
    ) -> Option<(f32, [f32; frost_assets::scatter::grown::MOST])> {
        let (height, normal) = self.ground.at(x, z)?;
        self.ground.weights_into(x, z, height, weights);
        let spot = Spot { ground: &self.ground, x, z, height, normal, weights };
        let mut shares = [0.0; frost_assets::scatter::grown::MOST];
        for (crop, share) in self.crops.iter().zip(&mut shares) {
            *share = crop.rule.share(&spot, &self.cover.pictures);
        }
        Some((height, shares))
    }

    /// Works out `page`: its texels, how high it is and how much stands in its patches.
    fn work_out(&self, page: &mut Page, texels: &mut [[f32; 4]], sample: usize) {
        const SAMPLES: usize = PAGE * PAGE;
        let (_, level, ix, iz) = page.which;
        let step = self.finest.map(|n| n * f32::from(1u16 << level));
        let half = self.ground.size.map(|n| n / 2.0);
        let first = [ix, iz].map(|n| f32::from(n) * CELLS as f32);
        let from = [first[0] * step[0] - half[0], first[1] * step[1] - half[1]];
        texels[0] = [from[0], from[1], step[0], step[1]];
        page.heights = [f32::MAX, f32::MIN];
        // What stands for others far off is of the colour the ground shows them by there.
        let stands_in = self.crops.iter().all(|crop| crop.level != level || crop.near[1] > 0.0);
        let mut weights = Vec::new();
        let mut shares = [0u8; SAMPLES * frost_assets::scatter::grown::MOST];
        for at in 0..SAMPLES {
            // Past the ground's edge it is as its edge: its copies there are not drawn.
            let on = |n: usize, axis: usize| {
                let edge = half[axis] * 0.999_999;
                (from[axis] + n as f32 * step[axis]).clamp(-edge, edge)
            };
            let (x, z) = (on(at % PAGE, 0), on(at / PAGE, 1));
            let Some((height, there)) = self.shares((x, z), &mut weights) else { continue };
            page.heights = [page.heights[0].min(height), page.heights[1].max(height)];
            // The shares of three kinds in the sample's first texel, of twelve in its next.
            let mut whole = [0u32; 5];
            for (own, share) in there.into_iter().enumerate().take(self.crops.len()) {
                let share = (share * 255.0).round() as u8;
                shares[own * SAMPLES + at] = share;
                whole[own / 3] |= u32::from(share) << (own % 3 * 8);
            }
            let hidden = if stands_in { self.hidden(&there) } else { [0.0; 4] };
            let tone = self.ground.tone(&weights, x, z).map_or(0, |tone| {
                let tone: [f32; 3] = std::array::from_fn(|at| tone[at] + (hidden[at] - tone[at]) * hidden[3]);
                // Never none of all three, which says there is no tone.
                let [r, g, b] = tone.map(|n| ((n * 255.0).round() as u32).clamp(1, 255));
                r | g << 8 | b << 16
            });
            let smooth = self.ground.smooth_normal(x, z);
            let lean = |n: f32| ((n * 2047.0).round() + 2047.0) as u32;
            let leans = lean(smooth[0]) | lean(smooth[2]) << 12;
            let texel = 1 + at * sample;
            texels[texel] = [height, tone as f32, leans as f32, whole[0] as f32];
            if sample > 1 {
                texels[texel + 1] = [1, 2, 3, 4].map(|at| whole[at] as f32);
            }
        }
        page.most.clear();
        for (own, crop) in self.crops.iter().enumerate().filter(|(_, crop)| crop.level == level) {
            let across = crop.patches.across;
            let cells = CELLS / across;
            for patch in 0..across * across {
                let (x, z) = (patch % across * cells, patch / across * cells);
                let there = (z..=z + cells).flat_map(|z| (x..=x + cells).map(move |x| z * PAGE + x));
                page.most.push(there.map(|at| shares[own * SAMPLES + at]).max().unwrap_or(0));
            }
        }
    }
}

impl Crop {
    /// The kind `rule` grows on `field`, its copies the model `body`: how far it is seen, how
    /// large its pages and its patches are. None for one that never is.
    fn of(
        (at, kind, rule): (usize, &Kind, Grown),
        field: &Field,
        (body, next): (&Parts, &Parts),
        phone: bool,
    ) -> Option<Self> {
        // A phone draws it less far, as it does grass.
        let tier = if phone { 0.6 } else { 1.0 };
        let (far, near) = (kind.far.map(|n| n * tier), rule.near.map(|n| n * tier));
        let corners = next.iter().map(|(data, _)| data.positions.len()).max().unwrap_or(0);
        if far[1] <= 0.0 || rule.density <= 0.0 || corners == 0 {
            return None;
        }
        // Some ten pages across what is seen of it, so far cover is not a thousand pages.
        let long = |level: u8| field.pages(level).0.into_iter().fold(0.0, f32::max);
        let level = (0..7).find(|level| long(*level) >= (far[1] / 10.0).max(4.0)).unwrap_or(7);
        let (page, _) = field.pages(level);
        let copies = |across: usize| rule.density / 100.0 * page[0] * page[1] / (across * across) as f32;
        // Patches small enough to leave out what is out of the picture, and no smaller.
        let fits = |across: &usize| {
            long(level) / *across as f32 <= far[1] / 5.0 && copies(*across) * corners as f32 <= MOST as f32
        };
        let across = [1, 2, 4, 8, 16].into_iter().find(fits).unwrap_or(16);
        let far_corner = |p: &[f32; 3]| p[0].hypot(p[2]).hypot(p[1] * rule.tall[1].max(1.0));
        let reach = body.iter().flat_map(|(data, _)| &data.positions).map(far_corner).fold(0.0, f32::max);
        let side = page.map(|n| n / across as f32);
        Some(Self {
            kind: at,
            rule,
            far,
            near,
            level,
            patches: Patches { across, side, reach: (reach + rule.sink) * rule.scale[1] + rule.rows / 2.0 },
            copies: copies(across),
            kept: 1.0,
            counts: Vec::new(),
            names: Vec::new(),
            growths: [0; 3],
            numbered: 0,
            most: 0,
            shown: afar::Shown::default(),
        })
    }

    /// Where its model's levels change: its own sizes, or the game's.
    fn sizes(&self, game: [f32; 2]) -> [f32; 2] {
        if self.rule.sizes[0] > 0.0 {
            self.rule.sizes
        } else {
            game
        }
    }

    /// What the copies of the part `data` are placed by, the kind's share the one at `share`.
    fn growth(
        &self,
        kind: &Kind,
        (data, look): &(MeshData, crate::Look),
        (share, field): (usize, u32),
        half: [f32; 2],
    ) -> Growth {
        let rule = &self.rule;
        let corners = data.colors.len() as f32;
        let mean = |channel: usize| match data.colors.is_empty() {
            true => 1.0,
            false => data.colors.iter().map(|color| linear(color[channel])).sum::<f32>() / corners,
        };
        Growth {
            corners: data.positions.len() as u32,
            copies: self.copies,
            kept: self.kept,
            seed: (rule.lot ^ field << 16) & 0x00ff_ffff,
            share: share as u32,
            texels: 0,
            across: self.patches.across as u32,
            double_sided: look.double_sided,
            half,
            sink: rule.sink,
            far: self.far,
            near: self.near,
            scale: rule.scale,
            tall: rule.tall,
            turn: rule.turn,
            tilt: rule.tilt,
            sway: kind.sway,
            thin: rule.thin,
            blend: rule.blend,
            height: data.positions.iter().map(|p| p[1]).fold(0.0, f32::max),
            mean: [mean(0), mean(1), mean(2)],
            rows: rule.rows,
        }
    }
}

impl Patches {
    /// The box of `patch` of a page whose ground is `heights` high and begins at `from`.
    fn box_of(&self, patch: usize, from: [f32; 4], heights: [f32; 2]) -> [[f32; 3]; 2] {
        let low = |axis: usize, at: usize| from[axis] + at as f32 * self.side[axis];
        let (x, z) = (low(0, patch % self.across), low(1, patch / self.across));
        [[x, heights[0], z], [x + self.side[0], heights[1], z + self.side[1]]]
    }

    /// The ball round what stands in a box: its middle and how far it reaches.
    fn round(&self, [low, high]: [[f32; 3]; 2]) -> ([f32; 3], f32) {
        let middle = std::array::from_fn(|axis| (low[axis] + high[axis]) / 2.0);
        // And a little more, for what the wind leans.
        (middle, super::distance(low, high) / 2.0 + self.reach * 1.2)
    }
}

impl Growing {
    /// Begins with `growths` in the first rows and no page.
    fn start(&mut self, mut growths: Vec<Growth>) {
        // As many as a grown draw's word can name.
        growths.truncate(((1u32 << 19) - GROWN) as usize);
        self.each = 1 + PAGE * PAGE * self.sample;
        self.head = (growths.len() * GROWTH).next_multiple_of(COVER_ROW);
        self.texels.resize(self.head, [0.0; 4]);
        for (growth, out) in growths.iter_mut().zip(self.texels.chunks_mut(GROWTH)) {
            growth.texels = self.sample as u32;
            out.copy_from_slice(&growth.texels());
        }
        self.write(0, self.head);
    }

    /// Marks `count` texels from `first` on as written.
    fn write(&mut self, first: usize, count: usize) {
        let stamp = STAMP.fetch_add(1, Ordering::Relaxed);
        self.stamps.resize(self.texels.len().div_ceil(COVER_ROW), 1);
        if count > 0 {
            self.stamps[first / COVER_ROW..=(first + count - 1) / COVER_ROW].fill(stamp);
        }
    }

    /// The frame's cover.
    pub(crate) fn cover(&self) -> frost_gfx::Cover<'_> {
        frost_gfx::Cover { texels: &self.texels, stamps: &self.stamps }
    }

    /// The ball round the patch `draw` draws, in the world.
    pub(crate) fn ball(&self, draw: &MeshDraw) -> [f32; 4] {
        let [base, patch] = draw.uv.map(|n| n as usize);
        let page = base.checked_sub(self.head).and_then(|at| self.pages.get(at / self.each));
        let (Some(patches), Some(page)) = (self.patches.get((draw.skin - GROWN) as usize), page) else {
            return [0.0, 0.0, 0.0, -1.0];
        };
        let (middle, reach) = patches.round(patches.box_of(patch, self.texels[base], page.heights));
        let rows = &draw.rows;
        let [x, y, z] = std::array::from_fn(|r| {
            rows[r][0] * middle[0] + rows[r][1] * middle[1] + rows[r][2] * middle[2] + rows[r][3]
        });
        let long = |c: usize| rows.iter().map(|row| row[c] * row[c]).sum::<f32>();
        [x, y, z, reach * long(0).max(long(1)).max(long(2)).sqrt()]
    }

    /// Makes room for the pages the frame lacks and works them out.
    fn fill(&mut self) {
        if self.lacking.is_empty() {
            return;
        }
        let _span = frost_profile::span("render.cover.pages");
        let most = (COVER_ROWS * COVER_ROW - self.head) / self.each;
        for which in self.lacking.drain(..) {
            // In place of one long out of sight, else a new one, else in place of any the
            // frame does not draw from.
            let oldest =
                self.pages.iter().enumerate().max_by_key(|(_, page)| self.frame.wrapping_sub(page.used));
            let oldest = oldest.map(|(slot, page)| (slot, self.frame.wrapping_sub(page.used)));
            let slot = match oldest {
                Some((slot, age)) if age > KEPT || (age > 0 && self.pages.len() >= most) => slot,
                _ if self.pages.len() < most => {
                    self.pages.push(Page::default());
                    self.pages.len() - 1
                }
                _ => break,
            };
            let page = &mut self.pages[slot];
            if self.by.get(&page.which) == Some(&(slot as u32)) {
                self.by.remove(&page.which);
            }
            (page.which, page.used, page.fresh) = (which, self.frame, true);
            self.by.insert(which, slot as u32);
        }
        // In steps, so a walk does not make the device's picture again and again.
        let texels = self.head + self.pages.len() * self.each;
        if texels > self.texels.len() {
            let room = (texels + texels / 2).next_multiple_of(COVER_ROW).min(COVER_ROWS * COVER_ROW);
            self.texels.resize(room, [0.0; 4]);
        }
        let (fields, sample) = (&self.fields, self.sample);
        let room = self.texels[self.head..].chunks_mut(self.each);
        let mut work: Vec<_> = self.pages.iter_mut().zip(room).filter(|(page, _)| page.fresh).collect();
        frost_profile::count("cover_pages", work.len() as u64);
        let size = split::size(work.len(), split::parts(work.len(), LEAST));
        split::each(work.chunks_mut(size), |part| {
            for (page, texels) in part {
                fields[usize::from(page.which.0)].work_out(page, texels, sample);
            }
        });
        for slot in 0..self.pages.len() {
            if std::mem::take(&mut self.pages[slot].fresh) {
                self.write(self.head + slot * self.each, self.each);
            }
        }
    }

    /// Finds the pages in reach of the eye of each of the frame's things, and works out those
    /// not there: all it draws from, and of the ring after a few, so a walk finds them there.
    fn find(&mut self) {
        for ahead in [false, true] {
            for (_, at, _, eye, _) in &self.things {
                let field = &self.fields[*at];
                for level in 0..8u8 {
                    let crops = field.crops.iter().filter(|crop| crop.level == level);
                    let far = crops.map(|crop| crop.far[1]).fold(0.0, f32::max);
                    if far <= 0.0 {
                        continue;
                    }
                    let side = field.pages(level).0;
                    let reach = far + if ahead { side[0].max(side[1]) * 0.75 } else { 0.0 };
                    for (ix, iz) in field.near(level, [eye[0], eye[2]], reach) {
                        let which = (*at as u16, level, ix, iz);
                        match self.by.get(&which) {
                            Some(slot) => self.pages[*slot as usize].used = self.frame,
                            None if !ahead || self.lacking.len() < AHEAD => self.lacking.push(which),
                            None => {}
                        }
                    }
                }
            }
            self.fill();
        }
    }
}

/// The levels a patch of `model` is drawn at whose copies are `size` in the picture, each with its
/// share of them (0 all, below 0 those the other level leaves): one, or within `band` of one
/// of `sizes` two, the finer more as they grow. By the size alone, with nothing kept: each
/// copy goes over by itself, and one that stands still stays what it is.
fn levels_of(
    model: &crate::lods::Model,
    size: f32,
    (sizes, band): ([f32; 2], f32),
) -> [Option<(usize, f32)>; 2] {
    for (level, under) in sizes.into_iter().enumerate() {
        let (low, high) = (under * (1.0 - band), under * (1.0 + band));
        let (finer, coarser) = (model.same(level), model.same(level + 1));
        if finer != coarser && (low..high).contains(&size) {
            let share = ((size - low) / (high - low)).max(f32::MIN_POSITIVE);
            return [Some((finer, share)), Some((coarser, -share))];
        }
    }
    [Some((model.same(sizes.iter().filter(|under| size < **under).count()), 0.0)), None]
}

/// How a patch's draw says which of its copies are drawn at its level, `share` of them
/// ([`levels_of`]), between 0 and 1 for the shader: a copy is of one level or the other, whole.
fn door(share: f32) -> f32 {
    let part = share.abs().clamp(0.002, 0.998) / 2.0;
    match share {
        0.0 => 0.0,
        share if share > 0.0 => part,
        _ => part + 0.5,
    }
}

/// How far `eye` is from the nearest and from the farthest point of a box.
fn apart(eye: [f32; 3], [low, high]: [[f32; 3]; 2]) -> [f32; 2] {
    let (mut near, mut far) = (0.0f32, 0.0f32);
    for axis in 0..3 {
        let (below, above) = (low[axis] - eye[axis], eye[axis] - high[axis]);
        near += below.max(above).max(0.0).powi(2);
        far += below.abs().max(above.abs()).powi(2);
    }
    // The farthest corner along each axis is on the other side of the box.
    let across = super::distance(low, high);
    [near.sqrt(), far.sqrt() + across]
}

/// The draws of what the world's `Scatter` parts grow, after `draws`: a draw a patch in
/// reach of the eye and in the picture or, casting, in a shadow's view. `joints` are the
/// texels the frame's joints take of the picture the cover lies in too.
pub(crate) fn cover_draws(
    eyes: &Eyes,
    (scatter, strewn, growing): (ComponentId, &[(String, Strewn)], &mut Growing),
    mesh_of: &dyn Fn(&str) -> Option<(u32, u32)>,
    place_of: &dyn Fn(Entity) -> Option<frost_core::Place>,
    (view, _, models, rule, materials): Seen<'_>,
    (draws, numbers, _): Out<'_>,
    joints: usize,
) {
    let world = eyes.world();
    // A frame of more joints than leave the cover its rows grows nothing.
    if growing.fields.is_empty() || joints + COVER_ROWS * COVER_ROW > 3 * frost_gfx::MOST_JOINTS {
        return;
    }
    let Some(files) = world.column_str(scatter, "file") else { return };
    let _span = frost_profile::span("render.cover");
    growing.frame = growing.frame.wrapping_add(1);
    growing.things.clear();
    for (entity, file) in world.entities(scatter).zip(files) {
        let Some(field) = growing.fields.iter().position(|field| field.file == *file) else { continue };
        let Some(place) = place_of(entity) else { continue };
        let m = Mat4::of(&place).0;
        let long = |c: usize| m[c * 4..c * 4 + 3].iter().map(|n| n * n).sum::<f32>().max(1e-12);
        let off = |row: usize| view.eye[row] - m[12 + row];
        let eye = std::array::from_fn(|c| (0..3).map(|row| m[c * 4 + row] * off(row)).sum::<f32>() / long(c));
        let stretch = long(0).max(long(1)).max(long(2)).sqrt();
        growing.things.push((entity, field, m, eye, stretch));
    }
    growing.find();
    let growing = &*growing;
    let sight = Sight::of(view);
    let before = draws.len();
    for (entity, at, m, eye, stretch) in &growing.things {
        let field = &growing.fields[*at];
        let Some((_, strewn)) = strewn.iter().find(|(known, _)| *known == field.file) else { continue };
        let numbered = strewn.places();
        let rows: [[f32; 4]; 3] = std::array::from_fn(|row| std::array::from_fn(|c| m[c * 4 + row]));
        for crop in &field.crops {
            let (kind, patches) = (&strewn.kinds[crop.kind], &crop.patches);
            // Its meshes on the device, by its model's level and then by how many copies.
            let mut meshes = [[None; FEWER]; 3];
            for (names, meshes) in crop.names.iter().zip(&mut meshes) {
                names.iter().zip(meshes).for_each(|(name, mesh)| *mesh = mesh_of(name));
            }
            let (named, whole) = (materials.number(&kind.material), mesh_of(&kind.model));
            let moved = whole.map_or(0.0, |whole| materials.moved(named, whole));
            let model = models.iter().find(|model| Some(model.range(0)) == whole);
            let model = model.filter(|_| crop.names.len() > 1);
            let placed = |middle: [f32; 3]| -> [f32; 3] {
                std::array::from_fn(|r| (0..3).map(|c| rows[r][c] * middle[c]).sum::<f32>() + rows[r][3])
            };
            // Whether anything sees what stands in a box.
            let holds = |space: [[f32; 3]; 2]| {
                let (middle, reach) = patches.round(space);
                sight.holds(placed(middle), reach * stretch + moved, kind.cast)
            };
            for (ix, iz) in field.near(crop.level, [eye[0], eye[2]], crop.far[1]) {
                let Some(&slot) = growing.by.get(&(*at as u16, crop.level, ix, iz)) else { continue };
                let slot = slot as usize;
                let (page, base) = (&growing.pages[slot], growing.head + slot * growing.each);
                // The whole page first: most are behind the eye.
                let [low, _] = patches.box_of(0, growing.texels[base], page.heights);
                let [_, high] = patches.box_of(patches.across.pow(2) - 1, growing.texels[base], page.heights);
                if !holds([low, high]) {
                    continue;
                }
                for patch in 0..patches.across.pow(2) {
                    let most = f32::from(page.most[crop.most + patch]) / 255.0;
                    let space = patches.box_of(patch, growing.texels[base], page.heights);
                    let [near, far] = apart(*eye, space);
                    // The most of its copies any place of it shows.
                    let mut shown = most * (1.0 - over(near, crop.far));
                    if crop.near[1] > 0.0 {
                        shown *= over(far, crop.near);
                    }
                    if shown <= 0.0 {
                        continue;
                    }
                    if !holds(space) {
                        continue;
                    }
                    // The mesh of the fewest copies that has them.
                    let need = (shown * crop.copies * crop.kept).ceil() as usize;
                    let fewer = crop.counts.iter().rposition(|count| *count >= need).unwrap_or(0);
                    let levels = match model {
                        Some(model) => {
                            let size = (crop.rule.scale[0] + crop.rule.scale[1]) / 2.0 * stretch;
                            let middle = placed(patches.round(space).0);
                            let mut stands = [[0.0; 4]; 3];
                            for (r, row) in stands.iter_mut().enumerate() {
                                (row[r], row[3]) = (size, middle[r]);
                            }
                            let tall = model.share(&stands, model.round(&stands).0, &view.clip);
                            levels_of(model, tall, (crop.sizes(rule.0), rule.1))
                        }
                        None => [Some((0, 0.0)), None],
                    };
                    for (level, share) in levels.into_iter().flatten() {
                        let fewer = if level + 1 < crop.names.len() { fewer / 2 } else { fewer };
                        let Some((first, parts)) = meshes[level][fewer] else { continue };
                        for part in 0..parts {
                            let draw = MeshDraw {
                                mesh: first + part,
                                rows,
                                color: kind.tint,
                                material: materials.of(named, first + part),
                                own: kind.own,
                                look: MeshDraw::MODEL_S,
                                emission: [0.0; 4],
                                tile: None,
                                skin: GROWN + crop.growths[level] + part,
                                dither: 0.0,
                                outline: MeshDraw::NO_OUTLINE,
                                uv: [base as f32, patch as f32 + door(share)],
                                solid: true,
                                impostors: false,
                            };
                            draws.push((draw.mesh, entity.index(), draw));
                            let own = crop.numbered + (patch * 3 + level) * parts as usize + part as usize;
                            numbers.push(number(numbered + slot * growing.numbers + own, kind.cast));
                        }
                    }
                }
            }
        }
    }
    frost_profile::count("cover_draws", (draws.len() - before) as u64);
    // What the budget lets be of them, where it lets least.
    let kept = growing.fields.iter().flat_map(|field| &field.crops).map(|crop| crop.kept);
    frost_profile::count("cover_kept_percent", (kept.fold(1.0, f32::min) * 100.0) as u64);
}

#[cfg(test)]
mod tests;
