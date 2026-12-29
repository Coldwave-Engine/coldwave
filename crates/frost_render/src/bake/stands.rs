//! What stands on the land as light meets it ([`Outdoors`]): each house, wall and rock a
//! place of a [`Shape`], its model thinned to at most [`MOST`] triangles with a colour each,
//! under one tree over their boxes, so a village of a thousand houses is a few shapes and a
//! thousand places; and each tree of a wood its [`Crown`], leaves over the cells of the land
//! it stands on (`land.rs`), whatever its triangles.

use super::bvh::{cross, dot, Bvh, Tree};
use super::land::{Land, Wood};
use super::{Scene, Surface};

/// The most triangles a shape keeps.
const MOST: usize = 384;
/// The most places the tree holds, the largest first.
const PLACES: usize = 16384;
/// A thing whose longest side is less than this, in metres, gives light back like the ground
/// it stands on: it is left out.
const SMALL: f32 = 0.75;
/// A shape with more places than this is leaves over the land though it has none: a way
/// through a wood of trees modelled whole is told by how much stands there, and never walks
/// their triangles.
const MANY: usize = 512;
/// The most triangles of a shape that glow, and of a whole world, the brightest first.
const GLOWS: usize = 64;
const ALL_GLOWS: usize = 8192;
/// The most leaf over a square metre of the ground under one crown that shuts out light. A
/// wood has some six, in clumps with light going between and through them, and an eye there
/// opens to what is left, which a picture's does not: so a third of them. A model's leaves
/// are cards laid one over another, often thirty deep: counted whole, a wood's floor is night.
const FULL: f32 = 2.0;

/// A model as light meets it: a few triangles, or a crown of leaves. Made of the model and
/// its pictures by a program with the cook, which `frost export` writes for a player
/// ([`Shape::put`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    /// Its triangles, in its own space.
    pub triangles: Vec<[[f32; 3]; 3]>,
    /// Each one's colour, its three parts packed in one number (`packed`).
    pub colours: Vec<u32>,
    /// It as leaves: all of it when it is more leaves than anything else, and then it has no
    /// triangles; else what it is among `MANY` of its kind.
    pub crown: Option<Crown>,
    /// Its triangles that glow, none of them among `triangles`, each with its light and the
    /// colour it gives back: a lit window, a lantern's flame.
    pub glows: Vec<([[f32; 3]; 3], Surface)>,
}

/// A tree's leaves: how many square metres of them shut out light, what they give back, how
/// far they reach from its middle, and the heights between which they are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Crown {
    /// Square metres of leaves, one side, and no more over its ground than [`FULL`].
    pub area: f32,
    /// Their colour in linear light.
    pub colour: [f32; 3],
    /// How far from the model's middle they reach, in metres.
    pub reach: f32,
    /// Where they begin and end over the model's foot.
    pub heights: [f32; 2],
}

/// A colour in linear light in 30 bits, ten of the square root of each, and in the 31st
/// whether both its sides are lit.
fn packed(colour: [f32; 3], both: bool) -> u32 {
    let part = |v: f32| (v.clamp(0.0, 1.0).sqrt() * 1023.0 + 0.5) as u32;
    part(colour[0]) | part(colour[1]) << 10 | part(colour[2]) << 20 | u32::from(both) << 30
}

/// [`packed`]'s colour back.
fn unpacked(word: u32) -> [f32; 3] {
    [0, 10, 20].map(|shift| {
        let v = (word >> shift & 1023) as f32 / 1023.0;
        v * v
    })
}

fn area_of(t: &[[f32; 3]; 3]) -> f32 {
    let n = cross([0, 1, 2].map(|k| t[1][k] - t[0][k]), [0, 1, 2].map(|k| t[2][k] - t[0][k]));
    0.5 * dot(n, n).sqrt()
}

/// How bright a colour in linear light is, by its greatest part.
fn bright(colour: [f32; 3]) -> f32 {
    colour[0].max(colour[1]).max(colour[2])
}

