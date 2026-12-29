//! Light round the eye: a world of kilometres (a ground, a scatter) has no one grid that
//! holds it, so its light is kept in up to four that go with the eye, each some times as wide
//! as the one before with as many probes: fine by the eye, coarse far off, and past the widest
//! the light as it is with no bake. It is live light (`live.rs`) with the same tracer, on the
//! card or the processor; what is new is which probes there are.
//!
//! A grid's probes stand on a lattice of the world, not on the eye: as the eye goes a spacing
//! on, a plane of them is left behind and one ahead begins, and every other keeps its place
//! and its light. How much a grid counts at a point goes by the point's way from the eye alone
//! (`frost_gfx`'s `Baked::light`), and is nothing where a plane begins, so nothing steps as
//! the eye walks. A probe that begins takes the next wider grid's light at once
//! ([`Mode::Borrow`]) and is traced before any other is traced again. A probe no surface reads
//! (high over the land, deep under it) is never traced; one a little under the ground sees
//! from over it.
//!
//! The device keeps each probe by its place on the lattice, wrapped round the grid's counts
//! (`wrap`), so nothing of it moves when the grid does; the picture the lit pass reads is laid
//! again from it ([`Mode::Lay`]).

use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use frost_gfx::{Baked, Grid, Probe};

use super::card::{self, Card, Instance};
use super::live::{traced, Lighting, Moved, Pace, STARTS};
use super::trace::{convolved, shares, spiral, Built, Moving, Tracer};
use super::{Outdoors, Scene};

/// Probes along x, y and z of each grid.
const COUNTS: [u32; 3] = [32, 16, 32];
/// Each grid's spacing over that of the one before it, the finest first.
const WIDER: [f32; 4] = [1.0, 4.0, 16.0, 64.0];
/// The most probes of one step: the traced light of one is what the next is lit by.
const STEP: usize = 2048;
/// How many times as many probes a step traces as its pace while some have never been.
const HURRY: usize = 8;
/// The float of a probe that says it is inside a wall, 1 (the last of its shares' two spare).
const INSIDE: usize = 7;

/// What is done with the probes of a step ([`Step`]); the number is the card's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mode {
    /// Traced, and moved half way to what they gathered.
    Again = 1,
    /// Traced, and what they gathered.
    First = 2,
    /// Given what the next wider grid says where they are.
    Borrow = 3,
    /// The grid's picture made again from the probes, the grid having moved.
    Lay = 4,
}

/// Some probes of the grids, and what is done with them at once: each probe's number (its
/// place among all the grids' as the device keeps them) and where it sees from.
#[derive(Clone, Debug)]
pub(super) struct Step {
    pub(super) mode: Mode,
    /// The grid, for the modes of one grid's probes.
    pub(super) grid: usize,
    pub(super) probes: Vec<(usize, [f32; 3])>,
}

/// A grid that goes with the eye.
#[derive(Debug)]
struct Nest {
    spacing: f32,
    /// The lattice place of its first probe.
    base: [i64; 3],
    /// Where each probe sees from, by its number in the grid; None: no surface reads it.
    sees: Vec<Option<[f32; 3]>>,
}

/// A world's light kept round the eye.
pub struct Round {
    scene: Scene,
    built: Built,
    /// As the grids of `baked`: the widest, then the finest and each wider one.
    nests: Vec<Nest>,
    /// Nothing found out yet, and the grids as they stand (on the card, their places alone).
    first: Arc<Baked>,
    baked: Arc<Baked>,
    pace: Pace,
    bounces: u32,
    directions: Vec<[f64; 3]>,
    /// Probes never traced, by their number, in the order they began.
    waiting: VecDeque<usize>,
    /// Where the round of all the probes is.
    next: usize,
    card: Option<Card>,
    starts: u32,
}

/// The lattice place `p` as a probe's number in its grid.
fn stored(p: [i64; 3]) -> usize {
    let [x, y, z] = [0, 1, 2].map(|k| p[k].rem_euclid(i64::from(COUNTS[k])) as usize);
    x + COUNTS[0] as usize * (y + COUNTS[1] as usize * z)
}

