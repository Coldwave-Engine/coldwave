//! Live light (`[render.baked] live`): the bake kept up to date as the game plays, a few
//! probes a step, so a lamp that moves or a door that opens changes the light bounced round
//! the room over a few frames (docs/guide/guides/3d-rendering.md, Live light).
//!
//! It is the bake's own tracer on the processor, not a second way: each step the next probes
//! of a fixed order are traced again through the still meshes and, beside them, the things
//! that move as they stand now (their tree made again each step, `Moving`), lit by the
//! lights, the sun and the sky of the frame and by the grid itself (so light bounces once
//! more each time round), and written into the grid where the device reads it
//! (`Baked::set_probes`): the lit pass reads the same texture the same way, on every backend.
//! A reflection probe is traced again a few rows a step, and its levels made again once it
//! is whole.
//!
//! Why the processor: the bake's tracer, its tree and its rules (backs, closed probes, glow
//! drawn by its own tree) are there already and are the same bytes on every machine, so a
//! frame is the same picture natively, in WebGPU and WebGL2, and `frame.at` reads the grid
//! the card reads. A tracer on the card would be faster for large scenes and is left for
//! when a game needs it (STATE.md, `frost_render`).
//!
//! What a frame shows is the world's: the probes a step traces are fixed by the order and
//! how many steps were relit, the rays are the bake's fixed spiral (no noise, so nothing
//! flickers from frame to frame), and each probe moves half way to what it traced, so a
//! light that keeps moving leaves no edge where the probes traced last meet the others.
//! Closed probes (inside walls) keep the mean of their open neighbours, as in the bake.

use frost_gfx::{level_side, Baked, Probe};

use super::card::{self, Card, Instance};
use super::reflect;
use super::trace::{convolved, facing, fill_closed, shares, spiral, Built, Moving, Tracer};
use super::{Scene, Surface};

/// How far a probe moves towards what it traced each time: half way.
const STEADY: f32 = 0.5;
/// Rows of a reflection probe's sharpest level traced a step: the whole probe in 16 steps.
const ROWS: usize = 4;

/// How live light is kept (`[render.baked] live`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    /// Probes traced again each step.
    pub probes: u32,
    /// Rays each sends, and points drawn on the glowing surfaces.
    pub rays: u32,
}

impl Default for Pace {
    fn default() -> Self {
        Self { probes: 64, rays: 128 }
    }
}

/// The light of the frame a step is traced with: the light that is everywhere, the sun, the
/// point and spot lights and the sky, as the bake's [`Scene`] has them.
pub struct Lighting {
    /// The light that is everywhere.
    pub ambient: [f32; 3],
    /// The way the sun shines and its colour times its energy.
    pub sun: ([f32; 3], [f32; 3]),
    /// Every point and spot light.
    pub lights: Vec<frost_gfx::PointLight>,
    /// The physical or pictured sky.
    pub sky: Option<std::sync::Arc<frost_gfx::SkyData>>,
}

/// The things that move as they stand this step: their triangles in the world and the
/// surface of each.
#[derive(Default)]
pub struct Moved {
    /// Every triangle's corners.
    pub triangles: Vec<[[f32; 3]; 3]>,
    /// Each triangle's surface.
    pub surfaces: Vec<Surface>,
}

/// The starts of live light in this program, so the device's grid is never taken for
/// another game's or another start's: drawing alone, no checksum sees it.
static STARTS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// A scene's light kept live: its still meshes and their tree, the grid it relights and
/// where it is in its order.
pub struct Live {
    scene: Scene,
    built: Built,
    /// The bake it started from, and the grid as it stands.
    first: std::sync::Arc<Baked>,
    baked: std::sync::Arc<Baked>,
    /// Every open probe, as its grid and its place there, in the order they are traced.
    order: Vec<(usize, usize)>,
    next: usize,
    pace: Pace,
    directions: Vec<[f64; 3]>,
    /// The reflection probe being traced again, and its rows traced so far.
    mirrored: (usize, Vec<[f32; 3]>),
    /// Every reflection probe is to be traced again whole at the next step ([`Live::recapture`]).
    recapture: bool,
    /// The scene's words for the card, once it traces (`card.rs`).
    card: Option<Card>,
    /// Which start from the bake this is, a number no other start in the program had
    /// ([`STARTS`]): the card starts again from the bake each time it changes, a new game's
    /// light or one put back to an earlier step alike.
    starts: u32,
}

impl Live {
    /// Light kept live from `baked`, the bake of `scene`'s still meshes, at `pace`.
    pub fn new(scene: Scene, baked: std::sync::Arc<Baked>, pace: Pace) -> Self {
        let open: Vec<(usize, usize)> = baked
            .grids
            .iter()
            .enumerate()
            .flat_map(|(g, grid)| {
                grid.probes.iter().enumerate().filter(|(_, p)| p.open).map(move |(i, _)| (g, i))
            })
            .collect();
        Self {
            built: Built::new(&scene),
            scene,
            first: std::sync::Arc::clone(&baked),
            baked,
            order: scattered(open),
            next: 0,
            directions: spiral(pace.rays.max(4)),
            pace,
            mirrored: (0, Vec::new()),
            recapture: false,
            card: None,
            starts: STARTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        }
    }