/// Keeps the `most` of `glows` that give the most light, in their order.
fn brightest(glows: &mut Vec<([[f32; 3]; 3], Surface)>, most: usize) {
    if glows.len() > most {
        let light = |(corners, surface): &([[f32; 3]; 3], Surface)| area_of(corners) * bright(surface.glow);
        let mut lights: Vec<f32> = glows.iter().map(light).collect();
        lights.sort_by(|a, b| b.total_cmp(a));
        let least = lights[most];
        glows.retain(|one| light(one) > least);
    }
}

impl Shape {
    /// The code that makes a shape of a model, for the key it is kept under.
    pub const CODE: &str = include_str!("stands.rs");

    /// The shape of a model whose triangles are `scene`'s, in its own space, with the share
    /// of each that its picture leaves (`shown`; 1 for one that is not cut out).
    pub fn of(scene: &Scene, shown: &[f32]) -> Self {
        let glows = |t: usize| bright(scene.surfaces[scene.surface_of[t] as usize].glow) > 0.0;
        let (lit, parts): (Vec<_>, Vec<(f32, usize)>) =
            scene.triangles.iter().map(area_of).zip(0..).partition(|(_, t)| glows(*t));
        let mut glows: Vec<_> = lit
            .iter()
            .map(|(_, t)| (scene.triangles[*t], scene.surfaces[scene.surface_of[*t] as usize]))
            .collect();
        brightest(&mut glows, GLOWS);
        let whole: f32 = parts.iter().map(|(area, _)| area).sum();
        let surface = |t: usize| scene.surfaces[scene.surface_of[t] as usize];
        let leaf = |t: usize| surface(t).double_sided && shown.get(t).is_some_and(|share| *share < 0.98);
        let leaves: f32 = parts.iter().filter(|(_, t)| leaf(*t)).map(|(area, _)| area).sum();
        let leafy = leaves > 0.5 * whole;
        let crown = {
            // A crown as wide and as tall as an even one whose leaves are as far apart. What is
            // no leaf shuts out light as one of half its area: its back is another's front.
            let (mut sum, mut off, mut high, mut spread) = (0.0f32, 0.0, 0.0, 0.0);
            let mut colour = [0.0f32; 3];
            for &(area, t) in parts.iter().filter(|(_, t)| !leafy || leaf(*t)) {
                let sides = if surface(t).double_sided { 1.0 } else { 0.5 };
                let area = area * shown.get(t).copied().unwrap_or(1.0) * sides;
                let p = [0, 1, 2].map(|k| scene.triangles[t].iter().map(|c| c[k]).sum::<f32>() / 3.0);
                sum += area;
                off += area * (p[0] * p[0] + p[2] * p[2]);
                high += area * p[1];
                spread += area * p[1] * p[1];
                (0..3).for_each(|c| colour[c] += area * surface(t).albedo[c]);
            }
            let middle = high / sum.max(1e-6);
            let half = (3.0 * (spread / sum.max(1e-6) - middle * middle).max(0.0)).sqrt();
            let reach = (2.0 * off / sum.max(1e-6)).sqrt();
            let full = FULL * std::f32::consts::PI * reach * reach;
            (sum > 0.0).then(|| Crown {
                area: if leafy { full * (1.0 - (-sum / full.max(1e-6)).exp()) } else { sum },
                colour: colour.map(|c| c / sum),
                reach,
                heights: [(middle - half).max(0.0), middle + half],
            })
        };
        let mut made = Self { crown, glows, ..Self::default() };
        if leafy && crown.is_some() {
            return made;
        }
        let mut keep = |t: usize, scale: f32| {
            let corners = scene.triangles[t];
            let middle = [0, 1, 2].map(|k| corners.iter().map(|c| c[k]).sum::<f32>() / 3.0);
            made.triangles.push(corners.map(|c| [0, 1, 2].map(|k| middle[k] + (c[k] - middle[k]) * scale)));
            made.colours.push(packed(surface(t).albedo, surface(t).double_sided));
        };
        if parts.len() <= MOST {
            parts.iter().filter(|(area, _)| *area > 0.0).for_each(|(_, t)| keep(*t, 1.0));
            return made;
        }
        // The larger ones as they are; of the rest every so many square metres one, made as
        // large as those it stands for.
        let mut by_size = parts;
        by_size.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut left = whole;
        let mut large = 0;
        while large < MOST && by_size[large].0 >= left / (MOST - large) as f32 {
            left -= by_size[large].0;
            large += 1;
        }
        by_size[..large].iter().for_each(|(_, t)| keep(*t, 1.0));
        let each = left / (MOST - large).max(1) as f32;
        let mut rest = by_size.split_off(large.min(by_size.len()));
        rest.sort_by_key(|(_, t)| *t);
        let mut due = 0.5 * each;
        for (area, t) in rest {
            due -= area;
            if due < 0.0 && area > 0.0 {
                keep(t, (each / area).sqrt().min(8.0));
                due += each;
            }
        }
        made
    }

