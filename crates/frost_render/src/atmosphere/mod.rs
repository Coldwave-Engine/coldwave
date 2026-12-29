//! Opt-in physical sky: live pixel weather and step-budgeted environment rebuilds.
#[cfg(test)]
mod cache_tests;
mod clouds;
mod deck;
mod invalidation;
pub(crate) mod land;
mod lighting;
mod night;
mod params;
mod rebuild;
mod reflection;
mod tables;
#[cfg(test)]
mod tests;
mod uniforms;
use frost_core::World;
use frost_gfx::{SkyData, View3, CASCADES};
use params::Params;
use std::sync::Arc;
use tables::{Tables, R};
#[derive(Debug, Default)]
pub(crate) struct Cache {
    tables: Option<Arc<Tables>>,
    key: Option<(Params, [f32; 3], u32)>,
    built: Option<invalidation::Environment>,
    data: Option<Arc<SkyData>>,
    pending: Option<rebuild::Build>,
    arena: Vec<SkyData>,
    live: Vec<Arc<SkyData>>,
    published: u32,
    last_slice: Option<u32>,
    settle: bool,
    /// The side wanted for a pictured sky's own square (`[render.sky] size`; 0: the default).
    picture_size: u32,
}
impl Cache {
    /// Takes the sky `before` had built, which goes on where this game's is the same one
    /// ([`Renderer::physical_sky`] settles another at once).
    pub(crate) fn take_over(&mut self, before: &mut Self) {
        if self.data.is_none() && self.picture_size == before.picture_size {
            (self.tables, self.built) = (before.tables.take(), before.built.take());
            (self.data, self.arena) = (before.data.take(), std::mem::take(&mut before.arena));
        }
    }

    // Views can retain their uniform values after a frame. Rotate small metadata
    // slots as those views retire, without copying the shared atlas or allocating
    // a new Arc on every frame. Growth is confined to this explicit arena.
    fn live_mut(&mut self) -> &mut SkyData {
        let data = self.data.as_mut().expect("published sky");
        if Arc::strong_count(data) > 1 {
            let free = self.live.iter().position(|slot| Arc::strong_count(slot) == 1);
            let next = if let Some(i) = free {
                let mut next = self.live.swap_remove(i);
                Arc::get_mut(&mut next).unwrap().clone_from(data);
                next
            } else {
                Arc::new((**data).clone())
            };
            self.live.push(std::mem::replace(data, next));
            self.live.truncate(4);
        }
        Arc::get_mut(data).unwrap()
    }
    pub(crate) fn invalidate(&mut self) {
        self.key = None;
        self.built = None;
    }
}
impl crate::Renderer {
    /// How many texels a side a pictured sky (`Sky.picture`) is seen at: `[render.sky] size`,
    /// held between 64 and 1024 and no finer than the picture; 0 is the default, 512. The
    /// sky's light is the picture's own whatever this is.
    pub fn set_sky_size(&mut self, size: u32) {
        if self.atmosphere.picture_size != size {
            self.atmosphere.picture_size = size;
            self.atmosphere.invalidate();
        }
    }
    /// Checks the authored physical-sky model and preset names before drawing.
    pub fn check_sky(&self, world: &World) -> Result<(), String> {
        let Some(solid) = &self.solid else { return Ok(()) };
        for (row, entity) in world.entities(solid.sky).enumerate() {
            for (field, allowed) in [
                ("model", &["", "physical"][..]),
                ("look", &["", "clear", "desert", "alpine", "overcast", "storm"][..]),
                ("clouds", &["", "soft"][..]),
            ] {
                let value = &world.column_str(solid.sky, field).expect("Sky schema")[row];
                if !allowed.contains(&value.as_str()) {
                    return Err(format!(
                        "{}.Sky.{field} names `{value}`; choose {}",
                        world.name_of(entity).unwrap_or("thing"),
                        allowed[1..].join(", ")
                    ));
                }
            }
        }
        Ok(())
    }

