//! A game's baked light (`[render.baked]`): baked as the game loads, from the scene it starts
//! in as its scripts left it, or taken from the cook's cache under the SHA-256 of everything
//! the bake reads, so an unchanged scene bakes nothing; a player, which has no bake, reads
//! the grid `frost export` wrote beside the scene (`SCENE.baked`). A world with a ground or a
//! scatter and no box written is lit round the eye instead (`outdoors.rs`).

use std::path::Path;
use std::sync::Arc;

#[cfg(feature = "protocol")]
use frost_core::Entity;
use frost_core::World;

#[cfg(feature = "protocol")]
use super::meshes::Due;
use super::outdoors::Simple;
use super::Painter;
use crate::error::RemoteError;
#[cfg(feature = "protocol")]
use crate::project::baked::{Baking, Reflecting};
use crate::source::Source;

/// The file beside a scene an exported game's grid is in.
#[cfg(not(feature = "protocol"))]
pub(crate) fn file_of(scene: &Path) -> std::path::PathBuf {
    let mut name = scene.as_os_str().to_owned();
    name.push(".baked");
    name.into()
}

/// What a game with baked light keeps to light each scene as it starts: how to bake, and
/// where its files are read from (a bake reads its models' pictures; a player reads the
/// grid `frost export` wrote beside the scene).
#[derive(Clone, Debug)]
pub(crate) struct Lighting {
    /// How to bake: a player, which reads its grids, has no use for it.
    #[cfg(feature = "protocol")]
    pub(crate) baking: Baking,
    pub(crate) source: Source,
    /// Live light (`[render.baked] live`): how fast, and the things that move. A player's;
    /// the tools' is in `baking`.
    #[cfg(not(feature = "protocol"))]
    pub(crate) live: Option<frost_render::bake::Pace>,
    /// The things that move. A player's.
    #[cfg(not(feature = "protocol"))]
    pub(crate) moving: Vec<String>,
    /// The scene's models as light meets them, where its light goes round the eye.
    #[cfg(feature = "protocol")]
    pub(crate) simple: Option<Simple>,
}

/// A part's pictures as [`super::painted::paint`] takes them.
#[cfg(feature = "protocol")]
pub(super) fn paint_of(part: &frost_render::bake::Part<'_>) -> super::painted::Paint {
    let look = part.look;
    ([look.base.clone(), look.glow.clone()], look.uv, look.glow_factor[3])
}

/// The pictures `painted` names, each once, by name.
#[cfg(feature = "protocol")]
pub(super) fn named(painted: &[super::painted::Paint]) -> Vec<&String> {
    let mut pictures: Vec<&String> = painted.iter().flat_map(|(names, ..)| names).flatten().collect();
    pictures.sort();
    pictures.dedup();
    pictures
}

impl Painter {
    /// Lights the scene the game starts now (`scene`, its file) by its baked light
    /// (`[render.baked]`, as `baking` says, the game's files read through `source`): baked
    /// now or taken from the cache ([`Painter::bake_light`]), saying so on a terminal when a
    /// bake took more than half a second.
    pub(crate) fn start_light(
        &mut self,
        baking: &crate::project::baked::Baking,
        source: &Source,
        world: &World,
        scene: &Path,
    ) -> Result<(), RemoteError> {
        #[cfg(not(feature = "protocol"))]
        let _ = baking;
        self.light = Some(Lighting {
            #[cfg(feature = "protocol")]
            baking: baking.clone(),
            source: source.clone(),
            #[cfg(not(feature = "protocol"))]
            live: baking.live.map(pace_of),
            #[cfg(not(feature = "protocol"))]
            moving: baking.moving.clone(),
            #[cfg(feature = "protocol")]
            simple: None,
        });
        let baked = self.bake_light(world, scene)?;
        #[cfg(feature = "protocol")]
        if let Some((took, probes)) =
            baked.filter(|(took, _)| crate::cooking::telling() && took.as_millis() > 500)
        {
            eprintln!(
                "baked the light of {} in {:.1} s: {probes} probes; the next run takes it from the cache",
                frost_platform::slashed(scene),
                took.as_secs_f64()
            );
        }
        #[cfg(not(feature = "protocol"))]
        let _ = baked;
        Ok(())
    }