    /// Its longest side, or a crown's height, in metres.
    fn size(&self) -> f32 {
        if let (Some(crown), true) = (&self.crown, self.triangles.is_empty()) {
            return crown.heights[1];
        }
        let (low, high) = self.around();
        (0..3).map(|k| high[k] - low[k]).fold(0.0, f32::max)
    }

    fn around(&self) -> ([f32; 3], [f32; 3]) {
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        self.triangles.iter().flatten().for_each(|&p| super::bvh::grow(&mut low, &mut high, p));
        (low, high)
    }

    /// Its bytes, onto `out`: the crown's seven numbers (its area 0 for none), how many
    /// triangles, each one's corners and colour, then the same of those that glow, whose
    /// light, own colour and whether both sides are lit are in place of the colour.
    pub fn put(&self, out: &mut Vec<u8>) {
        let crown = self.crown.unwrap_or_default();
        let [r, g, b] = crown.colour;
        for v in [crown.area, r, g, b, crown.reach, crown.heights[0], crown.heights[1]] {
            out.extend(v.to_le_bytes());
        }
        out.extend((self.triangles.len() as u32).to_le_bytes());
        for (corners, colour) in self.triangles.iter().zip(&self.colours) {
            corners.iter().flatten().for_each(|v| out.extend(v.to_le_bytes()));
            out.extend(colour.to_le_bytes());
        }
        out.extend((self.glows.len() as u32).to_le_bytes());
        for (corners, surface) in &self.glows {
            let numbers = corners.iter().flatten().chain(&surface.glow).chain(&surface.albedo);
            numbers.for_each(|v| out.extend(v.to_le_bytes()));
            out.extend(u32::from(surface.double_sided).to_le_bytes());
        }
    }

    /// The shape at the start of `bytes`, which go on after it; None when they are cut short.
    pub fn take(bytes: &mut &[u8]) -> Option<Self> {
        let mut word = || {
            let (first, rest) = bytes.split_first_chunk::<4>()?;
            *bytes = rest;
            Some(u32::from_le_bytes(*first))
        };
        let mut head = [0.0f32; 7];
        for v in &mut head {
            *v = f32::from_bits(word()?);
        }
        let [area, r, g, b, reach, low, high] = head;
        let crown = Crown { area, colour: [r, g, b], reach, heights: [low, high] };
        let mut made = Self { crown: (area > 0.0).then_some(crown), ..Self::default() };
        for _ in 0..word()? {
            let mut corners = [[0.0f32; 3]; 3];
            for v in corners.iter_mut().flatten() {
                *v = f32::from_bits(word()?);
            }
            made.triangles.push(corners);
            made.colours.push(word()?);
        }
        for _ in 0..word()? {
            let mut numbers = [0.0f32; 15];
            for v in &mut numbers {
                *v = f32::from_bits(word()?);
            }
            let [a, b, c, glow, albedo] = [0, 3, 6, 9, 12].map(|k| [0, 1, 2].map(|j| numbers[k + j]));
            made.glows.push(([a, b, c], Surface { albedo, glow, double_sided: word()? != 0 }));
        }
        Some(made)
    }
}

/// A shape somewhere: its place in the list of shapes, its rows to the world and its tint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Which shape.
    pub shape: usize,
    /// Its own space to the world.
    pub rows: [[f32; 4]; 3],
    /// What its colours are multiplied by, in linear light.
    pub tint: [f32; 3],
    /// Light every part of it gives of its own beside what its model does.
    pub glow: [f32; 3],
}

