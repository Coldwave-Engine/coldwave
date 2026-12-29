//! What the renderer gives a bake: its still meshes as they are drawn, and every light.

use std::sync::Arc;

use frost_core::{Entity, World};
use frost_gfx::{Camera, MeshData, MeshDraw};

use super::{Scene, Surface};
use crate::{Look, Renderer};

/// Where the card keeps the tree of a mesh's triangles, made of them the first time.
type Shaping<'a> = dyn FnMut(u32, &dyn Fn() -> Vec<[[f32; 3]; 3]>) -> (u32, u32) + 'a;

/// What a part of a model is, for the surface a bake sees: its model's name, its place among
/// the model's parts, its corners and its look.
pub struct Part<'a> {
    /// The model `Mesh` components call it by.
    pub model: &'a str,
    /// Its place among the model's parts.
    pub part: usize,
    /// Its corners.
    pub data: &'a MeshData,
    /// Its paint.
    pub look: &'a Look,
}

impl Renderer {
    /// The game's baked light, which every frame from now on is lit by in place of the light
    /// that is everywhere; None: none. Only a 3D game whose graph was made with
    /// `Raster::baked` reads it. Live light stops with it: `set_live` keeps the new grid live.
    pub fn set_baked(&mut self, baked: Option<Arc<frost_gfx::Baked>>) {
        if let Some(solid) = &mut self.solid {
            solid.baked = Light { grid: baked, live: None, job: None };
        }
    }

    /// The baked light the game is lit by, when it has some.
    pub fn baked(&self) -> Option<&frost_gfx::Baked> {
        self.solid.as_ref()?.baked.grid.as_deref()
    }

    /// How many steps the world has run: live light traces again what each step since the
    /// last it kept up with would have, however few of them were drawn (`relight`).
    pub fn set_steps(&mut self, steps: u64) {
        if let Some(live) = self.solid.as_mut().and_then(|solid| solid.baked.live.as_mut()) {
            live.relit.now = steps;
        }
    }

    /// Live light starts again from its bake in the next frame drawn and is traced for the
    /// world as it is then until it has settled (`relight`, `STILL`): the light of a
    /// still, a picture read back, which is the world's alone, whatever frames were drawn
    /// before it and with what light.
    pub(crate) fn light_anew(&mut self) {
        if let Some(live) = self.solid.as_mut().and_then(|solid| solid.baked.live.as_mut()) {
            live.relit.anew = true;
        }
    }