    /// Lights every frame from now on by the baked light of the scene the game starts now
    /// (`scene`, its file), as `world` stands: baked now or taken from the cache; a player
    /// reads it from beside the scene, and a scene with no grid there is lit by the light
    /// that is everywhere. `Ok(None)` when it was there; the time it took and the probes
    /// when it was baked now. Nothing in a game with no bake.
    pub(crate) fn bake_light(
        &mut self,
        world: &World,
        scene: &Path,
    ) -> Result<Option<(std::time::Duration, usize)>, RemoteError> {
        #[cfg_attr(not(feature = "protocol"), allow(unused_mut))]
        let Some(mut light) = self.light.take() else {
            return Ok(None);
        };
        let bad = |reason: String| RemoteError::Baked { path: scene.to_owned(), reason };
        #[cfg(not(feature = "protocol"))]
        let done = {
            match light.source.read_shared(&file_of(scene)) {
                Ok(blob) if Simple::begins(&blob) => match Simple::from_bytes(&blob) {
                    Some(simple) => {
                        self.light_round(world, &light.moving, &simple);
                        Ok(None)
                    }
                    None => Err("its file is cut short".to_owned()),
                },
                Ok(blob) => frost_gfx::Baked::from_bytes(&blob).map(|baked| {
                    let baked = Arc::new(baked);
                    self.renderer.set_baked(Some(Arc::clone(&baked)));
                    // A player reads no picture for the bake: what moves and what stands
                    // still are their corners' colours to live light.
                    if let Some(pace) = &light.live {
                        let moving = &light.moving;
                        let still = |entity| frost_render::bake::stands_still(world, entity, moving);
                        let camera = self.camera;
                        let scene = self.renderer.bake_scene(
                            world,
                            camera,
                            &still,
                            &frost_render::bake::plain_surface,
                        );
                        let live = scene.map(|scene| {
                            (frost_render::bake::Live::new(scene, baked, *pace), moving.clone())
                        });
                        self.renderer.set_live(live);
                    }
                    None
                }),
                Err(_) => {
                    self.renderer.set_baked(None);
                    Ok(None)
                }
            }
        };
        #[cfg(feature = "protocol")]
        let done = if light.baking.boxed() || !self.wide(world) {
            light.simple = None;
            self.bake_now(world, &light.baking, &light.source)
        } else {
            light.baking.round().map(|pace| {
                let moving = &light.baking.moving;
                let models = self.shapes(world, moving, &light.source);
                let (spacing, bounces) = (light.baking.spacing, light.baking.bounces);
                let simple = Simple { spacing, pace: pace_of(pace), bounces, models };
                self.light_round(world, moving, &simple);
                light.simple = Some(simple);
                None
            })
        };
        self.light = Some(light);
        done.map_err(bad)
    }