    /// Steps to trace every open probe once.
    pub fn round(&self) -> usize {
        self.order.len().div_ceil(self.pace.probes.max(1) as usize)
    }

    /// Back to the bake it started from, at the start of its order.
    pub fn restart(&mut self) {
        self.baked = std::sync::Arc::clone(&self.first);
        self.next = 0;
        self.mirrored = (0, Vec::new());
        self.starts = STARTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    /// The grid as it stands, the one the frame is lit by.
    pub fn baked(&self) -> &std::sync::Arc<Baked> {
        &self.baked
    }

    /// One step: the next probes traced again in `lighting` with `moved` beside the still
    /// meshes, on `threads` threads, and the next rows of a reflection probe; the grid made
    /// anew with them.
    pub fn step(&mut self, lighting: Lighting, moved: Moved, threads: usize) {
        let _span = frost_profile::span("render.relight");
        self.scene.ambient = lighting.ambient;
        self.scene.sun = lighting.sun;
        self.scene.lights = lighting.lights;
        self.scene.sky = lighting.sky;
        let taken = self.taken();
        let moving = Moving::new(moved.triangles, moved.surfaces);
        let tracer = Tracer {
            scene: &self.scene,
            built: &self.built,
            moving: moving.as_ref(),
            directions: self.directions.clone(),
            glows: self.pace.rays.max(1),
        };
        let before = std::sync::Arc::clone(&self.baked);
        let traced = traced(&tracer, &before, &taken, threads);
        // The light that is everywhere and the sky's seen from nowhere, each way: what a
        // probe's shares are of.
        let mut whole = [0.0f64; 6];
        for d in &tracer.directions {
            let dir = d.map(|v| v as f32);
            let bright = f64::from(tracer.away(dir));
            whole.iter_mut().zip(facing(dir)).for_each(|(s, f)| *s += bright * f);
        }
        let mut changed: Vec<(usize, usize, Probe)> = taken
            .iter()
            .zip(traced)
            .map(|(&(g, i), (sh, sky, _))| {
                let old = before.grids[g].probes[i];
                let new = Probe { sh: sh.map(convolved), sky: shares(&sky, &whole), open: true };
                let towards = |a: f32, b: f32| a + (b - a) * STEADY;
                let sh =
                    std::array::from_fn(|c| std::array::from_fn(|k| towards(old.sh[c][k], new.sh[c][k])));
                let sky = std::array::from_fn(|k| towards(old.sky[k], new.sky[k]));
                (g, i, Probe { sh, sky, open: true })
            })
            .collect();
        // Closed probes take the mean of their open neighbours again.
        for (g, grid) in before.grids.iter().enumerate() {
            if grid.probes.iter().all(|p| p.open) || !changed.iter().any(|(at, ..)| *at == g) {
                continue;
            }
            let mut probes = grid.probes.clone();
            changed.iter().filter(|(at, ..)| *at == g).for_each(|(_, i, p)| probes[*i] = *p);
            fill_closed(&mut probes, grid.counts);
            for (i, (now, was)) in probes.iter().zip(&grid.probes).enumerate() {
                if !was.open && now != was {
                    changed.push((g, i, *now));
                }
            }
        }
        let mirrored = mirrors(&mut self.mirrored, &mut self.recapture, &tracer, &before, 1);
        let baked = std::sync::Arc::make_mut(&mut self.baked);
        baked.set_probes(&changed);
        for (at, reflection) in mirrored {
            baked.set_reflection(at, reflection);
        }
    }
}

impl Live {
    /// The probes of the next step, in its order, and the order moved on past them.
    fn taken(&mut self) -> Vec<(usize, usize)> {
        let count = (self.pace.probes as usize).min(self.order.len());
        let taken = (0..count).map(|k| self.order[(self.next + k) % self.order.len().max(1)]).collect();
        self.next = (self.next + count) % self.order.len().max(1);
        taken
    }

    /// Every reflection probe traced again whole at the next step, from the scene as it is
    /// then, in place of the rows a step traces: how many there are.
    pub fn recapture(&mut self) -> usize {
        self.recapture = true;
        self.first.reflections.len()
    }

    /// Whether a recapture is asked for and not yet done.
    pub fn recapturing(&self) -> bool {
        self.recapture
    }

    /// Where the tree of the shape of `mesh` is for the card (`card.rs`), made of
    /// `triangles`, in the mesh's own space, the first time it is asked for.
    pub fn shape(&mut self, mesh: u32, triangles: impl FnOnce() -> Vec<[[f32; 3]; 3]>) -> (u32, u32) {
        let card = self.card.get_or_insert_with(|| Card::new(&self.scene, &self.built, &self.first));
        card.shape(mesh, triangles)
    }

