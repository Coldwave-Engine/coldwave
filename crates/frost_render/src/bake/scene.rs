//! What the renderer gives a bake: its still meshes as they are drawn, and every light.

use frost_core::{Entity, World};
use frost_gfx::{Camera, MeshData, MeshDraw};

use super::{Scene, Surface};
use crate::{Look, Renderer};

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
    pub fn set_baked(&mut self, baked: Option<std::sync::Arc<frost_gfx::Baked>>) {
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
            live.now = steps;
        }
    }

    /// Live light starts again from its bake in the next frame drawn and is traced for the
    /// world as it is then until it has settled (`relight`, `STILL`): the light of a
    /// still, a picture read back, which is the world's alone, whatever frames were drawn
    /// before it and with what light.
    pub fn light_anew(&mut self) {
        if let Some(live) = self.solid.as_mut().and_then(|solid| solid.baked.live.as_mut()) {
            live.anew = true;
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
            scene.surfaces.push(tinted(surface(part), draw));
            let id = scene.surfaces.len() as u32 - 1;
            let rows = draw.rows;
            let place = |p: [f32; 3]| rows.map(|row| row[0] * p[0] + row[1] * p[1] + row[2] * p[2] + row[3]);
            for corners in part.data.indices.as_chunks::<3>().0 {
                let corner = |i: u32| part.data.positions.get(i as usize).copied().map(place);
                if let (Some(a), Some(b), Some(c)) =
                    (corner(corners[0]), corner(corners[1]), corner(corners[2]))
                {
                    scene.triangles.push([a, b, c]);
                    let uv = |i: u32| part.data.uvs.get(i as usize).copied().unwrap_or([0.0; 2]);
                    scene.uvs.push([uv(corners[0]), uv(corners[1]), uv(corners[2])]);
                    scene.surface_of.push(id);
                }
            }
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

    /// Keeps the baked light live from now on (`[render.baked] live`, `live.rs`): each step
    /// drawn, the next probes are traced again with the frame's light and the things that
    /// `moving` names (with what is under them, and bodies the physics moves) as they stand.
    /// None: the grid stays as it is.
    pub fn set_live(&mut self, live: Option<(super::Live, Vec<String>)>) {
        if let Some(solid) = &mut self.solid {
            if let Some((live, _)) = &live {
                solid.baked.grid = Some(std::sync::Arc::clone(live.baked()));
            }
            solid.baked.live = live.map(|(live, moving)| {
                Box::new(Relit { live, moving, now: 0, kept: None, anew: false, card: false, asked: false })
            });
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
        let Some(mut kept) = solid.baked.live.take() else { return };
        let steps = kept.now;
        let still = std::mem::take(&mut kept.anew);
        let restarted = still || kept.kept.is_some_and(|last| steps < last);
        if restarted {
            kept.live.restart();
        }
        let round = kept.live.round() as u64;
        let due = match (still, restarted) {
            (true, _) => STILL * round,
            (false, true) => steps.min(6 * round),
            (false, false) => (steps - kept.kept.unwrap_or(0)).min(6 * round),
        };
        // A recapture of the reflection probes asked for is a step even while the game stands.
        let due = due.max(u64::from(kept.live.recapturing()));
        kept.kept = Some(steps);
        // Put back to step 0, the card is still told, to start again from the bake.
        if due > 0 || (restarted && kept.card) {
            let names = &kept.moving;
            let moving = |entity| !stands_still(world, entity, names);
            let mut scene = Scene::default();
            self.gather(world, &moving, &plain_surface, &mut scene);
            let surfaces: Vec<Surface> =
                scene.surface_of.iter().map(|s| scene.surfaces[*s as usize]).collect();
            let moved = || super::Moved { triangles: scene.triangles.clone(), surfaces: surfaces.clone() };
            if kept.card {
                // The same things for the card: each its shape's tree and where it is.
                let mut things = Vec::new();
                self.each_whole(world, &moving, &mut |part, draw| {
                    let tree = kept.live.shape(draw.mesh, || {
                        let at = |i: u32| part.data.positions.get(i as usize).copied();
                        let corners = part.data.indices.as_chunks::<3>().0.iter();
                        corners.filter_map(|c| Some([at(c[0])?, at(c[1])?, at(c[2])?])).collect()
                    });
                    let surface = tinted(plain_surface(part), draw);
                    things.push((super::Instance { mesh: draw.mesh, rows: draw.rows, surface }, tree));
                });
                let job = kept.live.card_steps(self.lighting(world, view), &things, moved(), due as usize);
                if let Some(solid) = self.solid.as_mut() {
                    solid.baked.job = Some(job);
                }
            } else {
                for _ in 0..due {
                    kept.live.step(self.lighting(world, view), moved(), threads());
                }
            }
        }
        if let Some(solid) = self.solid.as_mut() {
            solid.baked.grid = Some(std::sync::Arc::clone(kept.live.baked()));
            solid.baked.live = Some(kept);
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
    pub fn live_light(&self, gfx: &mut frost_gfx::Gfx) -> Option<std::sync::Arc<frost_gfx::Baked>> {
        let kept = self.solid.as_ref()?.baked.live.as_ref()?;
        let held = kept.live.baked();
        let traced = if kept.card { gfx.relit_grid() } else { None };
        Some(match traced {
            Some(floats) => std::sync::Arc::new(frost_gfx::relight::traced(held, &floats)),
            None => std::sync::Arc::clone(held),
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
        Some(self.solid.as_mut()?.baked.live.as_mut()?.live.recapture())
    }

    /// Tells live light whether the device the frame is drawn with traces it itself
    /// (`frost_gfx::Gfx::relights`): asked before each frame, kept from the first answer.
    pub(crate) fn relights_on_card(&mut self, card: bool) {
        if let Some(kept) = self.solid.as_mut().and_then(|solid| solid.baked.live.as_mut()) {
            if !kept.asked {
                kept.asked = true;
                kept.card = card;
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
    pub(crate) grid: Option<std::sync::Arc<frost_gfx::Baked>>,
    live: Option<Box<Relit>>,
    /// The steps the card is to trace before the frame is drawn, when it traces them.
    job: Option<frost_gfx::Relit>,
}

/// Live light as a renderer keeps it: the light, what moves, the step the world is at and
/// the one it was last kept up with.
struct Relit {
    live: super::Live,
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