    /// Bakes the light of `world`, or takes it from the cache.
    #[cfg(feature = "protocol")]
    fn bake_now(
        &mut self,
        world: &World,
        baking: &Baking,
        source: &Source,
    ) -> Result<Option<(std::time::Duration, usize)>, String> {
        let started = std::time::Instant::now();
        let still = |entity: Entity| frost_render::bake::stands_still(world, entity, &baking.moving);
        // Each surface's pictures, base and glow, by name: their colours are read only when
        // the bake is made, and the key names the pictures by a print of their bytes.
        let painted = std::cell::RefCell::new(Vec::new());
        let surface = |part: &frost_render::bake::Part<'_>| {
            painted.borrow_mut().push(paint_of(part));
            frost_render::bake::plain_surface(part)
        };
        let camera = self.camera;
        let Some(mut scene_of) = self.renderer.bake_scene(world, camera, &still, &surface) else {
            return Ok(None);
        };
        let painted = painted.into_inner();
        let settings = frost_render::bake::Settings {
            spacing: baking.spacing,
            rays: baking.rays,
            glows: baking.glows,
            bounces: baking.bounces,
            bounds: baking.bounds,
            boxes: baking.boxes.clone(),
            reflections: match &baking.reflections {
                Reflecting::None => frost_render::bake::Reflections::None,
                Reflecting::Auto => frost_render::bake::Reflections::Auto,
                Reflecting::Placed(placed) => frost_render::bake::Reflections::Placed(placed.clone()),
            },
            visibility: baking.visibility,
        };
        let pictures = named(&painted);
        // The code that reads the pictures is in the key too.
        let text = format!(
            "frost bake\n{}paint {}\nscene {}\n{}",
            settings.key_text(),
            frost_assets::sha256::sha256(
                frost_render::bake::without_tests(include_str!("painted.rs")).as_bytes()
            ),
            frost_assets::sha256::sha256(&scene_of.key_bytes()),
            self.prints(&pictures, source)
        );
        let key = frost_assets::Key::of_text(&text);
        let cache = crate::cooking::cache().map(|(cache, _)| cache);
        let cached =
            cache.and_then(|cache| cache.get(&key)).and_then(|blob| frost_gfx::Baked::from_bytes(&blob).ok());
        // Live light traces the scene as the bake does, its pictures read: so they are, bake
        // or not.
        if let (Some(baked), None) = (&cached, baking.live) {
            self.renderer.set_baked(Some(Arc::new(baked.clone())));
            return Ok(None);
        }
        // Now the pictures, each read once, and each triangle's own colour and glow in them.
        let small = self.small(&pictures, source);
        super::painted::paint(&mut scene_of, &painted, &small);
        let fresh = cached.is_none();
        let baked = match cached {
            Some(baked) => baked,
            None => {
                // Half the machine's cores: a bake is a cook, and the machine is shared.
                let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1));
                let baked = frost_render::bake::bake(&scene_of, &settings, threads)?;
                if let Some(cache) = cache {
                    // A cache that cannot be written is never the game's problem: it bakes again.
                    let _ = cache.put(&key, &baked.to_bytes());
                }
                baked
            }
        };
        let probes = baked.probes();
        let baked = Arc::new(baked);
        self.renderer.set_baked(Some(Arc::clone(&baked)));
        if let Some(pace) = baking.live {
            let live = frost_render::bake::Live::new(scene_of, baked, pace_of(pace));
            self.renderer.set_live(Some((live, baking.moving.clone())));
        }
        Ok(fresh.then(|| (started.elapsed(), probes)))
    }

    /// A picture's bytes, read from where it is whether or not it has been handed to the
    /// renderer (the queue of those not yet handed over empties as something is drawn): the
    /// same scene bakes the same, and its key holds each picture's bytes, whatever was drawn
    /// first.
    #[cfg(feature = "protocol")]
    fn picture_bytes(&self, name: &str, source: &Source) -> Option<std::borrow::Cow<'_, [u8]>> {
        self.pictures.iter().find(|(named, _)| named == name).and_then(|(_, due)| bytes(due, source))
    }

    /// A line a picture of a cache key: its name and a print of its bytes.
    #[cfg(feature = "protocol")]
    pub(super) fn prints(&self, pictures: &[&String], source: &Source) -> String {
        let print = |name: &str| {
            self.picture_bytes(name, source).map(|bytes| frost_assets::sha256::fingerprint(&bytes))
        };
        pictures.iter().map(|name| format!("picture {name} {:?}\n", print(name))).collect()
    }

    /// The pictures as a bake reads them, each read once.
    #[cfg(feature = "protocol")]
    pub(super) fn small<'a>(
        &self,
        pictures: &[&'a String],
        source: &Source,
    ) -> std::collections::HashMap<&'a String, super::painted::Small> {
        let small = |name: &str| super::painted::Small::of(&self.picture_bytes(name, source)?);
        pictures.iter().filter_map(|name| Some((*name, small(name)?))).collect()
    }

    /// Every reflection probe traced again whole in the next frame drawn
    /// (`render.reflections`): how many; None without live light.
    #[cfg(feature = "protocol")]
    pub(crate) fn recapture_reflections(&mut self) -> Option<usize> {
        self.renderer.recapture_reflections()
    }

    /// Whether the game's light is kept as it goes: live (`[render.baked] live`), or round the
    /// eye.
    #[cfg(feature = "protocol")]
    pub(crate) fn lit_live(&self) -> bool {
        self.light.as_ref().is_some_and(|light| light.baking.live.is_some() || light.simple.is_some())
    }

    /// The grid the last picture drawn on `gfx` was lit by where the light is kept live.
    #[cfg(feature = "protocol")]
    pub(crate) fn live_light(&self, gfx: &mut frost_gfx::Gfx) -> Option<Arc<frost_gfx::Baked>> {
        self.renderer.live_light(gfx)
    }

    /// The grid the game is lit by, or its models as the light round the eye meets them, as
    /// `frost export` writes it beside the scene.
    #[cfg(feature = "protocol")]
    pub(crate) fn baked_bytes(&self) -> Option<Vec<u8>> {
        let simple = self.light.as_ref().and_then(|light| light.simple.as_ref());
        simple.map(Simple::to_bytes).or_else(|| self.renderer.baked().map(|baked| baked.to_bytes()))
    }
}

/// Live light's pace from `[render.baked] live`'s probes and rays.
fn pace_of((probes, rays): (u32, u32)) -> frost_render::bake::Pace {
    frost_render::bake::Pace { probes, rays }
}

/// A picture's bytes as the model has them: the cooked texture inside it, or the file
/// beside it, read now.
#[cfg(feature = "protocol")]
fn bytes<'a>(due: &'a Due, source: &Source) -> Option<std::borrow::Cow<'a, [u8]>> {
    match due {
        Due::Inside(cooked) | Due::Small { cooked, .. } => Some(std::borrow::Cow::Borrowed(&cooked[..])),
        Due::Beside(file, ..) => {
            source.read_bytes(file).ok().map(|bytes| std::borrow::Cow::Owned(bytes.into_owned()))
        }
    }
}