/// A place in the tree.
struct Stand {
    shape: u32,
    /// The world to its own space.
    inverse: [[f32; 4]; 3],
    low: [f32; 3],
    high: [f32; 3],
    /// Its tint ([`packed`]).
    tint: u32,
    /// Its rows turn its triangles' winding round.
    turned: bool,
}

/// What a way met of what stands: how far, on which side, its normal, colour and whether both
/// its sides are lit.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stood {
    pub(super) t: f32,
    pub(super) front: bool,
    pub(super) normal: [f32; 3],
    pub(super) colour: [f32; 3],
    pub(super) both: bool,
}

/// A world of kilometres as light meets it: its ground with its woods, and what stands on it.
pub struct Outdoors {
    /// The ground, when it has one.
    pub(super) land: Option<Land>,
    shapes: Vec<(Bvh, Vec<u32>)>,
    stands: Vec<Stand>,
    tree: Tree,
}

/// `p` by `rows`, or (`w` 0) a way.
fn by(rows: &[[f32; 4]; 3], p: [f32; 3], w: f32) -> [f32; 3] {
    rows.map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3] * w)
}

impl Outdoors {
    /// `land` with `placed` on it, each one of `shapes`: a crown among the land's leaves, the
    /// rest places in the tree. A crown off the land, or with none, is left out.
    pub fn new(land: Option<Land>, shapes: &[Shape], placed: &[Placed]) -> Self {
        let mut wood = land.as_ref().map(Wood::over);
        let mut stands = Vec::new();
        let sizes: Vec<f32> = shapes.iter().map(Shape::size).collect();
        let mut places = vec![0usize; shapes.len()];
        placed.iter().for_each(|place| places[place.shape] += 1);
        let leaves = |at: usize| shapes[at].triangles.is_empty() || (places[at] > MANY && land.is_some());
        for place in placed {
            let shape = &shapes[place.shape];
            // What glows whole is among the scene's own triangles.
            if bright(place.glow) > 0.0 {
                continue;
            }
            // How much longer its rows make each of its own ways.
            let long =
                [0, 1, 2].map(|c| (0..3).map(|r| place.rows[r][c] * place.rows[r][c]).sum::<f32>().sqrt());
            let most = long.into_iter().fold(0.0, f32::max);
            if sizes[place.shape] * most < SMALL {
                continue;
            }
            if let Some(crown) = shape.crown.as_ref().filter(|_| leaves(place.shape)) {
                let Some(wood) = &mut wood else { continue };
                let [x, y, z] = [0, 1, 2].map(|r| place.rows[r][3]);
                let wide = (long[0] * long[2]).sqrt();
                let colour = [0, 1, 2].map(|c| crown.colour[c] * place.tint[c]);
                wood.plant(
                    [x, z],
                    crown.reach * wide,
                    (y + crown.heights[0] * long[1], y + crown.heights[1] * long[1]),
                    (crown.area * (wide * long[1]), colour),
                );
                continue;
            }
            let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
            let (from, to) = shape.around();
            for k in 0..8 {
                let corner = [0, 1, 2].map(|a| if k >> a & 1 == 0 { from[a] } else { to[a] });
                super::bvh::grow(&mut low, &mut high, by(&place.rows, corner, 1.0));
            }
            let r = place.rows;
            let column = |c: usize| [r[0][c], r[1][c], r[2][c]];
            stands.push(Stand {
                shape: place.shape as u32,
                inverse: super::card::inverse(place.rows),
                low,
                high,
                tint: packed(place.tint, false),
                turned: dot(cross(column(0), column(1)), column(2)) < 0.0,
            });
        }
        if stands.len() > PLACES {
            let size = |s: &Stand| (0..3).map(|k| s.high[k] - s.low[k]).fold(0.0, f32::max);
            stands.sort_by(|a, b| size(b).total_cmp(&size(a)));
            stands.truncate(PLACES);
        }
        let middles: Vec<[f32; 3]> =
            stands.iter().map(|s| [0, 1, 2].map(|k| (s.low[k] + s.high[k]) / 2.0)).collect();
        let tree = Tree::new(&middles, &|i| (stands[i as usize].low, stands[i as usize].high));
        let shapes = shapes.iter().map(|s| (Bvh::new(s.triangles.clone()), s.colours.clone())).collect();
        let land = wood.map(Wood::grown);
        Self { land, shapes, stands, tree }
    }