    /// Resolve the history-free limit before a still capture, seek or CPU witness.
    /// Live frames use fixed-work slices; captures must not depend on which frames drew.
    pub fn settle_sky(&mut self, world: &World, camera: frost_gfx::Camera) {
        self.atmosphere.settle = true;
        let _ = self.frame_lighting(world, camera);
        self.atmosphere.settle = false;
    }
    /// The world's land, where its grounds stand: every one that is not turned. The last frame's
    /// again while none has come, gone or moved.
    fn land(&self, world: &World) -> Option<land::Land> {
        let solid = self.solid.as_ref()?;
        let (places, eyes) = (self.places.as_ref(), world.eyes(self.player));
        let pieces = || {
            let files = world.column_str(solid.ground, "file").into_iter().flatten();
            world.entities(solid.ground).zip(files).filter_map(|(entity, file)| {
                let (_, tiled) = self.grounds.iter().find(|(name, _)| name == file)?;
                let m = frost_core::Mat4::of(&crate::placed::shown(places, &eyes, entity)?).0.map(f64::from);
                let turned = [1, 2, 4, 6, 8, 9].iter().any(|at| m[*at].abs() > 1e-4);
                let (middle, scale) = ([m[12], m[13], m[14]], [m[0], m[5], m[10]]);
                let stands = !turned && scale.iter().all(|by| *by > 0.0);
                stands.then(|| land::Piece { heights: Arc::clone(&tiled.shape), middle, scale })
            })
        };
        let before = self.atmosphere.key.as_ref().and_then(|(p, ..)| p.land.as_ref());
        match before.filter(|land| land.is_of(pieces())) {
            Some(land) => Some(land.clone()),
            None => land::Land::of(pieces().collect()),
        }
    }
    pub(crate) fn physical_sky(&mut self, world: &World, view: &mut View3) {
        let Some(solid) = self.solid.as_ref() else { return };
        let id = solid.sky;
        let Some(row) = solid.sky_row(&world.eyes(self.player)) else { return };
        let Some(mut p) = Params::read(world, id, row, view.eye) else { return };
        if world.column_bool(id, "land_shadow").is_some_and(|on| on.at(row)) {
            p.land = self.land(world);
        }
        // The physical sky's whole cost a frame, its slices (`sky.slice`) within it: a line
        // of its own in `profile.summary`.
        let _span = frost_profile::span("sky");
        let step = world.change_tick().wrapping_sub(1);
        let day = crate::sky::day(p.time, p.turn);
        for c in 0..3 {
            view.ambient[c] = (view.ambient[c] - day.ambient[c]).max(0.0);
        }
        view.sun = day.towards.map(|n| -n as f32);
        // A sky's light is read from a picture's pixels: one in blocks has none to read.
        #[cfg(feature = "basis")]
        self.out_of_blocks(&p.picture);
        let cache = &mut self.atmosphere;
        // Discontinuous author edits/rewinds settle once. Continuous simulation never
        // takes this path, however far the background integrator is behind the sun.
        let jump = cache.key.as_ref().is_some_and(|(old, _, tick)| {
            let hours = (p.time - old.time).rem_euclid(24.0);
            step < *tick || hours.min(24.0 - hours) > 0.5 || (p.deck() - old.deck()).abs() > 0.25
        });
        let capture_changed =
            cache.settle && cache.built.as_ref().is_none_or(|old| !old.matches_capture(&p, view.eye, step));
        // The game before's, taken over for a sky that is not this one's.
        let other = cache.key.is_none() && cache.built.as_ref().is_some_and(|old| old.changed(&p));
        let settle = capture_changed || jump || other || cache.data.is_none() || cache.built.is_none();
        // A capture owns the exact result, even if a now-reverted live edit left a
        // replacement in flight. Never let that stale job overwrite the capture.
        if settle || cache.settle {
            cache.pending = None;
        }
        let key = (p.clone(), view.eye, step);
        if cache.key.as_ref() != Some(&key) || settle {
            let changed = cache.built.as_ref().is_none_or(|old| old.changed(&p));
            let mut light_changed = cache.key.as_ref().is_none_or(|(old, _, _)| !old.same_light(&p));
            // A ground that came, went or moved leaves the sky as it is but for the land's shade.
            let still = cache.built.as_ref().filter(|old| !changed && !settle && old.p.land != p.land);
            if let Some(old) = still.filter(|_| cache.pending.is_none()) {
                let shown = cache.data.as_deref().expect("a built sky").clone();
                let tables = cache.tables.clone().expect("a built sky's tables");
                let moved = Params { land: p.land.clone(), ..old.p.clone() };
                cache.pending = Some(rebuild::Build::shaded(moved, view.eye, step, tables, shown));
            }
            if cache.pending.is_none() && (changed || settle) {
                let free = cache.arena.iter().position(|d| Arc::strong_count(&d.texels) == 1);
                let data = free.map_or_else(SkyData::default, |i| cache.arena.swap_remove(i));
                let mut job = rebuild::Build::new(p.clone(), view.eye, step, cache.tables.clone(), data);
                job.fine = cache.picture_size;
                cache.pending = Some(job);
            }
            if cache.pending.is_some() && (settle || cache.last_slice != Some(step)) {
                let _span = frost_profile::span("sky.slice");
                let job = cache.pending.as_mut().unwrap();
                // The picture it was begun with to its end, whatever the sky is given meanwhile.
                let picture =
                    self.named.get(&job.p.picture).and_then(|i| self.pictures.get(*i as usize)).filter(
                        |picture| picture.texels == frost_gfx::Texels::Rgba8 && !picture.pixels.is_empty(),
                    );
                let done = if settle {
                    job.whole = true;
                    while !job.slice(picture) {}
                    true
                } else {
                    job.slice(picture)
                };
                cache.last_slice = Some(step);
                if done {
                    let mut job = cache.pending.take().unwrap();
                    job.finish(if settle { None } else { cache.data.as_deref() });
                    cache.tables = Some(job.tables);
                    cache.built = Some(invalidation::Environment {
                        p: job.p,
                        eye: job.eye,
                        step: job.step,
                        exact: settle,
                    });
                    light_changed = true;
                    cache.published = step;
                    job.data.blend = if settle { 1.0 } else { 0.0 };
                    if let Some(old) = cache.data.take() {
                        cache.arena.push((*old).clone());
                    }
                    cache.data = Some(Arc::new(job.data));
                    cache.arena.truncate(3);
                }
            }
            if cache.data.is_some() {
                let tables = cache.tables.clone().unwrap();
                let published = cache.published;
                let data = cache.live_mut();
                if data.blend < 1.0 {
                    data.blend = (step.wrapping_sub(published) as f32 / 30.0).min(1.0);
                }
                if light_changed {
                    uniforms::update(data, &p, &tables, view.eye, step);
                } else {
                    uniforms::weather(data, &p, view.eye, step);
                }
            }
            cache.key = Some(key);
        }
        let t = cache.tables.as_ref().expect("physical sky tables");
        let sun = t.sun([0.0, R + p.altitude / 1000.0, 0.0], day.towards);
        let open = 1.0 - p.closed();
        view.sun_color = [0, 1, 2].map(|c| (sun[c] * p.tint[c] * open) as f32);
        if open <= 0.0 {
            // No sun, no shadow: its map is not drawn.
            (view.shadow, view.cascades) = (None, [None; CASCADES]);
        }
        view.atmosphere = cache.data.clone();
    }
}