/// The lattice place of the first probe of a grid round `eye`: the eye is between its two
/// middle probes each way.
fn base_of(eye: [f32; 3], spacing: f32) -> [i64; 3] {
    [0, 1, 2].map(|k| (f64::from(eye[k]) / f64::from(spacing)).floor() as i64 - i64::from(COUNTS[k] / 2) + 1)
}

/// Probes a grid has.
fn probes() -> usize {
    COUNTS.iter().map(|c| *c as usize).product()
}

/// Every lattice place of a grid that begins at `base`, x first, as `Grid::probes` has them.
fn cells(base: [i64; 3]) -> impl Iterator<Item = [i64; 3]> {
    let [cx, cy, cz] = COUNTS.map(i64::from);
    (0..cx * cy * cz).map(move |i| [base[0] + i % cx, base[1] + i / cx % cy, base[2] + i / (cx * cy)])
}

impl Round {
    /// The light of `scene`'s ground, scatters and glowing things, `spacing` metres between the
    /// finest grid's probes, `pace` probes and rays a step and `bounces` bounces.
    pub fn new(scene: Scene, spacing: f32, pace: Pace, bounces: u32) -> Self {
        let wide: Vec<f32> = WIDER.iter().map(|times| spacing * times).collect();
        let order = [wide.len() - 1].into_iter().chain(0..wide.len() - 1);
        let nests: Vec<Nest> = order
            .map(|g| Nest { spacing: wide[g], base: [i64::MIN / 2; 3], sees: vec![None; probes()] })
            .collect();
        let open = Arc::new(vec![Probe::OPEN; probes()]);
        let grid = |nest: &Nest| Grid {
            origin: [0.0; 3],
            spacing: nest.spacing,
            counts: COUNTS,
            probes: Arc::clone(&open),
            faces: Vec::new(),
        };
        let mut first =
            Baked::new(nests.iter().map(grid).collect()).expect("four grids of 32 by 16 by 32 fit a bake");
        first.eye = Some([0.0; 3]);
        let first = Arc::new(first);
        Self {
            built: Built::new(&scene),
            scene,
            nests,
            baked: Arc::clone(&first),
            first,
            directions: spiral(pace.rays.max(4)),
            pace,
            bounces,
            waiting: VecDeque::new(),
            next: 0,
            card: None,
            starts: STARTS.fetch_add(1, Ordering::Relaxed),
        }
    }

    /// The grids the frame is lit by.
    pub fn baked(&self) -> &Arc<Baked> {
        &self.baked
    }

    fn outdoors(&self) -> &Outdoors {
        self.scene.outdoors.as_ref().expect("light round the eye is of a ground or a scatter")
    }

    /// Everything found out forgotten: the grids begin again round the next eye.
    fn forget(&mut self) {
        self.nests.iter_mut().for_each(|nest| nest.base = [i64::MIN / 2; 3]);
        self.baked = Arc::clone(&self.first);
        (self.next, self.starts) = (0, STARTS.fetch_add(1, Ordering::Relaxed));
        self.waiting.clear();
    }

    /// The grids moved with the eye to `eye`, the widest first: the steps that begin the
    /// probes it brings.
    fn follow(&mut self, eye: [f32; 3]) -> Vec<Step> {
        let mut steps = Vec::new();
        let order = [0].into_iter().chain((1..self.nests.len()).rev());
        for g in order {
            let nest = &self.nests[g];
            let (spacing, old) = (nest.spacing, nest.base);
            let base = base_of(eye, spacing);
            if base == old {
                continue;
            }
            let had = |p: [i64; 3]| (0..3).all(|k| (old[k]..old[k] + i64::from(COUNTS[k])).contains(&p[k]));
            let begun: Vec<([i64; 3], [f32; 3])> = cells(base)
                .filter(|p| !had(*p))
                .map(|p| (p, p.map(|v| (v as f64 * f64::from(spacing)) as f32)))
                .collect();
            let sees: Vec<(usize, Option<[f32; 3]>)> =
                begun.iter().map(|(p, at)| (stored(*p), self.outdoors().wanted(*at, spacing))).collect();
            let first = g * probes();
            let nest = &mut self.nests[g];
            nest.base = base;
            for (at, seen) in sees {
                nest.sees[at] = seen;
                if seen.is_some() {
                    self.waiting.push_back(first + at);
                }
            }
            // The grids' places, and on the processor their probes, go with them.
            let baked = Arc::make_mut(&mut self.baked);
            let grid = &mut baked.grids[g];
            grid.origin = base.map(|v| (v as f64 * f64::from(spacing)) as f32);
            let begun = begun.iter().map(|(p, at)| (first + stored(*p), *at)).collect();
            steps.push(Step { mode: Mode::Borrow, grid: g, probes: begun });
            steps.push(Step { mode: Mode::Lay, grid: g, probes: Vec::new() });
        }
        Arc::make_mut(&mut self.baked).eye = Some(eye);
        steps
    }

