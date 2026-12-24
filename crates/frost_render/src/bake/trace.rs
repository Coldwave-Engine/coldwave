//! The bake's passes: rays from every probe, gathered into spherical harmonics.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use frost_gfx::{Baked, Grid, Probe, BAKED_SIDE};

use super::bvh::{cross, dot, Bvh};
use super::glow::{sequence, showing, Glowing};
use super::{short_of, Scene, Settings, Surface};

/// The bake's own version: in every cache key, raised whenever what it makes of a scene
/// changes.
pub(super) const VERSION: u32 = 7;

/// Probes a worker takes at once.
const CHUNK: usize = 64;
/// How far off a surface a ray from it starts, in metres.
pub(super) const LIFT: f32 = 0.002;
/// The share of a probe's rays that may meet the back of a face before it is inside a wall.
pub(super) const CLOSED: f64 = 0.25;
/// The most a surface gives back of the light that reaches it, so passes cannot add up.
const ALBEDO: f32 = 0.95;
/// How likely a ray from a probe goes any one way, per unit of solid angle: its rays are
/// spread evenly over the sphere.
const RAY: f64 = 1.0 / (4.0 * std::f64::consts::PI);
/// The constant and linear spherical harmonics (`frost_gfx::sky_basis`'s first four).
const Y0: f64 = 0.282_095;
const Y1: f64 = 0.488_603;

/// `rays` directions spread evenly over the sphere: a spiral of equal areas.
pub(super) fn spiral(rays: u32) -> Vec<[f64; 3]> {
    // The golden angle in degrees.
    let golden = 180.0 * (3.0 - 5.0f64.sqrt());
    (0..rays)
        .map(|i| {
            let y = 1.0 - (f64::from(i) + 0.5) * 2.0 / f64::from(rays);
            let r = (1.0 - y * y).max(0.0).sqrt();
            let turn = frost_core::quat::turn((f64::from(i) * golden) % 360.0, 0.0, 0.0);
            frost_core::quat::rotate(turn, [r, y, 0.0])
        })
        .collect()
}

/// What a bake builds once of a scene's still meshes: their tree, each triangle's normal and
/// the glowing surfaces.
pub(super) struct Built {
    pub(super) tree: Bvh,
    pub(super) normals: Vec<[f32; 3]>,
    pub(super) glowing: Option<Glowing>,
}

impl Built {
    pub(super) fn new(scene: &Scene) -> Self {
        Self {
            tree: Bvh::new(scene.triangles.clone()),
            normals: normals(&scene.triangles),
            glowing: Glowing::new(scene),
        }
    }
}

/// Each triangle's unit normal, by its corners' winding.
fn normals(triangles: &[[[f32; 3]; 3]]) -> Vec<[f32; 3]> {
    triangles
        .iter()
        .map(|[a, b, c]| {
            let n = cross([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| c[k] - a[k]));
            let long = dot(n, n).sqrt().max(1e-30);
            n.map(|v| v / long)
        })
        .collect()
}

/// The things that move, as they stand now, traced beside the still ones (live light,
/// `live.rs`): their triangles in the world, each with its surface.
pub(super) struct Moving {
    tree: Bvh,
    normals: Vec<[f32; 3]>,
    surfaces: Vec<Surface>,
}

impl Moving {
    /// None for no triangle.
    pub(super) fn new(triangles: Vec<[[f32; 3]; 3]>, surfaces: Vec<Surface>) -> Option<Self> {
        (!triangles.is_empty()).then(|| Self {
            normals: normals(&triangles),
            tree: Bvh::new(triangles),
            surfaces,
        })
    }
}

/// What a ray met first: how far, on which side, the surface's normal and the surface, and
/// the still triangle (None for a moving one, which no glow is drawn on).
#[derive(Clone, Copy)]
pub(super) struct Hit {
    pub(super) t: f32,
    front: bool,
    pub(super) normal: [f32; 3],
    surface: Surface,
    triangle: Option<u32>,
}

/// The bake as it goes: the scene, its tree, what moves, and what each probe sees.
pub(super) struct Tracer<'a> {
    pub(super) scene: &'a Scene,
    pub(super) built: &'a Built,
    pub(super) moving: Option<&'a Moving>,
    pub(super) directions: Vec<[f64; 3]>,
    /// Points drawn on the glowing surfaces from each probe.
    pub(super) glows: u32,
}