    /// `steps` steps for the card to trace (`frost_gfx::Relit`) in `lighting`, with the
    /// moving `things` (each with its shape's tree, [`Live::shape`]): the same probes in the
    /// same order as [`Live::step`], the grid kept on the card. The rows of the reflection
    /// probes are traced here as [`Live::step`] traces them, with `moved` (the same things'
    /// triangles in the world), lit by the bake's grid, and each probe whole is handed over
    /// as its slice of the texture. The grid here stays the bake.
    pub fn card_steps(
        &mut self,
        lighting: Lighting,
        things: &[(Instance, (u32, u32))],
        moved: Moved,
        steps: usize,
    ) -> frost_gfx::Relit {
        let _span = frost_profile::span("render.relight");
        let taken: Vec<Vec<(usize, usize)>> = (0..steps).map(|_| self.taken()).collect();
        self.scene.ambient = lighting.ambient;
        self.scene.sun = lighting.sun;
        self.scene.lights = lighting.lights.clone();
        self.scene.sky = lighting.sky.clone();
        let card = self.card.get_or_insert_with(|| Card::new(&self.scene, &self.built, &self.first));
        let moving = Moving::new(moved.triangles, moved.surfaces);
        let tracer = Tracer {
            scene: &self.scene,
            built: &self.built,
            moving: moving.as_ref(),
            directions: self.directions.clone(),
            glows: self.pace.rays.max(1),
        };
        let mirrors = mirrors(&mut self.mirrored, &mut self.recapture, &tracer, &self.baked, steps)
            .into_iter()
            .filter_map(|(at, reflection)| self.baked.reflection_slice(at, &reflection))
            .collect();
        let frame = card.frame(&tracer, &lighting, &self.first, things);
        let scene = std::sync::Arc::clone(&card.scene);
        let steps = taken.iter().map(|taken| card::step(&self.first, taken)).collect();
        let first = std::sync::Arc::clone(&self.first);
        frost_gfx::Relit { scene, frame, steps, first, start: self.starts, mirrors }
    }
}

/// The reflection probes made whole by `steps` steps through `tracer`, lit by `before`:
/// every probe at once when a recapture is asked for ([`Live::recapture`]), the rows of the
/// one being traced begun again; else the next rows of one at a time.
fn mirrors(
    mirrored: &mut (usize, Vec<[f32; 3]>),
    recapture: &mut bool,
    tracer: &Tracer<'_>,
    before: &Baked,
    steps: usize,
) -> Vec<(usize, frost_gfx::Reflection)> {
    if std::mem::take(recapture) {
        *mirrored = (0, Vec::new());
        let side = level_side(0);
        return (before.reflections.iter().enumerate())
            .map(|(at, probe)| {
                let rows = reflect::sharpest(tracer, probe.at, before, 0..side);
                (at, frost_gfx::Reflection { levels: reflect::levels(rows), ..probe.clone() })
            })
            .collect();
    }
    (0..steps).filter_map(|_| mirror_rows(mirrored, tracer, before)).collect()
}

/// The next rows of the reflection probe being traced again (`mirrored`: which, and its rows
/// so far), and the probe whole once its last rows are.
fn mirror_rows(
    mirrored: &mut (usize, Vec<[f32; 3]>),
    tracer: &Tracer<'_>,
    before: &Baked,
) -> Option<(usize, frost_gfx::Reflection)> {
    let (at, rows) = mirrored;
    let probe = before.reflections.get(*at)?;
    let side = level_side(0);
    let first = rows.len() / side;
    rows.extend(reflect::sharpest(tracer, probe.at, before, first..(first + ROWS).min(side)));
    if rows.len() < side * side {
        return None;
    }
    let done = frost_gfx::Reflection { levels: reflect::levels(std::mem::take(rows)), ..probe.clone() };
    let index = *at;
    *at = (*at + 1) % before.reflections.len();
    Some((index, done))
}

/// `taken`'s probes traced through `tracer`, lit by `before`, on `threads` threads, in order.
fn traced(
    tracer: &Tracer<'_>,
    before: &Baked,
    taken: &[(usize, usize)],
    threads: usize,
) -> Vec<super::trace::Gathered> {
    let at = |&(g, i): &(usize, usize)| {
        let grid = &before.grids[g];
        let [cx, cy, _] = grid.counts.map(|c| c as usize);
        let cell = [i % cx, i / cx % cy, i / (cx * cy)];
        [0, 1, 2].map(|k| grid.origin[k] + cell[k] as f32 * grid.spacing)
    };
    // Each probe's place in the bake's one list of every grid's probes: its glow's points.
    let first: Vec<usize> =
        before.grids.iter().scan(0, |n, grid| Some(std::mem::replace(n, *n + grid.probes.len()))).collect();
    let one = |&(g, i): &(usize, usize)| tracer.probe(first[g] + i, at(&(g, i)), Some(before));
    let threads = threads.clamp(1, taken.len().max(1));
    if threads == 1 {
        return taken.iter().map(one).collect();
    }
    let per = taken.len().div_ceil(threads);
    std::thread::scope(|scope| {
        let parts: Vec<_> = taken
            .chunks(per)
            .map(|part| scope.spawn(move || part.iter().map(one).collect::<Vec<_>>()))
            .collect();
        parts.into_iter().flat_map(|part| part.join().unwrap_or_default()).collect()
    })
}

/// `probes` in an order that goes round all of them, each step's spread over the grids
/// rather than in a row: by a stride near the golden share of their number that has no
/// factor in common with it.
fn scattered(probes: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    let n = probes.len();
    if n < 3 {
        return probes;
    }
    let gcd = |mut a: usize, mut b: usize| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    let mut stride = ((n as f64) * 0.618_034) as usize;
    while gcd(stride, n) != 1 {
        stride += 1;
    }
    // In 64 bits, so a wasm32 build goes round the same: there `k * stride` passes a
    // `usize` past 65,536 probes or so.
    (0..n as u64).map(|k| probes[(k * stride as u64 % n as u64) as usize]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bake::trace::tests::{room, settings};
    use crate::bake::Instance;
    use crate::bake::{bake, Reflections, Settings, Surface};

    /// Each game's light and each start again from the bake is a start the card has not
    /// seen, so a grid left on it by another is never taken for this one's.
    #[test]
    fn every_start_is_one_the_card_has_not_seen() {
        let first = std::sync::Arc::new(baked(&lamp_at(-1.5)));
        let pace = Pace { probes: 16, rays: 16 };
        let mut one = Live::new(dark_room(), std::sync::Arc::clone(&first), pace);
        let other = Live::new(dark_room(), std::sync::Arc::clone(&first), pace);
        let was = one.starts;
        one.restart();
        assert!(one.starts != was && other.starts != was && one.starts != other.starts);
    }

    /// A hundred thousand probes go round every one, as a 32-bit build sees them.
    #[test]
    fn many_probes_are_each_visited_once() {
        let n = 100_000;
        let order = scattered((0..n).map(|at| (0, at)).collect());
        let mut seen = vec![false; n];
        for (_, at) in order {
            assert!(!std::mem::replace(&mut seen[at], true), "{at} twice");
        }
        assert!(seen.iter().all(|s| *s));
    }

    /// The room with its panel dark, lit by a lamp at `x`.
    fn lamp_at(x: f32) -> Lighting {
        let lamp =
            frost_gfx::PointLight { at: [x, 1.5, 0.0], range: 6.0, color: [3.0; 3], cone: None, fog: 0.0 };
        Lighting { ambient: [0.0; 3], sun: ([0.0, -1.0, 0.0], [0.0; 3]), lights: vec![lamp], sky: None }
    }

    fn dark_room() -> Scene {
        let mut scene = room();
        scene.surfaces[2].glow = [0.0; 3];
        scene
    }

    /// How bright the probe nearest `at` is: its constant term, summed over colours.
    fn bright(baked: &Baked, at: [f32; 3]) -> f32 {
        let grid = &baked.grids[0];
        let [cx, cy, _] = grid.counts.map(|c| c as usize);
        let cell = [0, 1, 2].map(|k| ((at[k] - grid.origin[k]) / grid.spacing).round() as usize);
        let probe = grid.probes[cell[0] + cell[1] * cx + cell[2] * cx * cy];
        probe.sh.iter().map(|c| c[0]).sum()
    }

    fn baked(lighting: &Lighting) -> Baked {
        let mut scene = dark_room();
        scene.lights = lighting.lights.clone();
        bake(&scene, &settings(), 2).unwrap()
    }

    /// A lamp moved from one side of the room to the other: three rounds of steps later
    /// (each probe half way to what it traced each time) the side it went to is the brighter, and some rounds later the grid is what a bake with
    /// it there gives, one of many bounces, since each round bounces the light once more.
    #[test]
    fn a_lamp_moved_across_the_room_moves_its_light_over_a_few_rounds() {
        let first = std::sync::Arc::new(baked(&lamp_at(-1.5)));
        // The probes a metre either side of the middle.
        let (left, right) = ([-1.0, 1.0, 0.0], [1.0, 1.0, 0.0]);
        assert!(bright(&first, left) > 1.2 * bright(&first, right));
        let pace = Pace { probes: 16, rays: 64 };
        let mut live = Live::new(dark_room(), std::sync::Arc::clone(&first), pace);
        for _ in 0..3 * live.round() {
            live.step(lamp_at(1.5), Moved::default(), 2);
        }
        let (l, r) = (bright(live.baked(), left), bright(live.baked(), right));
        assert!(r > 1.2 * l, "left {l}, right {r}");
        for _ in 0..8 * live.round() {
            live.step(lamp_at(1.5), Moved::default(), 2);
        }
        // Live light bounces once more each round, so it is held to a bake of many bounces.
        let mut scene = dark_room();
        scene.lights = lamp_at(1.5).lights;
        let there = bake(&scene, &Settings { bounces: 16, ..settings() }, 2).unwrap();
        for at in [left, right, [0.0, 2.0, 1.0]] {
            let (now, baked) = (bright(live.baked(), at), bright(&there, at));
            assert!((now - baked).abs() < 0.1 * baked, "{at:?}: live {now}, a bake {baked}");
        }
        // And back to the bake it started from.
        live.restart();
        assert_eq!(live.baked().to_bytes(), first.to_bytes());
    }

    /// A wall that moves in between the lamp and half the room darkens that half: the
    /// things that move are traced beside the still ones.
    #[test]
    fn a_wall_moved_in_front_of_the_lamp_shades_the_room_behind_it() {
        let first = std::sync::Arc::new(baked(&lamp_at(-1.5)));
        let behind = [1.5, 1.0, 0.0];
        let wall = Moved {
            triangles: vec![
                [[-0.5, 0.0, -2.0], [-0.5, 3.0, -2.0], [-0.5, 3.0, 2.0]],
                [[-0.5, 0.0, -2.0], [-0.5, 3.0, 2.0], [-0.5, 0.0, 2.0]],
            ],
            surfaces: vec![Surface { albedo: [0.1; 3], double_sided: true, ..Surface::default() }; 2],
        };
        let pace = Pace { probes: 1000, rays: 64 };
        let mut live = Live::new(dark_room(), std::sync::Arc::clone(&first), pace);
        for _ in 0..6 {
            let moved = Moved { triangles: wall.triangles.clone(), surfaces: wall.surfaces.clone() };
            live.step(lamp_at(-1.5), moved, 1);
        }
        assert!(bright(live.baked(), behind) < 0.5 * bright(&first, behind));
    }

    /// A lamp inside its bulb keeps its bounced light, baked and live: what is drawn round it
    /// nearer than its drawn shadow begins (6 cm for this one, `PointLight::shadow_from`) shuts
    /// in none of it, as the picture's shadow lets all of the direct light out; a box past
    /// that shuts in all of it, as the picture's does.
    #[test]
    fn a_lamp_inside_its_bulb_keeps_its_bounced_light() {
        let at = [0.0, 1.5, 0.0];
        // A box round the lamp, `wide` metres across: its corners are 1.7 times as far off.
        let round = |wide: f32| -> Vec<[[f32; 3]; 3]> {
            cube().iter().map(|t| t.map(|p| [0, 1, 2].map(|k| at[k] + p[k] * wide))).collect()
        };
        let boxed = |wide: f32| {
            let mut scene = dark_room();
            scene.surfaces.push(Surface { albedo: [0.8; 3], ..Surface::default() });
            scene.triangles.extend(round(wide));
            scene.surface_of.extend([scene.surfaces.len() as u32 - 1; 12]);
            scene.uvs.extend([[[0.0; 2]; 3]; 12]);
            scene.lights = lamp_at(0.0).lights;
            bake(&scene, &settings(), 2).unwrap()
        };
        let live = |wide: f32| {
            let (triangles, surface) = (round(wide), Surface { albedo: [0.8; 3], ..Surface::default() });
            let pace = Pace { probes: 1000, rays: 64 };
            let mut live = Live::new(dark_room(), std::sync::Arc::new(baked(&lamp_at(0.0))), pace);
            for _ in 0..12 {
                let moved = Moved { triangles: triangles.clone(), surfaces: vec![surface; 12] };
                live.step(lamp_at(0.0), moved, 2);
            }
            Baked::clone(live.baked())
        };
        // Two metres of the room from the lamp's own cell, and the middle of the floor.
        for probe in [[-1.0, 1.0, 0.0], [1.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            let (open, bulb, shut) = (
                bright(&baked(&lamp_at(0.0)), probe),
                bright(&boxed(0.06), probe),
                bright(&boxed(0.14), probe),
            );
            assert!(
                (bulb - open).abs() < 0.05 * open,
                "baked at {probe:?}: {bulb} in a bulb, {open} with none"
            );
            assert!(shut < 0.05 * open, "baked at {probe:?}: {shut} in a box, {open} with none");
            // Live light bounces once more each round: in a bulb still as bright as the bake.
            let (bulb, shut) = (bright(&live(0.06), probe), bright(&live(0.14), probe));
            assert!(bulb > 0.95 * open, "live at {probe:?}: {bulb} in a bulb, {open} baked with none");
            assert!(shut < 0.05 * open, "live at {probe:?}: {shut} in a box, {open} baked with none");
        }
    }

    /// The same steps make the same grid on any number of threads.
    #[test]
    fn live_light_is_the_same_bytes_on_any_number_of_threads() {
        let first = std::sync::Arc::new(baked(&lamp_at(-1.5)));
        let run = |threads| {
            let mut live =
                Live::new(dark_room(), std::sync::Arc::clone(&first), Pace { probes: 30, rays: 32 });
            (0..5).for_each(|_| live.step(lamp_at(1.0), Moved::default(), threads));
            live.baked().to_bytes()
        };
        assert_eq!(run(1), run(3));
    }

    /// The grid of `baked` laid out as the card keeps it.
    fn floats(baked: &Baked) -> Vec<f32> {
        baked
            .grids
            .iter()
            .flat_map(|g| &g.probes)
            .flat_map(|p| p.sh.iter().flatten().chain(&p.sky).copied())
            .collect()
    }

    /// How many rounds live light takes to settle after a lamp jumps across the room: each
    /// round's distance from a bake of many bounces with the lamp there, as a share of the
    /// first bake's, summed over every probe's constant terms. A measurement, run by hand:
    /// `cargo test -p frost_render --lib settles -- --ignored --nocapture`. The card's grid
    /// is the processor's (the test below), so its rounds are these.
    #[test]
    #[ignore]
    fn how_many_rounds_live_light_takes_to_settle() {
        let first = std::sync::Arc::new(baked(&lamp_at(-1.5)));
        let mut scene = dark_room();
        scene.lights = lamp_at(1.5).lights;
        let there = bake(&scene, &Settings { bounces: 16, ..settings() }, 2).unwrap();
        let constant = |baked: &Baked| -> Vec<f32> {
            baked.grids[0].probes.iter().flat_map(|p| p.sh.map(|c| c[0])).collect()
        };
        let far = |baked: &Baked| -> f32 {
            constant(baked).iter().zip(constant(&there)).map(|(a, b)| (a - b).abs()).sum()
        };
        let pace = Pace { probes: 16, rays: 64 };
        let mut live = Live::new(dark_room(), std::sync::Arc::clone(&first), pace);
        let start = far(&first);
        println!(
            "{} probes, {} a step, a round {} steps",
            first.grids[0].probes.len(),
            pace.probes,
            live.round()
        );
        for round in 1..=12 {
            for _ in 0..live.round() {
                live.step(lamp_at(1.5), Moved::default(), 2);
            }
            println!("round {round}: {:.3} of the way still to go", far(live.baked()) / start);
        }
    }

    /// A box of side one about the origin, its twelve triangles facing out.
    fn cube() -> Vec<[[f32; 3]; 3]> {
        let mut out = Vec::new();
        for axis in 0..3 {
            for side in [-0.5f32, 0.5] {
                // The face's corners in turn round its normal (axis, side).
                let corner = |u: f32, v: f32| {
                    let mut p = [0.0; 3];
                    p[axis] = side;
                    p[(axis + 1) % 3] = u;
                    p[(axis + 2) % 3] = v;
                    p
                };
                let (a, b, c, d) =
                    (corner(-0.5, -0.5), corner(0.5, -0.5), corner(0.5, 0.5), corner(-0.5, 0.5));
                if side > 0.0 {
                    out.extend([[a, b, c], [a, c, d]]);
                } else {
                    out.extend([[a, c, b], [a, d, c]]);
                }
            }
        }
        out
    }

    /// The same steps traced on the processor and on the card: how far apart the grids end,
    /// at most, over the brightest number of the processor's.
    fn apart(
        scene: Scene,
        first: Baked,
        steps: usize,
        lighting: impl Fn() -> Lighting,
        thing: Option<(Moved, [[f32; 4]; 3])>,
    ) -> Option<f32> {
        let mut gfx = frost_gfx::Gfx::headless().ok()?;
        if !gfx.relights() {
            return None;
        }
        let first = std::sync::Arc::new(first);
        let pace = Pace { probes: 24, rays: 64 };
        let mut cpu = Live::new(scene.clone(), std::sync::Arc::clone(&first), pace);
        let mut card = Live::new(scene, std::sync::Arc::clone(&first), pace);
        // The thing's shape, and where its rows place it in the world for the processor.
        let things: Vec<(Instance, (u32, u32))> = match &thing {
            Some((shape, rows)) => {
                let thing = Instance { mesh: 7, rows: *rows, surface: shape.surfaces[0] };
                vec![(thing, card.shape(7, || shape.triangles.clone()))]
            }
            None => Vec::new(),
        };
        let placed =
            |p: [f32; 3], rows: &[[f32; 4]; 3]| rows.map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3]);
        let moved = || {
            thing.as_ref().map_or_else(Moved::default, |(shape, rows)| Moved {
                triangles: shape.triangles.iter().map(|t| t.map(|p| placed(p, rows))).collect(),
                surfaces: shape.surfaces.clone(),
            })
        };
        for _ in 0..steps {
            cpu.step(lighting(), moved(), 2);
        }
        // Half the steps in one frame, then the rest one a frame.
        let job = card.card_steps(lighting(), &things, moved(), steps / 2);
        assert!(gfx.relight(&job));
        for _ in steps / 2..steps {
            let job = card.card_steps(lighting(), &things, moved(), 1);
            assert!(gfx.relight(&job));
        }
        let got = gfx.relit_grid()?;
        let want = floats(cpu.baked());
        let most = want.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        Some(got.iter().zip(&want).fold(0.0f32, |m, (a, b)| m.max((a - b).abs())) / most)
    }

    /// The card traces what the processor does: a lamp moved across the room, a glowing
    /// panel lighting it, a wall moved in front of the lamp, a glowing shade round it, each to within a thousandth of
    /// the grid's brightest number after eight steps, half of them in one frame (measured
    /// on an M4 Max: the same half floats for the first two, 6e-5 for the wall).
    #[test]
    fn the_card_traces_the_grid_the_processor_does() {
        let first = baked(&lamp_at(-1.5));
        let Some(lamp) = apart(dark_room(), first.clone(), 8, || lamp_at(1.5), None) else {
            eprintln!("no device with compute: skipped");
            return;
        };
        assert!(lamp < 1e-3, "a lamp moved: {lamp}");
        let glowing = bake(&room(), &settings(), 2).unwrap();
        let panel = apart(room(), glowing, 8, || lamp_at(0.5), None).unwrap();
        assert!(panel < 1e-3, "a glowing panel: {panel}");
        let wall = Moved {
            triangles: vec![
                [[-0.5, 0.0, -2.0], [-0.5, 3.0, -2.0], [-0.5, 3.0, 2.0]],
                [[-0.5, 0.0, -2.0], [-0.5, 3.0, 2.0], [-0.5, 0.0, 2.0]],
            ],
            surfaces: vec![Surface { albedo: [0.1; 3], double_sided: true, ..Surface::default() }; 2],
        };
        let still = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
        let walled = apart(dark_room(), first.clone(), 8, || lamp_at(-1.5), Some((wall, still))).unwrap();
        assert!(walled < 1e-3, "a moving wall: {walled}");
        // A glowing shade round the lamp, a box a fifth of a metre wide placed by its rows:
        // the lamp lights only its inside, so a triangle's normal from the wrong corners
        // shows at once (fixtures/relight's lamp is such a thing).
        let shade = Moved {
            triangles: cube(),
            surfaces: vec![Surface { albedo: [0.8; 3], glow: [2.0; 3], double_sided: false }; 12],
        };
        let rows = [[0.2, 0.0, 0.0, 1.5], [0.0, 0.2, 0.0, 1.5], [0.0, 0.0, 0.2, 0.0]];
        let shaded = apart(
            dark_room(),
            first.clone(),
            8,
            || lamp_at(1.5),
            Some((Moved { triangles: shade.triangles.clone(), surfaces: shade.surfaces.clone() }, rows)),
        )
        .unwrap();
        assert!(shaded < 1e-3, "a glowing shade round the lamp: {shaded}");
        // A bulb round it, its faces nearer than where the lamp's drawn shadow begins and its
        // corners past it: the light goes out by the faces alone, by the same rays on both.
        let bulb = Moved {
            triangles: cube(),
            surfaces: vec![Surface { albedo: [0.8; 3], ..Surface::default() }; 12],
        };
        let rows = [[0.1, 0.0, 0.0, 1.5], [0.0, 0.1, 0.0, 1.5], [0.0, 0.0, 0.1, 0.0]];
        let bulbed = apart(dark_room(), first.clone(), 8, || lamp_at(1.5), Some((bulb, rows))).unwrap();
        assert!(bulbed < 1e-3, "a bulb round the lamp: {bulbed}");
        // The same shade mirrored (x scaled by a negative): its winding turns in the world,
        // and its front is the world's on the card as on the processor.
        let mirrored = [[-0.2, 0.0, 0.0, 1.5], [0.0, 0.2, 0.0, 1.5], [0.0, 0.0, 0.2, 0.0]];
        let flipped = apart(dark_room(), first, 8, || lamp_at(1.5), Some((shade, mirrored))).unwrap();
        assert!(flipped < 1e-3, "a mirrored shade round the lamp: {flipped}");
        // A lamp moved to the other side of a thin wall, with visibility: the card weighs
        // the probes round each point by what they see, as the processor does.
        let mut split = split_room(0.05);
        split.lights = lamp_at(-1.5).lights;
        let seeing = bake(&split, &Settings { visibility: true, ..settings() }, 2).unwrap();
        let seen = apart(split_room(0.05), seeing, 8, || lamp_at(1.5), None).unwrap();
        assert!(seen < 1e-3, "a lamp past a thin wall, with visibility: {seen}");
    }

    /// The card's steps trace a reflection probe's rows here as the processor's steps do,
    /// and hand it over whole, once, as its slice of the texture: the bytes the processor's
    /// grid holds at that depth after the same steps, when the light has not moved (both
    /// light it by the same grid then).
    #[test]
    fn the_cards_steps_hand_over_each_reflection_probe_whole() {
        let placed = vec![([0.0, 1.5, 0.0], [-2.0, 0.0, -2.0], [2.0, 3.0, 2.0])];
        let mut scene = dark_room();
        scene.lights = lamp_at(-1.5).lights;
        let lit = Settings { reflections: Reflections::Placed(placed), ..settings() };
        let first = std::sync::Arc::new(bake(&scene, &lit, 2).unwrap());
        let pace = Pace { probes: 4, rays: 16 };
        let mut card = Live::new(dark_room(), std::sync::Arc::clone(&first), pace);
        let steps = level_side(0).div_ceil(ROWS);
        let early = card.card_steps(lamp_at(-1.5), &[], Moved::default(), steps - 1);
        assert!(early.mirrors.is_empty(), "handed over before its last rows");
        let job = card.card_steps(lamp_at(-1.5), &[], Moved::default(), 1);
        let [(z, slice)] = &job.mirrors[..] else { panic!("{} probes handed over", job.mirrors.len()) };
        let deep: u32 = first.grids.iter().map(|grid| grid.counts[2]).sum();
        assert_eq!(*z, deep);
        // The processor's, lit by a grid that has not moved from the bake: the same rows.
        let mut cpu = Live::new(dark_room(), first, Pace { probes: 0, rays: 16 });
        for _ in 0..steps {
            cpu.step(lamp_at(-1.5), Moved::default(), 2);
        }
        let texels: Vec<u8> = cpu.baked().texels().iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
        let start = slice.len() * *z as usize;
        assert!(texels[start..start + slice.len()] == slice[..], "another slice");
    }

    /// A recapture asked for hands every reflection probe over whole at the next step, the
    /// card's with no step of probes at all (a game that stands still), from the start of
    /// its rows: the same slice as a probe traced row by row.
    #[test]
    fn a_recapture_traces_every_reflection_probe_at_once() {
        let placed = vec![
            ([0.0, 1.5, 0.0], [-2.0, 0.0, -2.0], [2.0, 3.0, 2.0]),
            ([1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [2.0, 3.0, 2.0]),
        ];
        let mut scene = dark_room();
        scene.lights = lamp_at(-1.5).lights;
        let lit = Settings { reflections: Reflections::Placed(placed), ..settings() };
        let first = std::sync::Arc::new(bake(&scene, &lit, 2).unwrap());
        let mut card = Live::new(dark_room(), std::sync::Arc::clone(&first), Pace { probes: 4, rays: 16 });
        let row_by_row = card.card_steps(lamp_at(-1.5), &[], Moved::default(), level_side(0).div_ceil(ROWS));
        // Half way through the second probe's rows, every probe at once.
        card.card_steps(lamp_at(-1.5), &[], Moved::default(), 3);
        assert_eq!(card.recapture(), 2);
        let job = card.card_steps(lamp_at(-1.5), &[], Moved::default(), 0);
        let deep: u32 = first.grids.iter().map(|grid| grid.counts[2]).sum();
        let depths: Vec<u32> = job.mirrors.iter().map(|(z, _)| *z).collect();
        assert_eq!(depths, [deep, deep + 1]);
        assert!(job.mirrors[0] == row_by_row.mirrors[0], "the first probe, traced whole, is the same slice");
        assert!(!card.recapturing());
    }

    /// A room split by a wall at x = 0.1 `thick` metres thick, lit by a lamp on its -x side,
    /// its probes between the room's planes, as a bake given no bounds puts them: the light a
    /// surface past the wall is given over what its like as far before the wall is given,
    /// baked with or without visibility. The wall's own face, asked 5 cm off it; then the most
    /// of the floor and the ceiling from half a centimetre past the wall to ten.
    fn leak(thick: f32, visibility: bool) -> [f32; 2] {
        let (a, b) = (0.1 - thick / 2.0, 0.1 + thick / 2.0);
        let mut scene = split_room(thick);
        scene.lights = lamp_at(-1.5).lights;
        let bounds = Some(([-2.85, -0.8, -2.5], [2.15, 3.2, 2.5]));
        let baked = bake(&scene, &Settings { visibility, bounds, ..settings() }, 2).unwrap();
        let bright = |at: [f32; 3], n: [f32; 3]| baked.light(at, n).0.iter().sum::<f32>();
        let mut most = 0.0f32;
        for (y, up) in [(0.0, 1.0), (3.0, -1.0)] {
            for off in [0.005, 0.01, 0.02, 0.05, 0.1] {
                for z in [-1.2, -0.3, 0.5, 1.4] {
                    let n = [0.0, up, 0.0];
                    most = most.max(bright([b + off, y, z], n) / bright([a - off, y, z], n));
                }
            }
        }
        let lit = bright([a - 0.05, 1.0, 0.5], [-1.0, 0.0, 0.0]);
        [bright([b + 0.05, 1.0, 0.5], [1.0, 0.0, 0.0]) / lit, most]
    }

    /// The dark room split by a wall at x = 0.1 `thick` metres thick.
    fn split_room(thick: f32) -> Scene {
        let mut scene = dark_room();
        let (a, b) = (0.1 - thick / 2.0, 0.1 + thick / 2.0);
        scene.surfaces.push(Surface { albedo: [0.7; 3], double_sided: true, ..Surface::default() });
        let wall = scene.surfaces.len() as u32 - 1;
        for x in [a, b] {
            let face = [[x, 0.0, -2.0], [x, 3.0, -2.0], [x, 3.0, 2.0], [x, 0.0, 2.0]];
            scene.triangles.extend([[face[0], face[1], face[2]], [face[0], face[2], face[3]]]);
            scene.surface_of.extend([wall, wall]);
            scene.uvs.extend([[[0.0; 2]; 3]; 2]);
        }
        scene
    }

    /// How much light leaks through a thin wall, for walls thinner than the spacing (1 m),
    /// without and with visibility. A measurement, run by hand:
    /// `cargo test -p frost_render --lib leaks -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn how_much_light_leaks_through_a_thin_wall() {
        for thick in [0.05f32, 0.2, 0.5] {
            for (visibility, said) in [(false, "without"), (true, "with")] {
                let [wall, foot] = leak(thick, visibility);
                println!("a wall {thick} m thick, {said} visibility: its dark side is given {wall:.4} of the lit side's light, the floor and ceiling at it {foot:.4}");
            }
        }
    }

    /// With visibility a 5 cm wall keeps the lamp's light on its side: its dark side is given
    /// under a hundredth of the lit side's, and so are the floor and the ceiling where they
    /// meet it, which its probes see past the wall at a slant.
    #[test]
    fn with_visibility_a_thin_wall_keeps_the_light_on_its_side() {
        let leaked = leak(0.05, true);
        assert!(leaked.iter().all(|share| *share < 0.01), "{leaked:?}");
    }

    #[test]
    fn the_order_goes_round_every_probe_once() {
        let probes: Vec<(usize, usize)> = (0..100).map(|i| (0, i)).collect();
        let mut order = scattered(probes.clone());
        assert_ne!(order[..3], probes[..3]);
        order.sort();
        assert_eq!(order, probes);
    }
}