    /// Where the probe `number` sees from; None where no surface reads it.
    fn sees(&self, number: usize) -> Option<[f32; 3]> {
        self.nests[number / probes()].sees[number % probes()]
    }

    /// The steps of a frame seen from `eye` that `steps` steps of the world went by since: the
    /// grids moved, the probes never traced, then the next of all of them.
    fn due(&mut self, eye: [f32; 3], steps: usize) -> Vec<Step> {
        let mut out = self.follow(eye);
        let mut left = steps * self.pace.probes.max(1) as usize;
        let mut fresh = Vec::new();
        while fresh.len() < left * HURRY {
            let Some(number) = self.waiting.pop_front() else { break };
            fresh.extend(self.sees(number).map(|at| (number, at)));
        }
        left = left.saturating_sub(fresh.len());
        out.extend(stepped(Mode::First, fresh));
        // The next of all the probes, in an order that goes to each once and spreads each
        // step's over the grids.
        let total = self.nests.len() * probes();
        let mut again = Vec::new();
        for _ in 0..(left * 16).min(total) {
            if again.len() == left {
                break;
            }
            // Odd, so with no factor in common with a total that is a power of two.
            let number = (self.next as u64 * STRIDE % total as u64) as usize;
            self.next = (self.next + 1) % total;
            again.extend(self.sees(number).map(|at| (number, at)));
        }
        out.extend(stepped(Mode::Again, again));
        out
    }

    /// The steps that find the whole light of the world as it is seen from `eye`, whatever was
    /// known: every probe a surface reads, the widest grid's first, once for each bounce and
    /// once for the sky.
    fn anew(&mut self, eye: [f32; 3]) -> Vec<Step> {
        self.forget();
        let mut out = self.follow(eye);
        let every: Vec<usize> = std::mem::take(&mut self.waiting).into();
        for _ in 0..=self.bounces {
            let all = every.iter().filter_map(|number| Some((*number, self.sees(*number)?))).collect();
            out.extend(stepped(Mode::First, all));
        }
        out
    }
}

/// The stride of the round of all the probes, near the golden share of their number.
const STRIDE: u64 = 40_503;

/// `probes` in steps of at most [`STEP`].
fn stepped(mode: Mode, probes: Vec<(usize, [f32; 3])>) -> Vec<Step> {
    probes.chunks(STEP).map(|some| Step { mode, grid: 0, probes: some.to_vec() }).collect()
}

/// What a frame's light round the eye is worked out from.
pub struct Seen {
    /// Where the picture is seen from.
    pub eye: [f32; 3],
    /// The light of the frame.
    pub lighting: Lighting,
    /// The steps the world went on since the last frame; None: its whole light is worked out
    /// anew (a still, a game's first frame).
    pub steps: Option<usize>,
}

impl Round {
    fn steps(&mut self, seen: &Seen) -> Vec<Step> {
        self.scene.ambient = seen.lighting.ambient;
        self.scene.sun = seen.lighting.sun;
        self.scene.lights = seen.lighting.lights.clone();
        self.scene.sky = seen.lighting.sky.clone();
        match seen.steps {
            Some(steps) => self.due(seen.eye, steps),
            None => self.anew(seen.eye),
        }
    }