impl Tracer<'_> {
    /// What a ray from `at` along `dir` meets first within `most`, still or moving; any it
    /// meets when `any`.
    pub(super) fn cast(&self, at: [f32; 3], dir: [f32; 3], most: f32, any: bool) -> Option<Hit> {
        let scene = self.scene;
        let still = self.built.tree.cast(at, dir, most, any).map(|met| Hit {
            t: met.t,
            front: met.front,
            normal: self.built.normals[met.triangle as usize],
            surface: scene.surfaces[scene.surface_of[met.triangle as usize] as usize],
            triangle: Some(met.triangle),
        });
        if any && still.is_some() {
            return still;
        }
        let moved = self.moving.and_then(|moving| {
            let met = moving.tree.cast(at, dir, still.map_or(most, |hit| hit.t), any)?;
            let i = met.triangle as usize;
            Some(Hit {
                t: met.t,
                front: met.front,
                normal: moving.normals[i],
                surface: moving.surfaces[i],
                triangle: None,
            })
        });
        moved.or(still)
    }

    /// Whether nothing stands between `at` and `most` along `dir`.
    fn clear(&self, at: [f32; 3], dir: [f32; 3], most: f32) -> bool {
        self.cast(at, dir, most, true).is_none()
    }

    /// One point drawn on the glowing surfaces for `from` (the `i`th of the sequence, down
    /// the tree by what each glow could give there), as seen from it: the way to it, its
    /// glow, and how likely that way was to be drawn (per unit of solid angle), or None where
    /// nothing glows or could light it, it shows its back, or something stands between.
    fn glow_seen(&self, from: [f32; 3], i: u32, shift: [f64; 3]) -> Option<([f32; 3], [f32; 3], f64)> {
        let glowing = self.built.glowing.as_ref()?;
        let drawn = glowing.draw(self.scene, from, scrambled(sequence(i), shift))?;
        let surface = self.scene.surfaces[self.scene.surface_of[drawn.triangle as usize] as usize];
        let to = [0, 1, 2].map(|k| drawn.at[k] - from[k]);
        let distance = dot(to, to).sqrt();
        if distance <= LIFT * 4.0 {
            return None;
        }
        let towards = to.map(|v| v / distance);
        let cosine =
            showing(self.built.normals[drawn.triangle as usize], towards.map(|v| -v), surface.double_sided);
        if cosine <= 0.0 || !self.clear(from, towards, distance - LIFT * 2.0) {
            return None;
        }
        let d = f64::from(distance);
        Some((towards, surface.glow, drawn.density * d * d / f64::from(cosine)))
    }

    /// The light of the sun and the lights that reaches a surface at `at` facing `n`, as
    /// the lit pass adds their diffuse part (each light's colour times its falloff, its
    /// cone and the cosine, with no division by pi), each only where nothing stands between,
    /// but for what is as near a lamp as its bulb (`short_of`).
    /// The glowing surfaces' light reaches it through the grid of the pass before, as the
    /// sky's does.
    fn direct(&self, at: [f32; 3], n: [f32; 3]) -> [f32; 3] {
        let from = [0, 1, 2].map(|k| at[k] + n[k] * LIFT);
        let mut sum = [0.0f32; 3];
        let (shines, color) = self.scene.sun;
        let towards = shines.map(|v| -v);
        let facing = dot(n, towards);
        if facing > 0.0 && color != [0.0; 3] && self.clear(from, towards, f32::MAX) {
            (0..3).for_each(|c| sum[c] += color[c] * facing);
        }
        for lamp in &self.scene.lights {
            let to = [0, 1, 2].map(|k| lamp.at[k] - at[k]);
            let distance = dot(to, to).sqrt();
            let fade = (1.0 - distance / lamp.range).max(0.0);
            if fade <= 0.0 || distance <= 0.0001 {
                continue;
            }
            let from_lamp = to.map(|v| v / distance);
            let facing = dot(n, from_lamp);
            if facing <= 0.0 {
                continue;
            }
            let mut strength = fade * fade * facing;
            if let Some((aim, inner, outer)) = lamp.cone {
                let x = -dot(from_lamp, aim);
                let t = ((x - outer) / (inner - outer)).clamp(0.0, 1.0);
                strength *= t * t * (3.0 - 2.0 * t);
            }
            if strength <= 0.0 || !self.clear(from, from_lamp, distance - short_of(lamp)) {
                continue;
            }
            (0..3).for_each(|c| sum[c] += lamp.color[c] * strength);
        }
        sum
    }

    /// How bright what a ray that leaves the scene along `dir` brings is.
    pub(super) fn away(&self, dir: [f32; 3]) -> f32 {
        let light = self.sky_seen(dir);
        0.2126 * light[0] + 0.7152 * light[1] + 0.0722 * light[2]
    }

    /// The light that is everywhere and the sky's light that reaches a surface facing `n`
    /// with nothing in the way, as the lit pass gives it (the physical sky's in second order).
    fn everywhere(&self, n: [f32; 3]) -> [f32; 3] {
        let mut light = self.scene.ambient;
        if let Some(sky) = &self.scene.sky {
            let seen = sky.ambient(n);
            (0..3).for_each(|c| light[c] += seen[c]);
        }
        light
    }

    /// The light that is everywhere and the sky's radiance along `dir`.
    pub(super) fn sky_seen(&self, dir: [f32; 3]) -> [f32; 3] {
        let mut light = self.scene.ambient;
        if let Some(sky) = &self.scene.sky {
            let seen = sky.sample([0, 64, 64, 64], frost_gfx::sky_uv(dir));
            (0..3).for_each(|c| light[c] += seen[c]);
        }
        light
    }

    /// What the surface `hit` met by a ray from `at` along `dir` gives back towards `at`,
    /// glow aside: its colour times the light that reaches it there, the sun's and the
    /// lights' (`direct`) and the grid's (`before`, the scene's light and the share of the
    /// everywhere light and the sky's it sees).
    fn given_back(&self, at: [f32; 3], dir: [f32; 3], hit: &Hit, before: &Baked) -> [f32; 3] {
        let point = [0, 1, 2].map(|k| at[k] + dir[k] * hit.t);
        let n = if dot(hit.normal, dir) > 0.0 { hit.normal.map(|v| -v) } else { hit.normal };
        let mut reaching = self.direct(point, n);
        let (bounced, share) = before.light(point, n);
        let open = self.everywhere(n);
        (0..3).for_each(|c| reaching[c] += bounced[c] + open[c] * share);
        [0, 1, 2].map(|c| hit.surface.albedo[c].min(ALBEDO) * reaching[c])
    }

    /// The light that comes to `at` along `-dir`, from what a ray along `dir` meets: the sky
    /// where it meets nothing, the back of a face as nothing, else what the surface gives back
    /// (`given_back`) and its glow. A reflection probe's texel (`reflect.rs`).
    pub(super) fn radiance(&self, at: [f32; 3], dir: [f32; 3], before: &Baked) -> [f32; 3] {
        match self.cast(at, dir, f32::MAX, false) {
            None => self.sky_seen(dir),
            Some(hit) if !hit.front && !hit.surface.double_sided => [0.0; 3],
            Some(hit) => {
                let back = self.given_back(at, dir, &hit, before);
                [0, 1, 2].map(|c| back[c] + hit.surface.glow[c])
            }
        }
    }

    /// One probe's light in one pass: what the scene gives it, the brightness of the light
    /// that is everywhere and the sky's it sees, and how many of its rays met a back; the
    /// pass before's grid lighting what its rays meet. With no pass before, the first, only
    /// what it sees of the sky and the backs: what the next lights the surfaces its rays meet
    /// by, so the sky's light given back is never more than they see of it.
    pub(super) fn probe(&self, index: usize, at: [f32; 3], before: Option<&Baked>) -> Gathered {
        let mut sh = [[0.0f64; 4]; 3];
        let mut sky = [0.0f64; 6];
        let mut backs = 0;
        let rays = self.directions.len() as u32;
        let weight = 4.0 * std::f64::consts::PI / f64::from(rays);
        let (sent, drawn) = (f64::from(rays), f64::from(self.glows));
        for d in &self.directions {
            let dir = d.map(|v| v as f32);
            let basis = [Y0, Y1 * f64::from(dir[1]), Y1 * f64::from(dir[2]), Y1 * f64::from(dir[0])];
            let light = match self.cast(at, dir, f32::MAX, false) {
                None => {
                    let bright = f64::from(self.away(dir));
                    sky.iter_mut().zip(facing(dir)).for_each(|(s, f)| *s += bright * f);
                    [0.0; 3]
                }
                Some(hit) => {
                    if !hit.front && !hit.surface.double_sided {
                        backs += 1;
                        [0.0; 3]
                    } else if let Some(before) = before {
                        let reaching = self.given_back(at, dir, &hit, before);
                        // Its glow, weighed against the points drawn on the glowing surfaces
                        // (the balance heuristic of multiple importance sampling); a moving
                        // surface's is never drawn, so its rays bring all of it.
                        let shared = match (self.built.glowing.as_ref(), hit.triangle) {
                            (Some(glowing), Some(triangle)) => {
                                let cosine = showing(hit.normal, dir.map(|v| -v), hit.surface.double_sided);
                                let d = f64::from(hit.t);
                                if cosine > 0.0 {
                                    glowing.density(at, triangle) * d * d / f64::from(cosine)
                                } else {
                                    0.0
                                }
                            }
                            _ => 0.0,
                        };
                        // Both counts weigh it: the rays sent and the points drawn.
                        let own = sent * RAY / (sent * RAY + drawn * shared);
                        [0, 1, 2].map(|c| (f64::from(hit.surface.glow[c]) * own) as f32 + reaching[c])
                    } else {
                        [0.0; 3]
                    }
                }
            };
            for c in 0..3 {
                for (k, b) in basis.iter().enumerate() {
                    sh[c][k] += f64::from(light[c]) * b * weight;
                }
            }
        }
        // The glowing surfaces: `glows` points drawn on them, this probe's own (the sequence
        // moved by a shift made of the probe's place in the list, so neighbouring probes draw
        // different points and the bake stays the same bytes on any number of threads),
        // each weighed against the rays that could have met it.
        let shift = probe_shift(index);
        for i in (0..self.glows).filter(|_| before.is_some()) {
            let Some((dir, glow, likely)) = self.glow_seen(at, i, shift) else { continue };
            let basis = [Y0, Y1 * f64::from(dir[1]), Y1 * f64::from(dir[2]), Y1 * f64::from(dir[0])];
            for c in 0..3 {
                for (k, b) in basis.iter().enumerate() {
                    sh[c][k] += f64::from(glow[c]) * b / (drawn * likely + sent * RAY);
                }
            }
        }
        (sh, sky, backs)
    }
}

