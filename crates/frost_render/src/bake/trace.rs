//! The bake's passes: rays from every probe, gathered into spherical harmonics.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use frost_gfx::{Baked, Grid, Probe, BAKED_SIDE};

use super::bvh::{cross, dot, Bvh};
use super::glow::{sequence, showing, Glowing};
use super::land::{Kind, Land};
use super::{short_of, Scene, Settings, Surface};

/// The bake's own version: in every cache key, raised whenever what it makes of a scene
/// changes.
pub(super) const VERSION: u32 = 7;

/// Probes a worker takes at once.
const CHUNK: usize = 64;
/// How far off a surface a ray from it starts, in metres.
pub(super) const LIFT: f32 = 0.002;
/// The same over land of kilometres, whose heights are held to a few millimetres.
pub(super) const LAND_LIFT: f32 = 0.02;
/// How deep in leaves a ray that is no probe's meets one: half the light has by there.
pub(super) const MIDST: f32 = 0.7;
/// How deep in leaves light is taken to have gone out.
const SHADE: f32 = 5.0;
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
    /// It is among leaves, which are lit from every side (`land.rs`).
    leaves: bool,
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
    /// The ground, in a world with one.
    fn land(&self) -> Option<&Land> {
        self.scene.outdoors.as_ref()?.land.as_ref()
    }

    /// The light that is everywhere and the sky's seen from nowhere, each way: what a probe's
    /// shares are of.
    pub(super) fn whole(&self) -> [f64; 6] {
        let mut whole = [0.0f64; 6];
        for d in &self.directions {
            let dir = d.map(|v| v as f32);
            let bright = f64::from(self.away(dir));
            whole.iter_mut().zip(facing(dir)).for_each(|(s, f)| *s += bright * f);
        }
        whole
    }

    /// What a ray from `at` along `dir` meets first within `most`: a still mesh, a moving
    /// one, what stands on the ground, or the ground or the leaves over it where it has gone
    /// `stop` deep into them.
    pub(super) fn cast(&self, at: [f32; 3], dir: [f32; 3], most: f32, stop: f32) -> Option<Hit> {
        let hit = self.meet(at, dir, most, false);
        let Some(land) = self.land() else { return hit };
        let met = land.march(at, dir, hit.map_or(most, |hit| hit.t), stop);
        let Some(kind) = met.met else { return hit };
        let leaves = kind == Kind::Leaves;
        Some(Hit {
            t: met.t,
            front: true,
            normal: met.normal,
            surface: Surface { albedo: met.colour, glow: [0.0; 3], double_sided: leaves },
            triangle: None,
            leaves,
        })
    }

    /// What a ray meets first of all but the ground and its leaves; any it meets when `any`.
    fn meet(&self, at: [f32; 3], dir: [f32; 3], most: f32, any: bool) -> Option<Hit> {
        let scene = self.scene;
        let still = self.built.tree.cast(at, dir, most, any).map(|met| Hit {
            t: met.t,
            front: met.front,
            normal: self.built.normals[met.triangle as usize],
            surface: scene.surfaces[scene.surface_of[met.triangle as usize] as usize],
            triangle: Some(met.triangle),
            leaves: false,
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
                leaves: false,
            })
        });
        let hit = moved.or(still);
        let Some(outdoors) = scene.outdoors.as_ref().filter(|_| !any || hit.is_none()) else { return hit };
        let stood = outdoors.stand(at, dir, hit.map_or(most, |hit| hit.t), any).map(|met| Hit {
            t: met.t,
            front: met.front,
            normal: met.normal,
            surface: Surface { albedo: met.colour, glow: [0.0; 3], double_sided: met.both },
            triangle: None,
            leaves: false,
        });
        stood.or(hit)
    }

    /// How much of the light that comes from `most` along `dir` reaches `at`: all of it where
    /// nothing stands between, none past a surface, and what a wood's leaves let through.
    fn clear(&self, at: [f32; 3], dir: [f32; 3], most: f32) -> f32 {
        if self.meet(at, dir, most, true).is_some() {
            return 0.0;
        }
        let Some(land) = self.land() else { return 1.0 };
        match land.march(at, dir, most, SHADE) {
            met if met.met.is_some() => 0.0,
            met => (-met.depth).exp(),
        }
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
        if cosine <= 0.0 {
            return None;
        }
        let through = self.clear(from, towards, distance - LIFT * 2.0);
        if through <= 0.0 {
            return None;
        }
        let d = f64::from(distance);
        Some((towards, surface.glow.map(|c| c * through), drawn.density * d * d / f64::from(cosine)))
    }

    /// The light of the sun and the lights that reaches a surface at `at` facing `n`, as
    /// the lit pass adds their diffuse part (each light's colour times its falloff, its
    /// cone and the cosine, with no division by pi), each only where nothing stands between,
    /// but for what is as near a lamp as its bulb (`short_of`).
    /// The glowing surfaces' light reaches it through the grid of the pass before, as the
    /// sky's does.
    /// Among `leaves` a leaf is turned any way: half the light on it whichever way it comes.
    fn direct(&self, at: [f32; 3], n: [f32; 3], leaves: bool) -> [f32; 3] {
        let lift = if self.scene.outdoors.is_some() { LAND_LIFT } else { LIFT };
        let from = if leaves { at } else { [0, 1, 2].map(|k| at[k] + n[k] * lift) };
        let mut sum = [0.0f32; 3];
        let (shines, color) = self.scene.sun;
        let towards = shines.map(|v| -v);
        let facing = if leaves { 0.5 } else { dot(n, towards) };
        if facing > 0.0 && color != [0.0; 3] {
            let facing = facing * self.clear(from, towards, f32::MAX);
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
            let facing = if leaves { 0.5 } else { dot(n, from_lamp) };
            if facing <= 0.0 {
                continue;
            }
            let mut strength = fade * fade * facing;
            if let Some((aim, inner, outer)) = lamp.cone {
                let x = -dot(from_lamp, aim);
                let t = ((x - outer) / (inner - outer)).clamp(0.0, 1.0);
                strength *= t * t * (3.0 - 2.0 * t);
            }
            if strength <= 0.0 {
                continue;
            }
            strength *= self.clear(from, from_lamp, distance - short_of(lamp));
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
        let mut reaching = self.direct(point, n, hit.leaves);
        let (bounced, share) = before.light(point, n);
        let open = self.everywhere(n);
        (0..3).for_each(|c| reaching[c] += bounced[c] + open[c] * share);
        // Leaves take in the light of both their sides, so they give back half as much at most.
        let most = if hit.leaves { ALBEDO / 2.0 } else { ALBEDO };
        [0, 1, 2].map(|c| hit.surface.albedo[c].min(most) * reaching[c])
    }

    /// The light that comes to `at` along `-dir`, from what a ray along `dir` meets: the sky
    /// where it meets nothing, the back of a face as nothing, else what the surface gives back
    /// (`given_back`) and its glow. A reflection probe's texel (`reflect.rs`).
    pub(super) fn radiance(&self, at: [f32; 3], dir: [f32; 3], before: &Baked) -> [f32; 3] {
        match self.cast(at, dir, f32::MAX, MIDST) {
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
        let outdoors = self.scene.outdoors.is_some();
        let fringe = self.scene.outdoors.as_ref().map_or(0.0, |outdoors| outdoors.fringe(at));
        let rays = self.directions.len() as u32;
        let weight = 4.0 * std::f64::consts::PI / f64::from(rays);
        let (sent, drawn) = (f64::from(rays), f64::from(self.glows));
        for (r, d) in self.directions.iter().enumerate() {
            let dir = d.map(|v| v as f32);
            let basis = [Y0, Y1 * f64::from(dir[1]), Y1 * f64::from(dir[2]), Y1 * f64::from(dir[0])];
            let light = match self.cast(at, dir, f32::MAX, stop(r) + fringe) {
                None => {
                    let bright = f64::from(self.away(dir));
                    sky.iter_mut().zip(facing(dir)).for_each(|(s, f)| *s += bright * f);
                    backs -= i32::from(outdoors);
                    [0.0; 3]
                }
                Some(hit) => {
                    let turned = !hit.front && !hit.surface.double_sided;
                    if turned || outdoors && !hit.front {
                        backs += 3;
                    }
                    if turned {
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
        if fringe > 0.0 {
            // What lights a leaf: a leaf lets through about as much as it gives back, so it
            // shows the light on its back beside that on its front, whichever way it faces.
            sh = sh.map(|[all, ..]| [2.0 * all, 0.0, 0.0, 0.0]);
            for way in sky.as_chunks_mut::<2>().0 {
                *way = [way[0] + way[1]; 2];
            }
        }
        (sh, sky, backs)
    }

    /// Whether a probe that gathered `backs` is inside a wall: a quarter of its rays met the
    /// backs of faces. Outdoors a house is a shell with its roof's boards, its floor and its
    /// timbers turned in, and its model often says that both sides of its walls show: a quarter of
    /// those that met any back or the sky, and a sixteenth of all.
    pub(super) fn inside(&self, backs: i32) -> bool {
        let rays = self.directions.len() as i32;
        let least = if self.scene.outdoors.is_some() { 16 } else { 4 };
        backs * least >= rays * 3
    }
}

/// How deep in leaves a probe's ray `r` goes before it meets one: the depths of all its rays
/// together are those of light, which a depth of one thins to a third. The same for every
/// probe, as the rays are, so that what noise they leave draws no blotches.
pub(super) fn stop(r: usize) -> f32 {
    // The turns of the golden ratio's cube root's kin are not the spiral's.
    let u = (r as f64 * 0.754_877_666_246_693 + 0.5).fract();
    -(1.0 - u).ln() as f32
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
/// of the sky it sees, and three for each ray that met a back less, outdoors, one for each that
/// met nothing ([`Tracer::inside`]).
pub(super) type Gathered = ([[f64; 4]; 3], [f64; 6], i32);

/// Bakes `scene` by `settings` on `threads` threads: the grid of probes, or why not.
pub fn bake(scene: &Scene, settings: &Settings, threads: usize) -> Result<Baked, String> {
    if scene.triangles.is_empty() && settings.bounds.is_none() {
        return Err(match scene.outdoors {
            Some(_) => "a ground or a scatter is lit round the eye, or in a box: write its `from` and `to`",
            None => "there is no still mesh to bake light round",
        }
        .to_owned());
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
            probes: Default::default(),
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
            let at = [0, 1, 2].map(|k| grid.origin[k] + cell[k] as f32 * grid.spacing);
            places.push((g, scene.outdoors.as_ref().map_or(at, |outdoors| outdoors.above(at, grid.spacing))));
        }
    }
    let whole = tracer.whole();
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
            open = done.iter().map(|(_, _, backs)| !tracer.inside(*backs)).collect();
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
        let mut lists = vec![Vec::new(); made.len()];
        for ((g, _), probe) in places.iter().zip(probes) {
            lists[*g].push(probe);
        }
        for (grid, mut list) in made.iter_mut().zip(lists) {
            fill_closed(&mut list, grid.counts);
            grid.probes = std::sync::Arc::new(list);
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
pub(super) mod tests;