    /// The frame's steps worked out here, with `moved` beside what stands still, on `threads`
    /// threads.
    pub fn step(&mut self, seen: &Seen, moved: Moved, threads: usize) {
        let _span = frost_profile::span("render.relight");
        // The grids as they were, when any of them moves.
        let moves = self.nests.iter().any(|nest| base_of(seen.eye, nest.spacing) != nest.base);
        let was = moves.then(|| Arc::clone(&self.baked));
        let steps = self.steps(seen);
        let moving = Moving::new(moved.triangles, moved.surfaces);
        let tracer = Tracer {
            scene: &self.scene,
            built: &self.built,
            moving: moving.as_ref(),
            directions: self.directions.clone(),
            glows: self.pace.rays.max(1),
        };
        let whole = tracer.whole();
        let bases: Vec<[i64; 3]> = self.nests.iter().map(|nest| nest.base).collect();
        // A probe's grid and its place in it as the grid stands.
        let place = |number: usize| {
            let (g, at) = (number / probes(), number % probes());
            let [cx, cy, _] = COUNTS.map(|c| c as usize);
            let stored = [at % cx, at / cx % cy, at / (cx * cy)];
            let [x, y, z] =
                [0, 1, 2].map(|k| (stored[k] as i64 - bases[g][k]).rem_euclid(i64::from(COUNTS[k])) as usize);
            (g, x + cx * (y + cy * z))
        };
        let baked = &mut self.baked;
        for step in &steps {
            let changed: Vec<(usize, usize, Probe)> = match step.mode {
                Mode::Borrow => {
                    // The probes that stay, from where they were; then those that begin.
                    let g = step.grid;
                    let Some(old) = was.as_ref().map(|was| &was.grids[g]) else { continue };
                    let spacing = old.spacing;
                    let from = old.origin.map(|v| (f64::from(v) / f64::from(spacing)).round() as i64);
                    let stay = cells(bases[g]).enumerate().filter_map(|(i, p)| {
                        let at = [0, 1, 2].map(|k| p[k] - from[k]);
                        let held = (0..3).all(|k| (0..i64::from(COUNTS[k])).contains(&at[k]));
                        let [cx, cy, _] = COUNTS.map(i64::from);
                        held.then(|| (g, i, old.probes[(at[0] + cx * (at[1] + cy * at[2])) as usize]))
                    });
                    let stay: Vec<_> = stay.collect();
                    Arc::make_mut(baked).set_probes(&stay);
                    step.probes.iter().map(|&(n, at)| (g, place(n).1, borrowed(baked, g, at))).collect()
                }
                Mode::Lay => continue,
                Mode::First | Mode::Again => {
                    let half = step.mode == Mode::Again;
                    let gathered = traced(&tracer, baked, &step.probes, threads);
                    let mut inside = Vec::new();
                    let mut changed = Vec::new();
                    for (&(number, _), (sh, sky, backs)) in step.probes.iter().zip(gathered) {
                        let (g, i) = place(number);
                        let old = baked.grids[g].probes[i];
                        if tracer.inside(backs) {
                            inside.push((g, i, old));
                            continue;
                        }
                        let new = Probe { sh: sh.map(convolved), sky: shares(&sky, &whole), open: true };
                        let towards = |a: f32, b: f32| if half { a + (b - a) * 0.5 } else { b };
                        let sh = std::array::from_fn(|c| {
                            std::array::from_fn(|k| towards(old.sh[c][k], new.sh[c][k]))
                        });
                        let mut sky = std::array::from_fn(|k| towards(old.sky[k], new.sky[k]));
                        sky[INSIDE] = 0.0;
                        changed.push((g, i, Probe { sh, sky, open: true }));
                    }
                    // Those inside a wall: the mean of what is round them and is not.
                    changed.extend(inside.iter().map(|&(g, i, mut old)| {
                        old.sky[INSIDE] = 1.0;
                        (g, i, old)
                    }));
                    let baked = Arc::make_mut(baked);
                    baked.set_probes(&changed);
                    inside.iter().map(|&(g, i, old)| (g, i, outside(&baked.grids[g], i, old))).collect()
                }
            };
            Arc::make_mut(baked).set_probes(&changed);
        }
    }

    /// Where the tree of the shape of `mesh`, a thing that moves, is for the card
    /// ([`super::Live::shape`]).
    pub fn shape(&mut self, mesh: u32, triangles: impl FnOnce() -> Vec<[[f32; 3]; 3]>) -> (u32, u32) {
        self.card
            .get_or_insert_with(|| Card::new(&self.scene, &self.built, &self.first))
            .shape(mesh, triangles)
    }