/// A probe's own shift of the sequence of points drawn on the glowing surfaces, from its
/// place in the list of probes: three numbers from 0 to 1, a SplitMix64 mix of the place
/// (whole numbers alone, the same bits everywhere).
pub(super) fn probe_shift(index: usize) -> [f64; 3] {
    let mut state = index as u64;
    [0, 1, 2].map(|_| {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) as f64 / 18_446_744_073_709_551_616.0
    })
}

/// A point of the sequence moved by `shift`, wrapped back into the unit cube (a
/// Cranley-Patterson rotation: still even, and each probe's own).
fn scrambled(u: [f64; 3], shift: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| (u[k] + shift[k]).fract())
}

/// What one probe gathers in a pass: the scene's light (red, green, blue), the brightness
/// of the sky it sees, and how many of its rays met a back.
pub(super) type Gathered = ([[f64; 4]; 3], [f64; 6], usize);

/// Bakes `scene` by `settings` on `threads` threads: the grid of probes, or why not.
pub fn bake(scene: &Scene, settings: &Settings, threads: usize) -> Result<Baked, String> {
    if scene.triangles.is_empty() {
        return Err("there is no still mesh to bake light round".to_owned());
    }
    let (low, high) = settings.bounds.unwrap_or_else(|| {
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in scene.triangles.iter().flatten() {
            for k in 0..3 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
        (low, high)
    });
    // The whole grid, then each denser box: as many probes as the box holds a spacing
    // apart, the grid's middle at the box's, so a probe falls between the planes a box of
    // whole spacings is made of, never on one.
    let mut frames = vec![(low, high, settings.spacing)];
    frames.extend(settings.boxes.iter().copied());
    let mut grids = Vec::new();
    for (low, high, spacing) in frames {
        let counts = [0, 1, 2].map(|k| ((high[k] - low[k]).max(0.0) / spacing).ceil().max(1.0) as u64);
        if (0..3).any(|k| counts[k] > u64::from(BAKED_SIDE[k])) {
            let [x, y, z] = BAKED_SIDE;
            return Err(format!(
                "a grid of {} by {} by {} probes is more than the {x} by {y} by {z} a bake holds (a web page's 3D pictures are 256 a side): give `spacing` more than {spacing}, or `from` and `to` a smaller box",
                counts[0], counts[1], counts[2]
            ));
        }
        let origin = [0, 1, 2].map(|k| (low[k] + high[k]) / 2.0 - (counts[k] - 1) as f32 * spacing / 2.0);
        grids.push(Grid {
            origin,
            spacing,
            counts: counts.map(|c| c as u32),
            probes: Vec::new(),
            faces: Vec::new(),
        });
    }
    if grids.iter().map(|grid| grid.counts[2]).sum::<u32>() > BAKED_SIDE[2] {
        return Err(format!("the grids are more than {} probes deep along z together: give the boxes a larger `spacing` or less depth", BAKED_SIDE[2]));
    }
    let built = Built::new(scene);
    let tracer = Tracer {
        scene,
        built: &built,
        moving: None,
        directions: spiral(settings.rays.max(4)),
        glows: settings.glows.max(1),
    };
    // Every probe of every grid, one list: its grid, and its place in the world.
    let mut places: Vec<(usize, [f32; 3])> = Vec::new();
    for (g, grid) in grids.iter().enumerate() {
        let [cx, cy, cz] = grid.counts.map(|c| c as usize);
        for i in 0..cx * cy * cz {
            let cell = [i % cx, i / cx % cy, i / (cx * cy)];
            places.push((g, [0, 1, 2].map(|k| grid.origin[k] + cell[k] as f32 * grid.spacing)));
        }
    }
    // The light that is everywhere and the sky's seen from nowhere, each way: what a probe's
    // shares are of.
    let mut whole = [0.0f64; 6];
    for d in &tracer.directions {
        let dir = d.map(|v| v as f32);
        let bright = f64::from(tracer.away(dir));
        whole.iter_mut().zip(facing(dir)).for_each(|(s, f)| *s += bright * f);
    }
    // What each probe sees, once, of the still meshes: every pass's grid is read with it.
    if settings.visibility {
        super::seen::trace(&tracer, &mut grids, &places, threads);
    }
    let total = places.len();
    let mut open = vec![true; total];
    let mut before: Option<Baked> = None;
    // A pass for what each probe sees of the sky, then one a bounce.
    for pass in 0..=settings.bounces.max(1) {
        let none = ([[0.0; 4]; 3], [0.0; 6], 0);
        let done: Mutex<Vec<Gathered>> = Mutex::new(vec![none; total]);
        let taken = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..threads.max(1) {
                scope.spawn(|| loop {
                    let from = taken.fetch_add(CHUNK, Ordering::Relaxed);
                    if from >= total {
                        break;
                    }
                    let to = (from + CHUNK).min(total);
                    let made: Vec<_> = places[from..to]
                        .iter()
                        .enumerate()
                        .map(|(k, (_, at))| tracer.probe(from + k, *at, before.as_ref()))
                        .collect();
                    let mut done = done.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                    done[from..to].copy_from_slice(&made);
                });
            }
        });
        let done = done.into_inner().unwrap_or_else(|poisoned| poisoned.into_inner());
        if pass == 0 {
            let rays = tracer.directions.len() as f64;
            open = done.iter().map(|(_, _, backs)| (*backs as f64) < rays * CLOSED).collect();
            super::seen::blind(&mut grids, &open);
        }
        // Irradiance divided by pi: the constant band times 1, the linear ones times 2/3; the
        // basis is named y, z, x and the grid reads x, y, z.
        let probes = done.iter().zip(&open).map(|((sh, sky, _), open)| Probe {
            sh: sh.map(convolved),
            sky: shares(sky, &whole),
            open: *open,
        });
        let mut made = grids.clone();
        for ((g, _), probe) in places.iter().zip(probes) {
            made[*g].probes.push(probe);
        }
        for grid in &mut made {
            fill_closed(&mut grid.probes, grid.counts);
        }
        let unmade = match settings.visibility {
            // Each probe's map of what it sees is 10 by 10 texels after the grids, in a texture
            // at most 256 a side: about 50 by 50 probes across at any height.
            true => "with `visibility` the grids' probes and what each sees are more than a texture of 256 a side holds: give `spacing` more, or `from` and `to` a smaller box",
            false => "the grids could not be made",
        };
        before = Some(Baked::new(made).ok_or(unmade)?);
    }
    let baked = before.ok_or_else(|| "nothing was baked".to_owned())?;
    // The reflection probes, lit by the grid as it is now.
    let places = super::reflect::places(&settings.reflections, (low, high), &settings.boxes);
    if places.is_empty() {
        return Ok(baked);
    }
    let reflections = super::reflect::capture(&tracer, &baked, &places, threads);
    Baked::with_reflections(baked.grids, reflections)
        .ok_or_else(|| "a reflection probe's box is empty: give each `to` more than its `from`".to_owned())
}

