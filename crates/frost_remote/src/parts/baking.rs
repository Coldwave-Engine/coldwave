//! A game's baked light (`[render.baked]`): baked as the game loads, from the scene it starts
//! in as its scripts left it, or taken from the cook's cache under the SHA-256 of everything
//! the bake reads, so an unchanged scene bakes nothing; a player, which has no bake, reads
//! the grid `frost export` wrote beside the scene (`SCENE.baked`).

use std::path::Path;
use std::sync::Arc;

#[cfg(feature = "protocol")]
use frost_core::Entity;
use frost_core::World;

#[cfg(feature = "protocol")]
use super::meshes::Due;
use super::Painter;
use crate::error::RemoteError;
#[cfg(feature = "protocol")]
use crate::project::baked::Baking;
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
        let Some(light) = self.light.take() else { return Ok(None) };
        let bad = |reason: String| RemoteError::Baked { path: scene.to_owned(), reason };
        #[cfg(not(feature = "protocol"))]
        let done = {
            let _ = world;
            match light.source.read_shared(&file_of(scene)) {
                Ok(blob) => frost_gfx::Baked::from_bytes(&blob).map(|baked| {
                    self.renderer.set_baked(Some(Arc::new(baked)));
                    None
                }),
                Err(_) => {
                    self.renderer.set_baked(None);
                    Ok(None)
                }
            }
        };
        #[cfg(feature = "protocol")]
        let done = self.bake_now(world, &light.baking, &light.source);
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
        let still = |entity: Entity| still(world, entity, &baking.moving);
        // Each surface's pictures, base and glow, by name: their colours are read only when
        // the bake is made, and the key names the pictures by a print of their bytes.
        let painted = std::cell::RefCell::new(Vec::new());
        let surface = |part: &frost_render::bake::Part<'_>| {
            painted.borrow_mut().push(([part.look.base.clone(), part.look.glow.clone()], part.look.uv));
            surface_of(part)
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
        };
        let mut pictures: Vec<&String> = painted.iter().flat_map(|(names, _)| names).flatten().collect();
        pictures.sort();
        pictures.dedup();
        // Read from where each picture is, whether or not it has been handed to the renderer
        // (the queue of those not yet handed over empties as something is drawn): the same
        // scene bakes the same, and its key holds each picture's bytes, whatever was drawn first.
        let kept = &self.pictures;
        let bytes_of =
            |name: &str| kept.iter().find(|(named, _)| named == name).and_then(|(_, due)| bytes(due, source));
        // The code that reads the pictures is in the key too.
        let mut text = format!(
            "frost bake\n{}paint {}\nscene {}\n",
            settings.key_text(),
            frost_assets::sha256::sha256(
                frost_render::bake::without_tests(include_str!("painted.rs")).as_bytes()
            ),
            frost_assets::sha256::sha256(&scene_of.key_bytes())
        );
        for name in &pictures {
            let print = bytes_of(name).map(|bytes| frost_assets::sha256::fingerprint(&bytes));
            text += &format!("picture {name} {print:?}\n");
        }
        let key = frost_assets::Key::of_text(&text);
        let cache = crate::cooking::cache().map(|(cache, _)| cache);
        if let Some(baked) =
            cache.and_then(|cache| cache.get(&key)).and_then(|blob| frost_gfx::Baked::from_bytes(&blob).ok())
        {
            self.renderer.set_baked(Some(Arc::new(baked)));
            return Ok(None);
        }
        // Now the pictures, each read once, and each triangle's own colour and glow in them.
        let small: std::collections::HashMap<&String, super::painted::Small> = pictures
            .iter()
            .filter_map(|name| Some((*name, super::painted::Small::of(&bytes_of(name)?)?)))
            .collect();
        super::painted::paint(&mut scene_of, &painted, &small);
        // Half the machine's cores: a bake is a cook, and the machine is shared.
        let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1));
        let baked = frost_render::bake::bake(&scene_of, &settings, threads)?;
        if let Some(cache) = cache {
            // A cache that cannot be written is never the game's problem: it bakes again.
            let _ = cache.put(&key, &baked.to_bytes());
        }
        let probes = baked.probes();
        self.renderer.set_baked(Some(Arc::new(baked)));
        Ok(Some((started.elapsed(), probes)))
    }

    /// The grid the game is lit by, as `frost export` writes it beside the scene.
    #[cfg(feature = "protocol")]
    pub(crate) fn baked_bytes(&self) -> Option<Vec<u8>> {
        self.renderer.baked().map(|baked| baked.to_bytes())
    }
}

/// Whether `entity` stands still for the bake: not named in `moving`, nor under a thing that
/// is, and not a body the physics moves.
#[cfg(feature = "protocol")]
fn still(world: &World, entity: Entity, moving: &[String]) -> bool {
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
#[cfg(feature = "protocol")]
fn surface_of(part: &frost_render::bake::Part<'_>) -> frost_render::bake::Surface {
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
    frost_render::bake::Surface {
        albedo: corners,
        glow: [0, 1, 2].map(|c| part.look.glow_factor[c]),
        double_sided: part.look.double_sided,
    }
}

/// A picture's bytes as the model has them: the cooked texture inside it, or the file
/// beside it, read now.
#[cfg(feature = "protocol")]
fn bytes<'a>(due: &'a Due, source: &Source) -> Option<std::borrow::Cow<'a, [u8]>> {
    match due {
        Due::Inside(cooked) => Some(std::borrow::Cow::Borrowed(&cooked[..])),
        Due::Beside(file, _) => {
            source.read_bytes(file).ok().map(|bytes| std::borrow::Cow::Owned(bytes.into_owned()))
        }
    }
}