    /// The triangles in the world that `shapes` placed as `placed` glow with, the scene that
    /// lights what stands: each with its surface.
    pub fn glowing(shapes: &[Shape], placed: &[Placed]) -> Scene {
        let mut lit = Vec::new();
        for place in placed {
            let shape = &shapes[place.shape];
            let mut add = |corners: &[[f32; 3]; 3], surface: Surface| {
                let glow = [0, 1, 2].map(|c| surface.glow[c] + place.glow[c]);
                let albedo = [0, 1, 2].map(|c| surface.albedo[c] * place.tint[c]);
                lit.push((corners.map(|p| by(&place.rows, p, 1.0)), Surface { albedo, glow, ..surface }));
            };
            shape.glows.iter().for_each(|(corners, surface)| add(corners, *surface));
            if bright(place.glow) > 0.0 {
                for (corners, colour) in shape.triangles.iter().zip(&shape.colours) {
                    let double_sided = colour >> 30 & 1 == 1;
                    add(corners, Surface { albedo: unpacked(*colour), glow: [0.0; 3], double_sided });
                }
            }
        }
        brightest(&mut lit, ALL_GLOWS);
        Scene {
            triangles: lit.iter().map(|(corners, _)| *corners).collect(),
            surface_of: (0..lit.len() as u32).collect(),
            uvs: vec![[[0.0; 2]; 3]; lit.len()],
            surfaces: lit.iter().map(|(_, surface)| *surface).collect(),
            ..Scene::default()
        }
    }

    /// The first triangle of what stands that the way from `at` along `dir` meets before
    /// `most`; with `any`, any it meets.
    pub(super) fn stand(&self, at: [f32; 3], dir: [f32; 3], most: f32, any: bool) -> Option<Stood> {
        let mut best = None;
        self.tree.walk(at, dir, most, any, &mut |i, most| {
            let stand = &self.stands[i as usize];
            let (tree, _) = &self.shapes[stand.shape as usize];
            let met = tree.cast(by(&stand.inverse, at, 1.0), by(&stand.inverse, dir, 0.0), most, any)?;
            (met.t < most).then(|| {
                best = Some((i, met));
                met.t
            })
        });
        let (i, met) = best?;
        let stand = &self.stands[i as usize];
        let (tree, colours) = &self.shapes[stand.shape as usize];
        let [a, b, c] = tree.corners(met.triangle);
        let n = cross([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| c[k] - a[k]));
        // A normal goes to the world by the rows back, turned over: `n` times them.
        let m = &stand.inverse;
        let n = [0, 1, 2].map(|k| m[0][k] * n[0] + m[1][k] * n[1] + m[2][k] * n[2]);
        let long = dot(n, n).sqrt().max(1e-30) * if stand.turned { -1.0 } else { 1.0 };
        let word = colours[met.triangle as usize];
        let (own, tint) = (unpacked(word), unpacked(stand.tint));
        Some(Stood {
            t: met.t,
            front: met.front != stand.turned,
            normal: n.map(|v| v / long),
            colour: [0, 1, 2].map(|c| own[c] * tint[c]),
            both: word >> 30 & 1 == 1,
        })
    }

    /// Whether anything that stands comes within `reach` of `at` each way.
    pub(super) fn near(&self, at: [f32; 3], reach: f32) -> bool {
        self.touched(at, reach, &|_| true).is_some()
    }

    /// The first thing found that stands within `reach` of `at` each way and that `counts`.
    fn touched(&self, at: [f32; 3], reach: f32, counts: &dyn Fn(&Stand) -> bool) -> Option<&Stand> {
        let around = (at.map(|v| v - reach), at.map(|v| v + reach));
        let stand = |i: u32| &self.stands[i as usize];
        self.tree.touched(around, &|i| (stand(i).low, stand(i).high), &|i| counts(stand(i))).map(stand)
    }