/// Spherical harmonics of radiance as irradiance divided by pi, `[a, bx, by, bz]`: the
/// constant band times 1, the linear ones times 2/3, the basis (named y, z, x) read x, y, z.
pub(super) fn convolved(c: [f64; 4]) -> [f32; 4] {
    [c[0] * Y0, c[3] * Y1 * 2.0 / 3.0, c[1] * Y1 * 2.0 / 3.0, c[2] * Y1 * 2.0 / 3.0].map(|v| v as f32)
}

/// How much a ray along `dir` counts for a surface facing +x, -x, +y, -y, +z and -z: the
/// cosine, 0 behind it.
pub(super) fn facing(dir: [f32; 3]) -> [f64; 6] {
    let d = dir.map(f64::from);
    [d[0], -d[0], d[1], -d[1], d[2], -d[2]].map(|v| v.max(0.0))
}

/// What a probe sees of the light that is everywhere and the sky's each way, over the same
/// with nothing in the way (`whole`), held to 0 to 1 (all of it where there is none); as
/// [`Probe::sky`] holds it.
pub(super) fn shares(seen: &[f64; 6], whole: &[f64; 6]) -> [f32; 8] {
    let mut out = [0.0f32; 8];
    for k in 0..6 {
        out[k] = if whole[k] > 0.0 { (seen[k] / whole[k]).clamp(0.0, 1.0) as f32 } else { 1.0 };
    }
    out
}

/// How many times the closed probes are filled outwards from the open ones: a probe this many
/// steps from the nearest open one still takes their light.
const FILLS: usize = 4;