    /// The scene a bake sees in `world` now: of every thing drawn whole (not posed, not
    /// a ground's tile, not see-through unless it glows) that `still` says stands still, its triangles in
    /// the world and the surface `surface` makes of each part, times the thing's tint, with
    /// its own glow added; and the light of the frame `camera` sees, with every point and
    /// spot light. None in a 2D game.
    pub fn bake_scene(
        &mut self,
        world: &World,
        camera: Camera,
        still: &dyn Fn(Entity) -> bool,
        surface: &dyn Fn(&Part<'_>) -> Surface,
    ) -> Option<Scene> {
        self.solid.as_ref()?;
        self.batch(world, camera);
        let view = self.solid(world, camera, camera);
        let mut scene = Scene {
            ambient: view.ambient,
            sun: (view.sun, view.sun_color),
            sky: view.atmosphere.clone(),
            ..Scene::default()
        };
        self.gather(world, still, surface, &mut scene);
        scene.lights = self.every_light(world);
        Some(scene)
    }

    /// Of every thing drawn whole (not posed, not a ground's tile, not see-through unless
    /// it glows) that `keep` takes, its triangles in the world and the surface `surface`
    /// makes of each part, times the thing's tint, with its own glow added, into `scene`.
    fn gather(
        &self,
        world: &World,
        keep: &dyn Fn(Entity) -> bool,
        surface: &dyn Fn(&Part<'_>) -> Surface,
        scene: &mut Scene,
    ) {
        self.each_whole(world, keep, &mut |part, draw| {
            scene.add(tinted(surface(part), draw), part.data, &draw.rows);
        });
    }

    /// Each thing drawn whole (not posed, not a ground's tile, not see-through unless it
    /// glows) that `keep` takes: its part and its draw, to `each`.
    fn each_whole(
        &self,
        world: &World,
        keep: &dyn Fn(Entity) -> bool,
        each: &mut dyn FnMut(&Part<'_>, &MeshDraw),
    ) {
        let parts: Vec<Part<'_>> = self
            .meshes
            .iter()
            .flat_map(|(model, parts)| {
                parts.iter().enumerate().map(move |(part, (data, look))| Part { model, part, data, look })
            })
            .collect();
        for ((_, slot), draw) in self.placed.iter().zip(&self.draws) {
            let Some(part) = parts.get(draw.mesh as usize) else { continue };
            // A see-through part is left out, but for one that glows (a lamp's glass): it is
            // the lamp's light, and what it shuts out of the bulb it holds is the lamp's own.
            let glows = part.look.glow_factor[..3].iter().chain(&draw.emission[..3]).any(|c| *c > 0.0);
            let seen = !(part.look.blend || draw.look[2] >= 0.5) || glows;
            let whole = draw.skin == 0 && draw.tile.is_none() && seen;
            if whole && world.entity_at(*slot).is_some_and(keep) {
                each(part, draw);
            }
        }
    }

    /// What stands in `world` for the light round the eye: every still thing with a `Mesh`
    /// (`still`), at its model's own place, and every place of a scatter's kinds that cast a
    /// shadow; each by its model's place in `models`, which grows with those not in it yet.
    pub fn stands(
        &mut self,
        world: &World,
        camera: Camera,
        still: &dyn Fn(Entity) -> bool,
        models: &mut Vec<String>,
    ) -> Vec<super::Placed> {
        self.batch(world, camera);
        self.solid(world, camera, camera);
        let mut shape = |name: &str| match models.iter().position(|known| known == name) {
            Some(at) => at,
            None => {
                models.push(name.to_owned());
                models.len() - 1
            }
        };
        let linear = |c: frost_gfx::Color| [c.r, c.g, c.b].map(frost_core::linear_of);
        let mut out = Vec::new();
        let names: Vec<&str> =
            self.meshes.iter().flat_map(|(name, parts)| parts.iter().map(move |_| name.as_str())).collect();
        let mut last = None;
        for ((_, slot), draw) in self.placed.iter().zip(&self.draws) {
            let Some(name) = names.get(draw.mesh as usize) else { continue };
            // A thing's parts are one after another, and its model is one shape.
            if last.replace((*slot, *name)) == Some((*slot, *name)) || draw.skin != 0 || draw.tile.is_some() {
                continue;
            }
            if world.entity_at(*slot).is_some_and(still) {
                let glow = [0, 1, 2].map(|c| draw.emission[c]);
                out.push(super::Placed {
                    shape: shape(name),
                    rows: draw.rows,
                    tint: linear(draw.color),
                    glow,
                });
            }
        }
        let Some(solid) = &self.solid else { return out };
        let (places, eyes) = (self.places.as_ref(), world.eyes(self.player));
        let files = world.column_str(solid.scatter, "file").into_iter().flatten();
        for (entity, file) in world.entities(solid.scatter).zip(files) {
            let Some((_, strewn)) = solid.strewn.iter().find(|(known, _)| known == file) else { continue };
            let Some(place) = crate::placed::shown(places, &eyes, entity) else { continue };
            let m = frost_core::Mat4::of(&place).0;
            for (model, tint, rows) in strewn.casting() {
                let (shape, tint) = (shape(model), linear(tint));
                out.extend(rows.iter().map(|r| {
                    let rows = std::array::from_fn(|row| {
                        std::array::from_fn(|c| {
                            let moved = if c == 3 { m[12 + row] } else { 0.0 };
                            (0..3).map(|k| m[k * 4 + row] * r[k][c]).sum::<f32>() + moved
                        })
                    });
                    super::Placed { shape, rows, tint, glow: [0.0; 3] }
                }));
            }
        }
        out
    }

    /// The triangles of the model `name` at its coarsest level, in its own space, each part's
    /// surface made by `surface`, for its [`super::Shape`]; None for one that is not kept.
    pub fn model_scene(&self, name: &str, surface: &dyn Fn(&Part<'_>) -> Surface) -> Option<Scene> {
        let coarse = self.lods.levels.iter().find(|(known, _)| known == name).map(|(_, levels)| &levels[1]);
        let of = |name: &str| self.meshes.iter().find(|(known, _)| known == name);
        let (model, parts) = coarse.and_then(|coarse| of(coarse)).or_else(|| of(name))?;
        let mut scene = Scene::default();
        for (part, (data, look)) in parts.iter().enumerate() {
            // See-through and not a lamp's glass: light goes on through it.
            if look.blend && look.glow_factor[..3].iter().all(|c| *c <= 0.0) {
                continue;
            }
            let whole = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
            scene.add(surface(&Part { model, part, data, look }), data, &whole);
        }
        Some(scene)
    }

    /// Lights every frame from now on by `round`, the light round the eye of a ground and what
    /// stands on it (`round.rs`), with the things `moving` names as they stand; None: by
    /// nothing baked.
    pub fn set_round(&mut self, round: Option<(super::Round, Vec<String>)>) {
        if let Some(solid) = &mut self.solid {
            solid.baked = Light::default();
            solid.baked.live = round.map(|(round, moving)| Living::of(Kept::Round(round), moving));
        }
    }

    /// Keeps the baked light live from now on (`[render.baked] live`, `live.rs`): each step
    /// drawn, the next probes are traced again with the frame's light and the things that
    /// `moving` names (with what is under them, and bodies the physics moves) as they stand.
    /// None: the grid stays as it is.
    pub fn set_live(&mut self, live: Option<(super::Live, Vec<String>)>) {
        if let Some(solid) = &mut self.solid {
            if let Some((live, _)) = &live {
                solid.baked.grid = Some(Arc::clone(live.baked()));
            }
            solid.baked.live = live.map(|(live, moving)| Living::of(Kept::Boxed(live), moving));
        }
    }

    /// Live light kept up with the world's steps (`set_steps`): each step since the last it
    /// kept up with traced again now, however few were drawn, with the light of `view` and
    /// the moving things as this frame places them, at most six times round every probe (a
    /// frame after a seek or a long stretch undrawn traces them all at once, and the frames
    /// after it settle the rest); a world put back to an earlier step starts again from the
    /// bake. A still (`light_anew`) starts again from the bake too and goes `STILL` times
    /// round, however many steps the world has run: the light the world as it stands
    /// settles to. The grid the frame is lit by is then the one it made.
    pub(crate) fn relight(&mut self, world: &World, view: &frost_gfx::View3) {
        let Some(solid) = self.solid.as_mut() else { return };
        let Some(mut live) = solid.baked.live.take() else { return };
        let grid = match &mut live.light {
            Kept::Boxed(light) => self.relight_boxed(world, view, light, &mut live.relit),
            Kept::Round(light) => self.relight_round(world, view, light, &mut live.relit),
        };
        if let Some(solid) = self.solid.as_mut() {
            solid.baked.job = live.relit.job.take().or(solid.baked.job.take());
            solid.baked.grid = Some(grid);
            solid.baked.live = Some(live);
        }
    }

    /// [`Renderer::relight`] of a grid that stands still.
    fn relight_boxed(
        &mut self,
        world: &World,
        view: &frost_gfx::View3,
        live: &mut super::Live,
        kept: &mut Relit,
    ) -> Arc<frost_gfx::Baked> {
        let steps = kept.now;
        let still = std::mem::take(&mut kept.anew);
        let restarted = still || kept.kept.is_some_and(|last| steps < last);
        if restarted {
            live.restart();
        }
        let round = live.round() as u64;
        let due = match (still, restarted) {
            (true, _) => STILL * round,
            (false, true) => steps.min(6 * round),
            (false, false) => (steps - kept.kept.unwrap_or(0)).min(6 * round),
        };
        // A recapture of the reflection probes asked for is a step even while the game stands.
        let due = due.max(u64::from(live.recapturing()));
        kept.kept = Some(steps);
        // Put back to step 0, the card is still told, to start again from the bake.
        if due > 0 || (restarted && kept.card) {
            let moving = |entity| !stands_still(world, entity, &kept.moving);
            let moved = self.moved(world, &moving);
            if kept.card {
                let things = self.instances(world, &moving, &mut |mesh, corners| live.shape(mesh, corners));
                kept.job = Some(live.card_steps(self.lighting(world, view), &things, moved, due as usize));
            } else {
                for _ in 0..due {
                    let moved =
                        super::Moved { triangles: moved.triangles.clone(), surfaces: moved.surfaces.clone() };
                    live.step(self.lighting(world, view), moved, threads());
                }
            }
        }
        Arc::clone(live.baked())
    }

    /// [`Renderer::relight`] of the light round the eye: what the steps since the last frame
    /// trace, [`CAUGHT_UP`] at most, or its whole light for a game's first frame, a still, and
    /// a world put back more than a moment (`REWOUND`). Of the things that move those near the
    /// eye, and of the lamps the nearest, are in it ([`ROUND_MOVING`], [`ROUND_LAMPS`]).
    fn relight_round(
        &mut self,
        world: &World,
        view: &frost_gfx::View3,
        round: &mut super::Round,
        kept: &mut Relit,
    ) -> Arc<frost_gfx::Baked> {
        let (now, last) = (kept.now, kept.kept.replace(kept.now));
        let anew = std::mem::take(&mut kept.anew);
        let gone = last.filter(|last| !anew && now + REWOUND >= *last);
        let steps = gone.map(|last| now.saturating_sub(last).min(CAUGHT_UP) as usize);
        let eye = view.eye;
        if steps == Some(0) && round.baked().eye == Some(eye) {
            return Arc::clone(round.baked());
        }
        let mut lighting = self.lighting(world, view);
        let far = |p: [f32; 3]| (0..3).map(|k| (p[k] - eye[k]) * (p[k] - eye[k])).sum::<f32>();
        if lighting.lights.len() > ROUND_LAMPS {
            lighting.lights.sort_by(|a, b| far(a.at).total_cmp(&far(b.at)));
            lighting.lights.truncate(ROUND_LAMPS);
        }
        let near = self.near_moving(world, &kept.moving, &far);
        let moving = |entity| near.contains(&entity);
        let seen = super::Seen { eye, lighting, steps };
        if kept.card {
            let things = self.instances(world, &moving, &mut |mesh, corners| round.shape(mesh, corners));
            kept.job = Some(round.card_steps(&seen, &things));
        } else {
            round.step(&seen, self.moved(world, &moving), threads());
        }
        Arc::clone(round.baked())
    }

    /// The things drawn that do not stand still and are near, by `far` of where they are (its
    /// square of metres), the nearest [`ROUND_MOVING`].
    fn near_moving(&self, world: &World, moving: &[String], far: &dyn Fn([f32; 3]) -> f32) -> Vec<Entity> {
        let mut near: Vec<(f32, u32)> = Vec::new();
        for ((_, slot), draw) in self.placed.iter().zip(&self.draws) {
            let away = far([draw.rows[0][3], draw.rows[1][3], draw.rows[2][3]]);
            if away < ROUND_NEAR * ROUND_NEAR && near.last().is_none_or(|(_, last)| last != slot) {
                near.push((away, *slot));
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let things = near.iter().filter_map(|(_, slot)| world.entity_at(*slot));
        things.filter(|entity| !stands_still(world, *entity, moving)).take(ROUND_MOVING).collect()
    }

    /// The triangles in the world of the things `moving` takes, each with its surface.
    fn moved(&self, world: &World, moving: &dyn Fn(Entity) -> bool) -> super::Moved {
        let mut scene = Scene::default();
        self.gather(world, moving, &plain_surface, &mut scene);
        let surfaces = scene.surface_of.iter().map(|s| scene.surfaces[*s as usize]).collect();
        super::Moved { triangles: scene.triangles, surfaces }
    }

    /// The same things for the card: each its shape's tree, which `shape` keeps, and where it
    /// is.
    fn instances(
        &self,
        world: &World,
        moving: &dyn Fn(Entity) -> bool,
        shape: &mut Shaping<'_>,
    ) -> Vec<(super::Instance, (u32, u32))> {
        let mut things = Vec::new();
        self.each_whole(world, moving, &mut |part, draw| {
            let tree = shape(draw.mesh, &|| {
                let at = |i: u32| part.data.positions.get(i as usize).copied();
                let corners = part.data.indices.as_chunks::<3>().0.iter();
                corners.filter_map(|c| Some([at(c[0])?, at(c[1])?, at(c[2])?])).collect()
            });
            let surface = tinted(plain_surface(part), draw);
            things.push((super::Instance { mesh: draw.mesh, rows: draw.rows, surface }, tree));
        });
        things
    }
}

impl Scene {
    /// Adds the triangles of `data`, placed by `rows`, each of `surface`.
    fn add(&mut self, surface: Surface, data: &MeshData, rows: &[[f32; 4]; 3]) {
        self.surfaces.push(surface);
        let id = self.surfaces.len() as u32 - 1;
        let place = |p: [f32; 3]| rows.map(|row| row[0] * p[0] + row[1] * p[1] + row[2] * p[2] + row[3]);
        for corners in data.indices.as_chunks::<3>().0 {
            let corner = |i: u32| data.positions.get(i as usize).copied().map(place);
            if let (Some(a), Some(b), Some(c)) = (corner(corners[0]), corner(corners[1]), corner(corners[2]))
            {
                self.triangles.push([a, b, c]);
                let uv = |i: u32| data.uvs.get(i as usize).copied().unwrap_or([0.0; 2]);
                self.uvs.push([uv(corners[0]), uv(corners[1]), uv(corners[2])]);
                self.surface_of.push(id);
            }
        }
    }
}

impl Renderer {
    /// The steps the card is to trace before this frame is drawn, once.
    pub(crate) fn take_relit(&mut self) -> Option<frost_gfx::Relit> {
        self.solid.as_mut()?.baked.job.take()
    }

    /// The grid the last picture drawn on `gfx` was lit by in a game whose light is kept live
    /// (`set_live`): the processor's own, or the card's, read back once it has traced it.
    /// None where the light is not live.
    #[cfg(feature = "asks")]
    pub fn live_light(&self, gfx: &mut frost_gfx::Gfx) -> Option<Arc<frost_gfx::Baked>> {
        let kept = self.solid.as_ref()?.baked.live.as_ref()?;
        let held = match &kept.light {
            Kept::Boxed(live) => live.baked(),
            Kept::Round(round) => round.baked(),
        };
        let traced = if kept.relit.card { gfx.relit_grid() } else { None };
        Some(match traced {
            Some(floats) => Arc::new(match &kept.light {
                Kept::Boxed(_) => frost_gfx::relight::traced(held, &floats),
                Kept::Round(round) => round.read(&floats),
            }),
            None => Arc::clone(held),
        })
    }

    /// The light of the frame `view` draws: its ambient light, sun and sky, and every point
    /// and spot light of `world`.
    fn lighting(&self, world: &World, view: &frost_gfx::View3) -> super::Lighting {
        super::Lighting {
            ambient: view.ambient,
            sun: (view.sun, view.sun_color),
            lights: self.every_light(world),
            sky: view.atmosphere.clone(),
        }
    }

    /// Every point and spot light of `world` that is shown.
    fn every_light(&self, world: &World) -> Vec<frost_gfx::PointLight> {
        let (places, eyes) = (self.places.as_ref(), world.eyes(self.player));
        let place_of = |entity| crate::placed::shown(places, &eyes, entity);
        self.solid.as_ref().map(|solid| solid.every_light(&eyes, &place_of)).unwrap_or_default()
    }

    /// Every reflection probe traced again whole in the next frame drawn, from the scene as
    /// it is then (`render.reflections`): how many there are. None without live light
    /// (`[render.baked] live`), which alone keeps what it takes to trace them.
    pub fn recapture_reflections(&mut self) -> Option<usize> {
        match &mut self.solid.as_mut()?.baked.live.as_mut()?.light {
            Kept::Boxed(live) => Some(live.recapture()),
            Kept::Round(_) => Some(0),
        }
    }

    /// Tells live light whether the device the frame is drawn with traces it itself
    /// (`frost_gfx::Gfx::relights`): asked before each frame, kept from the first answer.
    pub(crate) fn relights_on_card(&mut self, card: bool) {
        if let Some(kept) = self.solid.as_mut().and_then(|solid| solid.baked.live.as_mut()) {
            if !kept.relit.asked {
                kept.relit.asked = true;
                kept.relit.card = card;
            }
        }
    }
}

/// How many times round every probe a still's light is traced from the bake
/// (`Renderer::light_anew`). A round leaves two thirds to five sixths of what is left of
/// the light before (each probe goes half way, and the light bounces on), measured:
/// `fixtures/relight/wall.toml`, the slowest of the engine's own, is 53 levels of 255 from
/// where it settles after 6 rounds, 20 after 12, within one level on 6,360 of 230,400 pixels
/// after 24 and on 286 after 32.
const STILL: u64 = 32;

/// The most steps of light round the eye a frame traces: after a long stretch undrawn the
/// frames after it trace the rest.
const CAUGHT_UP: u64 = 8;
/// Steps a world may be put back (a rollback) and keep its light round the eye.
const REWOUND: u64 = 60;
/// How near the eye a moving thing is in the light round it, in metres, and how many are.
const ROUND_NEAR: f32 = 40.0;
const ROUND_MOVING: usize = 16;
/// The most lamps light round the eye bounces, the nearest.
const ROUND_LAMPS: usize = 32;

/// `made` as `draw` paints it: times its tint, with its own glow added.
fn tinted(made: Surface, draw: &MeshDraw) -> Surface {
    let tint = [draw.color.r, draw.color.g, draw.color.b].map(frost_core::linear_of);
    Surface {
        albedo: [0, 1, 2].map(|c| made.albedo[c] * tint[c]),
        glow: [0, 1, 2].map(|c| made.glow[c] + draw.emission[c]),
        double_sided: made.double_sided,
    }
}

/// The baked light a renderer draws with: the grid a frame is lit by, and the live light
/// that makes it anew as the world steps (`set_live`).
#[derive(Debug, Default)]
pub(crate) struct Light {
    pub(crate) grid: Option<Arc<frost_gfx::Baked>>,
    live: Option<Box<Living>>,
    /// The steps the card is to trace before the frame is drawn, when it traces them.
    job: Option<frost_gfx::Relit>,
}

/// Light that is kept as the world goes: in a grid that stands still, or round the eye.
enum Kept {
    Boxed(super::Live),
    Round(super::Round),
}

/// Live light as a renderer keeps it: the light, and what a frame needs to go on with it.
struct Living {
    light: Kept,
    relit: Relit,
}

impl Living {
    fn of(light: Kept, moving: Vec<String>) -> Box<Self> {
        Box::new(Self { light, relit: Relit { moving, ..Relit::default() } })
    }
}

impl std::fmt::Debug for Living {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.relit.fmt(f)
    }
}

/// What moves, the step the world is at and the one the light was last kept up with.
#[derive(Default)]
struct Relit {
    moving: Vec<String>,
    now: u64,
    kept: Option<u64>,
    /// The next frame starts again from the bake (`light_anew`).
    anew: bool,
    /// Traced on the card (`card.rs`): chosen at its first frame by the device it is drawn
    /// with, and kept, since the card keeps the grid it made.
    card: bool,
    /// Whether the device drawing it has said whether it traces.
    asked: bool,
    /// What the card is to trace before this frame.
    job: Option<frost_gfx::Relit>,
}

impl std::fmt::Debug for Relit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Relit")
            .field("moving", &self.moving)
            .field("kept", &self.kept)
            .field("card", &self.card)
            .finish()
    }
}

/// Threads live light traces on: a quarter of the machine's, at least one (none but the
/// program's own where it has no others, a web page).
fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| (n.get() / 4).max(1))
}

/// Whether `entity` stands still for the bake: not named in `moving`, nor under a thing that
/// is, and not a body the physics moves.
pub fn stands_still(world: &World, entity: Entity, moving: &[String]) -> bool {
    let parent = world.component("Parent");
    let body = world.component("Body");
    let mut at = Some(entity);
    for _ in 0..33 {
        let Some(thing) = at else { return true };
        if world.name_of(thing).is_some_and(|name| moving.iter().any(|m| m == name)) {
            return false;
        }
        let kind = body.and_then(|body| world.get(thing, body, "kind").ok());
        if matches!(kind, Some(frost_core::Value::Str(kind)) if kind != "static") {
            return false;
        }
        let over = parent.and_then(|parent| world.get(thing, parent, "of").ok());
        at = match over {
            Some(frost_core::Value::Str(name)) if !name.is_empty() => world.named(&name),
            _ => None,
        };
    }
    true
}

/// What a part of a model is to the bake before its pictures are read: its corners'
/// colour averaged in linear light, and its glow's colour.
pub fn plain_surface(part: &Part<'_>) -> Surface {
    let colors = &part.data.colors;
    let corners = if colors.is_empty() {
        [1.0; 3]
    } else {
        let mut sum = [0.0f64; 3];
        for color in colors {
            (0..3).for_each(|c| sum[c] += f64::from(frost_core::linear_of(color[c])));
        }
        sum.map(|s| (s / colors.len() as f64) as f32)
    };
    Surface {
        albedo: corners,
        glow: [0, 1, 2].map(|c| part.look.glow_factor[c]),
        double_sided: part.look.double_sided,
    }
}