    /// Its words for the card onto `out`: where the land starts (0 for none), and the tree of
    /// places, the places (sixteen words each: its rows from the world, its shape's nodes and
    /// triangles, its tint and whether its winding is turned) and how many.
    pub(super) fn put(&self, out: &mut Vec<u32>) -> [u32; 4] {
        let land = match &self.land {
            None => 0,
            Some(land) => {
                let at = out.len() as u32;
                out.extend(land.words());
                at
            }
        };
        if self.stands.is_empty() {
            return [land, 0, 0, 0];
        }
        let shapes: Vec<(u32, u32)> =
            self.shapes.iter().map(|(tree, colours)| tree.put(out, &|t| colours[t as usize])).collect();
        let nodes = self.tree.put_nodes(out);
        let places = out.len() as u32;
        for &i in self.tree.order() {
            let stand = &self.stands[i as usize];
            out.extend(stand.inverse.iter().flatten().map(|v| v.to_bits()));
            let (tree, tris) = shapes[stand.shape as usize];
            out.extend([tree, tris, stand.tint, u32::from(stand.turned)]);
        }
        [land, nodes, places, self.stands.len() as u32]
    }

    /// Its words alone, as the card holds them.
    pub(super) fn words(&self) -> Vec<u32> {
        let mut out = Vec::new();
        self.put(&mut out);
        out
    }

    /// Where a probe at `at` of a grid with this `spacing` sees from. By a thing too small for
    /// the grid to tell its sides apart, a quarter spacing off it: the probe speaks for all the
    /// open round it, and a roof beside it would be all it sees. Under the ground, over it: a
    /// quarter spacing up, a metre at most.
    pub(super) fn above(&self, mut at: [f32; 3], spacing: f32) -> [f32; 3] {
        let small = |s: &Stand| (s.high[0] - s.low[0]).min(s.high[2] - s.low[2]) < 2.0 * spacing;
        if let Some(stand) = self.touched(at, spacing / 4.0, &small) {
            // Out of the nearest of its four sides and its top.
            let (low, high) = (stand.low.map(|v| v - spacing / 4.0), stand.high.map(|v| v + spacing / 4.0));
            let ways = [(0, low[0]), (0, high[0]), (2, low[2]), (2, high[2]), (1, high[1])];
            let far = |(k, to): (usize, f32)| (to - at[k]).abs();
            if let Some((k, to)) = ways.into_iter().min_by(|a, b| far(*a).total_cmp(&far(*b))) {
                at[k] = to;
            }
        }
        let ground = self.land.as_ref().and_then(|land| land.at(at[0], at[2]));
        let least = ground.map_or(f32::MIN, |ground| ground + (spacing / 4.0).min(1.0));
        [at[0], at[1].max(least), at[2]]
    }

    /// How deep in leaves the rays of a probe at `at` go before the first can meet one: as far
    /// as light goes, where it is among leaves itself. It lights the leaves that are seen, which
    /// have none before them the way they are seen from.
    pub(super) fn fringe(&self, at: [f32; 3]) -> f32 {
        let leaves = self.land.as_ref().and_then(|land| land.leaves_over(at[0], at[2]));
        if leaves.is_some_and(|(base, top)| (base..top).contains(&at[1])) {
            1.0
        } else {
            0.0
        }
    }

    /// Where a probe at `at` of a grid with this `spacing` sees from ([`Outdoors::above`]), or
    /// None where no surface reads it: high over the land, or deep under it.
    pub(super) fn wanted(&self, at: [f32; 3], spacing: f32) -> Option<[f32; 3]> {
        // A surface reads the probes round a point a quarter spacing off it.
        let reach = 1.25 * spacing;
        let ground = self.land.as_ref().and_then(|land| land.span(at[0], at[2], reach));
        let by_ground = ground.is_some_and(|(low, high)| at[1] + reach >= low && at[1] - reach <= high);
        (by_ground || self.near(at, reach)).then(|| self.above(at, spacing))
    }
}

impl PartialEq for Outdoors {
    fn eq(&self, other: &Self) -> bool {
        self.words() == other.words()
    }
}

impl std::fmt::Debug for Outdoors {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let land = self.land.as_ref().map(|land| land.words().len());
        f.debug_struct("Outdoors").field("land", &land).field("stands", &self.stands.len()).finish()
    }
}