/// Gives each closed probe (inside a wall, under the ground) the mean of its neighbours that
/// are open or were filled, a step at a time ([`FILLS`]), so the card's filter, which mixes
/// the eight probes round a point as they are, mixes lit probes only near a wall.
pub(super) fn fill_closed(probes: &mut [Probe], [cx, cy, cz]: [u32; 3]) {
    let index = |x: i64, y: i64, z: i64| (x + i64::from(cx) * (y + i64::from(cy) * z)) as usize;
    let mut known: Vec<bool> = probes.iter().map(|probe| probe.open).collect();
    for _ in 0..FILLS {
        let filled: Vec<(usize, Probe)> = (0..probes.len())
            .filter(|&i| !known[i])
            .filter_map(|i| {
                let (x, y, z) = (
                    (i % cx as usize) as i64,
                    (i / cx as usize % cy as usize) as i64,
                    (i / (cx * cy) as usize) as i64,
                );
                let mut sum = [[0.0f64; 4]; 3];
                let mut sky = [0.0f64; 8];
                let mut n = 0;
                for dz in -1..=1 {
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            let (a, b, c) = (x + dx, y + dy, z + dz);
                            if a < 0
                                || b < 0
                                || c < 0
                                || a >= i64::from(cx)
                                || b >= i64::from(cy)
                                || c >= i64::from(cz)
                            {
                                continue;
                            }
                            let at = index(a, b, c);
                            if known[at] {
                                n += 1;
                                let other = &probes[at];
                                for (s, o) in sum.iter_mut().zip(&other.sh) {
                                    (0..4).for_each(|k| s[k] += f64::from(o[k]));
                                }
                                sky.iter_mut().zip(other.sky).for_each(|(s, o)| *s += f64::from(o));
                            }
                        }
                    }
                }
                let mean = |v: f64| (v / f64::from(n)) as f32;
                let probe = Probe { sh: sum.map(|s| s.map(mean)), sky: sky.map(mean), open: false };
                (n > 0).then_some((i, probe))
            })
            .collect();
        if filled.is_empty() {
            break;
        }
        for (i, probe) in filled {
            probes[i] = probe;
            known[i] = true;
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// No light that is everywhere: the scene's own light alone.
    const AMBIENT: [f32; 3] = [0.0; 3];

    /// What a surface at `at` facing `n` is lit by, for a scene whose only sky is `ambient`:
    /// the scene's light and the ambient light times the share the grid sees of it.
    fn lit(baked: &Baked, ambient: [f32; 3], at: [f32; 3], n: [f32; 3]) -> [f32; 3] {
        let (scene, share) = baked.light(at, n);
        [0, 1, 2].map(|c| scene[c] + ambient[c] * share)
    }
    use crate::bake::{Reflections, Surface};

    /// A closed box of 4 by 3 by 4 metres, its faces turned in, a red wall at -x, a
    /// glowing panel on the ceiling, and nothing else lighting it.
    pub(in crate::bake) fn room() -> Scene {
        let mut scene = Scene::default();
        let quad = |scene: &mut Scene, a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3], s: u32| {
            scene.triangles.push([a, b, c]);
            scene.triangles.push([a, c, d]);
            scene.surface_of.extend([s, s]);
            scene.uvs.extend([[[0.0; 2]; 3]; 2]);
        };
        scene.surfaces = vec![
            Surface { albedo: [0.7; 3], ..Surface::default() },
            Surface { albedo: [0.8, 0.05, 0.05], ..Surface::default() },
            Surface { albedo: [0.7; 3], glow: [4.0; 3], double_sided: true },
        ];
        let (l, h) = ([-2.0, 0.0, -2.0], [2.0, 3.0, 2.0]);
        // Floor (facing up), ceiling (down), walls facing in.
        quad(&mut scene, [l[0], l[1], l[2]], [l[0], l[1], h[2]], [h[0], l[1], h[2]], [h[0], l[1], l[2]], 0);
        quad(&mut scene, [l[0], h[1], l[2]], [h[0], h[1], l[2]], [h[0], h[1], h[2]], [l[0], h[1], h[2]], 0);
        quad(&mut scene, [l[0], l[1], l[2]], [l[0], h[1], l[2]], [l[0], h[1], h[2]], [l[0], l[1], h[2]], 1);
        quad(&mut scene, [h[0], l[1], l[2]], [h[0], l[1], h[2]], [h[0], h[1], h[2]], [h[0], h[1], l[2]], 0);
        quad(&mut scene, [l[0], l[1], l[2]], [h[0], l[1], l[2]], [h[0], h[1], l[2]], [l[0], h[1], l[2]], 0);
        quad(&mut scene, [l[0], l[1], h[2]], [l[0], h[1], h[2]], [h[0], h[1], h[2]], [h[0], l[1], h[2]], 0);
        // The panel, just under the ceiling.
        let y = 2.95;
        quad(&mut scene, [-0.5, y, -0.5], [0.5, y, -0.5], [0.5, y, 0.5], [-0.5, y, 0.5], 2);
        scene
    }

    pub(in crate::bake) fn settings() -> Settings {
        Settings {
            spacing: 1.0,
            rays: 64,
            glows: 64,
            bounces: 2,
            bounds: Some(([-2.5, -0.5, -2.5], [2.5, 3.5, 2.5])),
            boxes: Vec::new(),
            reflections: Reflections::None,
            visibility: false,
        }
    }

    #[test]
    fn the_same_scene_bakes_the_same_bytes_on_any_number_of_threads() {
        let one = bake(&room(), &settings(), 1).unwrap();
        let four = bake(&room(), &settings(), 4).unwrap();
        assert_eq!(one.to_bytes(), four.to_bytes());
        assert_eq!(one.grids[0].counts, [5, 4, 5]);
        // And with many glowing triangles, each probe going its own way down their tree.
        let lamps = lamps(0.001);
        let lit = Settings { bounds: Some(([-1.0, -1.0, -1.0], [1.0, 1.0, 1.0])), ..settings() };
        assert_eq!(bake(&lamps, &lit, 1).unwrap().to_bytes(), bake(&lamps, &lit, 3).unwrap().to_bytes());
    }

    /// A reflection probe in the middle of the room: looking at the red wall (-x) it sees red,
    /// across the room the white wall the panel lights, and the same bytes on any threads.
    #[test]
    fn a_reflection_probe_sees_the_red_wall_and_the_room_it_stands_in() {
        let placed = vec![([0.0, 1.5, 0.0], [-2.0, 0.0, -2.0], [2.0, 3.0, 2.0])];
        let settings = Settings { reflections: Reflections::Placed(placed), ..settings() };
        let baked = bake(&room(), &settings, 2).unwrap();
        assert_eq!(baked.reflections.len(), 1);
        let (red, shown) = baked.reflected([0.0, 1.5, 0.0], [-1.0, 0.0, 0.0], 0.0);
        let (white, _) = baked.reflected([0.0, 1.5, 0.0], [1.0, 0.0, 0.0], 0.0);
        assert_eq!(shown, 1.0);
        assert!(red[0] > 4.0 * red[1] && white[1] > 0.5 * white[0] && white[1] > 0.01, "{red:?} {white:?}");
        assert_eq!(bake(&room(), &settings, 1).unwrap().to_bytes(), baked.to_bytes());
    }

    /// A square `side` across at `at`, facing the way `n` (one of the axes) says, as two
    /// triangles of surface `s`.
    fn square(scene: &mut Scene, at: [f32; 3], n: usize, facing: f32, side: f32, s: u32) {
        let (u, v) = ((n + 1) % 3, (n + 2) % 3);
        let corner = |a: f32, b: f32| {
            let mut p = at;
            p[u] += a * side / 2.0;
            p[v] += b * side / 2.0;
            p
        };
        let (a, b, c, d) = (corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0));
        // (u x v) is the axis n: anticlockwise faces it, clockwise faces away.
        if facing > 0.0 {
            quad(scene, [a, b, c, d], s);
        } else {
            quad(scene, [a, d, c, b], s);
        }
    }

    /// A tiny bright square (a tenth of a metre, glowing 100) a metre from the origin,
    /// facing it, and a great dim one (400 metres, glowing `dim`) 200 metres off the other
    /// way, facing it too, in 64 pieces: 130 glowing triangles in all.
    fn lamps(dim: f32) -> Scene {
        let mut scene = Scene {
            surfaces: vec![
                Surface { glow: [100.0; 3], ..Surface::default() },
                Surface { glow: [dim; 3], ..Surface::default() },
            ],
            ..Scene::default()
        };
        square(&mut scene, [0.0, 0.0, 1.0], 2, -1.0, 0.1, 0);
        for i in 0..8 {
            for j in 0..8 {
                let at = [-175.0 + 50.0 * i as f32, -175.0 + 50.0 * j as f32, -200.0];
                square(&mut scene, at, 2, 1.0, 50.0, 1);
            }
        }
        scene
    }

    /// A small bright glow beside a probe lights it at a modest count of points although a
    /// great dim one far off gives 160 times its light in all: drawn by light alone, its
    /// 64 points would fall on the tiny one 0.4 times on the mean (none, or one worth 2.5
    /// times the whole), and the probe was lit 0 or 2.5 times what it is.
    #[test]
    fn a_small_bright_glow_beside_a_probe_lights_it_beside_a_great_dim_one_far_off() {
        let scene = lamps(0.001);
        let one = Settings {
            spacing: 1.0,
            rays: 64,
            glows: 64,
            bounces: 1,
            bounds: Some(([0.0; 3], [0.0; 3])),
            boxes: Vec::new(),
            reflections: Reflections::None,
            visibility: false,
        };
        let baked = bake(&scene, &one, 1).unwrap();
        assert_eq!(baked.grids[0].probes.len(), 1);
        // The solid angle of a square 2a across seen square on from d is 4 asin(a^2 / (a^2 + d^2)),
        // and the probe's constant band is Y0 times the radiance over it, times Y0 again.
        let solid = |a: f64, d: f64| 4.0 * (a * a / (a * a + d * d)).asin();
        let seen = 100.0 * solid(0.05, 1.0) + 0.001 * solid(200.0, 200.0);
        let want = Y0 * Y0 * seen;
        let got = f64::from(baked.grids[0].probes[0].sh[0][0]);
        assert!((got - want).abs() < 0.05 * want, "{got} against {want}");
    }

    #[test]
    fn a_glowing_panel_lights_the_room_and_the_red_wall_tints_what_faces_it() {
        let baked = bake(&room(), &settings(), 2).unwrap();
        let floor = lit(&baked, AMBIENT, [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert!(floor[1] > 0.08, "the panel lights the floor: {floor:?}");
        let facing_red = lit(&baked, AMBIENT, [0.0, 1.5, 0.0], [-1.0, 0.0, 0.0]);
        let facing_away = lit(&baked, AMBIENT, [0.0, 1.5, 0.0], [1.0, 0.0, 0.0]);
        let warmth = |c: [f32; 3]| c[0] / c[1].max(1e-6);
        assert!(warmth(facing_red) > warmth(facing_away) * 1.05, "{facing_red:?} {facing_away:?}");
    }

    #[test]
    fn open_air_bakes_to_the_light_that_is_everywhere_and_half_of_it_by_a_floor() {
        // One small triangle far off: every probe sees the open air on every side.
        let mut scene = Scene { ambient: [0.3, 0.2, 0.1], ..Scene::default() };
        scene.triangles.push([[100.0, 0.0, 100.0], [101.0, 0.0, 100.0], [100.0, 0.0, 101.0]]);
        scene.surface_of.push(0);
        scene.uvs.push([[0.0; 2]; 3]);
        scene.surfaces.push(Surface::default());
        let open = Settings {
            spacing: 1.0,
            rays: 256,
            glows: 256,
            bounces: 1,
            bounds: Some(([0.0; 3], [1.0; 3])),
            boxes: Vec::new(),
            reflections: Reflections::None,
            visibility: false,
        };
        let baked = bake(&scene, &open, 1).unwrap();
        for n in [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]] {
            let got = lit(&baked, scene.ambient, [0.5; 3], n);
            assert!(
                (0..3).all(|c| (got[c] - scene.ambient[c]).abs() < 0.01 * scene.ambient[c] + 1e-4),
                "{got:?}"
            );
        }
        // A black floor under the probes takes the lower half of the sky: a surface facing
        // up keeps all of it, one facing sideways half, as the cosine says.
        let (l, h) = (-500.0, 500.0);
        scene.triangles = vec![
            [[l, -0.01, l], [l, -0.01, h], [h, -0.01, h]],
            [[l, -0.01, l], [h, -0.01, h], [h, -0.01, l]],
        ];
        scene.surface_of = vec![0, 0];
        scene.uvs = vec![[[0.0; 2]; 3]; 2];
        let baked = bake(&scene, &open, 1).unwrap();
        let up = lit(&baked, scene.ambient, [0.5, 0.5, 0.5], [0.0, 1.0, 0.0]);
        let side = lit(&baked, scene.ambient, [0.5, 0.5, 0.5], [1.0, 0.0, 0.0]);
        // The sky over a floor is L (1 + cos) / 2, which first-order harmonics hold exactly.
        assert!((up[0] - 0.3).abs() < 0.01 && (side[0] - 0.15).abs() < 0.01, "{up:?} {side:?}");
    }

    #[test]
    fn a_room_whose_walls_all_glow_lights_a_point_in_it_as_their_glow() {
        // Every face of the closed room glows 1 and gives nothing back: a point anywhere in
        // it sees 1 every way, which the points drawn on the glow must add up to.
        let mut scene = room();
        scene.triangles.truncate(12);
        scene.surface_of.truncate(12);
        scene.uvs.truncate(12);
        scene.surfaces = vec![Surface { glow: [1.0; 3], ..Surface::default() }];
        scene.surface_of.iter_mut().for_each(|s| *s = 0);
        let open = Settings {
            spacing: 1.0,
            rays: 1024,
            glows: 1024,
            bounces: 1,
            bounds: Some(([-1.0, 1.0, -1.0], [1.0, 2.0, 1.0])),
            boxes: Vec::new(),
            reflections: Reflections::None,
            visibility: false,
        };
        let baked = bake(&scene, &open, 2).unwrap();
        for n in [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]] {
            let got = lit(&baked, AMBIENT, [0.0, 1.5, 0.0], n);
            assert!((got[0] - 1.0).abs() < 0.05, "{n:?} {got:?}");
        }
    }

    #[test]
    fn a_denser_box_bakes_its_own_grid_inside_the_whole_and_agrees_with_it() {
        // One bounce: what a probe gathers then depends on nothing but where it stands.
        let mut settings = Settings { bounces: 1, ..settings() };
        settings.boxes = vec![([-2.0, 0.0, -2.0], [2.0, 3.0, 2.0], 0.25)];
        let baked = bake(&room(), &settings, 2).unwrap();
        assert_eq!((baked.grids.len(), baked.grids[1].counts), (2, [16, 12, 16]));
        // Inside the box the denser grid lights a point as a whole grid that dense does.
        let dense = Settings { spacing: 0.25, bounces: 1, ..self::settings() };
        let dense = bake(&room(), &dense, 2).unwrap();
        let at = [0.1, 1.6, -0.2];
        let (fine, whole) =
            (lit(&baked, AMBIENT, at, [0.0, 1.0, 0.0]), lit(&dense, AMBIENT, at, [0.0, 1.0, 0.0]));
        assert!((fine[1] - whole[1]).abs() < 0.01 * whole[1], "{fine:?} {whole:?}");
    }

    #[test]
    fn a_bake_s_key_holds_its_code_and_not_its_tests() {
        let key = Settings::default().key_text();
        assert!(key.contains("code sha256:"), "{key}");
        assert!(!crate::bake::code().contains("mod tests"), "the tests are left out of the code");
        assert_eq!(crate::bake::without_tests("a\n#[cfg(test)]\nmod tests {}"), "a");
        assert!(
            crate::bake::code().contains("pub fn without_tests"),
            "the code after a mention of tests is kept"
        );
    }

    /// One face of `scene` as two triangles of surface `s`, its front (anticlockwise) the
    /// side `(b - a) x (c - a)` points to.
    fn quad(scene: &mut Scene, [a, b, c, d]: [[f32; 3]; 4], s: u32) {
        scene.triangles.extend([[a, b, c], [a, c, d]]);
        scene.surface_of.extend([s, s]);
        scene.uvs.extend([[[0.0; 2]; 3]; 2]);
    }

    fn grid(from: [f32; 3], to: [f32; 3], spacing: f32, rays: u32, bounces: u32) -> Settings {
        Settings {
            spacing,
            rays,
            glows: rays,
            bounces,
            bounds: Some((from, to)),
            boxes: Vec::new(),
            reflections: Reflections::None,
            visibility: false,
        }
    }

    /// A wall at x = 0 facing +x, albedo 0.8, lit by a sun at 45 degrees, over a black floor:
    /// from the floor at its foot the wall fills a quarter of the sphere, which is half of what
    /// a floor sees (its form factor), so the floor is lit 0.5 * 0.8 * cos 45 = 0.283.
    #[test]
    fn a_sunlit_wall_lights_the_floor_at_its_foot_by_its_form_factor() {
        let big = 200.0;
        let mut scene = Scene {
            sun: ([-std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2, 0.0], [1.0; 3]),
            ..Scene::default()
        };
        scene.surfaces = vec![Surface { albedo: [0.8; 3], ..Surface::default() }, Surface::default()];
        quad(&mut scene, [[0.0, 0.0, -big], [0.0, big, -big], [0.0, big, big], [0.0, 0.0, big]], 0);
        quad(&mut scene, [[0.0, -0.01, -big], [0.0, -0.01, big], [big, -0.01, big], [big, -0.01, -big]], 1);
        let baked = bake(&scene, &grid([0.5, 0.0, -1.0], [2.5, 2.0, 1.0], 0.5, 1024, 2), 4).unwrap();
        let want = 0.5 * 0.8 * std::f32::consts::FRAC_1_SQRT_2;
        for x in [0.5, 1.0, 2.0] {
            let floor = lit(&baked, AMBIENT, [x, 0.0, 0.0], [0.0, 1.0, 0.0])[0];
            assert!((floor - want).abs() < 0.1 * want, "at {x}: {floor} against {want}");
        }
    }

    /// The white furnace of bounces: a closed room whose every face glows 1 and gives back
    /// half of what reaches it is lit 1, then 1.5, 1.75 and on to 2 as the bounces add up,
    /// in its middle and by a corner alike.
    #[test]
    fn light_bounced_round_a_closed_room_adds_up_as_a_geometric_series() {
        let mut scene = room();
        scene.triangles.truncate(12);
        scene.surface_of.truncate(12);
        scene.uvs.truncate(12);
        scene.surfaces = vec![Surface { albedo: [0.5; 3], glow: [1.0; 3], ..Surface::default() }];
        scene.surface_of.iter_mut().for_each(|s| *s = 0);
        for bounces in [1, 2, 3, 8] {
            let baked =
                bake(&scene, &grid([-2.0, 0.0, -2.0], [2.0, 3.0, 2.0], 0.5, 1024, bounces), 4).unwrap();
            let want = 2.0 * (1.0 - 0.5f32.powi(bounces as i32));
            for (at, n) in [([0.0, 1.5, 0.0], [0.0, 1.0, 0.0]), ([1.5, 0.5, 1.5], [1.0, 0.0, 0.0])] {
                let got = lit(&baked, AMBIENT, at, n)[0];
                assert!(
                    (got - want).abs() < 0.03 * want,
                    "{bounces} bounces at {at:?}: {got} against {want}"
                );
            }
        }
    }

    /// The room lit by its panel alone (4, a square metre, facing down), every face giving
    /// back 0.7: what arrives on its 80 square metres of faces is what the panel sends (4)
    /// and 0.7 of all that arrives, so 4 / (80 * 0.3) on the mean, once the bounces are
    /// enough (0.7 to the 16th is 0.3%): no light is lost from one bounce to the next.
    #[test]
    fn a_room_lit_by_one_panel_keeps_all_its_light() {
        let mut scene = room();
        scene.surfaces[1].albedo = [0.7; 3];
        scene.surfaces[2].double_sided = false;
        let baked = bake(&scene, &grid([-2.0, 0.0, -2.0], [2.0, 3.0, 2.0], 0.5, 1024, 16), 4).unwrap();
        let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
            ([0.0, 1.0, 0.0], [0.0, 0.01, 0.0], [4.0, 0.0, 4.0]),
            ([0.0, -1.0, 0.0], [0.0, 2.99, 0.0], [4.0, 0.0, 4.0]),
            ([1.0, 0.0, 0.0], [-1.99, 1.5, 0.0], [0.0, 3.0, 4.0]),
            ([-1.0, 0.0, 0.0], [1.99, 1.5, 0.0], [0.0, 3.0, 4.0]),
            ([0.0, 0.0, 1.0], [0.0, 1.5, -1.99], [4.0, 3.0, 0.0]),
            ([0.0, 0.0, -1.0], [0.0, 1.5, 1.99], [4.0, 3.0, 0.0]),
        ];
        let (mut sum, mut area, steps) = (0.0f64, 0.0f64, 20);
        for (n, middle, size) in faces {
            let a = f64::from(size.iter().filter(|v| **v > 0.0).product::<f32>());
            let mut e = 0.0f64;
            for i in 0..steps {
                for j in 0..steps {
                    let [u, v] = [i, j].map(|t| (t as f32 + 0.5) / steps as f32 - 0.5);
                    let along = match size {
                        [0.0, _, _] => [0.0, u, v],
                        [_, 0.0, _] => [u, 0.0, v],
                        _ => [u, v, 0.0],
                    };
                    let at = [0, 1, 2].map(|k| middle[k] + along[k] * size[k]);
                    e += f64::from(lit(&baked, AMBIENT, at, n)[0]);
                }
            }
            sum += e / f64::from(steps * steps) * a;
            area += a;
        }
        let (mean, want) = (sum / area, 4.0 / (80.0 * 0.3));
        assert!((mean - want).abs() < 0.1 * want, "{mean} against {want}");
    }

    /// A street canyon `w` wide between black walls `h` high, long along z, under a sky of 1
    /// everywhere: the middle of its floor sees the strip of sky over it, whose form factor is
    /// the sine of its half-angle, (w / 2) / sqrt(h^2 + (w / 2)^2), not more for the street
    /// being open along its length.
    #[test]
    fn a_street_canyon_floor_sees_the_sky_its_form_factor_gives() {
        for (w, h) in [(2.0f32, 2.0f32), (2.0, 4.0), (4.0, 2.0), (10.0, 15.0)] {
            let mut scene = Scene { ambient: [1.0; 3], ..Scene::default() };
            scene.surfaces = vec![Surface::default()];
            let (x, l) = (w / 2.0, 200.0);
            quad(&mut scene, [[-x, 0.0, -l], [-x, h, -l], [-x, h, l], [-x, 0.0, l]], 0);
            quad(&mut scene, [[x, 0.0, -l], [x, 0.0, l], [x, h, l], [x, h, -l]], 0);
            quad(&mut scene, [[-x, -0.01, -l], [-x, -0.01, l], [x, -0.01, l], [x, -0.01, -l]], 0);
            let s = w / 8.0;
            let baked = bake(&scene, &grid([-x, 0.0, -s], [x, h, s], s, 1024, 1), 4).unwrap();
            let (_, share) = baked.light([0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
            let want = x / (h * h + x * x).sqrt();
            assert!((share - want).abs() < 0.1 * want, "{w} by {h}: {share} against {want}");
        }
    }

    /// Each bounce adds light and less than the one before: a grey canyon under a sky of 1,
    /// its floor lit by the sky it sees and by what the walls give back of theirs. (The
    /// first pass once took the surfaces its rays met as seeing the whole sky, which a
    /// second bounce then took back: three bounces were darker than two.)
    #[test]
    fn each_bounce_adds_less_than_the_one_before() {
        let mut scene = Scene { ambient: [1.0; 3], ..Scene::default() };
        scene.surfaces = vec![Surface { albedo: [0.5; 3], ..Surface::default() }];
        let (x, h, l) = (1.0f32, 2.0f32, 200.0f32);
        quad(&mut scene, [[-x, 0.0, -l], [-x, h, -l], [-x, h, l], [-x, 0.0, l]], 0);
        quad(&mut scene, [[x, 0.0, -l], [x, 0.0, l], [x, h, l], [x, h, -l]], 0);
        quad(&mut scene, [[-x, -0.01, -l], [-x, -0.01, l], [x, -0.01, l], [x, -0.01, -l]], 0);
        let floor: Vec<f32> = (1..=4)
            .map(|bounces| {
                let baked = bake(&scene, &grid([-x, 0.0, -0.5], [x, h, 0.5], 0.25, 512, bounces), 4).unwrap();
                lit(&baked, [1.0; 3], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0])[0]
            })
            .collect();
        let added: Vec<f32> = floor.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(added.iter().all(|a| *a >= 0.0), "{floor:?}");
        assert!(added.windows(2).all(|a| a[1] <= a[0]), "{floor:?}");
    }
}