    /// The frame's steps for the card to work out, with the moving `things`.
    pub fn card_steps(&mut self, seen: &Seen, things: &[(Instance, (u32, u32))]) -> frost_gfx::Relit {
        let _span = frost_profile::span("render.relight");
        let steps = self.steps(seen);
        let card = self.card.get_or_insert_with(|| Card::new(&self.scene, &self.built, &self.first));
        let tracer = Tracer {
            scene: &self.scene,
            built: &self.built,
            moving: None,
            directions: self.directions.clone(),
            glows: self.pace.rays.max(1),
        };
        let wraps: Vec<[u32; 3]> = self
            .nests
            .iter()
            .map(|nest| [0, 1, 2].map(|k| nest.base[k].rem_euclid(i64::from(COUNTS[k])) as u32))
            .collect();
        let frame = card.frame(&tracer, &seen.lighting, (&self.baked, &wraps), things);
        frost_gfx::Relit {
            scene: Arc::clone(&card.scene),
            frame,
            steps: steps.iter().map(|step| card::round_step(step, self.outdoors())).collect(),
            first: Arc::clone(&self.first),
            start: self.starts,
            mirrors: Vec::new(),
        }
    }

    /// The grids as they stand, their probes `floats` as the card keeps them.
    pub fn read(&self, floats: &[f32]) -> Baked {
        let mut baked = Baked::clone(&self.baked);
        let all = floats.as_chunks::<{ frost_gfx::relight::PROBE }>().0;
        let changed: Vec<(usize, usize, Probe)> = self
            .nests
            .iter()
            .enumerate()
            .flat_map(|(g, nest)| {
                cells(nest.base).enumerate().map(move |(i, p)| (g, i, g * probes() + stored(p)))
            })
            .filter_map(|(g, i, at)| {
                let f = all.get(at)?;
                let sh = std::array::from_fn(|c| std::array::from_fn(|k| f[4 * c + k]));
                Some((g, i, Probe { sh, sky: std::array::from_fn(|k| f[12 + k]), open: true }))
            })
            .collect();
        baked.set_probes(&changed);
        baked
    }
}

/// What a probe of grid `g` at `at` begins with: what the next wider grid says there.
fn borrowed(baked: &Baked, g: usize, at: [f32; 3]) -> Probe {
    if g == 0 {
        return Probe::OPEN;
    }
    let wider = if g + 1 < baked.grids.len() { g + 1 } else { 0 };
    let mut probe = baked.grids[wider].at(at);
    probe.sky[INSIDE] = 0.0;
    probe
}

/// The mean of the probes round the `i`th of `grid` that are not inside a wall; `old` where
/// every one is.
fn outside(grid: &Grid, i: usize, old: Probe) -> Probe {
    let [cx, cy, cz] = grid.counts.map(|c| c as i64);
    let cell = [i as i64 % cx, i as i64 / cx % cy, i as i64 / (cx * cy)];
    let mut sum = Probe { sh: [[0.0; 4]; 3], sky: [0.0; 8], open: true };
    let mut n = 0.0f32;
    for k in 0..27 {
        let [x, y, z] = [cell[0] + k % 3 - 1, cell[1] + k / 3 % 3 - 1, cell[2] + k / 9 - 1];
        if !(0..cx).contains(&x) || !(0..cy).contains(&y) || !(0..cz).contains(&z) {
            continue;
        }
        let other = &grid.probes[(x + cx * (y + cy * z)) as usize];
        if other.sky[INSIDE] > 0.0 {
            continue;
        }
        n += 1.0;
        sum.sh.iter_mut().flatten().zip(other.sh.iter().flatten()).for_each(|(s, o)| *s += o);
        sum.sky.iter_mut().zip(other.sky).for_each(|(s, o)| *s += o);
    }
    if n > 0.0 {
        sum.sh.iter_mut().flatten().for_each(|v| *v /= n);
        sum.sky.iter_mut().for_each(|v| *v /= n);
    } else {
        sum = old;
    }
    sum.sky[INSIDE] = 1.0;
    sum
}

#[cfg(test)]
mod tests;
